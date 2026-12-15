use std::time::Duration;

use std::sync::Arc;

use pyo3::exceptions::{PyIndexError, PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use tixel_binding_rt::{Payload, Target};
use tixel_python_capsule::convert::{
    duration_to_py, extract_duration, geometry_to_py, none_or_duration,
};
use tixel_python_capsule::error::client as client_error;
use tixel_python_capsule::{capsule_of, geometry_from_capsule};
use tixel_rs::{FirmwareConfig as CoreFirmwareConfig, Frames, Geometry};

use crate::future::{Completed, Completer, abort_on_cancel, future_into_py, running_loop};
use crate::push_command::{Expand, command_of};
use crate::requests::{Replied, request_of};
use crate::runtime;

#[pyclass(name = "FirmwareVersion", module = "tixel", eq, ord, hash, frozen)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FirmwareVersion(u8, u8, u16);

impl From<tixel_rs::FirmwareVersion> for FirmwareVersion {
    fn from(v: tixel_rs::FirmwareVersion) -> Self {
        Self(v.major, v.minor, v.patch)
    }
}

#[pymethods]
impl FirmwareVersion {
    #[new]
    fn new(major: u8, minor: u8, patch: u16) -> Self {
        Self(major, minor, patch)
    }

    #[getter]
    fn major(&self) -> u8 {
        self.0
    }

    #[getter]
    fn minor(&self) -> u8 {
        self.1
    }

    #[getter]
    fn patch(&self) -> u16 {
        self.2
    }

    fn __str__(&self) -> String {
        tixel_rs::FirmwareVersion::new(self.0, self.1, self.2).to_string()
    }

    pub(crate) fn __repr__(&self) -> String {
        format!("FirmwareVersion({})", self.__str__())
    }
}

#[pyclass(name = "FirmwareConfig", module = "tixel", eq, frozen, from_py_object)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FirmwareConfig(pub(crate) CoreFirmwareConfig);

#[pymethods]
impl FirmwareConfig {
    #[new]
    #[pyo3(signature = (
        *,
        ptp_sync_interval = CoreFirmwareConfig::default().ptp_sync_interval,
        ptp_step_threshold = CoreFirmwareConfig::default().ptp_step_threshold,
        ptp_max_rate_ppb = CoreFirmwareConfig::default().ptp_max_rate_ppb,
        ptp_kp_milli = CoreFirmwareConfig::default().ptp_kp_milli,
        ptp_ki_milli = CoreFirmwareConfig::default().ptp_ki_milli,
        failsafe_host_timeout = CoreFirmwareConfig::default().failsafe_host_timeout,
        failsafe_ptp_unlock_timeout = CoreFirmwareConfig::default().failsafe_ptp_unlock_timeout,
        watchdog_timeout = CoreFirmwareConfig::default().watchdog_timeout,
    ))]
    #[allow(clippy::too_many_arguments, clippy::similar_names)]
    fn new(
        #[pyo3(from_py_with = extract_duration)] ptp_sync_interval: Duration,
        #[pyo3(from_py_with = extract_duration)] ptp_step_threshold: Duration,
        ptp_max_rate_ppb: u32,
        ptp_kp_milli: u32,
        ptp_ki_milli: u32,
        #[pyo3(from_py_with = none_or_duration)] failsafe_host_timeout: Option<Duration>,
        #[pyo3(from_py_with = none_or_duration)] failsafe_ptp_unlock_timeout: Option<Duration>,
        #[pyo3(from_py_with = none_or_duration)] watchdog_timeout: Option<Duration>,
    ) -> Self {
        Self(CoreFirmwareConfig {
            ptp_sync_interval,
            ptp_step_threshold,
            ptp_max_rate_ppb,
            ptp_kp_milli,
            ptp_ki_milli,
            failsafe_host_timeout,
            failsafe_ptp_unlock_timeout,
            watchdog_timeout,
        })
    }

    #[getter]
    fn ptp_sync_interval<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        duration_to_py(py, self.0.ptp_sync_interval)
    }

    #[getter]
    fn ptp_step_threshold<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        duration_to_py(py, self.0.ptp_step_threshold)
    }

    #[getter]
    fn ptp_max_rate_ppb(&self) -> u32 {
        self.0.ptp_max_rate_ppb
    }

    #[getter]
    fn ptp_kp_milli(&self) -> u32 {
        self.0.ptp_kp_milli
    }

    #[getter]
    fn ptp_ki_milli(&self) -> u32 {
        self.0.ptp_ki_milli
    }

    #[getter]
    fn failsafe_host_timeout<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0
            .failsafe_host_timeout
            .map(|d| duration_to_py(py, d))
            .transpose()
    }

    #[getter]
    fn failsafe_ptp_unlock_timeout<'py>(
        &self,
        py: Python<'py>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0
            .failsafe_ptp_unlock_timeout
            .map(|d| duration_to_py(py, d))
            .transpose()
    }

    #[getter]
    fn watchdog_timeout<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0
            .watchdog_timeout
            .map(|d| duration_to_py(py, d))
            .transpose()
    }

    fn __repr__(&self) -> String {
        format!("{:?}", self.0)
    }
}

