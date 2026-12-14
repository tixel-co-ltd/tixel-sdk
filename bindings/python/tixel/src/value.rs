use core::num::NonZeroU16;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use tixel_python_capsule::convert::{extract_point, extract_u8, intensity_to_py, phase_to_py};
use tixel_python_capsule::error::invalid_argument;
use tixel_python_capsule::numpy::{f32_vec3_rows_from_ndarray, f32_vector, is_ndarray};
use tixel_rs::Point3;
use tixel_rs::commands::PatternEncoding as CorePatternEncoding;
use tixel_rs::value::{
    ControlPoint as CoreControlPoint, ControlPoints as CoreControlPoints, Intensity,
    LoopBehavior as CoreLoopBehavior, ModulationBank as CoreModulationBank,
    PatternBank as CorePatternBank, Phase, PulseWidth as CorePulseWidth,
    TransitionMode as CoreTransitionMode,
};

macro_rules! unit_enum {
    ($py:ident, $name:literal, $core:ty, $($variant:ident => $value:expr),+ $(,)?) => {
        #[pyclass(name = $name, module = "tixel.value", eq, hash, frozen, from_py_object)]
        #[derive(Clone, Copy, PartialEq, Eq)]
        pub struct $py(pub(crate) $core);

        impl core::hash::Hash for $py {
            fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
                core::mem::discriminant(&self.0).hash(state);
            }
        }

        #[pymethods]
        impl $py {
            $(
                #[classattr]
                #[allow(non_snake_case)]
                fn $variant() -> Self {
                    Self($value)
                }
            )+

            fn __repr__(&self) -> String {
                format!("{}.{:?}", $name, self.0)
            }
        }
    };
}

unit_enum!(PatternBank, "PatternBank", CorePatternBank, B0 => CorePatternBank::B0, B1 => CorePatternBank::B1);
unit_enum!(
    ModulationBank,
    "ModulationBank",
    CoreModulationBank,
    B0 => CoreModulationBank::B0,
    B1 => CoreModulationBank::B1,
);
unit_enum!(
    TransitionMode,
    "TransitionMode",
    CoreTransitionMode,
    Immediate => CoreTransitionMode::Immediate,
    SyncIdx => CoreTransitionMode::SyncIdx,
    Ext => CoreTransitionMode::Ext,
);
unit_enum!(
    PatternEncoding,
    "PatternEncoding",
    CorePatternEncoding,
    Full => CorePatternEncoding::Full,
    Packed62 => CorePatternEncoding::Packed62,
);

#[pyclass(
    name = "LoopBehavior",
    module = "tixel.value",
    eq,
    hash,
    frozen,
    from_py_object
)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LoopBehavior(pub(crate) CoreLoopBehavior);

impl core::hash::Hash for LoopBehavior {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.0.to_wire().hash(state);
    }
}

#[pymethods]
impl LoopBehavior {
    #[classattr]
    #[pyo3(name = "Infinite")]
    fn infinite() -> Self {
        Self(CoreLoopBehavior::Infinite)
    }

    #[classattr]
    #[pyo3(name = "Once")]
    fn once() -> Self {
        Self(CoreLoopBehavior::ONCE)
    }

    #[staticmethod]
    #[pyo3(name = "Finite")]
    fn finite(count: u16) -> PyResult<Self> {
        let count =
            NonZeroU16::new(count).ok_or_else(|| invalid_argument("loop count must be >= 1"))?;
        Ok(Self(CoreLoopBehavior::Finite(count)))
    }

    fn __repr__(&self) -> String {
        format!("LoopBehavior.{:?}", self.0)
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
        f32_vector(py, [p.x, p.y, p.z])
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

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PatternBank>()?;
    m.add_class::<ModulationBank>()?;
    m.add_class::<TransitionMode>()?;
    m.add_class::<LoopBehavior>()?;
    m.add_class::<PatternEncoding>()?;
    m.add_class::<PulseWidth>()?;
    m.add_class::<ControlPoint>()?;
    m.add_class::<ControlPoints>()?;
    Ok(())
}
