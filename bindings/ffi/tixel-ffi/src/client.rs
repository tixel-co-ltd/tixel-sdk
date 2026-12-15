use std::ffi::{CString, c_char, c_void};
use std::future::Future;
use std::mem::ManuallyDrop;
use std::sync::{Arc, OnceLock};

use tixel_binding_rt::{Client, Runtime, new_runtime};
use tixel_ffi_abi::{
    TIXEL_ERR, TIXEL_ERR_ABORTED, TIXEL_ERR_INVALID_ARGUMENT, TIXEL_OK, drop_handle, handle_ref,
    into_handle,
};
use tixel_rs::commands::{ReadConfig, ReadFirmwareVersion, RestorePhaseCorrection, SetConfig};
use tixel_rs::{Error, Frames, Geometry};
use tokio::sync::watch;

use crate::error_code;
use crate::firmware::{
    FirmwareConfigArray, FirmwareVersionArray, TixelFirmwareConfig, TixelFirmwareVersion,
};
use crate::udp;

pub(crate) type CompletionFn =
    extern "C" fn(code: i32, value: *mut c_void, msg: *const c_char, user_data: *mut c_void);

pub(crate) type CompletionCallback = Option<CompletionFn>;

pub(crate) struct CompletionCtx {
    cb: CompletionFn,
    user_data: *mut c_void,
}

unsafe impl Send for CompletionCtx {}

impl CompletionCtx {
    #[must_use]
    pub(crate) fn new(cb: CompletionCallback, user_data: *mut c_void) -> Option<Self> {
        Some(Self { cb: cb?, user_data })
    }

    pub(crate) fn ok(self, value: *mut c_void) {
        let this = ManuallyDrop::new(self);
        (this.cb)(TIXEL_OK, value, std::ptr::null(), this.user_data);
    }

    pub(crate) fn err(self, message: &str) {
        self.fail(TIXEL_ERR, message);
    }

    pub(crate) fn invalid_argument(self, message: &str) {
        self.fail(TIXEL_ERR_INVALID_ARGUMENT, message);
    }

    pub(crate) fn fail(self, code: i32, message: &str) {
        let this = ManuallyDrop::new(self);
        let msg = CString::new(message.replace('\0', " ")).unwrap_or_default();
        (this.cb)(code, std::ptr::null_mut(), msg.as_ptr(), this.user_data);
    }
}

impl Drop for CompletionCtx {
    fn drop(&mut self) {
        let msg = c"operation aborted";
        (self.cb)(
            TIXEL_ERR_ABORTED,
            std::ptr::null_mut(),
            msg.as_ptr(),
            self.user_data,
        );
    }
}

pub(crate) struct ClientHandle(Client);

pub(crate) struct CancelToken(watch::Sender<bool>);

fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(new_runtime)
}

async fn cancelled(cancel: Option<watch::Receiver<bool>>) {
    if let Some(mut cancel) = cancel
        && cancel.wait_for(|&cancelled| cancelled).await.is_ok()
    {
        return;
    }
    std::future::pending::<()>().await;
}

pub(crate) unsafe fn spawn_completion<T: Send + 'static>(
    ctx: CompletionCtx,
    cancel: *const CancelToken,
    future: impl Future<Output = Result<T, Error>> + Send + 'static,
    into_value: impl FnOnce(T) -> *mut c_void + Send + 'static,
) {
    let cancel = unsafe { handle_ref(cancel) }.map(|token| token.0.subscribe());
    runtime().spawn(async move {
        let result = tokio::select! {
            result = future => result,
            () = cancelled(cancel) => return,
        };
        match result {
            Ok(value) => ctx.ok(into_value(value)),
            Err(e) => ctx.fail(error_code(&e), &e.to_string()),
        }
    });
}

unsafe fn client_ctx(
    client: *const ClientHandle,
    cb: CompletionCallback,
    user_data: *mut c_void,
) -> Option<(Client, CompletionCtx)> {
    let ctx = CompletionCtx::new(cb, user_data)?;
    let Some(client) = (unsafe { handle_ref(client) }) else {
        ctx.err("null client");
        return None;
    };
    Some((client.0.clone(), ctx))
}

