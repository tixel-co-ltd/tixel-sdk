import asyncio
from collections.abc import Callable, Iterator, Sequence
from types import TracebackType
from typing import Any, ClassVar, TypeAlias, final

import numpy as np
import numpy.typing as npt
from tixel_core import (
    Device,
    Duration,
    Emission,
    Geometry,
    Intensity,
    Phase,
    SamplingConfig,
    Velocity,
)
from tixel_modulation import ModulationBuffer
from tixel_pattern import EmissionBuffer, PhaseBuffer

_Vec3: TypeAlias = Sequence[float] | npt.NDArray[np.floating[Any]]
_Emissions: TypeAlias = EmissionBuffer | Sequence[Sequence[Emission]] | npt.NDArray[np.uint8]
_SingleCommand: TypeAlias = (
    ActivateModulationBank
    | ActivatePatternBank
    | Clear
    | ConfigFociPattern
    | ConfigModulation
    | ConfigPattern
    | ConfigureFociGeometry
    | FociStm
    | Modulation
    | Pattern
    | PatternStm
    | ReleaseFailsafe
    | SetOutputMask
    | SetPhaseCorrection
    | SetPulseWidthTable
    | SetSilencer
    | WriteFociBuffer
    | WriteModulationBuffer
    | WritePatternComponent
    | WritePatternFused
    | WritePatternPacked
)
_Command: TypeAlias = _SingleCommand | Each | list[_Command]

DEFAULT_MAX_INFLIGHT: int
ULTRASOUND_PERIOD: Duration
ULTRASOUND_FREQ_HZ: int
MOD_BUFFER_SAMPLES: int
BUFFER_SIZE_MIN: int
EMISSION_MAX_INDICES: int
NUM_FOCI_MAX: int
PWE_TABLE_SIZE: int
PULSE_WIDTH_PERIOD: int
PORT: int

@final
class FirmwareVersion:
    def __new__(cls, major: int, minor: int, patch: int) -> FirmwareVersion: ...
    @property
    def major(self) -> int: ...
    @property
    def minor(self) -> int: ...
    @property
    def patch(self) -> int: ...
    def __eq__(self, other: object) -> bool: ...
    def __lt__(self, other: FirmwareVersion) -> bool: ...
    def __le__(self, other: FirmwareVersion) -> bool: ...
    def __gt__(self, other: FirmwareVersion) -> bool: ...
    def __ge__(self, other: FirmwareVersion) -> bool: ...
    def __hash__(self) -> int: ...

@final
class GatewayConfig:
    def __new__(
        cls,
        *,
        ptp_sync_interval: Duration = ...,
        ptp_step_threshold: Duration = ...,
        ptp_max_rate_ppb: int = ...,
        ptp_kp_milli: int = ...,
        ptp_ki_milli: int = ...,
        failsafe_host_timeout: Duration | None = ...,
        failsafe_ptp_unlock_timeout: Duration | None = ...,
        watchdog_timeout: Duration | None = ...,
    ) -> GatewayConfig: ...
    @property
    def ptp_sync_interval(self) -> Duration: ...
    @property
    def ptp_step_threshold(self) -> Duration: ...
    @property
    def ptp_max_rate_ppb(self) -> int: ...
    @property
    def ptp_kp_milli(self) -> int: ...
    @property
    def ptp_ki_milli(self) -> int: ...
    @property
    def failsafe_host_timeout(self) -> Duration | None: ...
    @property
    def failsafe_ptp_unlock_timeout(self) -> Duration | None: ...
    @property
    def watchdog_timeout(self) -> Duration | None: ...
    def __eq__(self, other: object) -> bool: ...

@final
class Interface:
    Auto: ClassVar[Interface]
    @staticmethod
    def Name(name: str) -> Interface: ...
    @staticmethod
    def Loopback(port: int = ...) -> Interface: ...
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

@final
class LogWriter:
    Stdout: ClassVar[LogWriter]
    Stderr: ClassVar[LogWriter]
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

@final
class TracingGuard:
    def close(self) -> None: ...
    def __enter__(self) -> TracingGuard: ...
    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        traceback: TracebackType | None,
    ) -> None: ...

def init_tracing(default_filter: str = ..., writer: LogWriter = ...) -> TracingGuard: ...

@final
class TransportOption:
    def __new__(
        cls,
        iface: Interface | str = ...,
        timeout: Duration = ...,
        open_timeout: Duration = ...,
        realign_timeout: Duration = ...,
        realign_attempts: int = ...,
        max_inflight: int = ...,
        init_arrays_on_open: bool = ...,
    ) -> TransportOption: ...
    @property
    def iface(self) -> Interface: ...
    @property
    def timeout(self) -> Duration: ...
    @property
    def open_timeout(self) -> Duration: ...
    @property
    def realign_timeout(self) -> Duration: ...
    @property
    def realign_attempts(self) -> int: ...
    @property
    def max_inflight(self) -> int: ...
    @property
    def init_arrays_on_open(self) -> bool: ...
    def __eq__(self, other: object) -> bool: ...

