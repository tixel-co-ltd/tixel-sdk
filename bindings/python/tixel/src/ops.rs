use std::sync::Arc;

use pyo3::prelude::*;
use tixel_python_capsule::convert::{extract_sampling_config, extract_velocity};
use tixel_python_capsule::{capsule_of, modulation_from_capsule};
use tixel_rs::Velocity;
use tixel_rs::commands::{
    ActivateModulationBank as CoreActivateModulationBank,
    ActivatePatternBank as CoreActivatePatternBank, ConfigFociPattern as CoreConfigFociPattern,
    ConfigModulation as CoreConfigModulation, ConfigPattern as CoreConfigPattern, Expansion,
    Modulation as CoreModulation, Pattern as CorePattern, PatternEncoding as CorePatternEncoding,
    WriteModulationBuffer as CoreWriteModulationBuffer, WritePatternFused as CoreWritePatternFused,
    WritePatternIntensity as CoreWritePatternIntensity,
    WritePatternPacked as CoreWritePatternPacked, WritePatternPhase as CoreWritePatternPhase,
};
use tixel_rs::value::{
    Intensity, LoopBehavior as CoreLoopBehavior, ModulationBank as CoreModulationBank,
    PatternBank as CorePatternBank, Phase, SamplingConfig, TransitionMode as CoreTransitionMode,
};

use crate::push_command::{PushCommand, extract_intensities, extract_phases};
use crate::value::{LoopBehavior, ModulationBank, PatternBank, PatternEncoding, TransitionMode};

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

pub(crate) struct PatternData {
    bank: CorePatternBank,
    phases: Vec<Vec<Phase>>,
    intensities: Vec<Vec<Intensity>>,
    transition_mode: CoreTransitionMode,
    encoding: CorePatternEncoding,
}

impl PushCommand for PatternData {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push(CorePattern {
            transition_mode: self.transition_mode,
            encoding: self.encoding,
            ..CorePattern::with_bank(self.bank, &self.phases, &self.intensities)
        })?;
        Ok(())
    }
}

#[pyclass(name = "Pattern", module = "tixel.commands", frozen)]
pub struct Pattern(pub(crate) Arc<PatternData>);

#[pymethods]
impl Pattern {
    #[new]
    #[pyo3(signature = (
        phases,
        intensities,
        bank = PatternBank(CorePattern::new(&[], &[]).bank),
        transition_mode = TransitionMode(CorePattern::new(&[], &[]).transition_mode),
        encoding = PatternEncoding(CorePattern::new(&[], &[]).encoding),
    ))]
    fn new(
        phases: &Bound<'_, PyAny>,
        intensities: &Bound<'_, PyAny>,
        bank: PatternBank,
        transition_mode: TransitionMode,
        encoding: PatternEncoding,
    ) -> PyResult<Self> {
        Ok(Self(Arc::new(PatternData {
            bank: bank.0,
            phases: extract_phases(phases)?,
            intensities: extract_intensities(intensities)?,
            transition_mode: transition_mode.0,
            encoding: encoding.0,
        })))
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

pub(crate) struct ModulationData {
    bank: CoreModulationBank,
    config: SamplingConfig,
    data: Vec<u8>,
    loop_behavior: CoreLoopBehavior,
    transition_mode: CoreTransitionMode,
}

impl PushCommand for ModulationData {
    fn push_into(&self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        let mut cmd = CoreModulation::with_bank(self.bank, self.config, &self.data);
        cmd.loop_behavior = self.loop_behavior;
        cmd.transition_mode = self.transition_mode;
        expansion.push(cmd)?;
        Ok(())
    }
}

#[pyclass(name = "Modulation", module = "tixel.commands", frozen)]
pub struct Modulation(pub(crate) Arc<ModulationData>);

#[pymethods]
impl Modulation {
    #[new]
    #[pyo3(signature = (
        config,
        data,
        bank = ModulationBank(CoreModulation::new(SamplingConfig::FREQ_4K, &[]).bank),
        loop_behavior = LoopBehavior(CoreModulation::new(SamplingConfig::FREQ_4K, &[]).loop_behavior),
        transition_mode = TransitionMode(CoreModulation::new(SamplingConfig::FREQ_4K, &[]).transition_mode),
    ))]
    fn new(
        #[pyo3(from_py_with = extract_sampling_config)] config: SamplingConfig,
        data: &Bound<'_, PyAny>,
        bank: ModulationBank,
        loop_behavior: LoopBehavior,
        transition_mode: TransitionMode,
    ) -> PyResult<Self> {
        let capsule = capsule_of(data)?;
        let data = modulation_from_capsule(&capsule)?.to_vec();
        Ok(Self(Arc::new(ModulationData {
            bank: bank.0,
            config,
            data,
            loop_behavior: loop_behavior.0,
            transition_mode: transition_mode.0,
        })))
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<ConfigPattern>()?;
    m.add_class::<ActivatePatternBank>()?;
    m.add_class::<ConfigFociPattern>()?;
    m.add_class::<WritePatternPhase>()?;
    m.add_class::<WritePatternIntensity>()?;
    m.add_class::<WritePatternPacked>()?;
    m.add_class::<WritePatternFused>()?;
    m.add_class::<Pattern>()?;
    m.add_class::<WriteModulationBuffer>()?;
    m.add_class::<ConfigModulation>()?;
    m.add_class::<ActivateModulationBank>()?;
    m.add_class::<Modulation>()?;
    Ok(())
}
