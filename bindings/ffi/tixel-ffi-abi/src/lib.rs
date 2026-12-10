use std::ffi::{CString, c_char, c_void};
use std::mem::ManuallyDrop;
use std::ptr::NonNull;

use tixel_rs_core::value::{Intensity, Phase, SamplingConfig};

const fn parse_version_field(s: &str) -> u16 {
    let bytes = s.as_bytes();
    let mut value = 0u16;
    let mut i = 0;
    while i < bytes.len() {
        value = value * 10 + (bytes[i] - b'0') as u16;
        i += 1;
    }
    assert!(value <= 0x3FF, "version field does not fit in 10 bits");
    value
}

pub const TIXEL_ABI_VERSION_MAJOR: u16 = parse_version_field(env!("CARGO_PKG_VERSION_MAJOR"));
pub const TIXEL_ABI_VERSION_MINOR: u16 = parse_version_field(env!("CARGO_PKG_VERSION_MINOR"));
pub const TIXEL_ABI_VERSION_PATCH: u16 = parse_version_field(env!("CARGO_PKG_VERSION_PATCH"));

#[must_use]
pub const fn abi_version() -> u32 {
    ((TIXEL_ABI_VERSION_MAJOR as u32) << 20)
        | ((TIXEL_ABI_VERSION_MINOR as u32) << 10)
        | TIXEL_ABI_VERSION_PATCH as u32
}

#[macro_export]
macro_rules! export_abi_version {
    () => {
        #[unsafe(no_mangle)]
        pub extern "C" fn tixel_abi_version() -> u32 {
            $crate::abi_version()
        }
    };
}

pub const TIXEL_OK: i32 = 0;
pub const TIXEL_ERR: i32 = -1;
pub const TIXEL_ERR_TIMEOUT: i32 = -2;
pub const TIXEL_ERR_DEVICE: i32 = -3;
pub const TIXEL_ERR_NETWORK: i32 = -4;
pub const TIXEL_ERR_INVALID_ARGUMENT: i32 = -5;
pub const TIXEL_ERR_ABORTED: i32 = -7;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TixelFirmwareVersion {
    pub major: u8,
    pub minor: u8,
    pub patch: u16,
}

#[repr(transparent)]
pub struct Buffer<T>(pub Vec<Vec<T>>);

pub type PhaseBuffer = Buffer<Phase>;
pub type IntensityBuffer = Buffer<Intensity>;

#[repr(transparent)]
pub struct ModulationBuffer(pub Vec<u8>);

#[must_use]
pub fn into_handle<T>(value: T) -> *mut T {
    Box::into_raw(Box::new(value))
}

pub unsafe fn drop_handle<T>(ptr: *mut T) {
    if !ptr.is_null() {
        drop(unsafe { Box::from_raw(ptr) });
    }
}

pub unsafe fn take_handle<T>(ptr: *mut T) -> Option<T> {
    let ptr = NonNull::new(ptr)?;
    Some(*unsafe { Box::from_raw(ptr.as_ptr()) })
}

pub unsafe fn handle_ref<'a, T>(ptr: *const T) -> Option<&'a T> {
    unsafe { ptr.as_ref() }
}

pub unsafe fn handle_mut<'a, T>(ptr: *mut T) -> Option<&'a mut T> {
    unsafe { ptr.as_mut() }
}

pub unsafe fn slice_ref<'a, T>(ptr: *const T, len: usize) -> Option<&'a [T]> {
    if len == 0 {
        return Some(&[]);
    }
    let ptr = NonNull::new(ptr.cast_mut())?;
    Some(unsafe { std::slice::from_raw_parts(ptr.as_ptr().cast_const(), len) })
}

pub unsafe fn slice_mut<'a, T>(ptr: *mut T, len: usize) -> Option<&'a mut [T]> {
    if len == 0 {
        return Some(&mut []);
    }
    let ptr = NonNull::new(ptr)?;
    Some(unsafe { std::slice::from_raw_parts_mut(ptr.as_ptr(), len) })
}

#[must_use]
pub unsafe fn cstr_to_string(ptr: *const c_char) -> Option<String> {
    let ptr = NonNull::new(ptr.cast_mut())?;
    Some(
        unsafe { std::ffi::CStr::from_ptr(ptr.as_ptr().cast_const()) }
            .to_string_lossy()
            .into_owned(),
    )
}

pub unsafe fn write_cstr(buf: *mut c_char, len: usize, s: &str) {
    let Some(buf) = NonNull::new(buf) else {
        return;
    };
    if len == 0 {
        return;
    }
    let bytes = s.as_bytes();
    let n = bytes.len().min(len - 1);

    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr().cast::<c_char>(), buf.as_ptr(), n);
        *buf.as_ptr().add(n) = 0;
    }
}

pub unsafe fn write_out<T>(ptr: *mut T, value: T) -> i32 {
    let Some(ptr) = NonNull::new(ptr) else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    unsafe { ptr.as_ptr().write(value) };
    TIXEL_OK
}

pub unsafe fn into_handle_or_err<T, E: std::fmt::Display>(
    result: Result<T, E>,
    out_err: *mut c_char,
    out_err_len: usize,
) -> *mut T {
    match result {
        Ok(value) => into_handle(value),
        Err(e) => {
            unsafe { write_cstr(out_err, out_err_len, &e.to_string()) };
            std::ptr::null_mut()
        }
    }
}

pub unsafe fn finish<E: std::fmt::Display>(
    result: Result<(), E>,
    out_err: *mut c_char,
    out_err_len: usize,
) -> i32 {
    match result {
        Ok(()) => TIXEL_OK,
        Err(e) => {
            unsafe { write_cstr(out_err, out_err_len, &e.to_string()) };
            TIXEL_ERR_INVALID_ARGUMENT
        }
    }
}

#[must_use]
pub fn first_error(codes: &[i32]) -> i32 {
    codes
        .iter()
        .copied()
        .find(|&code| code != TIXEL_OK)
        .unwrap_or(TIXEL_OK)
}

#[must_use]
pub fn to_sampling_config(divide: u16) -> Option<SamplingConfig> {
    std::num::NonZeroU16::new(divide).map(SamplingConfig::new)
}

pub type CompletionFn =
    extern "C" fn(code: i32, value: *mut c_void, msg: *const c_char, user_data: *mut c_void);

pub type CompletionCallback = Option<CompletionFn>;

pub struct CompletionCtx {
    cb: CompletionFn,
    user_data: *mut c_void,
}

unsafe impl Send for CompletionCtx {}

impl CompletionCtx {
    #[must_use]
    pub fn new(cb: CompletionCallback, user_data: *mut c_void) -> Option<Self> {
        Some(Self { cb: cb?, user_data })
    }

    pub fn ok(self, value: *mut c_void) {
        let this = ManuallyDrop::new(self);
        (this.cb)(TIXEL_OK, value, std::ptr::null(), this.user_data);
    }

    pub fn err(self, message: &str) {
        self.fail(TIXEL_ERR, message);
    }

    pub fn invalid_argument(self, message: &str) {
        self.fail(TIXEL_ERR_INVALID_ARGUMENT, message);
    }

    pub fn fail(self, code: i32, message: &str) {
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

#[must_use]
pub fn to_ns(d: std::time::Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}
