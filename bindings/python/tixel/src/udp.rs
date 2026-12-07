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
        realign_attempts = CoreOption::default().realign_attempts,
        max_inflight = CoreOption::default().max_inflight,
        init_arrays_on_open = CoreOption::default().init_arrays_on_open,
    ))]
    fn new(
        #[pyo3(from_py_with = extract_iface)] iface: CoreInterface,
        realign_attempts: usize,
        max_inflight: usize,
        init_arrays_on_open: bool,
    ) -> PyResult<Self> {
        if max_inflight == 0 {
            return Err(invalid_argument("max_inflight must be >= 1"));
        }
        Ok(Self(CoreOption {
            iface,
            realign_attempts,
            max_inflight,
            init_arrays_on_open,
            heartbeat_interval: None,
        }))
    }

    #[getter]
    fn iface(&self) -> Interface {
        Interface(self.0.iface.clone())
    }

    #[getter]
    fn realign_attempts(&self) -> usize {
        self.0.realign_attempts
    }

    #[getter]
    fn max_inflight(&self) -> usize {
        self.0.max_inflight
    }

    #[getter]
    fn init_arrays_on_open(&self) -> bool {
        self.0.init_arrays_on_open
    }

    fn __repr__(&self) -> String {
        format!("{:?}", self.0)
    }
}
