use std::sync::Arc;

use pyo3::exceptions::PyIndexError;
use pyo3::prelude::*;
use tixel_python_capsule::error::client as client_error;
use tixel_python_capsule::{capsule_of, frame_into_capsule, geometry_from_capsule};
use tixel_rs::Frames as CoreFrames;

use crate::push_command::{Expand, command_of};

#[pyclass(name = "Frame", module = "tixel")]
pub struct Frame {
    pub(crate) datagrams: Arc<CoreFrames>,
    pub(crate) index: usize,
}

#[pymethods]
impl Frame {
    fn _capsule<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, pyo3::types::PyCapsule>> {
        frame_into_capsule(py, Arc::clone(&self.datagrams), self.index)
    }
}

#[pyclass(name = "Frames", module = "tixel")]
pub struct Frames(pub(crate) Arc<CoreFrames>);

#[pymethods]
impl Frames {
    #[new]
    fn new() -> Self {
        Self(Arc::new(CoreFrames::default()))
    }

    #[staticmethod]
    fn encode(geometry: &Bound<'_, PyAny>, command: &Bound<'_, PyAny>) -> PyResult<Self> {
        let capsule = capsule_of(geometry)?;
        let geometry = geometry_from_capsule(&capsule)?;
        let command = command_of(command, geometry)?;
        let frames =
            CoreFrames::encode(geometry, Expand(command.as_ref())).map_err(client_error)?;
        Ok(Self(Arc::new(frames)))
    }

    fn encode_into(
        slf: &Bound<'_, Self>,
        geometry: &Bound<'_, PyAny>,
        command: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let capsule = capsule_of(geometry)?;
        let geometry = geometry_from_capsule(&capsule)?;
        let command = command_of(command, geometry)?;
        let mut this = slf.try_borrow_mut()?;
        if Arc::get_mut(&mut this.0).is_none() {
            this.0 = Arc::new(CoreFrames::default());
        }
        let frames = Arc::get_mut(&mut this.0).expect("the frames were just made unique");
        frames
            .encode_into(geometry, Expand(command.as_ref()))
            .map_err(client_error)
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn __len__(&self) -> usize {
        self.0.len()
    }

    fn __getitem__(&self, index: usize) -> PyResult<Frame> {
        if index >= self.0.len() {
            return Err(PyIndexError::new_err("frame index out of range"));
        }
        Ok(Frame {
            datagrams: Arc::clone(&self.0),
            index,
        })
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Frames>()?;
    m.add_class::<Frame>()?;
    Ok(())
}
