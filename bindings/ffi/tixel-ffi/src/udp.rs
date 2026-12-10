use std::ffi::c_char;
use std::num::NonZeroUsize;

use tixel_ffi_abi::{cstr_to_string, write_out};
use tixel_rs::Interface;
use tixel_rs::udp::TransportOption;

pub(crate) const TIXEL_IFACE_AUTO: u8 = 0;
pub(crate) const TIXEL_IFACE_NAME: u8 = 1;
pub(crate) const TIXEL_IFACE_LOOPBACK: u8 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TixelTransportOption {
    pub send_buffer_bytes: u64,
    pub init_arrays_on_open: bool,
}

impl From<&TransportOption> for TixelTransportOption {
    fn from(option: &TransportOption) -> Self {
        Self {
            send_buffer_bytes: option.send_buffer_bytes.map_or(0, |b| b.get() as u64),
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
    let send_buffer_bytes = usize::try_from(option.send_buffer_bytes).map_err(|_| {
        format!(
            "send_buffer_bytes is out of range: {}",
            option.send_buffer_bytes
        )
    })?;
    Ok(TransportOption {
        iface,
        send_buffer_bytes: NonZeroUsize::new(send_buffer_bytes),
        init_arrays_on_open: option.init_arrays_on_open,
        heartbeat_interval: None,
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
            send_buffer_bytes: 1,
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
            send_buffer_bytes: 5,
            init_arrays_on_open: false,
        };
        let converted =
            unsafe { to_transport_option(TIXEL_IFACE_AUTO, std::ptr::null(), option) }.unwrap();
        assert_eq!(
            converted,
            TransportOption {
                iface: Interface::Auto,
                send_buffer_bytes: NonZeroUsize::new(5),
                init_arrays_on_open: false,
                heartbeat_interval: None,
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
