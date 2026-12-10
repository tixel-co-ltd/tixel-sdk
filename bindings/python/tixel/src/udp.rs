use std::num::NonZeroUsize;
use std::time::Duration;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use tixel_python_capsule::error::invalid_argument;
use tixel_python_capsule::extract::extract_duration;
use tixel_rs::Interface as CoreInterface;
use tixel_rs::protocol::TIXEL_UDP_PORT;
use tixel_rs::udp::TransportOption as CoreOption;

pub(crate) fn none_or_duration(obj: &Bound<'_, PyAny>) -> PyResult<Option<Duration>> {
    if obj.is_none() {
        return Ok(None);
    }
    extract_duration(obj).map(Some)
}

#[pyclass(name = "Interface", module = "tixel", eq, hash, frozen, from_py_object)]
#[derive(Clone, PartialEq, Eq)]
pub struct Interface(pub(crate) CoreInterface);

impl core::hash::Hash for Interface {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        format!("{:?}", self.0).hash(state);
    }
}

#[pymethods]
impl Interface {
    #[classattr]
    #[pyo3(name = "Auto")]
    fn auto() -> Self {
        Self(CoreInterface::Auto)
    }

    #[staticmethod]
    #[pyo3(name = "Name")]
    fn name(name: String) -> Self {
        Self(CoreInterface::Name(name))
    }

    #[staticmethod]
    #[pyo3(name = "Loopback", signature = (port = TIXEL_UDP_PORT))]
    fn loopback(port: u16) -> Self {
        Self(CoreInterface::Loopback(port))
    }

    fn __repr__(&self) -> String {
        match &self.0 {
            CoreInterface::Name(name) => format!("Interface.Name({name:?})"),
            CoreInterface::Loopback(port) => format!("Interface.Loopback({port})"),
            CoreInterface::Auto | _ => "Interface.Auto".to_owned(),
        }
    }
}

fn extract_iface(obj: &Bound<'_, PyAny>) -> PyResult<CoreInterface> {
    if let Ok(iface) = obj.extract::<Interface>() {
        return Ok(iface.0);
    }
    if let Ok(name) = obj.extract::<String>() {
        return Ok(CoreInterface::from(name));
    }
    Err(PyTypeError::new_err(
        "iface must be an Interface or an interface name",
    ))
}

#[pyclass(name = "TransportOption", module = "tixel", eq)]
#[derive(PartialEq)]
pub struct TransportOption(pub(crate) CoreOption);

#[pymethods]
impl TransportOption {
    #[new]
    #[pyo3(signature = (
        iface = CoreOption::default().iface,
        send_buffer_bytes = None,
        init_arrays_on_open = CoreOption::default().init_arrays_on_open,
    ))]
    fn new(
        #[pyo3(from_py_with = extract_iface)] iface: CoreInterface,
        send_buffer_bytes: Option<usize>,
        init_arrays_on_open: bool,
    ) -> PyResult<Self> {
        let send_buffer_bytes = send_buffer_bytes
            .map(|b| {
                NonZeroUsize::new(b)
                    .ok_or_else(|| invalid_argument("send_buffer_bytes must be >= 1"))
            })
            .transpose()?;
        Ok(Self(CoreOption {
            iface,
            send_buffer_bytes,
            init_arrays_on_open,
            heartbeat_interval: None,
        }))
    }

    #[getter]
    fn iface(&self) -> Interface {
        Interface(self.0.iface.clone())
    }

    #[getter]
    fn send_buffer_bytes(&self) -> Option<usize> {
        self.0.send_buffer_bytes.map(NonZeroUsize::get)
    }

    #[getter]
    fn init_arrays_on_open(&self) -> bool {
        self.0.init_arrays_on_open
    }

    fn __repr__(&self) -> String {
        format!("{:?}", self.0)
    }
}
