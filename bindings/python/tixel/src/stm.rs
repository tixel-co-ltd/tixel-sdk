use std::sync::Arc;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use tixel_python_capsule::extract::{
    extract_point, extract_sampling_config, extract_u8, extract_velocity, intensity_to_py,
    phase_to_py, velocity_to_py,
};
use tixel_python_capsule::numpy::{f32_vec3, f32_vec3_rows_from_ndarray, is_ndarray};
use tixel_rs::commands::Expansion;
use tixel_rs::commands::WriteFociBuffer as CoreWriteFociBuffer;
use tixel_rs::commands::{
    FociStm as CoreFociStm, FociStmOption as CoreFociStmOption, PatternStm as CorePatternStm,
    PatternStmOption as CorePatternStmOption,
};
use tixel_rs::value::{
    ControlPoint as CoreControlPoint, ControlPoints as CoreControlPoints, Intensity,
    PatternBank as CorePatternBank, Phase, SamplingConfig,
};
use tixel_rs::{Point3, Velocity};

use crate::datagram::PushCommand;
use crate::ops;

#[pyclass(name = "ControlPoint", module = "tixel.value", eq, frozen)]
#[derive(Clone, Copy, PartialEq)]
pub struct ControlPoint(pub(crate) CoreControlPoint);

#[pymethods]
impl ControlPoint {
    #[new]
    #[pyo3(signature = (point, phase_offset))]
    fn new(point: &Bound<'_, PyAny>, phase_offset: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self(CoreControlPoint::new(
            extract_point(point)?,
            Phase(extract_u8(phase_offset)?),
        )))
    }

    #[getter]
    fn point<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let p = self.0.point;
        f32_vec3(py, [p.x, p.y, p.z])
    }

    #[getter]
    fn phase_offset<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        phase_to_py(py, self.0.phase_offset)
    }

    fn __repr__(&self) -> String {
        format!("{:?}", self.0)
    }
}

#[pyclass(name = "ControlPoints", module = "tixel.value", eq, frozen)]
#[derive(Clone, PartialEq)]
pub struct ControlPoints(pub(crate) CoreControlPoints);

#[pymethods]
impl ControlPoints {
    #[new]
    #[pyo3(signature = (points, intensity = Intensity::MAX.0))]
    fn new(
        points: &Bound<'_, PyAny>,
        #[pyo3(from_py_with = extract_u8)] intensity: u8,
    ) -> PyResult<Self> {
        let points = if is_ndarray(points)? {
            f32_vec3_rows_from_ndarray(points)?
                .into_iter()
                .map(|[x, y, z]| CoreControlPoint::new(Point3::new(x, y, z), Phase::ZERO))
                .collect::<Vec<_>>()
        } else if let Ok(point) = points.cast::<ControlPoint>() {
            vec![point.get().0]
        } else {
            points
                .extract::<Vec<PyRef<'_, ControlPoint>>>()
                .map_err(|_| {
                    PyTypeError::new_err(
                        "expected a ControlPoint, a sequence of ControlPoint, or a numpy.ndarray of shape (3,) or (n, 3)",
                    )
                })?
                .iter()
                .map(|p| p.0)
                .collect()
        };
        Ok(Self(CoreControlPoints::new(points, Intensity(intensity))))
    }

    #[getter]
    fn points(&self) -> Vec<ControlPoint> {
        self.0.points.iter().copied().map(ControlPoint).collect()
    }

    #[getter]
    fn intensity<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        intensity_to_py(py, self.0.intensity)
    }

    fn __repr__(&self) -> String {
        format!(
            "ControlPoints {{ points: {:?}, intensity: {:?} }}",
            self.0.points, self.0.intensity
        )
    }
}

#[pyclass(name = "FociStmOption", module = "tixel.commands", eq, frozen)]
#[derive(PartialEq)]
pub struct FociStmOption(pub(crate) CoreFociStmOption);

#[pymethods]
impl FociStmOption {
    #[new]
    #[pyo3(signature = (
        bank = ops::PatternBank(CoreFociStmOption::default().bank),
        sound_speed = CoreFociStmOption::default().sound_speed,
        loop_behavior = ops::LoopBehavior(CoreFociStmOption::default().loop_behavior),
        transition_mode = ops::TransitionMode(CoreFociStmOption::default().transition_mode),
    ))]
    fn new(
        bank: ops::PatternBank,
        #[pyo3(from_py_with = extract_velocity)] sound_speed: Velocity,
        loop_behavior: ops::LoopBehavior,
        transition_mode: ops::TransitionMode,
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
    fn bank(&self) -> ops::PatternBank {
        ops::PatternBank(self.0.bank)
    }

    #[getter]
    fn sound_speed<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        velocity_to_py(py, self.0.sound_speed)
    }

    #[getter]
    fn loop_behavior(&self) -> ops::LoopBehavior {
        ops::LoopBehavior(self.0.loop_behavior)
    }

    #[getter]
    fn transition_mode(&self) -> ops::TransitionMode {
        ops::TransitionMode(self.0.transition_mode)
    }
}

#[pyclass(name = "PatternStmOption", module = "tixel.commands", eq, frozen)]
#[derive(PartialEq)]
pub struct PatternStmOption(pub(crate) CorePatternStmOption);

#[pymethods]
impl PatternStmOption {
    #[new]
    #[pyo3(signature = (
        bank = ops::PatternBank(CorePatternStmOption::default().bank),
        loop_behavior = ops::LoopBehavior(CorePatternStmOption::default().loop_behavior),
        transition_mode = ops::TransitionMode(CorePatternStmOption::default().transition_mode),
        encoding = ops::PatternEncoding(CorePatternStmOption::default().encoding),
    ))]
    fn new(
        bank: ops::PatternBank,
        loop_behavior: ops::LoopBehavior,
        transition_mode: ops::TransitionMode,
        encoding: ops::PatternEncoding,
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
    fn bank(&self) -> ops::PatternBank {
        ops::PatternBank(self.0.bank)
    }

    #[getter]
    fn encoding(&self) -> ops::PatternEncoding {
        ops::PatternEncoding(self.0.encoding)
    }

    #[getter]
    fn loop_behavior(&self) -> ops::LoopBehavior {
        ops::LoopBehavior(self.0.loop_behavior)
    }

    #[getter]
    fn transition_mode(&self) -> ops::TransitionMode {
        ops::TransitionMode(self.0.transition_mode)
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

fn core_points(points: &[PyRef<'_, ControlPoints>]) -> Vec<CoreControlPoints> {
    points.iter().map(|p| p.0.clone()).collect()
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
            points: core_points(&points),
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
    fn new(
        bank: ops::PatternBank,
        start_index: usize,
        points: Vec<PyRef<'_, ControlPoints>>,
    ) -> Self {
        Self(Arc::new(WriteFociBufferData {
            bank: bank.0,
            start_index,
            points: core_points(&points),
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
            .map(crate::datagram::extract_phases)
            .collect::<PyResult<Vec<_>>>()?;
        let intensities = intensities
            .iter()
            .map(crate::datagram::extract_intensities)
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
    m.add_class::<ControlPoint>()?;
    m.add_class::<ControlPoints>()?;
    m.add_class::<FociStmOption>()?;
    m.add_class::<PatternStmOption>()?;
    m.add_class::<FociStm>()?;
    m.add_class::<WriteFociBuffer>()?;
    m.add_class::<PatternStm>()?;
    Ok(())
}
