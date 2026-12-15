use std::ffi::c_char;
use std::sync::Arc;

use tixel_ffi_abi::{
    TIXEL_ERR, TIXEL_OK, drop_handle, handle_mut, handle_ref, into_handle, invalid_argument,
    slice_ref, take_handle, write_cstr,
};
use tixel_rs::commands::{
    ActivateModulationBank, ActivatePatternBank, BoxedCommand, Clear, Command, ConfigFociPattern,
    ConfigModulation, ConfigPattern, ConfigureFociGeometry, Expansion, FociStm, FociStmOption,
    Modulation, Pattern, PatternEncoding, PatternStm, PatternStmOption, ReleaseFailsafe,
    SetOutputMask, SetPhaseCorrection, SetPulseWidthTable, SetSilencer, WriteFociBuffer,
    WriteModulationBuffer, WritePatternFused, WritePatternIntensity, WritePatternPacked,
    WritePatternPhase, each,
};
use tixel_rs::value::{
    ControlPoints, Intensity, LoopBehavior, ModulationBank, PatternBank, Phase, SamplingConfig,
    TransitionMode,
};
use tixel_rs::{Frames, Geometry, Velocity};

use crate::error_code;

pub(crate) enum OwnedCommand {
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

#[derive(Clone, Copy)]
struct SynchronizeFrame;

impl Command for SynchronizeFrame {
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), tixel_rs::Error> {
        expansion.push_synchronize();
        Ok(())
    }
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
            OwnedCommand::Synchronize => SynchronizeFrame.boxed(),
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

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_command_each(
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
    into_handle(OwnedCommand::Each {
        commands: unique
            .into_iter()
            .filter_map(|p| unsafe { take_handle(p) })
            .collect(),
        assignment,
    })
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_command_sequence(
    ops: *const *mut OwnedCommand,
    len: usize,
) -> *mut OwnedCommand {
    let Some(ops) = (unsafe { slice_ref(ops, len) }) else {
        return std::ptr::null_mut();
    };
    if ops.iter().any(|p| p.is_null())
        || !ops.iter().enumerate().all(|(i, p)| !ops[..i].contains(p))
    {
        return std::ptr::null_mut();
    }
    into_handle(OwnedCommand::Sequence(
        ops.iter()
            .filter_map(|&p| unsafe { take_handle(p) })
            .collect(),
    ))
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_op_free(op: *mut OwnedCommand) {
    unsafe { drop_handle(op) }
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn tixel_frames_new() -> *mut Arc<Frames> {
    into_handle(Arc::new(Frames::default()))
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_frames_encode_into(
    frames: *mut Arc<Frames>,
    geometry: *const Geometry,
    command: *mut OwnedCommand,
    out_err: *mut c_char,
    out_err_len: usize,
) -> i32 {
    let Some(frames) = (unsafe { handle_mut(frames) }) else {
        return unsafe { invalid_argument(out_err, out_err_len, "null frames") };
    };
    if Arc::get_mut(frames).is_none() {
        *frames = Arc::new(Frames::default());
    }
    let Some(frames) = Arc::get_mut(frames) else {
        unsafe { write_cstr(out_err, out_err_len, "the frames are shared") };
        return TIXEL_ERR;
    };
    let Some(geometry) = (unsafe { handle_ref(geometry) }) else {
        return unsafe { invalid_argument(out_err, out_err_len, "null geometry") };
    };
    let Some(pending) = (unsafe { handle_ref(command.cast_const()) }) else {
        return unsafe { invalid_argument(out_err, out_err_len, "null command") };
    };
    if let Err(message) = pending.check_each(geometry.num_devices()) {
        return unsafe { invalid_argument(out_err, out_err_len, &message) };
    }
    if let Err(e) = frames.encode_into(geometry, pending.boxed()) {
        unsafe { write_cstr(out_err, out_err_len, &e.to_string()) };
        return error_code(&e);
    }
    unsafe { drop_handle(command) };
    TIXEL_OK
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_frames_num_frames(frames: *const Arc<Frames>) -> usize {
    unsafe { handle_ref::<Arc<Frames>>(frames) }.map_or(0, |frames| frames.len())
}

#[unsafe(no_mangle)]
pub(crate) unsafe extern "C" fn tixel_frames_free(frames: *mut Arc<Frames>) {
    unsafe { drop_handle(frames) }
}