@final
class Frame: ...

@final
class Frames:
    def __new__(cls) -> Frames: ...
    @staticmethod
    def encode(geometry: Geometry, command: _Command) -> Frames: ...
    def encode_into(self, geometry: Geometry, command: _Command) -> None: ...
    def is_empty(self) -> bool: ...
    def __len__(self) -> int: ...
    def __getitem__(self, index: int) -> Frame: ...
    def __iter__(self) -> Iterator[Frame]: ...

@final
class Client:
    @staticmethod
    def open(geometry: Geometry, option: TransportOption) -> asyncio.Future[Client]: ...
    def num_devices(self) -> int: ...
    def geometry(self) -> Geometry: ...
    def init_arrays(self) -> asyncio.Future[None]: ...
    def reset_arrays(self) -> asyncio.Future[None]: ...
    def realign(self) -> asyncio.Future[None]: ...
    def store_phase_correction(self) -> asyncio.Future[None]: ...
    def restore_phase_correction(self) -> asyncio.Future[None]: ...
    def set_config(self, config: GatewayConfig) -> asyncio.Future[None]: ...
    def read_config(self) -> asyncio.Future[list[GatewayConfig]]: ...
    def read_firmware_version(self) -> asyncio.Future[list[FirmwareVersion]]: ...
    def read_array_firmware_version(self) -> asyncio.Future[list[list[FirmwareVersion]]]: ...
    def send(self, command: _Command) -> asyncio.Future[None]: ...
    def send_streaming(self, command: _Command) -> asyncio.Future[None]: ...
    def __enter__(self) -> Client: ...
    def __exit__(
        self,
        _exc_type: type[BaseException] | None = None,
        _exc_value: BaseException | None = None,
        _traceback: TracebackType | None = None,
    ) -> None: ...

@final
class PatternBank:
    B0: ClassVar[PatternBank]
    B1: ClassVar[PatternBank]
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

@final
class ModulationBank:
    B0: ClassVar[ModulationBank]
    B1: ClassVar[ModulationBank]
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

@final
class TransitionMode:
    Immediate: ClassVar[TransitionMode]
    SyncIdx: ClassVar[TransitionMode]
    Ext: ClassVar[TransitionMode]
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

@final
class PatternEncoding:
    Full: ClassVar[PatternEncoding]
    Packed62: ClassVar[PatternEncoding]
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

@final
class EmissionComponent:
    Phase: ClassVar[EmissionComponent]
    Intensity: ClassVar[EmissionComponent]
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

@final
class LoopBehavior:
    Infinite: ClassVar[LoopBehavior]
    Once: ClassVar[LoopBehavior]
    @staticmethod
    def Finite(count: int) -> LoopBehavior: ...
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

@final
class PulseWidth:
    def __new__(cls, pulse_width: int) -> PulseWidth: ...
    @staticmethod
    def from_duty(duty: float) -> PulseWidth: ...
    def pulse_width(self) -> int: ...
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

@final
class ControlPoint:
    def __new__(cls, point: _Vec3, phase_offset: Phase | int) -> ControlPoint: ...
    @property
    def point(self) -> npt.NDArray[np.float32]: ...
    @property
    def phase_offset(self) -> Phase: ...
    def __eq__(self, other: object) -> bool: ...

@final
class ControlPoints:
    def __new__(
        cls,
        points: ControlPoint | Sequence[ControlPoint] | npt.NDArray[np.floating[Any] | np.integer[Any]],
        intensity: Intensity | int = ...,
    ) -> ControlPoints: ...
    @property
    def points(self) -> list[ControlPoint]: ...
    @property
    def intensity(self) -> Intensity: ...
    def __eq__(self, other: object) -> bool: ...

@final
class Each: ...

def each(assign: Callable[[Device], _Command | None]) -> Each: ...

@final
class Pattern:
    def __new__(
        cls,
        emissions: _Emissions,
        bank: PatternBank = ...,
        transition_mode: TransitionMode = ...,
        encoding: PatternEncoding = ...,
    ) -> Pattern: ...

@final
class Modulation:
    def __new__(
        cls,
        config: SamplingConfig,
        data: ModulationBuffer,
        bank: ModulationBank = ...,
        loop_behavior: LoopBehavior = ...,
        transition_mode: TransitionMode = ...,
    ) -> Modulation: ...

@final
class WritePatternComponent:
    def __new__(
        cls,
        component: EmissionComponent,
        bank: PatternBank,
        index: int,
        emissions: _Emissions,
    ) -> WritePatternComponent: ...

