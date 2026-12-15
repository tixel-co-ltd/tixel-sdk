use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyList;
use tixel_binding_rt::{DeviceRequest, Reply, Request};
use tixel_python_capsule::error::client as client_error;
use tixel_rs::instruction::SyncState as CoreSyncState;

use crate::client::{FirmwareConfig, FirmwareVersion};

macro_rules! request {
    ($pyname:literal, $py:ident, $request:expr) => {
        #[pyclass(name = $pyname, module = "tixel.commands", frozen)]
        pub struct $py(Request);

        #[pymethods]
        impl $py {
            #[new]
            fn new() -> Self {
                Self($request)
            }
        }
    };
}

request!(
    "ReadFirmwareVersion",
    ReadFirmwareVersion,
    Request::Device(DeviceRequest::ReadFirmwareVersion)
);
request!(
    "ReadDeviceInfo",
    ReadDeviceInfo,
    Request::Device(DeviceRequest::ReadDeviceInfo)
);
request!(
    "Heartbeat",
    Heartbeat,
    Request::Device(DeviceRequest::Heartbeat)
);
request!(
    "ReadSyncStatus",
    ReadSyncStatus,
    Request::Device(DeviceRequest::ReadSyncStatus)
);
request!(
    "ReadConfig",
    ReadConfig,
    Request::Device(DeviceRequest::ReadConfig)
);
request!(
    "RestorePhaseCorrection",
    RestorePhaseCorrection,
    Request::Device(DeviceRequest::RestorePhaseCorrection)
);
request!("Synchronize", Synchronize, Request::Synchronize);
request!(
    "StorePhaseCorrection",
    StorePhaseCorrection,
    Request::Device(DeviceRequest::StorePhaseCorrection)
);

#[pyclass(name = "SetConfig", module = "tixel.commands", frozen)]
pub struct SetConfig(Request);

#[pymethods]
impl SetConfig {
    #[new]
    fn new(config: FirmwareConfig) -> Self {
        Self(Request::Device(DeviceRequest::SetConfig(config.0)))
    }
}

#[pyclass(name = "EnableSync", module = "tixel.commands", frozen)]
pub struct EnableSync(Request);

#[pymethods]
impl EnableSync {
    #[new]
    fn new(enabled: bool) -> Self {
        Self(Request::EnableSync(enabled))
    }
}

pub(crate) fn request_of(obj: &Bound<'_, PyAny>) -> Option<Request> {
    macro_rules! try_request {
        ($($ty:ty),* $(,)?) => {
            $(if let Ok(request) = obj.cast::<$ty>() {
                return Some(request.get().0);
            })*
        };
    }
    try_request!(
        ReadFirmwareVersion,
        ReadDeviceInfo,
        Heartbeat,
        ReadSyncStatus,
        ReadConfig,
        SetConfig,
        RestorePhaseCorrection,
        Synchronize,
        StorePhaseCorrection,
        EnableSync,
    );
    None
}

#[pyclass(name = "SyncState", module = "tixel", eq, hash, frozen, from_py_object)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SyncState(u8);

#[pymethods]
impl SyncState {
    #[classattr]
    #[pyo3(name = "FreeRun")]
    fn free_run() -> Self {
        Self(CoreSyncState::FreeRun.to_wire())
    }

    #[classattr]
    #[pyo3(name = "Locked")]
    fn locked() -> Self {
        Self(CoreSyncState::Locked.to_wire())
    }

    #[classattr]
    #[pyo3(name = "Holdover")]
    fn holdover() -> Self {
        Self(CoreSyncState::Holdover.to_wire())
    }

    fn __repr__(&self) -> String {
        CoreSyncState::from_wire(self.0)
            .map_or_else(String::new, |state| format!("SyncState.{state:?}"))
    }
}

#[pyclass(name = "SyncStatus", module = "tixel", eq, frozen)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SyncStatus {
    #[pyo3(get)]
    state: SyncState,
    #[pyo3(get)]
    stopped_by_sync_loss: bool,
}

#[pymethods]
impl SyncStatus {
    fn __repr__(&self) -> String {
        format!(
            "SyncStatus(state={}, stopped_by_sync_loss={})",
            self.state.__repr__(),
            if self.stopped_by_sync_loss {
                "True"
            } else {
                "False"
            }
        )
    }
}

#[pyclass(name = "DeviceInfo", module = "tixel", eq, frozen)]
#[derive(Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    #[pyo3(get)]
    serial_number: String,
    #[pyo3(get)]
    bootloader_version: Option<FirmwareVersion>,
}

#[pymethods]
impl DeviceInfo {
    fn __repr__(&self) -> String {
        format!(
            "DeviceInfo(serial_number='{}', bootloader_version={})",
            self.serial_number,
            self.bootloader_version
                .map_or_else(|| "None".to_owned(), |v| v.__repr__())
        )
    }
}

pub(crate) struct Replied {
    pub(crate) reply: Reply,
    pub(crate) device: Option<usize>,
}

fn items<'py, T, I>(py: Python<'py>, values: I) -> PyResult<Vec<Bound<'py, PyAny>>>
where
    I: IntoIterator<Item = T>,
    T: IntoPyObject<'py>,
{
    values
        .into_iter()
        .map(|value| value.into_bound_py_any(py))
        .collect()
}

impl<'py> IntoPyObject<'py> for Replied {
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Self::Output> {
        let replies = match self.reply {
            Reply::Done => return Ok(py.None().into_bound(py)),
            Reply::FirmwareVersion(versions) => {
                items(py, versions.into_iter().map(FirmwareVersion::from))?
            }
            Reply::DeviceInfo(infos) => items(
                py,
                infos.into_iter().map(|info| DeviceInfo {
                    serial_number: info.serial_number.to_string(),
                    bootloader_version: info.bootloader_version.map(FirmwareVersion::from),
                }),
            )?,
            Reply::Heartbeat(health) => health
                .into_iter()
                .map(|health| match health {
                    Ok(()) => Ok(py.None().into_bound(py)),
                    Err(e) => client_error(e).into_value(py).into_bound_py_any(py),
                })
                .collect::<PyResult<_>>()?,
            Reply::SyncStatus(statuses) => items(
                py,
                statuses.into_iter().map(|status| SyncStatus {
                    state: SyncState(status.state.to_wire()),
                    stopped_by_sync_loss: status.stopped_by_sync_loss,
                }),
            )?,
            Reply::Config(configs) => items(py, configs.into_iter().map(FirmwareConfig))?,
        };
        match self.device {
            None => PyList::new(py, replies).map(Bound::into_any),
            Some(_) => replies
                .into_iter()
                .next()
                .ok_or_else(|| PyRuntimeError::new_err("the device did not reply")),
        }
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<ReadFirmwareVersion>()?;
    m.add_class::<ReadDeviceInfo>()?;
    m.add_class::<Heartbeat>()?;
    m.add_class::<ReadSyncStatus>()?;
    m.add_class::<ReadConfig>()?;
    m.add_class::<SetConfig>()?;
    m.add_class::<RestorePhaseCorrection>()?;
    m.add_class::<Synchronize>()?;
    m.add_class::<StorePhaseCorrection>()?;
    m.add_class::<EnableSync>()?;
    m.add_class::<SyncState>()?;
    m.add_class::<SyncStatus>()?;
    m.add_class::<DeviceInfo>()?;
    Ok(())
}