unsafe fn send_ctx(
    client: *const ClientHandle,
    frames: *const Arc<Frames>,
    cb: CompletionCallback,
    user_data: *mut c_void,
) -> Option<(Client, Arc<Frames>, CompletionCtx)> {
    let ctx = CompletionCtx::new(cb, user_data)?;
    let (Some(client), Some(frames)) = (unsafe { handle_ref(client) }, unsafe {
        handle_ref::<Arc<Frames>>(frames)
    }) else {
        ctx.err("null argument");
        return None;
    };
    Some((client.0.clone(), Arc::clone(frames), ctx))
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_cancel_token_new() -> *mut CancelToken {
    into_handle(CancelToken(watch::Sender::new(false)))
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_cancel_token_cancel(token: *const CancelToken) {
    if let Some(token) = unsafe { handle_ref(token) } {
        token.0.send_replace(true);
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_cancel_token_free(token: *mut CancelToken) {
    unsafe { drop_handle(token) }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_client_open(
    geometry: *const Geometry,
    iface_kind: u8,
    iface: *const c_char,
    option: udp::TixelTransportOption,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some(ctx) = CompletionCtx::new(cb, user_data) else {
        return;
    };
    let Some(geometry) = (unsafe { handle_ref::<Geometry>(geometry) }) else {
        ctx.invalid_argument("null argument");
        return;
    };
    let option = match unsafe { udp::to_transport_option(iface_kind, iface, option) } {
        Ok(option) => option,
        Err(message) => {
            ctx.invalid_argument(&message);
            return;
        }
    };
    let geometry = geometry.clone();
    unsafe {
        spawn_completion(
            ctx,
            cancel,
            async move { Client::open(&geometry, &option).await },
            |client| into_handle(ClientHandle(client)).cast(),
        );
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_client_num_devices(client: *const ClientHandle) -> usize {
    unsafe { handle_ref(client) }.map_or(0, |client| client.0.num_devices())
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_client_send(
    client: *const ClientHandle,
    frames: *const Arc<Frames>,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some((client, frames, ctx)) = (unsafe { send_ctx(client, frames, cb, user_data) }) else {
        return;
    };
    let future = async move { client.send(&frames).await };
    unsafe { spawn_completion(ctx, cancel, future, |()| std::ptr::null_mut()) };
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_client_submit(
    client: *const ClientHandle,
    frames: *const Arc<Frames>,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
    reply_cb: CompletionCallback,
    reply_user_data: *mut c_void,
) {
    let reply = CompletionCtx::new(reply_cb, reply_user_data);
    let Some((client, frames, ctx)) = (unsafe { send_ctx(client, frames, cb, user_data) }) else {
        return;
    };
    let Some(reply) = reply else {
        ctx.invalid_argument("null reply callback");
        return;
    };
    let cancel = unsafe { handle_ref(cancel) }.map(|token| token.0.subscribe());
    runtime().spawn(async move {
        let submitted = tokio::select! {
            submitted = client.submit(&frames) => submitted,
            () = cancelled(cancel) => return,
        };
        let pending = match submitted {
            Ok(pending) => {
                ctx.ok(std::ptr::null_mut());
                pending
            }
            Err(e) => {
                ctx.fail(error_code(&e), &e.to_string());
                return;
            }
        };
        match pending.await {
            Ok(()) => reply.ok(std::ptr::null_mut()),
            Err(e) => reply.fail(error_code(&e), &e.to_string()),
        }
    });
}

macro_rules! client_unit_call {
    ($name:ident, |$controller:ident| $call:expr) => {
        #[unsafe(no_mangle)]
        pub(crate) unsafe extern "C" fn $name(
            client: *const ClientHandle,
            cancel: *const CancelToken,
            cb: CompletionCallback,
            user_data: *mut c_void,
        ) {
            let Some((client, ctx)) = (unsafe { client_ctx(client, cb, user_data) }) else {
                return;
            };
            unsafe {
                spawn_completion(
                    ctx,
                    cancel,
                    async move {
                        let $controller = client.controller();
                        $call.await
                    },
                    |()| std::ptr::null_mut(),
                );
            }
        }
    };
}

client_unit_call!(tixel_client_store_phase_correction, |controller| controller
    .store_phase_correction());
client_unit_call!(tixel_client_restore_phase_correction, |controller| {
    controller.send(RestorePhaseCorrection)
});

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_client_set_config(
    client: *const ClientHandle,
    config: TixelFirmwareConfig,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some((client, ctx)) = (unsafe { client_ctx(client, cb, user_data) }) else {
        return;
    };
    unsafe {
        spawn_completion(
            ctx,
            cancel,
            async move { client.controller().send(SetConfig(config.into())).await },
            |()| std::ptr::null_mut(),
        );
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_client_read_config(
    client: *const ClientHandle,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some((client, ctx)) = (unsafe { client_ctx(client, cb, user_data) }) else {
        return;
    };
    unsafe {
        spawn_completion(
            ctx,
            cancel,
            async move { client.controller().send(ReadConfig).await },
            |configs| {
                into_handle(FirmwareConfigArray(
                    configs.into_iter().map(Into::into).collect(),
                ))
                .cast()
            },
        );
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_client_read_firmware_version(
    client: *const ClientHandle,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some((client, ctx)) = (unsafe { client_ctx(client, cb, user_data) }) else {
        return;
    };
    unsafe {
        spawn_completion(
            ctx,
            cancel,
            async move { client.controller().send(ReadFirmwareVersion).await },
            |versions| {
                into_handle(FirmwareVersionArray(
                    versions
                        .into_iter()
                        .map(|v| {
                            vec![TixelFirmwareVersion {
                                major: v.major,
                                minor: v.minor,
                                patch: v.patch,
                            }]
                        })
                        .collect(),
                ))
                .cast()
            },
        );
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_client_free(client: *mut ClientHandle) {
    unsafe { drop_handle(client) }
}
