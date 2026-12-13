use core::num::NonZeroU16;
use core::time::Duration;
use std::sync::Arc;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use tixel_python_capsule::error::invalid_argument;
use tixel_python_capsule::extract::{duration_to_py, extract_duration};
use tixel_rs::commands::{
    Clear as CoreClear, ConfigureFociGeometry as CoreConfigureFociGeometry, Expansion,
    FixedCompletionTime, FixedUpdateRate, PWE_TABLE_SIZE, ReleaseFailsafe as CoreReleaseFailsafe,
    SetOutputMask, SetPhaseCorrection, SetPulseWidthTable as CoreSetPulseWidthTable, SetSilencer,
    SilencerConfig, Synchronize as CoreSynchronize,
};
use tixel_rs::value::PulseWidth as CorePulseWidth;

use crate::datagram::PushCommand;

macro_rules! simple_command {
    ($pyname:literal, $py:ident, $core:ident) => {
        #[pyclass(name = $pyname, module = "tixel.commands", frozen)]
        pub struct $py(pub(crate) Arc<$core>);

        #[pymethods]
        impl $py {
            #[new]
            fn new() -> Self {
                Self(Arc::new($core))
            }
        }
    };
}

simple_command!("Clear", Clear, CoreClear);
simple_command!("ReleaseFailsafe", ReleaseFailsafe, CoreReleaseFailsafe);
simple_command!("Synchronize", Synchronize, CoreSynchronize);
simple_command!(
    "ConfigureFociGeometry",
    ConfigureFociGeometry,
    CoreConfigureFociGeometry
);

#[pyclass(name = "FixedCompletionTime", module = "tixel.commands", eq, frozen)]
#[derive(PartialEq)]
pub struct FixedCompletionTimePy(FixedCompletionTime);

#[pymethods]
impl FixedCompletionTimePy {
    #[new]
    #[pyo3(signature = (
        intensity = FixedCompletionTime::default().intensity,
        phase = FixedCompletionTime::default().phase,
        strict_mode = FixedCompletionTime::default().strict_mode,
    ))]
    fn new(
        #[pyo3(from_py_with = extract_duration)] intensity: Duration,
        #[pyo3(from_py_with = extract_duration)] phase: Duration,
        strict_mode: bool,
    ) -> Self {
        Self(FixedCompletionTime {
            intensity,
            phase,
            strict_mode,
        })
    }

    #[getter]
    fn intensity<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        duration_to_py(py, self.0.intensity)
    }

    #[getter]
    fn phase<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        duration_to_py(py, self.0.phase)
    }

    #[getter]
    fn strict_mode(&self) -> bool {
        self.0.strict_mode
    }

    fn __repr__(&self) -> String {
        format!("{:?}", self.0)
    }
}

#[pyclass(name = "FixedUpdateRate", module = "tixel.commands", eq, frozen)]
#[derive(PartialEq)]
pub struct FixedUpdateRatePy(FixedUpdateRate);

#[pymethods]
impl FixedUpdateRatePy {
    #[new]
    #[pyo3(signature = (intensity, phase))]
    fn new(intensity: u16, phase: u16) -> PyResult<Self> {
        Ok(Self(FixedUpdateRate {
            intensity: NonZeroU16::new(intensity)
                .ok_or_else(|| invalid_argument("intensity must be >= 1"))?,
            phase: NonZeroU16::new(phase).ok_or_else(|| invalid_argument("phase must be >= 1"))?,
        }))
    }

    #[getter]
    fn intensity(&self) -> u16 {
        self.0.intensity.get()
    }

    #[getter]
    fn phase(&self) -> u16 {
        self.0.phase.get()
    }

    fn __repr__(&self) -> String {
        format!("{:?}", self.0)
    }
}

fn extract_silencer_config(config: &Bound<'_, PyAny>) -> PyResult<SilencerConfig> {
    if let Ok(c) = config.cast::<FixedCompletionTimePy>() {
        return Ok(c.get().0.into());
    }
    if let Ok(c) = config.cast::<FixedUpdateRatePy>() {
        return Ok(c.get().0.into());
    }
    Err(PyTypeError::new_err(
        "SetSilencer expects a FixedCompletionTime or FixedUpdateRate",
    ))
}

#[pyclass(name = "SetSilencer", module = "tixel.commands", frozen)]
pub struct SetSilencerPy(pub(crate) Arc<SetSilencer>);

#[pymethods]
impl SetSilencerPy {
    #[new]
    #[pyo3(signature = (config = SetSilencer::default().config))]
    fn new(#[pyo3(from_py_with = extract_silencer_config)] config: SilencerConfig) -> Self {
        Self(Arc::new(SetSilencer::new(config)))
    }

