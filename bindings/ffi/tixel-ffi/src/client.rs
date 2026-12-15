use std::ffi::{CString, c_char, c_void};
use std::future::Future;
use std::mem::ManuallyDrop;
use std::sync::{Arc, OnceLock};

use tixel_binding_rt::{
    Client, DeviceRequest, Payload, Reply, Request, Runtime, Target, new_runtime,
};
use tixel_ffi_abi::{
    TIXEL_ERR_ABORTED, TIXEL_ERR_INVALID_ARGUMENT, TIXEL_OK, drop_handle, handle_ref, into_handle,
};
use tixel_rs::{Error, Frames, Geometry};
use tokio::sync::watch;

use crate::error_code;
use crate::firmware::TixelFirmwareConfig;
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
        ctx.invalid_argument("null client");
        return None;
    };
    Some((client.0.clone(), ctx))
}

unsafe fn frames_payload(frames: *const Arc<Frames>) -> Option<Payload> {
    unsafe { handle_ref::<Arc<Frames>>(frames) }.map(|frames| Payload::Frames(Arc::clone(frames)))
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct TixelRequest {
    pub kind: u8,
    pub enabled: bool,
    pub config: TixelFirmwareConfig,
}

fn request_payload(request: TixelRequest) -> Option<Payload> {
    let device = |request| Some(Request::Device(request));
    let request = match request.kind {
        0 => device(DeviceRequest::ReadFirmwareVersion),
        1 => device(DeviceRequest::ReadDeviceInfo),
        2 => device(DeviceRequest::Heartbeat),
        3 => device(DeviceRequest::ReadSyncStatus),
        4 => device(DeviceRequest::ReadConfig),
        5 => device(DeviceRequest::SetConfig(request.config.into())),
        6 => device(DeviceRequest::RestorePhaseCorrection),
        7 => Some(Request::Synchronize),
        8 => device(DeviceRequest::StorePhaseCorrection),
        9 => Some(Request::EnableSync(request.enabled)),
        _ => None,
    };
    request.map(Payload::Request)
}

fn target(device: i32, payload: Option<Payload>) -> Result<Target, &'static str> {
    let payload = payload.ok_or("invalid request")?;
    Target::new(usize::try_from(device).ok(), payload)
        .ok_or("the request cannot be sent to a single device")
}

fn reply_value(reply: Reply) -> *mut c_void {
    match reply {
        Reply::Done => std::ptr::null_mut(),
        reply @ (Reply::FirmwareVersion(_)
        | Reply::DeviceInfo(_)
        | Reply::Heartbeat(_)
        | Reply::SyncStatus(_)
        | Reply::Config(_)) => into_handle(reply).cast(),
    }
}

unsafe fn send(
    client: *const ClientHandle,
    device: i32,
    payload: Option<Payload>,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some((client, ctx)) = (unsafe { client_ctx(client, cb, user_data) }) else {
        return;
    };
    let target = match target(device, payload) {
        Ok(target) => target,
        Err(message) => {
            ctx.invalid_argument(message);
            return;
        }
    };
    let future = async move { client.send(&target).await };
    unsafe { spawn_completion(ctx, cancel, future, reply_value) };
}

#[allow(clippy::too_many_arguments)]
unsafe fn submit(
    client: *const ClientHandle,
    device: i32,
    payload: Option<Payload>,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
    reply_cb: CompletionCallback,
    reply_user_data: *mut c_void,
) {
    let reply = CompletionCtx::new(reply_cb, reply_user_data);
    let Some((client, ctx)) = (unsafe { client_ctx(client, cb, user_data) }) else {
        return;
    };
    let Some(reply) = reply else {
        ctx.invalid_argument("null reply callback");
        return;
    };
    let target = match target(device, payload) {
        Ok(target) => target,
        Err(message) => {
            ctx.invalid_argument(message);
            return;
        }
    };
    let cancel = unsafe { handle_ref(cancel) }.map(|token| token.0.subscribe());
    runtime().spawn(async move {
        let submitted = tokio::select! {
            submitted = client.submit(&target) => submitted,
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
            Ok(value) => reply.ok(reply_value(value)),
            Err(e) => reply.fail(error_code(&e), &e.to_string()),
        }
    });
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
    device: i32,
    frames: *const Arc<Frames>,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    unsafe {
        send(
            client,
            device,
            frames_payload(frames),
            cancel,
            cb,
            user_data,
        );
    }
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "C" fn tixel_client_submit(
    client: *const ClientHandle,
    device: i32,
    frames: *const Arc<Frames>,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
    reply_cb: CompletionCallback,
    reply_user_data: *mut c_void,
) {
    unsafe {
        submit(
            client,
            device,
            frames_payload(frames),
            cancel,
            cb,
            user_data,
            reply_cb,
            reply_user_data,
        );
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_client_send_request(
    client: *const ClientHandle,
    device: i32,
    request: TixelRequest,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    unsafe {
        send(
            client,
            device,
            request_payload(request),
            cancel,
            cb,
            user_data,
        );
    }
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "C" fn tixel_client_submit_request(
    client: *const ClientHandle,
    device: i32,
    request: TixelRequest,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
    reply_cb: CompletionCallback,
    reply_user_data: *mut c_void,
) {
    unsafe {
        submit(
            client,
            device,
            request_payload(request),
            cancel,
            cb,
            user_data,
            reply_cb,
            reply_user_data,
        );
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_client_free(client: *mut ClientHandle) {
    unsafe { drop_handle(client) }
}
