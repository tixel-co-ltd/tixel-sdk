use std::ops::RangeInclusive;
use std::sync::Arc;
use std::time::Duration;

use pyo3::exceptions::{PyIndexError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};
use tixel_python_capsule::convert::{
    duration_to_py, extract_duration, extract_velocity, velocity_to_py,
};
use tixel_python_capsule::error::{client as client_error, invalid_argument};
use tixel_python_capsule::{capsule_of, frame_from_capsule, geometry_from_capsule};
use tixel_rs::{Frames, Geometry, Velocity};
use tixel_rs_emulator::{
    AxisOrder, Emulator as CoreEmulator, EmulatorError, Grid as CoreGrid, Instant as CoreInstant,
    InstantRecordOption as CoreInstantOption, RawColumn, RawFrame, Record as CoreRecord,
    Rms as CoreRms, RmsRecordOption as CoreRmsOption,
};
use zerocopy::IntoBytes;

use crate::current_thread;

#[allow(clippy::needless_pass_by_value)]
fn emulator_error(e: EmulatorError) -> PyErr {
    match e {
        EmulatorError::Tixel(e) => client_error(e),
        EmulatorError::InvalidGrid(_)
        | EmulatorError::InvalidTick
        | EmulatorError::InvalidDuration
        | EmulatorError::InvalidTimeStep
        | EmulatorError::NotRecorded => invalid_argument(e),
        _ => unreachable!(),
    }
}

fn raw_to_polars(py: Python<'_>, frame: RawFrame) -> PyResult<Bound<'_, PyAny>> {
    let frombuffer = py.import("numpy")?.getattr("frombuffer")?;
    let data = PyDict::new(py);
    for (name, col) in frame.columns {
        let (bytes, dtype) = match col {
            RawColumn::U8(v) => (PyBytes::new(py, &v), "uint8"),
            RawColumn::U16(v) => (PyBytes::new(py, v.as_bytes()), "uint16"),
            RawColumn::F32(v) => (PyBytes::new(py, v.as_bytes()), "float32"),
        };
        data.set_item(name, frombuffer.call1((bytes, dtype))?)?;
    }
    py.import("polars")?.getattr("DataFrame")?.call1((data,))
}

fn extract_axis(obj: &Bound<'_, PyAny>) -> PyResult<RangeInclusive<f32>> {
    if let Ok(v) = obj.extract::<f32>() {
        return Ok(v..=v);
    }
    let (start, end): (f32, f32) = obj
        .extract()
        .map_err(|_| PyTypeError::new_err("an axis must be a float or a (start, end) tuple"))?;
    Ok(start..=end)
}

#[pyclass(name = "Emulator", module = "tixel_emulator", frozen)]
pub struct Emulator {
    geometry: Geometry,
    geometry_py: Py<PyAny>,
}

#[pymethods]
impl Emulator {
    #[new]
    fn new(geometry: &Bound<'_, PyAny>) -> PyResult<Self> {
        let capsule = capsule_of(geometry)?;
        Ok(Self {
            geometry: geometry_from_capsule(&capsule)?.clone(),
            geometry_py: geometry.clone().unbind(),
        })
    }

    fn transducer_table<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        raw_to_polars(
            py,
            CoreEmulator::new(self.geometry.clone()).transducer_table(),
        )
    }

    fn record(&self, py: Python<'_>, callback: &Bound<'_, PyAny>) -> PyResult<Record> {
        let recorder = Bound::new(
            py,
            Recorder {
                geometry: self.geometry_py.clone_ref(py),
                steps: Vec::new(),
            },
        )?;
        callback.call1((&recorder,))?;
        let steps = std::mem::take(&mut recorder.borrow_mut().steps);
        let emulator = CoreEmulator::new(self.geometry.clone());
        let runtime = current_thread()?;
        py.detach(|| {
            runtime.block_on(emulator.record(async |recorder| {
                for step in steps {
                    match step {
                        Step::Send(frames, index) => {
                            let frames = index.map_or_else(
                                || frames.iter().collect::<Vec<_>>(),
                                |index| frames.frame(index).into_iter().collect(),
                            );
                            for frame in frames {
                                recorder.controller().send(frame).await?;
                            }
                        }
                        Step::Tick(duration) => recorder.tick(duration)?,
                    }
                }
                Ok(())
            }))
        })
        .map(|record| Record(Arc::new(record)))
        .map_err(emulator_error)
    }
}

