use std::time::Duration;

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use tixel_python_capsule::error::client as client_error;
use tixel_python_capsule::extract::{duration_to_py, extract_duration, geometry_to_py};
use tixel_python_capsule::{capsule_of, geometry_from_capsule};
use tixel_rs::{FirmwareConfig as CoreFirmwareConfig, Frames, Geometry};

use crate::datagram::{Expand, command_of};
use crate::future::{Completed, future_into_py};
use crate::udp::none_or_duration;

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

    fn __repr__(&self) -> String {
        format!("FirmwareVersion({})", self.__str__())
    }
}

#[pyclass(name = "FirmwareConfig", module = "tixel", eq, frozen, from_py_object)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FirmwareConfig(CoreFirmwareConfig);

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

    fn unit_call<'py, F>(
        &self,
        py: Python<'py>,
        call: impl FnOnce(tixel_binding_rt::Client) -> F + Send + 'static,
    ) -> PyResult<Bound<'py, PyAny>>
    where
        F: Future<Output = Result<(), tixel_rs::Error>> + Send + 'static,
    {
        let client = self.shared()?;
        future_into_py(py, async move { call(client).await.map(|()| Completed) })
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

    fn init_arrays<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.unit_call(py, move |client| async move {
            client.controller().init_arrays().await
        })
    }

    fn reset_arrays<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.unit_call(py, move |client| async move {
            client.controller().reset_arrays().await
        })
    }

    fn realign<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.unit_call(py, move |client| async move {
            client.controller().realign().await
        })
    }

    fn store_phase_correction<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.unit_call(py, move |client| async move {
            client.controller().store_phase_correction().await
        })
    }

    fn restore_phase_correction<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.unit_call(py, move |client| async move {
            client.controller().restore_phase_correction().await
        })
    }

    fn set_config<'py>(
        &self,
        py: Python<'py>,
        config: FirmwareConfig,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.unit_call(py, move |client| async move {
            client.controller().set_config(config.0).await
        })
    }

    fn num_devices(&self) -> PyResult<usize> {
        self.shared()?;
        Ok(self.geometry.num_devices())
    }

    fn geometry<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        geometry_to_py(py, &self.geometry)
    }

    fn read_firmware_version<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let client = self.shared()?;
        future_into_py(py, async move {
            let versions = client.controller().read_firmware_version().await?;
            Ok(versions
                .into_iter()
                .map(FirmwareVersion::from)
                .collect::<Vec<_>>())
        })
    }

    fn read_array_firmware_version<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let client = self.shared()?;
        future_into_py(py, async move {
            let versions = client.controller().read_array_firmware_version().await?;
            Ok(versions
                .into_iter()
                .map(|unit| {
                    unit.into_iter()
                        .map(FirmwareVersion::from)
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>())
        })
    }

    fn read_config<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let client = self.shared()?;
        future_into_py(py, async move {
            let configs = client.controller().read_config().await?;
            Ok(configs.into_iter().map(FirmwareConfig).collect::<Vec<_>>())
        })
    }

    fn send<'py>(
        &self,
        py: Python<'py>,
        command: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let client = self.shared()?;
        let command = command_of(command, &self.geometry)?;
        let frames =
            Frames::encode(client.geometry(), Expand(command.as_ref())).map_err(client_error)?;
        future_into_py(
            py,
            async move { client.send(&frames).await.map(|()| Completed) },
        )
    }

    fn send_streaming<'py>(
        &self,
        py: Python<'py>,
        command: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let client = self.shared()?;
        let command = command_of(command, &self.geometry)?;
        let frames =
            Frames::encode(client.geometry(), Expand(command.as_ref())).map_err(client_error)?;
        future_into_py(py, async move {
            client.send_streaming(&frames).await.map(|()| Completed)
        })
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
