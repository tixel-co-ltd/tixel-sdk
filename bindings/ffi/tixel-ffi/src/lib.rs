use std::ffi::{c_char, c_void};
use std::future::Future;
use std::num::NonZeroU16;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

mod logging;
mod udp;

use tixel_binding_rt::{Client, Runtime, new_runtime};
use tixel_ffi_abi::{
    CompletionCallback, CompletionCtx, IntensityBuffer, ModulationBuffer, PhaseBuffer, TIXEL_ERR,
    TIXEL_ERR_DEVICE, TIXEL_ERR_INVALID_ARGUMENT, TIXEL_ERR_NETWORK, TIXEL_ERR_TIMEOUT, TIXEL_OK,
    TixelFirmwareVersion, drop_handle, handle_mut, handle_ref, into_handle, slice_ref, take_handle,
    to_ns, write_cstr, write_out,
};
use tixel_rs::commands::{
    ActivateModulationBank, ActivatePatternBank, BoxedCommand, Clear, Command, ConfigFociPattern,
    ConfigModulation, ConfigPattern, ConfigureFociGeometry, FixedCompletionTime, FixedUpdateRate,
    FociStm, FociStmOption, Modulation, PWE_TABLE_SIZE, Pattern, PatternEncoding, PatternStm,
    PatternStmOption, ReleaseFailsafe, SetOutputMask, SetPhaseCorrection, SetPulseWidthTable,
    SetSilencer, Synchronize, WriteFociBuffer, WriteModulationBuffer, WritePatternFused,
    WritePatternIntensity, WritePatternPacked, WritePatternPhase, each,
};
use tixel_rs::params::NUM_FOCI_MAX;
use tixel_rs::udp::DEFAULT_MAX_INFLIGHT;
use tixel_rs::value::{
    ControlPoint, ControlPoints, Intensity, LoopBehavior, ModulationBank, PatternBank, Phase,
    PulseWidth, SamplingConfig, TransitionMode,
};
use tixel_rs::{Error, FirmwareConfig, FirmwareVersion, Frames, Geometry, Point3, Velocity};
use tokio::sync::watch;

fn to_pattern_bank(v: u8) -> Option<PatternBank> {
    match v {
        0 => Some(PatternBank::B0),
        1 => Some(PatternBank::B1),
        _ => None,
    }
}

fn to_modulation_bank(v: u8) -> Option<ModulationBank> {
    match v {
        0 => Some(ModulationBank::B0),
        1 => Some(ModulationBank::B1),
        _ => None,
    }
}

