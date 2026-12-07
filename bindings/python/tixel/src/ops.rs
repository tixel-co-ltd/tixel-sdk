use core::num::NonZeroU16;

use std::sync::Arc;

use pyo3::prelude::*;
use tixel_python_capsule::error::invalid_argument;
use tixel_python_capsule::extract::{extract_sampling_config, extract_velocity};
use tixel_python_capsule::{capsule_of, modulation_from_capsule};
use tixel_rs::Velocity;
use tixel_rs::commands::{
    ActivateModulationBank as CoreActivateModulationBank,
    ActivatePatternBank as CoreActivatePatternBank, ConfigFociPattern as CoreConfigFociPattern,
    ConfigModulation as CoreConfigModulation, ConfigPattern as CoreConfigPattern, Expansion,
    PatternEncoding as CorePatternEncoding, WriteModulationBuffer as CoreWriteModulationBuffer,
    WritePatternFused as CoreWritePatternFused, WritePatternIntensity as CoreWritePatternIntensity,
    WritePatternPacked as CoreWritePatternPacked, WritePatternPhase as CoreWritePatternPhase,
};
use tixel_rs::value::{
    Intensity, LoopBehavior as CoreLoopBehavior, ModulationBank as CoreModulationBank,
    PatternBank as CorePatternBank, Phase, SamplingConfig, TransitionMode as CoreTransitionMode,
};

use crate::datagram::{PushCommand, extract_intensities, extract_phases};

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

#[pyclass(name = "ConfigPattern", module = "tixel.commands", frozen)]
pub struct ConfigPattern(pub(crate) Arc<CoreConfigPattern>);

#[pymethods]
impl ConfigPattern {
    #[new]
    #[pyo3(signature = (bank, config, size, loop_behavior))]
    fn new(
        bank: PatternBank,
        #[pyo3(from_py_with = extract_sampling_config)] config: SamplingConfig,
        size: usize,
        loop_behavior: LoopBehavior,
    ) -> Self {
        Self(Arc::new(CoreConfigPattern {
            bank: bank.0,
            config,
            size,
            loop_behavior: loop_behavior.0,
        }))
    }
}

#[pyclass(name = "ActivatePatternBank", module = "tixel.commands", frozen)]
pub struct ActivatePatternBank(pub(crate) Arc<CoreActivatePatternBank>);

#[pymethods]
impl ActivatePatternBank {
    #[new]
    #[pyo3(signature = (bank, transition_mode))]
    fn new(bank: PatternBank, transition_mode: TransitionMode) -> Self {
        Self(Arc::new(CoreActivatePatternBank {
            bank: bank.0,
            transition_mode: transition_mode.0,
        }))
    }
}

#[pyclass(name = "ConfigFociPattern", module = "tixel.commands", frozen)]
pub struct ConfigFociPattern(pub(crate) Arc<CoreConfigFociPattern>);

#[pymethods]
impl ConfigFociPattern {
    #[new]
    #[pyo3(signature = (num_foci, coord_shift, sound_speed))]
    fn new(
        num_foci: u8,
        coord_shift: u8,
        #[pyo3(from_py_with = extract_velocity)] sound_speed: Velocity,
    ) -> Self {
        Self(Arc::new(CoreConfigFociPattern {
            num_foci,
            coord_shift,
            sound_speed,
        }))
    }
}

pub(crate) struct WritePatternPhaseData {
    bank: CorePatternBank,
    index: u16,
    phases: Vec<Vec<Phase>>,
}

impl PushCommand for WritePatternPhaseData {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(CoreWritePatternPhase {
            bank: self.bank,
            index: self.index,
            phases: &self.phases,
        })?;
        Ok(())
    }
}

#[pyclass(name = "WritePatternPhase", module = "tixel.commands", frozen)]
pub struct WritePatternPhase(pub(crate) Arc<WritePatternPhaseData>);

#[pymethods]
impl WritePatternPhase {
    #[new]
    #[pyo3(signature = (bank, index, phases))]
    fn new(bank: PatternBank, index: u16, phases: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self(Arc::new(WritePatternPhaseData {
            bank: bank.0,
            index,
            phases: extract_phases(phases)?,
        })))
    }
}

pub(crate) struct WritePatternIntensityData {
    bank: CorePatternBank,
    index: u16,
    intensities: Vec<Vec<Intensity>>,
}

impl PushCommand for WritePatternIntensityData {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(CoreWritePatternIntensity {
            bank: self.bank,
            index: self.index,
            intensities: (&self.intensities).into(),
        })?;
        Ok(())
    }
}

#[pyclass(name = "WritePatternIntensity", module = "tixel.commands", frozen)]
pub struct WritePatternIntensity(pub(crate) Arc<WritePatternIntensityData>);

#[pymethods]
impl WritePatternIntensity {
    #[new]
    #[pyo3(signature = (bank, index, intensities))]
    fn new(bank: PatternBank, index: u16, intensities: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self(Arc::new(WritePatternIntensityData {
            bank: bank.0,
            index,
            intensities: extract_intensities(intensities)?,
        })))
    }
}