#[pyclass(name = "Client", module = "tixel")]
pub struct Client {
    inner: Option<tixel_binding_rt::Client>,
    geometry: Geometry,
}

impl Client {
    fn shared(&self) -> PyResult<tixel_binding_rt::Client> {
        self.inner
            .clone()
            .ok_or_else(|| PyRuntimeError::new_err("the client has been released"))
    }

    fn payload(&self, request: &Bound<'_, PyAny>) -> PyResult<(tixel_binding_rt::Client, Payload)> {
        let client = self.shared()?;
        if let Some(request) = request_of(request) {
            return Ok((client, Payload::Request(request)));
        }
        let command = command_of(request, &self.geometry)?;
        let frames =
            Frames::encode(client.geometry(), Expand(command.as_ref())).map_err(client_error)?;
        Ok((client, Payload::Frames(Arc::new(frames))))
    }

    fn target(
        &self,
        device: Option<usize>,
        request: &Bound<'_, PyAny>,
    ) -> PyResult<(tixel_binding_rt::Client, Target)> {
        let (client, payload) = self.payload(request)?;
        let target = Target::new(device, payload).ok_or_else(|| {
            PyTypeError::new_err(format!(
                "{} cannot be sent to a single device",
                request
                    .get_type()
                    .name()
                    .map_or_else(|_| "the request".into(), |name| name.to_string())
            ))
        })?;
        Ok((client, target))
    }

    fn send_to<'py>(
        &self,
        py: Python<'py>,
        device: Option<usize>,
        request: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let (client, target) = self.target(device, request)?;
        future_into_py(py, async move {
            let reply = client.send(&target).await?;
            Ok(Replied { reply, device })
        })
    }

    fn submit_to<'py>(
        &self,
        py: Python<'py>,
        device: Option<usize>,
        request: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let (client, target) = self.target(device, request)?;
        let event_loop = running_loop(py)?;
        let (submitted, on_submitted) = Completer::new(py, &event_loop)?;
        let (reply, on_replied) = Completer::new(py, &event_loop)?;
        let reply_handle = reply.clone().unbind();
        let task = runtime::spawn(py, async move {
            match client.submit(&target).await {
                Ok(pending) => {
                    on_submitted.complete(Ok(reply_handle));
                    on_replied.complete(pending.await.map(|reply| Replied { reply, device }));
                }
                Err(e) => on_submitted.complete::<Completed>(Err(e)),
            }
        })?;
        abort_on_cancel(&submitted, task.clone())?;
        abort_on_cancel(&reply, task)?;
        Ok(submitted)
    }
}

#[pymethods]
impl Client {
    #[staticmethod]
    fn open<'py>(
        py: Python<'py>,
        geometry: &Bound<'py, PyAny>,
        option: &crate::udp::TransportOption,
    ) -> PyResult<Bound<'py, PyAny>> {
        let geometry = geometry_from_capsule(&capsule_of(geometry)?)?.clone();
        let option = option.0.clone();
        future_into_py(py, async move {
            let inner = tixel_binding_rt::Client::open(&geometry, &option).await?;
            Ok(Client {
                inner: Some(inner),
                geometry,
            })
        })
    }

    fn num_devices(&self) -> PyResult<usize> {
        self.shared()?;
        Ok(self.geometry.num_devices())
    }

    fn geometry<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        geometry_to_py(py, &self.geometry)
    }

    fn device(slf: Bound<'_, Self>, device: usize) -> PyResult<DeviceClient> {
        let num_devices = slf.borrow().num_devices()?;
        if device >= num_devices {
            return Err(PyIndexError::new_err(format!(
                "device index {device} is out of range for {num_devices} devices"
            )));
        }
        Ok(DeviceClient {
            client: slf.unbind(),
            device,
        })
    }

    fn send<'py>(
        &self,
        py: Python<'py>,
        request: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.send_to(py, None, request)
    }

    fn submit<'py>(
        &self,
        py: Python<'py>,
        request: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.submit_to(py, None, request)
    }

    fn __enter__(slf: Bound<'_, Self>) -> Bound<'_, Self> {
        slf
    }

    #[pyo3(signature = (_exc_type = None, _exc_value = None, _traceback = None))]
    fn __exit__(
        &mut self,
        _exc_type: Option<Bound<'_, PyAny>>,
        _exc_value: Option<Bound<'_, PyAny>>,
        _traceback: Option<Bound<'_, PyAny>>,
    ) {
        self.inner = None;
    }
}

#[pyclass(name = "DeviceClient", module = "tixel", frozen)]
pub struct DeviceClient {
    client: Py<Client>,
    device: usize,
}

#[pymethods]
impl DeviceClient {
    fn send<'py>(
        &self,
        py: Python<'py>,
        request: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.client
            .borrow(py)
            .send_to(py, Some(self.device), request)
    }

    fn submit<'py>(
        &self,
        py: Python<'py>,
        request: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.client
            .borrow(py)
            .submit_to(py, Some(self.device), request)
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Client>()?;
    m.add_class::<DeviceClient>()?;
    m.add_class::<FirmwareVersion>()?;
    m.add_class::<FirmwareConfig>()?;
    Ok(())
}