fn to_encoding(v: u8) -> Option<PatternEncoding> {
    match v {
        0 => Some(PatternEncoding::Full),
        1 => Some(PatternEncoding::Packed62),
        _ => None,
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TixelStmControlPoint {
    pub point: [f32; 3],
    pub phase_offset: u8,
}

unsafe fn foci_points(
    points: *const TixelStmControlPoint,
    num_samples: usize,
    num_foci: u8,
    intensities: *const u8,
) -> Option<Vec<ControlPoints>> {
    if !(1..=NUM_FOCI_MAX).contains(&num_foci) {
        return None;
    }
    let n = usize::from(num_foci);
    let points = unsafe { slice_ref(points, num_samples.checked_mul(n)?) }?;
    let intensities = unsafe { slice_ref(intensities, num_samples) }?;
    Some(
        points
            .chunks_exact(n)
            .zip(intensities)
            .map(|(chunk, &intensity)| {
                ControlPoints::new(
                    chunk
                        .iter()
                        .map(|p| {
                            ControlPoint::new(
                                Point3::new(p.point[0], p.point[1], p.point[2]),
                                Phase(p.phase_offset),
                            )
                        })
                        .collect::<Vec<_>>(),
                    Intensity(intensity),
                )
            })
            .collect(),
    )
}

unsafe fn clone_buffers<T: Clone>(
    buffers: *const *const tixel_ffi_abi::Buffer<T>,
    len: usize,
) -> Option<Vec<Vec<Vec<T>>>> {
    unsafe { slice_ref(buffers, len) }?
        .iter()
        .map(|&p| unsafe { handle_ref(p) }.map(|buffer| buffer.0.clone()))
        .collect()
}

unsafe fn clone_buffer<T: Clone>(buffer: *const tixel_ffi_abi::Buffer<T>) -> Option<Vec<Vec<T>>> {
    unsafe { handle_ref(buffer) }.map(|buffer| buffer.0.clone())
}

fn to_sampling_config(divide: u16) -> Option<SamplingConfig> {
    NonZeroU16::new(divide).map(SamplingConfig::new)
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_params_default_max_inflight() -> usize {
    DEFAULT_MAX_INFLIGHT
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_foci_stm_option_default_sound_speed() -> f32 {
    FociStmOption::default().sound_speed.m_s()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_silencer_default_completion_time(
    out_intensity_ns: *mut u64,
    out_phase_ns: *mut u64,
    out_strict_mode: *mut bool,
) -> i32 {
    let default = FixedCompletionTime::default();
    let codes = [
        unsafe { write_out(out_intensity_ns, to_ns(default.intensity)) },
        unsafe { write_out(out_phase_ns, to_ns(default.phase)) },
        unsafe { write_out(out_strict_mode, default.strict_mode) },
    ];
    codes
        .into_iter()
        .find(|&code| code != TIXEL_OK)
        .unwrap_or(TIXEL_OK)
}

pub enum OwnedCommand {
    Each {
        commands: Vec<OwnedCommand>,
        assignment: Vec<Option<usize>>,
    },
    Sequence(Vec<OwnedCommand>),
    Pattern {
        phases: Vec<Vec<Phase>>,
        intensities: Vec<Vec<Intensity>>,
        bank: PatternBank,
        transition_mode: TransitionMode,
        encoding: PatternEncoding,
    },
    Modulation {
        config: SamplingConfig,
        data: Vec<u8>,
        bank: ModulationBank,
        loop_behavior: LoopBehavior,
        transition_mode: TransitionMode,
    },
    WritePatternPhase {
        bank: PatternBank,
        index: u16,
        phases: Vec<Vec<Phase>>,
    },
    WritePatternIntensity {
        bank: PatternBank,
        index: u16,
        intensities: Vec<Vec<Intensity>>,
    },
    WritePatternPacked {
        bank: PatternBank,
        index: u16,
        phases: Vec<Vec<Phase>>,
        intensities: Vec<Vec<Intensity>>,
    },
    WritePatternFused {
        bank: PatternBank,
        transition_mode: TransitionMode,
        phases: Vec<Vec<Phase>>,
        intensities: Vec<Vec<Intensity>>,
    },
    WriteFociBuffer {
        bank: PatternBank,
        start_index: usize,
        points: Vec<ControlPoints>,
    },
    ConfigPattern {
        bank: PatternBank,
        config: SamplingConfig,
        size: u32,
        loop_behavior: LoopBehavior,
    },
    ConfigFociPattern {
        num_foci: u8,
        coord_shift: u8,
        sound_speed: Velocity,
    },
    ActivatePatternBank {
        bank: PatternBank,
        transition_mode: TransitionMode,
    },
    WriteModulationBuffer {
        bank: ModulationBank,
        offset: u32,
        data: Vec<u8>,
    },
    ConfigModulation {
        bank: ModulationBank,
        config: SamplingConfig,
        size: u32,
        loop_behavior: LoopBehavior,
    },
    ActivateModulationBank {
        bank: ModulationBank,
        transition_mode: TransitionMode,
    },
    Clear,
    ReleaseFailsafe,
    Synchronize,
    ConfigureFociGeometry,
    SetSilencer(SetSilencer),
    SetOutputMask(SetOutputMask),
    SetPhaseCorrection(SetPhaseCorrection),
    SetPulseWidthTable(Box<SetPulseWidthTable>),
    FociStm {
        config: SamplingConfig,
        points: Vec<ControlPoints>,
        option: FociStmOption,
    },
    PatternStm {
        config: SamplingConfig,
        phases: Vec<Vec<Vec<Phase>>>,
        intensities: Vec<Vec<Vec<Intensity>>>,
        option: PatternStmOption,
    },
}

fn op(command: OwnedCommand) -> *mut OwnedCommand {
    into_handle(command)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_op_pattern(
    bank: u8,
    phases: *const PhaseBuffer,
    intensities: *const IntensityBuffer,
    transition_mode: u8,
    encoding: u8,
) -> *mut OwnedCommand {
    let (Some(phases), Some(intensities), Some(bank), Some(transition_mode), Some(encoding)) = (
        unsafe { clone_buffer(phases) },
        unsafe { clone_buffer(intensities) },
        to_pattern_bank(bank),
        TransitionMode::from_wire(transition_mode),
        to_encoding(encoding),
    ) else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::Pattern {
        phases,
        intensities,
        bank,
        transition_mode,
        encoding,
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_op_modulation(
    bank: u8,
    sampling_divide: u16,
    modulation_buffer: *const ModulationBuffer,
    loop_rep: u16,
    transition_mode: u8,
) -> *mut OwnedCommand {
    let (Some(config), Some(modulation_buffer), Some(bank), Some(transition_mode)) = (
        to_sampling_config(sampling_divide),
        unsafe { handle_ref(modulation_buffer) },
        to_modulation_bank(bank),
        TransitionMode::from_wire(transition_mode),
    ) else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::Modulation {
        config,
        data: modulation_buffer.0.clone(),
        bank,
        loop_behavior: LoopBehavior::from_wire(loop_rep),
        transition_mode,
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_op_write_pattern_phase(
    bank: u8,
    index: u16,
    phases: *const PhaseBuffer,
) -> *mut OwnedCommand {
    let (Some(bank), Some(phases)) = (to_pattern_bank(bank), unsafe { clone_buffer(phases) })
    else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::WritePatternPhase {
        bank,
        index,
        phases,
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_op_write_pattern_intensity(
    bank: u8,
    index: u16,
    intensities: *const IntensityBuffer,
) -> *mut OwnedCommand {
    let (Some(bank), Some(intensities)) =
        (to_pattern_bank(bank), unsafe { clone_buffer(intensities) })
    else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::WritePatternIntensity {
        bank,
        index,
        intensities,
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_op_write_pattern_packed(
    bank: u8,
    index: u16,
    phases: *const PhaseBuffer,
    intensities: *const IntensityBuffer,
) -> *mut OwnedCommand {
    let (Some(bank), Some(phases), Some(intensities)) = (
        to_pattern_bank(bank),
        unsafe { clone_buffer(phases) },
        unsafe { clone_buffer(intensities) },
    ) else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::WritePatternPacked {
        bank,
        index,
        phases,
        intensities,
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_op_write_pattern_fused(
    bank: u8,
    transition_mode: u8,
    phases: *const PhaseBuffer,
    intensities: *const IntensityBuffer,
) -> *mut OwnedCommand {
    let (Some(bank), Some(transition_mode), Some(phases), Some(intensities)) = (
        to_pattern_bank(bank),
        TransitionMode::from_wire(transition_mode),
        unsafe { clone_buffer(phases) },
        unsafe { clone_buffer(intensities) },
    ) else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::WritePatternFused {
        bank,
        transition_mode,
        phases,
        intensities,
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_op_write_foci_buffer(
    bank: u8,
    start_index: u32,
    points: *const TixelStmControlPoint,
    num_samples: usize,
    num_foci: u8,
    intensities: *const u8,
) -> *mut OwnedCommand {
    let (Some(bank), Some(points)) = (to_pattern_bank(bank), unsafe {
        foci_points(points, num_samples, num_foci, intensities)
    }) else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::WriteFociBuffer {
        bank,
        start_index: start_index as usize,
        points,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_config_pattern(
    bank: u8,
    sampling_divide: u16,
    size: u32,
    loop_rep: u16,
) -> *mut OwnedCommand {
    let (Some(config), Some(bank)) = (to_sampling_config(sampling_divide), to_pattern_bank(bank))
    else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::ConfigPattern {
        bank,
        config,
        size,
        loop_behavior: LoopBehavior::from_wire(loop_rep),
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_config_foci_pattern(
    num_foci: u8,
    coord_shift: u8,
    sound_speed_m_s: f32,
) -> *mut OwnedCommand {
    op(OwnedCommand::ConfigFociPattern {
        num_foci,
        coord_shift,
        sound_speed: Velocity::from_m_s(sound_speed_m_s),
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_activate_pattern_bank(
    bank: u8,
    transition_mode: u8,
) -> *mut OwnedCommand {
    let (Some(bank), Some(transition_mode)) = (
        to_pattern_bank(bank),
        TransitionMode::from_wire(transition_mode),
    ) else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::ActivatePatternBank {
        bank,
        transition_mode,
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_op_write_modulation_buffer(
    bank: u8,
    offset: u32,
    modulation_buffer: *const ModulationBuffer,
) -> *mut OwnedCommand {
    let (Some(modulation_buffer), Some(bank)) = (
        unsafe { handle_ref(modulation_buffer) },
        to_modulation_bank(bank),
    ) else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::WriteModulationBuffer {
        bank,
        offset,
        data: modulation_buffer.0.clone(),
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_config_modulation(
    bank: u8,
    sampling_divide: u16,
    size: u32,
    loop_rep: u16,
) -> *mut OwnedCommand {
    let (Some(config), Some(bank)) = (
        to_sampling_config(sampling_divide),
        to_modulation_bank(bank),
    ) else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::ConfigModulation {
        bank,
        config,
        size,
        loop_behavior: LoopBehavior::from_wire(loop_rep),
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_activate_modulation_bank(
    bank: u8,
    transition_mode: u8,
) -> *mut OwnedCommand {
    let (Some(bank), Some(transition_mode)) = (
        to_modulation_bank(bank),
        TransitionMode::from_wire(transition_mode),
    ) else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::ActivateModulationBank {
        bank,
        transition_mode,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_clear() -> *mut OwnedCommand {
    op(OwnedCommand::Clear)
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_release_failsafe() -> *mut OwnedCommand {
    op(OwnedCommand::ReleaseFailsafe)
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_synchronize() -> *mut OwnedCommand {
    op(OwnedCommand::Synchronize)
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_configure_foci_geometry() -> *mut OwnedCommand {
    op(OwnedCommand::ConfigureFociGeometry)
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_set_silencer_completion_time(
    intensity_ns: u64,
    phase_ns: u64,
    strict: bool,
) -> *mut OwnedCommand {
    op(OwnedCommand::SetSilencer(SetSilencer::new(
        FixedCompletionTime {
            intensity: Duration::from_nanos(intensity_ns),
            phase: Duration::from_nanos(phase_ns),
            strict_mode: strict,
        },
    )))
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_set_silencer_update_rate(
    intensity: u16,
    phase: u16,
) -> *mut OwnedCommand {
    let (Some(intensity), Some(phase)) = (NonZeroU16::new(intensity), NonZeroU16::new(phase))
    else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::SetSilencer(SetSilencer::new(
        FixedUpdateRate { intensity, phase },
    )))
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_set_silencer_disable() -> *mut OwnedCommand {
    op(OwnedCommand::SetSilencer(SetSilencer::disable()))
}

fn total_len(lens: &[usize]) -> Option<usize> {
    lens.iter()
        .try_fold(0usize, |acc, &len| acc.checked_add(len))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_op_set_output_mask(
    masks: *const u8,
    lens: *const usize,
    num_devices: usize,
) -> *mut OwnedCommand {
    unsafe fn per_device(
        values: *const u8,
        lens: *const usize,
        num_devices: usize,
    ) -> Option<Vec<Vec<u8>>> {
        let lens = unsafe { slice_ref(lens, num_devices) }?;
        let mut rest = unsafe { slice_ref(values, total_len(lens)?) }?;
        Some(
            lens.iter()
                .map(|&len| {
                    let (device, tail) = rest.split_at(len);
                    rest = tail;
                    device.to_vec()
                })
                .collect(),
        )
    }

    match unsafe { per_device(masks, lens, num_devices) } {
        Some(masks) => op(OwnedCommand::SetOutputMask(SetOutputMask { masks })),
        None => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_op_set_phase_correction(
    phases: *const PhaseBuffer,
) -> *mut OwnedCommand {
    match unsafe { handle_ref(phases) } {
        Some(phases) => op(OwnedCommand::SetPhaseCorrection(SetPhaseCorrection {
            phases: phases.0.clone(),
        })),
        None => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_op_set_pulse_width_table(table: *const u8) -> *mut OwnedCommand {
    let Some(slice) = (unsafe { slice_ref(table, PWE_TABLE_SIZE) }) else {
        return std::ptr::null_mut();
    };
    let mut command = Box::new(SetPulseWidthTable {
        table: SetPulseWidthTable::empty_table(),
    });
    for (dst, &src) in command.table.iter_mut().zip(slice) {
        let Ok(value) = PulseWidth::new(src) else {
            return std::ptr::null_mut();
        };
        *dst = value;
    }
    op(OwnedCommand::SetPulseWidthTable(command))
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_op_set_pulse_width_table_default() -> *mut OwnedCommand {
    op(OwnedCommand::SetPulseWidthTable(Box::default()))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_pulse_width_new(
    raw: u8,
    out_err: *mut c_char,
    out_err_len: usize,
) -> i32 {
    match PulseWidth::new(raw) {
        Ok(_) => TIXEL_OK,
        Err(e) => {
            unsafe { write_cstr(out_err, out_err_len, &e.to_string()) };
            TIXEL_ERR_INVALID_ARGUMENT
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_pulse_width_from_duty(
    duty: f32,
    out: *mut u8,
    out_err: *mut c_char,
    out_err_len: usize,
) -> i32 {
    match PulseWidth::from_duty(duty) {
        Ok(value) => unsafe { write_out(out, value.pulse_width()) },
        Err(e) => {
            unsafe { write_cstr(out_err, out_err_len, &e.to_string()) };
            TIXEL_ERR_INVALID_ARGUMENT
        }
    }
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn tixel_op_foci_stm(
    config_divide: u16,
    points: *const TixelStmControlPoint,
    num_samples: usize,
    num_foci: u8,
    intensities: *const u8,
    bank: u8,
    sound_speed_m_s: f32,
    loop_rep: u16,
    transition_mode: u8,
) -> *mut OwnedCommand {
    let (Some(config), Some(bank), Some(transition_mode), Some(points)) = (
        to_sampling_config(config_divide),
        to_pattern_bank(bank),
        TransitionMode::from_wire(transition_mode),
        unsafe { foci_points(points, num_samples, num_foci, intensities) },
    ) else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::FociStm {
        config,
        points,
        option: FociStmOption {
            bank,
            sound_speed: Velocity::from_m_s(sound_speed_m_s),
            loop_behavior: LoopBehavior::from_wire(loop_rep),
            transition_mode,
        },
    })
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn tixel_op_pattern_stm(
    config_divide: u16,
    phases: *const *const PhaseBuffer,
    num_phases: usize,
    intensities: *const *const IntensityBuffer,
    num_intensities: usize,
    bank: u8,
    loop_rep: u16,
    transition_mode: u8,
    encoding: u8,
) -> *mut OwnedCommand {
    let (
        Some(config),
        Some(bank),
        Some(transition_mode),
        Some(encoding),
        Some(phases),
        Some(intensities),
    ) = (
        to_sampling_config(config_divide),
        to_pattern_bank(bank),
        TransitionMode::from_wire(transition_mode),
        to_encoding(encoding),
        unsafe { clone_buffers(phases, num_phases) },
        unsafe { clone_buffers(intensities, num_intensities) },
    )
    else {
        return std::ptr::null_mut();
    };
    op(OwnedCommand::PatternStm {
        config,
        phases,
        intensities,
        option: PatternStmOption {
            bank,
            loop_behavior: LoopBehavior::from_wire(loop_rep),
            transition_mode,
            encoding,
        },
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_op_free(op: *mut OwnedCommand) {
    unsafe { drop_handle(op) }
}

impl OwnedCommand {
    fn check_each(&self, num_devices: usize) -> Result<(), String> {
        if let OwnedCommand::Sequence(ops) = self {
            return ops.iter().try_for_each(|op| op.check_each(num_devices));
        }
        let OwnedCommand::Each {
            commands,
            assignment,
        } = self
        else {
            return Ok(());
        };
        if assignment.len() != num_devices {
            return Err(format!(
                "per-device command holds {} entries for {num_devices} devices",
                assignment.len()
            ));
        }
        commands
            .iter()
            .try_for_each(|command| command.check_each(num_devices))
    }

    #[allow(clippy::too_many_lines)]
    fn boxed(&self) -> BoxedCommand<'_> {
        match self {
            OwnedCommand::Each {
                commands,
                assignment,
            } => each(|device| {
                assignment
                    .get(device.idx())
                    .copied()
                    .flatten()
                    .map(|index| commands[index].boxed())
            })
            .boxed(),
            OwnedCommand::Sequence(ops) => ops
                .iter()
                .map(OwnedCommand::boxed)
                .collect::<Vec<_>>()
                .boxed(),
            OwnedCommand::Pattern {
                phases,
                intensities,
                bank,
                transition_mode,
                encoding,
            } => Pattern {
                transition_mode: *transition_mode,
                encoding: *encoding,
                ..Pattern::with_bank(*bank, phases, intensities)
            }
            .boxed(),
            OwnedCommand::Modulation {
                config,
                data,
                bank,
                loop_behavior,
                transition_mode,
            } => Modulation {
                bank: *bank,
                config: *config,
                data,
                loop_behavior: *loop_behavior,
                transition_mode: *transition_mode,
            }
            .boxed(),
            OwnedCommand::WritePatternPhase {
                bank,
                index,
                phases,
            } => WritePatternPhase {
                bank: *bank,
                index: *index,
                phases,
            }
            .boxed(),
            OwnedCommand::WritePatternIntensity {
                bank,
                index,
                intensities,
            } => WritePatternIntensity {
                bank: *bank,
                index: *index,
                intensities: intensities.into(),
            }
            .boxed(),
            OwnedCommand::WritePatternPacked {
                bank,
                index,
                phases,
                intensities,
            } => WritePatternPacked {
                bank: *bank,
                index: *index,
                phases,
                intensities: intensities.into(),
            }
            .boxed(),
            OwnedCommand::WritePatternFused {
                bank,
                transition_mode,
                phases,
                intensities,
            } => WritePatternFused {
                bank: *bank,
                transition_mode: *transition_mode,
                phases,
                intensities: intensities.into(),
            }
            .boxed(),
            OwnedCommand::WriteFociBuffer {
                bank,
                start_index,
                points,
            } => WriteFociBuffer {
                bank: *bank,
                start_index: *start_index,
                points,
            }
            .boxed(),
            OwnedCommand::ConfigPattern {
                bank,
                config,
                size,
                loop_behavior,
            } => ConfigPattern {
                bank: *bank,
                config: *config,
                size: usize::try_from(*size).unwrap_or(usize::MAX),
                loop_behavior: *loop_behavior,
            }
            .boxed(),
            OwnedCommand::ConfigFociPattern {
                num_foci,
                coord_shift,
                sound_speed,
            } => ConfigFociPattern {
                num_foci: *num_foci,
                coord_shift: *coord_shift,
                sound_speed: *sound_speed,
            }
            .boxed(),
            OwnedCommand::ActivatePatternBank {
                bank,
                transition_mode,
            } => ActivatePatternBank {
                bank: *bank,
                transition_mode: *transition_mode,
            }
            .boxed(),
            OwnedCommand::WriteModulationBuffer { bank, offset, data } => WriteModulationBuffer {
                bank: *bank,
                offset: usize::try_from(*offset).unwrap_or(usize::MAX),
                data,
            }
            .boxed(),
            OwnedCommand::ConfigModulation {
                bank,
                config,
                size,
                loop_behavior,
            } => ConfigModulation {
                bank: *bank,
                config: *config,
                size: usize::try_from(*size).unwrap_or(usize::MAX),
                loop_behavior: *loop_behavior,
            }
            .boxed(),
            OwnedCommand::ActivateModulationBank {
                bank,
                transition_mode,
            } => ActivateModulationBank {
                bank: *bank,
                transition_mode: *transition_mode,
            }
            .boxed(),
            OwnedCommand::Clear => Clear.boxed(),
            OwnedCommand::ReleaseFailsafe => ReleaseFailsafe.boxed(),
            OwnedCommand::Synchronize => Synchronize.boxed(),
            OwnedCommand::ConfigureFociGeometry => ConfigureFociGeometry.boxed(),
            OwnedCommand::SetSilencer(command) => command.boxed(),
            OwnedCommand::SetOutputMask(command) => command.boxed(),
            OwnedCommand::SetPhaseCorrection(command) => command.boxed(),
            OwnedCommand::SetPulseWidthTable(command) => (**command).clone().boxed(),
            OwnedCommand::FociStm {
                config,
                points,
                option,
            } => FociStm::new(*config, points, *option).boxed(),
            OwnedCommand::PatternStm {
                config,
                phases,
                intensities,
                option,
            } => PatternStm::new(*config, phases, intensities, *option).boxed(),
        }
    }
}

fn is_distinct(ops: &[*mut OwnedCommand]) -> bool {
    ops.iter()
        .enumerate()
        .all(|(i, p)| p.is_null() || !ops[..i].contains(p))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_command_each(
    ops: *const *mut OwnedCommand,
    num_devices: usize,
) -> *mut OwnedCommand {
    let Some(ops) = (unsafe { slice_ref(ops, num_devices) }) else {
        return std::ptr::null_mut();
    };
    let mut unique: Vec<*mut OwnedCommand> = Vec::new();
    let assignment = ops
        .iter()
        .map(|&p| {
            (!p.is_null()).then(|| {
                unique.iter().position(|&q| q == p).unwrap_or_else(|| {
                    unique.push(p);
                    unique.len() - 1
                })
            })
        })
        .collect();
    op(OwnedCommand::Each {
        commands: unique
            .into_iter()
            .filter_map(|p| unsafe { take_handle(p) })
            .collect(),
        assignment,
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_command_sequence(
    ops: *const *mut OwnedCommand,
    len: usize,
) -> *mut OwnedCommand {
    let Some(ops) = (unsafe { slice_ref(ops, len) }) else {
        return std::ptr::null_mut();
    };
    if ops.iter().any(|p| p.is_null()) || !is_distinct(ops) {
        return std::ptr::null_mut();
    }
    op(OwnedCommand::Sequence(
        ops.iter()
            .filter_map(|&p| unsafe { take_handle(p) })
            .collect(),
    ))
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_frames_new() -> *mut Arc<Frames> {
    into_handle(Arc::new(Frames::default()))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_frames_encode_into(
    frames: *mut Arc<Frames>,
    geometry: *const Geometry,
    command: *mut OwnedCommand,
    out_err: *mut c_char,
    out_err_len: usize,
) -> i32 {
    let Some(frames) = (unsafe { handle_mut(frames) }) else {
        unsafe { write_cstr(out_err, out_err_len, "null frames") };
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    if Arc::get_mut(frames).is_none() {
        *frames = Arc::new(Frames::default());
    }
    let Some(frames) = Arc::get_mut(frames) else {
        unsafe { write_cstr(out_err, out_err_len, "the frames are shared") };
        return TIXEL_ERR;
    };
    let Some(geometry) = (unsafe { handle_ref(geometry) }) else {
        unsafe { write_cstr(out_err, out_err_len, "null geometry") };
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    let Some(pending) = (unsafe { handle_ref(command.cast_const()) }) else {
        unsafe { write_cstr(out_err, out_err_len, "null command") };
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    if let Err(message) = pending.check_each(geometry.num_devices()) {
        unsafe { write_cstr(out_err, out_err_len, &message) };
        return TIXEL_ERR_INVALID_ARGUMENT;
    }
    if let Err(e) = frames.encode_into(geometry, pending.boxed()) {
        unsafe { write_cstr(out_err, out_err_len, &e.to_string()) };
        return error_code(&e);
    }
    unsafe { drop_handle(command) };
    TIXEL_OK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_frames_num_frames(frames: *const Arc<Frames>) -> usize {
    unsafe { handle_ref::<Arc<Frames>>(frames) }.map_or(0, |frames| frames.len())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_frames_free(frames: *mut Arc<Frames>) {
    unsafe { drop_handle(frames) }
}

pub struct ClientHandle(Client);

pub struct FirmwareVersionArray(Vec<Vec<TixelFirmwareVersion>>);

pub struct FirmwareConfigArray(Vec<TixelFirmwareConfig>);

pub struct CancelToken(watch::Sender<bool>);

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TixelFirmwareConfig {
    pub ptp_sync_interval_ns: u64,
    pub ptp_step_threshold_ns: u64,
    pub ptp_max_rate_ppb: u32,
    pub ptp_kp_milli: u32,
    pub ptp_ki_milli: u32,
    pub has_failsafe_host_timeout: bool,
    pub failsafe_host_timeout_ns: u64,
    pub has_failsafe_ptp_unlock_timeout: bool,
    pub failsafe_ptp_unlock_timeout_ns: u64,
    pub has_watchdog_timeout: bool,
    pub watchdog_timeout_ns: u64,
}

impl From<FirmwareConfig> for TixelFirmwareConfig {
    fn from(config: FirmwareConfig) -> Self {
        Self {
            ptp_sync_interval_ns: to_ns(config.ptp_sync_interval),
            ptp_step_threshold_ns: to_ns(config.ptp_step_threshold),
            ptp_max_rate_ppb: config.ptp_max_rate_ppb,
            ptp_kp_milli: config.ptp_kp_milli,
            ptp_ki_milli: config.ptp_ki_milli,
            has_failsafe_host_timeout: config.failsafe_host_timeout.is_some(),
            failsafe_host_timeout_ns: config.failsafe_host_timeout.map_or(0, to_ns),
            has_failsafe_ptp_unlock_timeout: config.failsafe_ptp_unlock_timeout.is_some(),
            failsafe_ptp_unlock_timeout_ns: config.failsafe_ptp_unlock_timeout.map_or(0, to_ns),
            has_watchdog_timeout: config.watchdog_timeout.is_some(),
            watchdog_timeout_ns: config.watchdog_timeout.map_or(0, to_ns),
        }
    }
}

impl From<TixelFirmwareConfig> for FirmwareConfig {
    fn from(config: TixelFirmwareConfig) -> Self {
        let optional = |has: bool, ns: u64| has.then(|| Duration::from_nanos(ns));
        Self {
            ptp_sync_interval: Duration::from_nanos(config.ptp_sync_interval_ns),
            ptp_step_threshold: Duration::from_nanos(config.ptp_step_threshold_ns),
            ptp_max_rate_ppb: config.ptp_max_rate_ppb,
            ptp_kp_milli: config.ptp_kp_milli,
            ptp_ki_milli: config.ptp_ki_milli,
            failsafe_host_timeout: optional(
                config.has_failsafe_host_timeout,
                config.failsafe_host_timeout_ns,
            ),
            failsafe_ptp_unlock_timeout: optional(
                config.has_failsafe_ptp_unlock_timeout,
                config.failsafe_ptp_unlock_timeout_ns,
            ),
            watchdog_timeout: optional(config.has_watchdog_timeout, config.watchdog_timeout_ns),
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_firmware_config_default(out: *mut TixelFirmwareConfig) -> i32 {
    unsafe { write_out(out, FirmwareConfig::default().into()) }
}

pub(crate) fn error_code(e: &Error) -> i32 {
    match e {
        Error::DeviceError { .. } | Error::UartError { .. } | Error::InvalidResponse => {
            TIXEL_ERR_DEVICE
        }
        Error::Network(_) => TIXEL_ERR_NETWORK,
        Error::Timeout => TIXEL_ERR_TIMEOUT,
        Error::InvalidPayload(_) | Error::InvalidUnitIndex(_) => TIXEL_ERR_INVALID_ARGUMENT,
        _ => TIXEL_ERR,
    }
}

fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(new_runtime)
}

async fn cancelled(cancel: Option<watch::Receiver<bool>>) {
    if let Some(mut cancel) = cancel
        && cancel.wait_for(|&cancelled| cancelled).await.is_ok()
    {
        return;
    }
    std::future::pending::<()>().await;
}

unsafe fn spawn_completion<T: Send + 'static>(
    ctx: CompletionCtx,
    cancel: *const CancelToken,
    future: impl Future<Output = Result<T, Error>> + Send + 'static,
    into_value: impl FnOnce(T) -> *mut c_void + Send + 'static,
) {
    let cancel = unsafe { handle_ref(cancel) }.map(|token| token.0.subscribe());
    runtime().spawn(async move {
        let result = tokio::select! {
            result = future => result,
            () = cancelled(cancel) => return,
        };
        match result {
            Ok(value) => ctx.ok(into_value(value)),
            Err(e) => ctx.fail(error_code(&e), &e.to_string()),
        }
    });
}

unsafe fn client_ctx(
    client: *const ClientHandle,
    cb: CompletionCallback,
    user_data: *mut c_void,
) -> Option<(Client, CompletionCtx)> {
    let ctx = CompletionCtx::new(cb, user_data)?;
    let Some(client) = (unsafe { handle_ref(client) }) else {
        ctx.err("null client");
        return None;
    };
    Some((client.0.clone(), ctx))
}

unsafe fn send_ctx(
    client: *const ClientHandle,
    frames: *const Arc<Frames>,
    cb: CompletionCallback,
    user_data: *mut c_void,
) -> Option<(Client, Arc<Frames>, CompletionCtx)> {
    let ctx = CompletionCtx::new(cb, user_data)?;
    let (Some(client), Some(frames)) = (unsafe { handle_ref(client) }, unsafe {
        handle_ref::<Arc<Frames>>(frames)
    }) else {
        ctx.err("null argument");
        return None;
    };
    Some((client.0.clone(), Arc::clone(frames), ctx))
}

#[unsafe(no_mangle)]
pub extern "C" fn tixel_cancel_token_new() -> *mut CancelToken {
    into_handle(CancelToken(watch::Sender::new(false)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_cancel_token_cancel(token: *const CancelToken) {
    if let Some(token) = unsafe { handle_ref(token) } {
        token.0.send_replace(true);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_cancel_token_free(token: *mut CancelToken) {
    unsafe { drop_handle(token) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_client_open(
    geometry: *const Geometry,
    iface_kind: u8,
    iface: *const c_char,
    option: udp::TixelTransportOption,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some(ctx) = CompletionCtx::new(cb, user_data) else {
        return;
    };
    let Some(geometry) = (unsafe { handle_ref::<Geometry>(geometry) }) else {
        ctx.invalid_argument("null argument");
        return;
    };
    let option = match unsafe { udp::to_transport_option(iface_kind, iface, option) } {
        Ok(option) => option,
        Err(message) => {
            ctx.invalid_argument(&message);
            return;
        }
    };
    let geometry = geometry.clone();
    unsafe {
        spawn_completion(
            ctx,
            cancel,
            async move { Client::open(&geometry, &option).await },
            |client| into_handle(ClientHandle(client)).cast(),
        );
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_client_num_devices(client: *const ClientHandle) -> usize {
    unsafe { handle_ref(client) }.map_or(0, |client| client.0.num_devices())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_client_send(
    client: *const ClientHandle,
    frames: *const Arc<Frames>,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some((client, frames, ctx)) = (unsafe { send_ctx(client, frames, cb, user_data) }) else {
        return;
    };
    let future = async move { client.send(&frames).await };
    unsafe { spawn_completion(ctx, cancel, future, |()| std::ptr::null_mut()) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_client_send_streaming(
    client: *const ClientHandle,
    frames: *const Arc<Frames>,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some((client, frames, ctx)) = (unsafe { send_ctx(client, frames, cb, user_data) }) else {
        return;
    };
    let future = async move { client.send_streaming(&frames).await };
    unsafe { spawn_completion(ctx, cancel, future, |()| std::ptr::null_mut()) };
}

macro_rules! client_unit_call {
    ($name:ident, $method:ident) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(
            client: *const ClientHandle,
            cancel: *const CancelToken,
            cb: CompletionCallback,
            user_data: *mut c_void,
        ) {
            let Some((client, ctx)) = (unsafe { client_ctx(client, cb, user_data) }) else {
                return;
            };
            unsafe {
                spawn_completion(
                    ctx,
                    cancel,
                    async move { client.controller().$method().await },
                    |()| std::ptr::null_mut(),
                );
            }
        }
    };
}

client_unit_call!(tixel_client_init_arrays, init_arrays);
client_unit_call!(tixel_client_reset_arrays, reset_arrays);
client_unit_call!(tixel_client_store_phase_correction, store_phase_correction);
client_unit_call!(
    tixel_client_restore_phase_correction,
    restore_phase_correction
);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_client_set_config(
    client: *const ClientHandle,
    config: TixelFirmwareConfig,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some((client, ctx)) = (unsafe { client_ctx(client, cb, user_data) }) else {
        return;
    };
    unsafe {
        spawn_completion(
            ctx,
            cancel,
            async move { client.controller().set_config(config.into()).await },
            |()| std::ptr::null_mut(),
        );
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_client_read_config(
    client: *const ClientHandle,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some((client, ctx)) = (unsafe { client_ctx(client, cb, user_data) }) else {
        return;
    };
    unsafe {
        spawn_completion(
            ctx,
            cancel,
            async move { client.controller().read_config().await },
            |configs| {
                into_handle(FirmwareConfigArray(
                    configs.into_iter().map(Into::into).collect(),
                ))
                .cast()
            },
        );
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_firmware_config_array_len(
    array: *const FirmwareConfigArray,
) -> usize {
    unsafe { handle_ref(array) }.map_or(0, |a| a.0.len())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_firmware_config_array_get(
    array: *const FirmwareConfigArray,
    index: usize,
    out: *mut TixelFirmwareConfig,
) -> i32 {
    let Some(config) = (unsafe { handle_ref(array) }).and_then(|a| a.0.get(index)) else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    unsafe { write_out(out, *config) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_firmware_config_array_free(array: *mut FirmwareConfigArray) {
    unsafe { drop_handle(array) }
}

fn to_version(version: FirmwareVersion) -> TixelFirmwareVersion {
    TixelFirmwareVersion {
        major: version.major,
        minor: version.minor,
        patch: version.patch,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_client_read_firmware_version(
    client: *const ClientHandle,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some((client, ctx)) = (unsafe { client_ctx(client, cb, user_data) }) else {
        return;
    };
    unsafe {
        spawn_completion(
            ctx,
            cancel,
            async move { client.controller().read_firmware_version().await },
            |versions| {
                into_handle(FirmwareVersionArray(
                    versions.into_iter().map(|v| vec![to_version(v)]).collect(),
                ))
                .cast()
            },
        );
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_client_read_array_firmware_version(
    client: *const ClientHandle,
    cancel: *const CancelToken,
    cb: CompletionCallback,
    user_data: *mut c_void,
) {
    let Some((client, ctx)) = (unsafe { client_ctx(client, cb, user_data) }) else {
        return;
    };
    unsafe {
        spawn_completion(
            ctx,
            cancel,
            async move { client.controller().read_array_firmware_version().await },
            |versions| {
                into_handle(FirmwareVersionArray(
                    versions
                        .into_iter()
                        .map(|unit| unit.into_iter().map(to_version).collect())
                        .collect(),
                ))
                .cast()
            },
        );
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_firmware_version_array_num_units(
    array: *const FirmwareVersionArray,
) -> usize {
    unsafe { handle_ref(array) }.map_or(0, |a| a.0.len())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_firmware_version_array_len(
    array: *const FirmwareVersionArray,
    unit: usize,
) -> usize {
    unsafe { handle_ref(array) }
        .and_then(|a| a.0.get(unit))
        .map_or(0, Vec::len)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_firmware_version_array_get(
    array: *const FirmwareVersionArray,
    unit: usize,
    index: usize,
    out: *mut TixelFirmwareVersion,
) -> i32 {
    let Some(version) = (unsafe { handle_ref(array) })
        .and_then(|a| a.0.get(unit))
        .and_then(|unit| unit.get(index))
    else {
        return TIXEL_ERR_INVALID_ARGUMENT;
    };
    unsafe { write_out(out, *version) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_firmware_version_array_free(array: *mut FirmwareVersionArray) {
    unsafe { drop_handle(array) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tixel_client_free(client: *mut ClientHandle) {
    unsafe { drop_handle(client) }
}

tixel_ffi_abi::export_abi_version!();

#[cfg(test)]
mod tests;
