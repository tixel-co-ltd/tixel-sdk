use std::ffi::c_char;
use std::time::Duration;

use tixel_ffi_abi::{cstr_to_string, to_ns, write_out};
use tixel_rs::Interface;
use tixel_rs::udp::TransportOption;

pub(crate) const TIXEL_IFACE_AUTO: u8 = 0;
pub(crate) const TIXEL_IFACE_NAME: u8 = 1;
pub(crate) const TIXEL_IFACE_LOOPBACK: u8 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TixelTransportOption {
    pub timeout_ns: u64,
    pub open_timeout_ns: u64,
    pub realign_timeout_ns: u64,
    pub realign_attempts: u64,
    pub max_inflight: u64,
    pub init_arrays_on_open: bool,
}

impl From<&TransportOption> for TixelTransportOption {
    fn from(option: &TransportOption) -> Self {
        Self {
            timeout_ns: to_ns(option.timeout),
            open_timeout_ns: to_ns(option.open_timeout),
            realign_timeout_ns: to_ns(option.realign_timeout),
            realign_attempts: option.realign_attempts as u64,
            max_inflight: option.max_inflight as u64,
            init_arrays_on_open: option.init_arrays_on_open,
        }
    }
}

pub(crate) unsafe fn to_transport_option(
    iface_kind: u8,
    iface: *const c_char,
    option: TixelTransportOption,
) -> Result<TransportOption, String> {
    let iface = match iface_kind {
        TIXEL_IFACE_AUTO => Interface::Auto,
        TIXEL_IFACE_NAME | TIXEL_IFACE_LOOPBACK => {
            let Some(value) = (unsafe { cstr_to_string(iface) }) else {
                return Err("null iface".to_owned());
            };
            if iface_kind == TIXEL_IFACE_NAME {
                Interface::Name(value)
            } else {
                Interface::Loopback(
                    value
                        .parse::<u16>()
                        .map_err(|_| format!("loopback port is not a port number: {value}"))?,
                )
            }
        }
        kind => return Err(format!("unknown iface kind: {kind}")),
    };
    let count = |field: &str, value: u64| {
        usize::try_from(value).map_err(|_| format!("{field} is out of range: {value}"))
    };
    Ok(TransportOption {
        iface,
        timeout: Duration::from_nanos(option.timeout_ns),
        open_timeout: Duration::from_nanos(option.open_timeout_ns),
        realign_timeout: Duration::from_nanos(option.realign_timeout_ns),
        realign_attempts: count("realign_attempts", option.realign_attempts)?,
        max_inflight: count("max_inflight", option.max_inflight)?,
        init_arrays_on_open: option.init_arrays_on_open,
    })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_transport_option_default(
    out: *mut TixelTransportOption,
) -> i32 {
    unsafe { write_out(out, (&TransportOption::default()).into()) }
}

#[cfg(test)]
mod tests {
    use std::ffi::CString;
    use std::sync::mpsc::{Sender, channel};

    use tixel_ffi_abi::{TIXEL_ERR_INVALID_ARGUMENT, TIXEL_OK};
    use tixel_rs::Geometry;
    use tixel_rs::geometry::Tixel;

    use super::*;

    fn default_option() -> TixelTransportOption {
        let mut option = TixelTransportOption {
            timeout_ns: 0,
            open_timeout_ns: 0,
            realign_timeout_ns: 0,
            realign_attempts: 0,
            max_inflight: 0,
            init_arrays_on_open: false,
        };
        assert_eq!(
            unsafe { tixel_transport_option_default(&raw mut option) },
            TIXEL_OK
        );
        option
    }

    fn convert(kind: u8, iface: Option<&str>) -> Result<TransportOption, String> {
        let iface = iface.map(|s| CString::new(s).unwrap());
        unsafe {
            to_transport_option(
                kind,
                iface.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
                default_option(),
            )
        }
    }

    #[test]
    fn the_defaults_reach_c_unchanged() {
        assert_eq!(
            convert(TIXEL_IFACE_AUTO, None),
            Ok(TransportOption::default())
        );
        assert_eq!(
            unsafe { tixel_transport_option_default(std::ptr::null_mut()) },
            TIXEL_ERR_INVALID_ARGUMENT
        );
    }

    #[test]
    fn every_field_reaches_the_rust_option() {
        let option = TixelTransportOption {
            timeout_ns: 1_000_000,
            open_timeout_ns: 2_000_000,
            realign_timeout_ns: 3_000_000,
            realign_attempts: 4,
            max_inflight: 5,
            init_arrays_on_open: false,
        };
        let converted =
            unsafe { to_transport_option(TIXEL_IFACE_AUTO, std::ptr::null(), option) }.unwrap();
        assert_eq!(
            converted,
            TransportOption {
                iface: Interface::Auto,
                timeout: Duration::from_millis(1),
                open_timeout: Duration::from_millis(2),
                realign_timeout: Duration::from_millis(3),
                realign_attempts: 4,
                max_inflight: 5,
                init_arrays_on_open: false,
            }
        );
    }

    #[test]
    fn the_interface_kinds_map_to_the_rust_variants() {
        assert_eq!(
            convert(TIXEL_IFACE_NAME, Some("eth0")).map(|o| o.iface),
            Ok(Interface::Name("eth0".to_owned()))
        );
        assert_eq!(
            convert(TIXEL_IFACE_LOOPBACK, Some("40000")).map(|o| o.iface),
            Ok(Interface::Loopback(40000))
        );
        assert_eq!(
            convert(TIXEL_IFACE_LOOPBACK, Some("x")),
            Err("loopback port is not a port number: x".to_owned())
        );
        assert_eq!(
            convert(TIXEL_IFACE_NAME, None),
            Err("null iface".to_owned())
        );
        assert_eq!(convert(9, None), Err("unknown iface kind: 9".to_owned()));
        assert_eq!(
            convert(TIXEL_IFACE_AUTO, Some("eth0")).map(|o| o.iface),
            Ok(Interface::Auto)
        );
    }

    type OpenResult = (i32, usize, String);

    extern "C" fn report_open(
        code: i32,
        value: *mut std::ffi::c_void,
        message: *const c_char,
        user_data: *mut std::ffi::c_void,
    ) {
        let done = unsafe { Box::from_raw(user_data.cast::<Sender<OpenResult>>()) };
        let message = if message.is_null() {
            String::new()
        } else {
            unsafe { std::ffi::CStr::from_ptr(message) }
                .to_string_lossy()
                .into_owned()
        };
        let _ = done.send((code, value as usize, message));
    }

    fn open(geometry: *const Geometry, iface_kind: u8) -> OpenResult {
        let (done, finished) = channel();
        unsafe {
            crate::tixel_client_open(
                geometry,
                iface_kind,
                std::ptr::null(),
                default_option(),
                std::ptr::null(),
                Some(report_open),
                Box::into_raw(Box::new(done)).cast(),
            );
        }
        finished.recv().unwrap()
    }

    #[test]
    fn a_rejected_client_open_reports_the_reason() {
        let (code, client, message) = open(std::ptr::null(), TIXEL_IFACE_AUTO);
        assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, code);
        assert_eq!(0, client);
        assert_eq!("null argument", message);

        let geometry = Geometry::new(vec![Tixel::default()]);
        let (code, client, message) = open(&raw const geometry, TIXEL_IFACE_NAME);
        assert_eq!(TIXEL_ERR_INVALID_ARGUMENT, code);
        assert_eq!(0, client);
        assert_eq!("null iface", message);
    }

    #[test]
    fn a_client_open_without_a_callback_does_nothing() {
        let geometry = Geometry::new(vec![Tixel::default()]);
        unsafe {
            crate::tixel_client_open(
                &raw const geometry,
                TIXEL_IFACE_AUTO,
                std::ptr::null(),
                default_option(),
                std::ptr::null(),
                None,
                std::ptr::null_mut(),
            );
        }
    }
}