    #[staticmethod]
    fn disable() -> Self {
        Self(Arc::new(SetSilencer::disable()))
    }
}

pub(crate) struct SetOutputMaskCmd(SetOutputMask);

impl PushCommand for SetOutputMaskCmd {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(&self.0)?;
        Ok(())
    }
}

#[pyclass(name = "SetOutputMask", module = "tixel.commands", frozen)]
pub struct SetOutputMaskPy(pub(crate) Arc<SetOutputMaskCmd>);

#[pymethods]
impl SetOutputMaskPy {
    #[new]
    fn new(masks: Vec<Vec<bool>>) -> Self {
        Self(Arc::new(SetOutputMaskCmd(SetOutputMask { masks })))
    }
}

pub(crate) struct SetPhaseCorrectionCmd(SetPhaseCorrection);

impl PushCommand for SetPhaseCorrectionCmd {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(&self.0)?;
        Ok(())
    }
}

#[pyclass(name = "SetPhaseCorrection", module = "tixel.commands", frozen)]
pub struct SetPhaseCorrectionPy(pub(crate) Arc<SetPhaseCorrectionCmd>);

#[pymethods]
impl SetPhaseCorrectionPy {
    #[new]
    fn new(phases: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self(Arc::new(SetPhaseCorrectionCmd(SetPhaseCorrection {
            phases: crate::datagram::extract_phases(phases)?,
        }))))
    }
}

fn extract_pulse_width_table(
    table: &Bound<'_, PyAny>,
) -> PyResult<Box<[CorePulseWidth; PWE_TABLE_SIZE]>> {
    let table: Vec<PulseWidth> = table.extract()?;
    let table: [PulseWidth; PWE_TABLE_SIZE] = table.try_into().map_err(|v: Vec<PulseWidth>| {
        invalid_argument(format!(
            "SetPulseWidthTable needs exactly {PWE_TABLE_SIZE} entries, got {}",
            v.len()
        ))
    })?;
    Ok(Box::new(table.map(|pulse_width| pulse_width.0)))
}

pub(crate) struct SetPulseWidthTableCmd(CoreSetPulseWidthTable);

impl PushCommand for SetPulseWidthTableCmd {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(self.0.clone())?;
        Ok(())
    }
}

#[pyclass(name = "SetPulseWidthTable", module = "tixel.commands", frozen)]
pub struct SetPulseWidthTablePy(pub(crate) Arc<SetPulseWidthTableCmd>);

#[pymethods]
impl SetPulseWidthTablePy {
    #[new]
    #[pyo3(signature = (table = Box::new(CoreSetPulseWidthTable::default().table)))]
    fn new(
        #[pyo3(from_py_with = extract_pulse_width_table)] table: Box<
            [CorePulseWidth; PWE_TABLE_SIZE],
        >,
    ) -> Self {
        Self(Arc::new(SetPulseWidthTableCmd(CoreSetPulseWidthTable {
            table: *table,
        })))
    }

    #[staticmethod]
    fn empty_table() -> Vec<PulseWidth> {
        CoreSetPulseWidthTable::empty_table()
            .into_iter()
            .map(PulseWidth)
            .collect()
    }
}

#[pyclass(
    name = "PulseWidth",
    module = "tixel.value",
    eq,
    hash,
    frozen,
    from_py_object
)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct PulseWidth(pub(crate) CorePulseWidth);

#[pymethods]
impl PulseWidth {
    #[new]
    fn new(pulse_width: u8) -> PyResult<Self> {
        CorePulseWidth::new(pulse_width)
            .map(Self)
            .map_err(invalid_argument)
    }

    #[staticmethod]
    fn from_duty(duty: f32) -> PyResult<Self> {
        CorePulseWidth::from_duty(duty)
            .map(Self)
            .map_err(invalid_argument)
    }

    fn pulse_width(&self) -> u8 {
        self.0.pulse_width()
    }

    fn __repr__(&self) -> String {
        format!("{:?}", self.0)
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Clear>()?;
    m.add_class::<ReleaseFailsafe>()?;
    m.add_class::<Synchronize>()?;
    m.add_class::<ConfigureFociGeometry>()?;
    m.add_class::<FixedCompletionTimePy>()?;
    m.add_class::<FixedUpdateRatePy>()?;
    m.add_class::<SetSilencerPy>()?;
    m.add_class::<SetOutputMaskPy>()?;
    m.add_class::<SetPhaseCorrectionPy>()?;
    m.add_class::<SetPulseWidthTablePy>()?;
    m.add_class::<PulseWidth>()?;
    Ok(())
}
