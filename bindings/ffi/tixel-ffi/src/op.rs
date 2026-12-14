use std::ffi::c_char;
use std::num::NonZeroU16;
use std::time::Duration;

use tixel_ffi_abi::{
    IntensityBuffer, ModulationBuffer, PhaseBuffer, finish, first_error, handle_ref, into_handle,
    invalid_argument, slice_ref, to_ns, to_sampling_config, write_out,
};
use tixel_rs::commands::{
    FixedCompletionTime, FixedUpdateRate, FociStmOption, PWE_TABLE_SIZE, PatternEncoding,
    PatternStmOption, SetOutputMask, SetPhaseCorrection, SetPulseWidthTable, SetSilencer,
};
use tixel_rs::params::NUM_FOCI_MAX;
use tixel_rs::value::{
    ControlPoint, ControlPoints, Intensity, LoopBehavior, ModulationBank, PatternBank, Phase,
    PulseWidth, TransitionMode,
};
use tixel_rs::{Point3, Velocity};

use crate::command::OwnedCommand;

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
pub(crate) struct TixelStmControlPoint {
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

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_op_pattern(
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
    into_handle(OwnedCommand::Pattern {
        phases,
        intensities,
        bank,
        transition_mode,
        encoding,
    })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_op_modulation(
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
    into_handle(OwnedCommand::Modulation {
        config,
        data: modulation_buffer.0.clone(),
        bank,
        loop_behavior: LoopBehavior::from_wire(loop_rep),
        transition_mode,
    })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_op_write_pattern_phase(
    bank: u8,
    index: u16,
    phases: *const PhaseBuffer,
) -> *mut OwnedCommand {
    let (Some(bank), Some(phases)) = (to_pattern_bank(bank), unsafe { clone_buffer(phases) })
    else {
        return std::ptr::null_mut();
    };
    into_handle(OwnedCommand::WritePatternPhase {
        bank,
        index,
        phases,
    })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_op_write_pattern_intensity(
    bank: u8,
    index: u16,
    intensities: *const IntensityBuffer,
) -> *mut OwnedCommand {
    let (Some(bank), Some(intensities)) =
        (to_pattern_bank(bank), unsafe { clone_buffer(intensities) })
    else {
        return std::ptr::null_mut();
    };
    into_handle(OwnedCommand::WritePatternIntensity {
        bank,
        index,
        intensities,
    })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_op_write_pattern_packed(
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
    into_handle(OwnedCommand::WritePatternPacked {
        bank,
        index,
        phases,
        intensities,
    })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_op_write_pattern_fused(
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
    into_handle(OwnedCommand::WritePatternFused {
        bank,
        transition_mode,
        phases,
        intensities,
    })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_op_write_foci_buffer(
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
    into_handle(OwnedCommand::WriteFociBuffer {
        bank,
        start_index: start_index as usize,
        points,
    })
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_config_pattern(
    bank: u8,
    sampling_divide: u16,
    size: u32,
    loop_rep: u16,
) -> *mut OwnedCommand {
    let (Some(config), Some(bank)) = (to_sampling_config(sampling_divide), to_pattern_bank(bank))
    else {
        return std::ptr::null_mut();
    };
    into_handle(OwnedCommand::ConfigPattern {
        bank,
        config,
        size,
        loop_behavior: LoopBehavior::from_wire(loop_rep),
    })
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_config_foci_pattern(
    num_foci: u8,
    coord_shift: u8,
    sound_speed_m_s: f32,
) -> *mut OwnedCommand {
    into_handle(OwnedCommand::ConfigFociPattern {
        num_foci,
        coord_shift,
        sound_speed: Velocity::from_m_s(sound_speed_m_s),
    })
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_activate_pattern_bank(
    bank: u8,
    transition_mode: u8,
) -> *mut OwnedCommand {
    let (Some(bank), Some(transition_mode)) = (
        to_pattern_bank(bank),
        TransitionMode::from_wire(transition_mode),
    ) else {
        return std::ptr::null_mut();
    };
    into_handle(OwnedCommand::ActivatePatternBank {
        bank,
        transition_mode,
    })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_op_write_modulation_buffer(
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
    into_handle(OwnedCommand::WriteModulationBuffer {
        bank,
        offset,
        data: modulation_buffer.0.clone(),
    })
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_config_modulation(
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
    into_handle(OwnedCommand::ConfigModulation {
        bank,
        config,
        size,
        loop_behavior: LoopBehavior::from_wire(loop_rep),
    })
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_activate_modulation_bank(
    bank: u8,
    transition_mode: u8,
) -> *mut OwnedCommand {
    let (Some(bank), Some(transition_mode)) = (
        to_modulation_bank(bank),
        TransitionMode::from_wire(transition_mode),
    ) else {
        return std::ptr::null_mut();
    };
    into_handle(OwnedCommand::ActivateModulationBank {
        bank,
        transition_mode,
    })
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_clear() -> *mut OwnedCommand {
    into_handle(OwnedCommand::Clear)
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_release_failsafe() -> *mut OwnedCommand {
    into_handle(OwnedCommand::ReleaseFailsafe)
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_synchronize() -> *mut OwnedCommand {
    into_handle(OwnedCommand::Synchronize)
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_configure_foci_geometry() -> *mut OwnedCommand {
    into_handle(OwnedCommand::ConfigureFociGeometry)
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_silencer_default_completion_time(
    out_intensity_ns: *mut u64,
    out_phase_ns: *mut u64,
    out_strict_mode: *mut bool,
) -> i32 {
    let default = FixedCompletionTime::default();
    first_error(&[
        unsafe { write_out(out_intensity_ns, to_ns(default.intensity)) },
        unsafe { write_out(out_phase_ns, to_ns(default.phase)) },
        unsafe { write_out(out_strict_mode, default.strict_mode) },
    ])
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_set_silencer_completion_time(
    intensity_ns: u64,
    phase_ns: u64,
    strict: bool,
) -> *mut OwnedCommand {
    into_handle(OwnedCommand::SetSilencer(SetSilencer::new(
        FixedCompletionTime {
            intensity: Duration::from_nanos(intensity_ns),
            phase: Duration::from_nanos(phase_ns),
            strict_mode: strict,
        },
    )))
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_set_silencer_update_rate(
    intensity: u16,
    phase: u16,
) -> *mut OwnedCommand {
    let (Some(intensity), Some(phase)) = (NonZeroU16::new(intensity), NonZeroU16::new(phase))
    else {
        return std::ptr::null_mut();
    };
    into_handle(OwnedCommand::SetSilencer(SetSilencer::new(
        FixedUpdateRate { intensity, phase },
    )))
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_set_silencer_disable() -> *mut OwnedCommand {
    into_handle(OwnedCommand::SetSilencer(SetSilencer::disable()))
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_op_set_output_mask(
    masks: *const u8,
    lens: *const usize,
    num_devices: usize,
) -> *mut OwnedCommand {
    unsafe fn per_device(
        values: *const u8,
        lens: *const usize,
        num_devices: usize,
    ) -> Option<Vec<Vec<bool>>> {
        let lens = unsafe { slice_ref(lens, num_devices) }?;
        let mut rest = unsafe {
            slice_ref(
                values,
                lens.iter()
                    .try_fold(0usize, |acc, &len| acc.checked_add(len))?,
            )
        }?;
        Some(
            lens.iter()
                .map(|&len| {
                    let (device, tail) = rest.split_at(len);
                    rest = tail;
                    device.iter().map(|&on| on != 0).collect()
                })
                .collect(),
        )
    }

    match unsafe { per_device(masks, lens, num_devices) } {
        Some(masks) => into_handle(OwnedCommand::SetOutputMask(SetOutputMask { masks })),
        None => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_op_set_phase_correction(
    phases: *const PhaseBuffer,
) -> *mut OwnedCommand {
    match unsafe { handle_ref(phases) } {
        Some(phases) => into_handle(OwnedCommand::SetPhaseCorrection(SetPhaseCorrection {
            phases: phases.0.clone(),
        })),
        None => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_op_set_pulse_width_table(
    table: *const u8,
) -> *mut OwnedCommand {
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
    into_handle(OwnedCommand::SetPulseWidthTable(command))
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_pulse_width_new(
    raw: u8,
    out_err: *mut c_char,
    out_err_len: usize,
) -> i32 {
    unsafe { finish(PulseWidth::new(raw).map(|_| ()), out_err, out_err_len) }
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_pulse_width_from_duty(
    duty: f32,
    out: *mut u8,
    out_err: *mut c_char,
    out_err_len: usize,
) -> i32 {
    match PulseWidth::from_duty(duty) {
        Ok(value) => unsafe { write_out(out, value.pulse_width()) },
        Err(e) => unsafe { invalid_argument(out_err, out_err_len, &e.to_string()) },
    }
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_op_set_pulse_width_table_default() -> *mut OwnedCommand {
    into_handle(OwnedCommand::SetPulseWidthTable(Box::default()))
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_foci_stm_option_default_sound_speed() -> f32 {
    FociStmOption::default().sound_speed.m_s()
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "C" fn tixel_op_foci_stm(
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
    into_handle(OwnedCommand::FociStm {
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
pub(crate) unsafe extern "C" fn tixel_op_pattern_stm(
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
    into_handle(OwnedCommand::PatternStm {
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