pub(crate) struct WritePatternPackedData {
    bank: CorePatternBank,
    index: u16,
    phases: Vec<Vec<Phase>>,
    intensities: Vec<Vec<Intensity>>,
}

impl PushCommand for WritePatternPackedData {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(CoreWritePatternPacked {
            bank: self.bank,
            index: self.index,
            phases: &self.phases,
            intensities: (&self.intensities).into(),
        })?;
        Ok(())
    }
}

#[pyclass(name = "WritePatternPacked", module = "tixel.commands", frozen)]
pub struct WritePatternPacked(pub(crate) Arc<WritePatternPackedData>);

#[pymethods]
impl WritePatternPacked {
    #[new]
    #[pyo3(signature = (bank, index, phases, intensities))]
    fn new(
        bank: PatternBank,
        index: u16,
        phases: &Bound<'_, PyAny>,
        intensities: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self(Arc::new(WritePatternPackedData {
            bank: bank.0,
            index,
            phases: extract_phases(phases)?,
            intensities: extract_intensities(intensities)?,
        })))
    }
}

pub(crate) struct WritePatternFusedData {
    bank: CorePatternBank,
    transition_mode: CoreTransitionMode,
    phases: Vec<Vec<Phase>>,
    intensities: Vec<Vec<Intensity>>,
}

impl PushCommand for WritePatternFusedData {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(CoreWritePatternFused {
            bank: self.bank,
            transition_mode: self.transition_mode,
            phases: &self.phases,
            intensities: (&self.intensities).into(),
        })?;
        Ok(())
    }
}

#[pyclass(name = "WritePatternFused", module = "tixel.commands", frozen)]
pub struct WritePatternFused(pub(crate) Arc<WritePatternFusedData>);

#[pymethods]
impl WritePatternFused {
    #[new]
    #[pyo3(signature = (bank, transition_mode, phases, intensities))]
    fn new(
        bank: PatternBank,
        transition_mode: TransitionMode,
        phases: &Bound<'_, PyAny>,
        intensities: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self(Arc::new(WritePatternFusedData {
            bank: bank.0,
            transition_mode: transition_mode.0,
            phases: extract_phases(phases)?,
            intensities: extract_intensities(intensities)?,
        })))
    }
}

pub(crate) struct WriteModulationBufferData {
    bank: CoreModulationBank,
    offset: usize,
    data: Vec<u8>,
}

impl PushCommand for WriteModulationBufferData {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(CoreWriteModulationBuffer {
            bank: self.bank,
            offset: self.offset,
            data: &self.data,
        })?;
        Ok(())
    }
}

#[pyclass(name = "WriteModulationBuffer", module = "tixel.commands", frozen)]
pub struct WriteModulationBuffer(pub(crate) Arc<WriteModulationBufferData>);

#[pymethods]
impl WriteModulationBuffer {
    #[new]
    fn new(bank: ModulationBank, offset: usize, data: &Bound<'_, PyAny>) -> PyResult<Self> {
        let capsule = capsule_of(data)?;
        let data = modulation_from_capsule(&capsule)?.to_vec();
        Ok(Self(Arc::new(WriteModulationBufferData {
            bank: bank.0,
            offset,
            data,
        })))
    }
}

#[pyclass(name = "ConfigModulation", module = "tixel.commands", frozen)]
pub struct ConfigModulation(pub(crate) Arc<CoreConfigModulation>);

#[pymethods]
impl ConfigModulation {
    #[new]
    #[pyo3(signature = (bank, config, size, loop_behavior))]
    fn new(
        bank: ModulationBank,
        #[pyo3(from_py_with = extract_sampling_config)] config: SamplingConfig,
        size: usize,
        loop_behavior: LoopBehavior,
    ) -> Self {
        Self(Arc::new(CoreConfigModulation {
            bank: bank.0,
            config,
            size,
            loop_behavior: loop_behavior.0,
        }))
    }
}

#[pyclass(name = "ActivateModulationBank", module = "tixel.commands", frozen)]
pub struct ActivateModulationBank(pub(crate) Arc<CoreActivateModulationBank>);

#[pymethods]
impl ActivateModulationBank {
    #[new]
    #[pyo3(signature = (bank, transition_mode))]
    fn new(bank: ModulationBank, transition_mode: TransitionMode) -> Self {
        Self(Arc::new(CoreActivateModulationBank {
            bank: bank.0,
            transition_mode: transition_mode.0,
        }))
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PatternBank>()?;
    m.add_class::<ModulationBank>()?;
    m.add_class::<TransitionMode>()?;
    m.add_class::<LoopBehavior>()?;
    m.add_class::<PatternEncoding>()?;
    m.add_class::<ConfigPattern>()?;
    m.add_class::<ActivatePatternBank>()?;
    m.add_class::<ConfigFociPattern>()?;
    m.add_class::<WritePatternPhase>()?;
    m.add_class::<WritePatternIntensity>()?;
    m.add_class::<WritePatternPacked>()?;
    m.add_class::<WritePatternFused>()?;
    m.add_class::<WriteModulationBuffer>()?;
    m.add_class::<ConfigModulation>()?;
    m.add_class::<ActivateModulationBank>()?;
    Ok(())
}
