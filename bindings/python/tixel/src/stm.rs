use std::sync::Arc;

use pyo3::prelude::*;
use tixel_python_capsule::convert::{extract_sampling_config, extract_velocity, velocity_to_py};
use tixel_rs::Velocity;
use tixel_rs::commands::Expansion;
use tixel_rs::commands::WriteFociBuffer as CoreWriteFociBuffer;
use tixel_rs::commands::{
    FociStm as CoreFociStm, FociStmOption as CoreFociStmOption, PatternStm as CorePatternStm,
    PatternStmOption as CorePatternStmOption,
};
use tixel_rs::value::{
    ControlPoints as CoreControlPoints, Intensity, PatternBank as CorePatternBank, Phase,
    SamplingConfig,
};

use crate::push_command::{PushCommand, extract_intensities, extract_phases};
use crate::value::{ControlPoints, LoopBehavior, PatternBank, PatternEncoding, TransitionMode};

#[pyclass(name = "FociStmOption", module = "tixel.commands", eq, frozen)]
#[derive(PartialEq)]
pub struct FociStmOption(pub(crate) CoreFociStmOption);

#[pymethods]
impl FociStmOption {
    #[new]
    #[pyo3(signature = (
        bank = PatternBank(CoreFociStmOption::default().bank),
        sound_speed = CoreFociStmOption::default().sound_speed,
        loop_behavior = LoopBehavior(CoreFociStmOption::default().loop_behavior),
        transition_mode = TransitionMode(CoreFociStmOption::default().transition_mode),
    ))]
    fn new(
        bank: PatternBank,
        #[pyo3(from_py_with = extract_velocity)] sound_speed: Velocity,
        loop_behavior: LoopBehavior,
        transition_mode: TransitionMode,
    ) -> Self {
        Self(CoreFociStmOption {
            bank: bank.0,
            sound_speed,
            loop_behavior: loop_behavior.0,
            transition_mode: transition_mode.0,
        })
    }

    fn __repr__(&self) -> String {
        format!("{:?}", self.0)
    }

    #[getter]
    fn bank(&self) -> PatternBank {
        PatternBank(self.0.bank)
    }

    #[getter]
    fn sound_speed<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        velocity_to_py(py, self.0.sound_speed)
    }

    #[getter]
    fn loop_behavior(&self) -> LoopBehavior {
        LoopBehavior(self.0.loop_behavior)
    }

    #[getter]
    fn transition_mode(&self) -> TransitionMode {
        TransitionMode(self.0.transition_mode)
    }
}

#[pyclass(name = "PatternStmOption", module = "tixel.commands", eq, frozen)]
#[derive(PartialEq)]
pub struct PatternStmOption(pub(crate) CorePatternStmOption);

#[pymethods]
impl PatternStmOption {
    #[new]
    #[pyo3(signature = (
        bank = PatternBank(CorePatternStmOption::default().bank),
        loop_behavior = LoopBehavior(CorePatternStmOption::default().loop_behavior),
        transition_mode = TransitionMode(CorePatternStmOption::default().transition_mode),
        encoding = PatternEncoding(CorePatternStmOption::default().encoding),
    ))]
    fn new(
        bank: PatternBank,
        loop_behavior: LoopBehavior,
        transition_mode: TransitionMode,
        encoding: PatternEncoding,
    ) -> Self {
        Self(CorePatternStmOption {
            bank: bank.0,
            loop_behavior: loop_behavior.0,
            transition_mode: transition_mode.0,
            encoding: encoding.0,
        })
    }

    fn __repr__(&self) -> String {
        format!("{:?}", self.0)
    }

    #[getter]
    fn bank(&self) -> PatternBank {
        PatternBank(self.0.bank)
    }

    #[getter]
    fn encoding(&self) -> PatternEncoding {
        PatternEncoding(self.0.encoding)
    }

    #[getter]
    fn loop_behavior(&self) -> LoopBehavior {
        LoopBehavior(self.0.loop_behavior)
    }

    #[getter]
    fn transition_mode(&self) -> TransitionMode {
        TransitionMode(self.0.transition_mode)
    }
}

pub(crate) struct FociStmData {
    config: SamplingConfig,
    points: Vec<CoreControlPoints>,
    option: CoreFociStmOption,
}

impl PushCommand for FociStmData {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(CoreFociStm::new(self.config, &self.points, self.option))?;
        Ok(())
    }
}

#[pyclass(name = "FociStm", module = "tixel.commands", frozen)]
pub struct FociStm(pub(crate) Arc<FociStmData>);

#[pymethods]
impl FociStm {
    #[new]
    #[pyo3(signature = (config, points, option))]
    fn new(
        #[pyo3(from_py_with = extract_sampling_config)] config: SamplingConfig,
        points: Vec<PyRef<'_, ControlPoints>>,
        option: PyRef<'_, FociStmOption>,
    ) -> Self {
        Self(Arc::new(FociStmData {
            config,
            points: points.iter().map(|p| p.0.clone()).collect(),
            option: option.0,
        }))
    }
}

pub(crate) struct WriteFociBufferData {
    bank: CorePatternBank,
    start_index: usize,
    points: Vec<CoreControlPoints>,
}

impl PushCommand for WriteFociBufferData {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(CoreWriteFociBuffer {
            bank: self.bank,
            start_index: self.start_index,
            points: &self.points,
        })?;
        Ok(())
    }
}

#[pyclass(name = "WriteFociBuffer", module = "tixel.commands", frozen)]
pub struct WriteFociBuffer(pub(crate) Arc<WriteFociBufferData>);

#[pymethods]
impl WriteFociBuffer {
    #[new]
    fn new(bank: PatternBank, start_index: usize, points: Vec<PyRef<'_, ControlPoints>>) -> Self {
        Self(Arc::new(WriteFociBufferData {
            bank: bank.0,
            start_index,
            points: points.iter().map(|p| p.0.clone()).collect(),
        }))
    }
}

pub(crate) struct PatternStmData {
    config: SamplingConfig,
    phases: Vec<Vec<Vec<Phase>>>,
    intensities: Vec<Vec<Vec<Intensity>>>,
    option: CorePatternStmOption,
}

impl PushCommand for PatternStmData {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(CorePatternStm::new(
            self.config,
            &self.phases,
            &self.intensities,
            self.option,
        ))?;
        Ok(())
    }
}

#[pyclass(name = "PatternStm", module = "tixel.commands", frozen)]
pub struct PatternStm(pub(crate) Arc<PatternStmData>);

#[pymethods]
impl PatternStm {
    #[new]
    #[pyo3(signature = (config, phases, intensities, option))]
    fn new(
        #[pyo3(from_py_with = extract_sampling_config)] config: SamplingConfig,
        phases: Vec<Bound<'_, PyAny>>,
        intensities: Vec<Bound<'_, PyAny>>,
        option: PyRef<'_, PatternStmOption>,
    ) -> PyResult<Self> {
        let phases = phases
            .iter()
            .map(extract_phases)
            .collect::<PyResult<Vec<_>>>()?;
        let intensities = intensities
            .iter()
            .map(extract_intensities)
            .collect::<PyResult<Vec<_>>>()?;
        Ok(Self(Arc::new(PatternStmData {
            config,
            phases,
            intensities,
            option: option.0,
        })))
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<FociStmOption>()?;
    m.add_class::<PatternStmOption>()?;
    m.add_class::<FociStm>()?;
    m.add_class::<WriteFociBuffer>()?;
    m.add_class::<PatternStm>()?;
    Ok(())
}