#[pyclass(name = "Recorder", module = "tixel_emulator")]
pub struct Recorder {
    geometry: Py<PyAny>,
    steps: Vec<Step>,
}

#[pymethods]
impl Recorder {
    fn send(&mut self, py: Python<'_>, command: &Bound<'_, PyAny>) -> PyResult<()> {
        let frames = py
            .import("tixel")?
            .getattr("Frames")?
            .call_method1("encode", (self.geometry.bind(py), command))?;
        if frames.len()? == 0 {
            return Ok(());
        }
        let (frames, _) = frame_from_capsule(&capsule_of(&frames.get_item(0)?)?)?;
        self.steps.push(Step::Send(frames, None));
        Ok(())
    }

    fn send_frame(&mut self, frame: &Bound<'_, PyAny>) -> PyResult<()> {
        let (frames, index) = frame_from_capsule(&capsule_of(frame)?)?;
        if frames.frame(index).is_none() {
            return Err(PyIndexError::new_err("frame index out of range"));
        }
        self.steps.push(Step::Send(frames, Some(index)));
        Ok(())
    }

    fn tick(&mut self, duration: &Bound<'_, PyAny>) -> PyResult<()> {
        self.steps.push(Step::Tick(extract_duration(duration)?));
        Ok(())
    }
}

enum Step {
    Send(Arc<Frames>, Option<usize>),
    Tick(Duration),
}

#[pyclass(name = "Record", module = "tixel_emulator")]
pub struct Record(Arc<CoreRecord>);

#[pymethods]
impl Record {
    fn num_transducers(&self) -> usize {
        self.0.num_transducers()
    }

    fn num_samples(&self) -> usize {
        self.0.num_samples()
    }

    fn phase<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        raw_to_polars(py, self.0.phase())
    }

    fn pulse_width<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        raw_to_polars(py, self.0.pulse_width())
    }

    fn output_voltage<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        raw_to_polars(py, self.0.output_voltage())
    }

    fn output_ultrasound<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        raw_to_polars(py, self.0.output_ultrasound())
    }

    fn sound_field(
        &self,
        py: Python<'_>,
        range: &Grid,
        option: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        if let Ok(opt) = option.cast::<RmsRecordOption>() {
            let rms = self
                .0
                .sound_field(range.0.clone(), opt.borrow().0.clone())
                .map_err(emulator_error)?;
            return Ok(Py::new(py, Rms(rms))?.into_any());
        }
        if let Ok(opt) = option.cast::<InstantRecordOption>() {
            let opt = opt.borrow().0.clone();
            let instant = RecordInstant::try_new(Arc::clone(&self.0), |record| {
                record.sound_field(range.0.clone(), opt)
            })
            .map_err(emulator_error)?;
            return Ok(Py::new(py, Instant(instant))?.into_any());
        }
        Err(PyTypeError::new_err(
            "option must be RmsRecordOption or InstantRecordOption",
        ))
    }
}

#[pyclass(name = "Grid", module = "tixel_emulator")]
pub struct Grid(CoreGrid);

#[pymethods]
impl Grid {
    #[new]
    #[pyo3(signature = (x, y, z, resolution, order))]
    fn new(
        x: &Bound<'_, PyAny>,
        y: &Bound<'_, PyAny>,
        z: &Bound<'_, PyAny>,
        resolution: f32,
        order: &str,
    ) -> PyResult<Self> {
        let order = match order {
            "xyz" => AxisOrder::XYZ,
            "xzy" => AxisOrder::XZY,
            "yxz" => AxisOrder::YXZ,
            "yzx" => AxisOrder::YZX,
            "zxy" => AxisOrder::ZXY,
            "zyx" => AxisOrder::ZYX,
            _ => {
                return Err(invalid_argument(
                    "order must be one of 'xyz', 'xzy', 'yxz', 'yzx', 'zxy', 'zyx'",
                ));
            }
        };
        Ok(Self(CoreGrid {
            x: extract_axis(x)?,
            y: extract_axis(y)?,
            z: extract_axis(z)?,
            resolution,
            order,
        }))
    }
}

