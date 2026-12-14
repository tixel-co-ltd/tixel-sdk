use std::sync::Arc;

use pyo3::exceptions::{PyRecursionError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::PyList;
use tixel_python_capsule::convert::geometry_to_py;
use tixel_python_capsule::{capsule_of, intensities_from_capsule, phases_from_capsule};
use tixel_rs::Geometry;
use tixel_rs::commands::{Command as CoreCommand, Expansion, each as core_each};
use tixel_rs::value::{Intensity, Phase};

use crate::{commands, ops, stm};

pub(crate) trait PushCommand: Send + Sync {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error>;
}

impl<C> PushCommand for C
where
    C: CoreCommand + Copy + Send + Sync,
{
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(*self)?;
        Ok(())
    }
}

pub(crate) fn extract_phases(obj: &Bound<'_, PyAny>) -> PyResult<Vec<Vec<Phase>>> {
    let capsule = capsule_of(obj)?;
    Ok(phases_from_capsule(&capsule)?.to_vec())
}

pub(crate) fn extract_intensities(obj: &Bound<'_, PyAny>) -> PyResult<Vec<Vec<Intensity>>> {
    let capsule = capsule_of(obj)?;
    Ok(intensities_from_capsule(&capsule)?.to_vec())
}

struct PerDevice(Vec<Option<Arc<dyn PushCommand>>>);

struct Sequence(Vec<Arc<dyn PushCommand>>);

pub(crate) struct Expand<'a>(pub(crate) &'a dyn PushCommand);

impl CoreCommand for Expand<'_> {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        self.0.push_into(expansion)
    }
}

impl PushCommand for PerDevice {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(core_each(|device| {
            self.0[device.idx()].as_deref().map(Expand)
        }))?;
        Ok(())
    }
}

impl PushCommand for Sequence {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        for command in &self.0 {
            command.push_into(expansion)?;
        }
        Ok(())
    }
}

#[pyclass(name = "Each", module = "tixel.commands", frozen)]
pub(crate) struct Each {
    assign: Py<PyAny>,
}

#[pyfunction]
pub(crate) fn each(assign: Bound<'_, PyAny>) -> PyResult<Each> {
    if !assign.is_callable() {
        return Err(PyTypeError::new_err(
            "each expects a callable taking a device",
        ));
    }
    Ok(Each {
        assign: assign.unbind(),
    })
}

const COMMAND_NESTING_MAX: usize = 64;

pub(crate) fn command_of(
    obj: &Bound<'_, PyAny>,
    geometry: &Geometry,
) -> PyResult<Arc<dyn PushCommand>> {
    nested_command_of(obj, geometry, 0)
}

fn nested_command_of(
    obj: &Bound<'_, PyAny>,
    geometry: &Geometry,
    depth: usize,
) -> PyResult<Arc<dyn PushCommand>> {
    if depth > COMMAND_NESTING_MAX {
        return Err(PyRecursionError::new_err(format!(
            "commands are nested deeper than {COMMAND_NESTING_MAX} levels"
        )));
    }
    macro_rules! try_cast {
        ($($ty:ty),* $(,)?) => {
            $(if let Ok(c) = obj.cast::<$ty>() {
                let command: Arc<dyn PushCommand> = c.get().0.clone();
                return Ok(command);
            })*
        };
    }
    try_cast!(
        ops::Pattern,
        ops::Modulation,
        ops::ConfigPattern,
        ops::ActivatePatternBank,
        ops::ConfigFociPattern,
        ops::WritePatternPhase,
        ops::WritePatternIntensity,
        ops::WritePatternPacked,
        ops::WritePatternFused,
        ops::WriteModulationBuffer,
        ops::ConfigModulation,
        ops::ActivateModulationBank,
        stm::WriteFociBuffer,
        stm::FociStm,
        stm::PatternStm,
        commands::Clear,
        commands::ReleaseFailsafe,
        commands::Synchronize,
        commands::ConfigureFociGeometry,
        commands::SetSilencerPy,
        commands::SetOutputMaskPy,
        commands::SetPhaseCorrectionPy,
        commands::SetPulseWidthTablePy,
    );
    if let Ok(per_device) = obj.cast::<Each>() {
        let py = obj.py();
        let assign = per_device.get().assign.bind(py);
        let devices = geometry_to_py(py, geometry)?;
        let commands = (0..geometry.num_devices())
            .map(|device| {
                let assigned = assign.call1((devices.get_item(device)?,))?;
                if assigned.is_none() {
                    return Ok(None);
                }
                nested_command_of(&assigned, geometry, depth + 1).map(Some)
            })
            .collect::<PyResult<Vec<_>>>()?;
        return Ok(Arc::new(PerDevice(commands)));
    }
    if let Ok(list) = obj.cast::<PyList>() {
        let commands = list
            .iter()
            .map(|item| nested_command_of(&item, geometry, depth + 1))
            .collect::<PyResult<Vec<_>>>()?;
        return Ok(Arc::new(Sequence(commands)));
    }
    Err(PyTypeError::new_err(format!(
        "expected a command, each(...), or a list of them, got {}",
        obj.get_type().name()?
    )))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Each>()?;
    m.add_function(wrap_pyfunction!(each, m)?)?;
    Ok(())
}