@final
class WritePatternPacked:
    def __new__(cls, bank: PatternBank, index: int, emissions: _Emissions) -> WritePatternPacked: ...

@final
class WritePatternFused:
    def __new__(
        cls,
        bank: PatternBank,
        transition_mode: TransitionMode,
        emissions: _Emissions,
    ) -> WritePatternFused: ...

@final
class ConfigPattern:
    def __new__(
        cls,
        bank: PatternBank,
        config: SamplingConfig,
        size: int,
        loop_behavior: LoopBehavior,
    ) -> ConfigPattern: ...

@final
class ConfigFociPattern:
    def __new__(cls, num_foci: int, coord_shift: int, sound_speed: Velocity) -> ConfigFociPattern: ...

@final
class ActivatePatternBank:
    def __new__(cls, bank: PatternBank, transition_mode: TransitionMode) -> ActivatePatternBank: ...

@final
class WriteModulationBuffer:
    def __new__(cls, bank: ModulationBank, offset: int, data: ModulationBuffer) -> WriteModulationBuffer: ...

@final
class ConfigModulation:
    def __new__(
        cls,
        bank: ModulationBank,
        config: SamplingConfig,
        size: int,
        loop_behavior: LoopBehavior,
    ) -> ConfigModulation: ...

@final
class ActivateModulationBank:
    def __new__(cls, bank: ModulationBank, transition_mode: TransitionMode) -> ActivateModulationBank: ...

@final
class FociStmOption:
    def __new__(
        cls,
        bank: PatternBank = ...,
        sound_speed: Velocity = ...,
        loop_behavior: LoopBehavior = ...,
        transition_mode: TransitionMode = ...,
    ) -> FociStmOption: ...
    @property
    def bank(self) -> PatternBank: ...
    @property
    def sound_speed(self) -> Velocity: ...
    @property
    def loop_behavior(self) -> LoopBehavior: ...
    @property
    def transition_mode(self) -> TransitionMode: ...
    def __eq__(self, other: object) -> bool: ...

@final
class PatternStmOption:
    def __new__(
        cls,
        bank: PatternBank = ...,
        loop_behavior: LoopBehavior = ...,
        transition_mode: TransitionMode = ...,
        encoding: PatternEncoding = ...,
    ) -> PatternStmOption: ...
    @property
    def bank(self) -> PatternBank: ...
    @property
    def encoding(self) -> PatternEncoding: ...
    @property
    def loop_behavior(self) -> LoopBehavior: ...
    @property
    def transition_mode(self) -> TransitionMode: ...
    def __eq__(self, other: object) -> bool: ...

@final
class FociStm:
    def __new__(
        cls,
        config: SamplingConfig,
        points: Sequence[ControlPoints],
        option: FociStmOption,
    ) -> FociStm: ...

@final
class WriteFociBuffer:
    def __new__(cls, bank: PatternBank, start_index: int, points: Sequence[ControlPoints]) -> WriteFociBuffer: ...

@final
class PatternStm:
    def __new__(
        cls,
        config: SamplingConfig,
        samples: Sequence[_Emissions],
        option: PatternStmOption,
    ) -> PatternStm: ...

@final
class Clear:
    def __new__(cls) -> Clear: ...

@final
class ReleaseFailsafe:
    def __new__(cls) -> ReleaseFailsafe: ...

@final
class ConfigureFociGeometry:
    def __new__(cls) -> ConfigureFociGeometry: ...

@final
class FixedCompletionTime:
    def __new__(
        cls,
        intensity: Duration = ...,
        phase: Duration = ...,
        strict_mode: bool = ...,
    ) -> FixedCompletionTime: ...
    @property
    def intensity(self) -> Duration: ...
    @property
    def phase(self) -> Duration: ...
    @property
    def strict_mode(self) -> bool: ...
    def __eq__(self, other: object) -> bool: ...

@final
class FixedUpdateRate:
    def __new__(cls, intensity: int, phase: int) -> FixedUpdateRate: ...
    @property
    def intensity(self) -> int: ...
    @property
    def phase(self) -> int: ...
    def __eq__(self, other: object) -> bool: ...

@final
class SetSilencer:
    def __new__(cls, config: FixedCompletionTime | FixedUpdateRate = ...) -> SetSilencer: ...
    @staticmethod
    def disable() -> SetSilencer: ...

@final
class SetOutputMask:
    def __new__(cls, masks: Sequence[Sequence[int]]) -> SetOutputMask: ...

@final
class SetPhaseCorrection:
    def __new__(cls, phases: PhaseBuffer) -> SetPhaseCorrection: ...

@final
class SetPulseWidthTable:
    def __new__(cls, table: Sequence[PulseWidth] = ...) -> SetPulseWidthTable: ...
    @staticmethod
    def empty_table() -> list[PulseWidth]: ...