#[pyclass(name = "RmsRecordOption", module = "tixel_emulator")]
pub struct RmsRecordOption(CoreRmsOption);

#[pymethods]
impl RmsRecordOption {
    #[new]
    #[pyo3(signature = (sound_speed = CoreRmsOption::default().sound_speed))]
    fn new(#[pyo3(from_py_with = extract_velocity)] sound_speed: Velocity) -> Self {
        Self(CoreRmsOption { sound_speed })
    }

    #[getter]
    fn sound_speed<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        velocity_to_py(py, self.0.sound_speed)
    }

    #[setter]
    fn set_sound_speed(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.0.sound_speed = extract_velocity(value)?;
        Ok(())
    }
}

#[pyclass(name = "InstantRecordOption", module = "tixel_emulator")]
pub struct InstantRecordOption(CoreInstantOption);

#[pymethods]
impl InstantRecordOption {
    #[new]
    #[pyo3(signature = (
        sound_speed = CoreInstantOption::default().sound_speed,
        time_step = CoreInstantOption::default().time_step,
        memory_limits_hint_mb = CoreInstantOption::default().memory_limits_hint_mb,
    ))]
    fn new(
        #[pyo3(from_py_with = extract_velocity)] sound_speed: Velocity,
        #[pyo3(from_py_with = extract_duration)] time_step: Duration,
        memory_limits_hint_mb: usize,
    ) -> Self {
        Self(CoreInstantOption {
            sound_speed,
            time_step,
            memory_limits_hint_mb,
        })
    }

    #[getter]
    fn sound_speed<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        velocity_to_py(py, self.0.sound_speed)
    }

    #[setter]
    fn set_sound_speed(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.0.sound_speed = extract_velocity(value)?;
        Ok(())
    }

    #[getter]
    fn time_step<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        duration_to_py(py, self.0.time_step)
    }

    #[setter]
    fn set_time_step(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.0.time_step = extract_duration(value)?;
        Ok(())
    }

    #[getter]
    fn memory_limits_hint_mb(&self) -> usize {
        self.0.memory_limits_hint_mb
    }

    #[setter]
    fn set_memory_limits_hint_mb(&mut self, value: usize) {
        self.0.memory_limits_hint_mb = value;
    }
}

#[pyclass(name = "Rms", module = "tixel_emulator")]
pub struct Rms(CoreRms);

#[pymethods]
impl Rms {
    fn observe_points<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        raw_to_polars(py, self.0.observe_points())
    }

    fn next<'py>(
        &mut self,
        py: Python<'py>,
        duration: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let d = extract_duration(duration)?;
        let frame = self.0.next(d).map_err(emulator_error)?;
        raw_to_polars(py, frame)
    }

    fn skip(&mut self, duration: &Bound<'_, PyAny>) -> PyResult<()> {
        let d = extract_duration(duration)?;
        self.0.skip(d).map_err(emulator_error)?;
        Ok(())
    }
}

self_cell::self_cell!(
    struct RecordInstant {
        owner: Arc<CoreRecord>,
        #[covariant]
        dependent: CoreInstant,
    }
);

#[pyclass(name = "Instant", module = "tixel_emulator")]
pub struct Instant(RecordInstant);

#[pymethods]
impl Instant {
    fn observe_points<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        raw_to_polars(py, self.0.borrow_dependent().observe_points())
    }

    fn next<'py>(
        &mut self,
        py: Python<'py>,
        duration: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let d = extract_duration(duration)?;
        let frame = self
            .0
            .with_dependent_mut(|_, instant| instant.next(d))
            .map_err(emulator_error)?;
        raw_to_polars(py, frame)
    }

    fn skip(&mut self, duration: &Bound<'_, PyAny>) -> PyResult<()> {
        let d = extract_duration(duration)?;
        self.0
            .with_dependent_mut(|_, instant| instant.skip(d).map(|_| ()))
            .map_err(emulator_error)?;
        Ok(())
    }
}
