import asyncio
from collections.abc import Callable, Iterator, Sequence
from types import TracebackType
from typing import Any, ClassVar, Generic, TypeAlias, TypeVar, final, overload

import numpy as np
import numpy.typing as npt
from tixel_core import (
    Device,
    Duration,
    Geometry,
    Intensity,
    Phase,
    SamplingConfig,
    TixelError,
    Velocity,
)
from tixel_modulation import ModulationBuffer
from tixel_pattern import IntensityBuffer, PhaseBuffer

_Vec3: TypeAlias = Sequence[float] | npt.NDArray[np.floating[Any]]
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
    | WritePatternFused
    | WritePatternIntensity
    | WritePatternPacked
    | WritePatternPhase
)
_Command: TypeAlias = _SingleCommand | Each | list[_Command]
_DeviceRequest: TypeAlias = SetConfig | RestorePhaseCorrection
_AllRequest: TypeAlias = _DeviceRequest | Synchronize | StorePhaseCorrection | EnableSync
_T = TypeVar("_T")

class _Request(Generic[_T]): ...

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
class FirmwareConfig:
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
    ) -> FirmwareConfig: ...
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
        send_buffer_bytes: int | None = ...,
        init_on_open: bool = ...,
    ) -> TransportOption: ...
    @property
    def iface(self) -> Interface: ...
    @property
    def send_buffer_bytes(self) -> int | None: ...
    @property
    def init_on_open(self) -> bool: ...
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
    def device(self, device: int) -> DeviceClient: ...
    @overload
    def send(self, request: _Request[_T]) -> asyncio.Future[list[_T]]: ...
    @overload
    def send(self, request: _Command | _AllRequest) -> asyncio.Future[None]: ...
    @overload
    def submit(self, request: _Request[_T]) -> asyncio.Future[asyncio.Future[list[_T]]]: ...
    @overload
    def submit(self, request: _Command | _AllRequest) -> asyncio.Future[asyncio.Future[None]]: ...
    def __enter__(self) -> Client: ...
    def __exit__(
        self,
        _exc_type: type[BaseException] | None = None,
        _exc_value: BaseException | None = None,
        _traceback: TracebackType | None = None,
    ) -> None: ...

@final
class DeviceClient:
    @overload
    def send(self, request: _Request[_T]) -> asyncio.Future[_T]: ...
    @overload
    def send(self, request: _Command | _DeviceRequest) -> asyncio.Future[None]: ...
    @overload
    def submit(self, request: _Request[_T]) -> asyncio.Future[asyncio.Future[_T]]: ...
    @overload
    def submit(self, request: _Command | _DeviceRequest) -> asyncio.Future[asyncio.Future[None]]: ...

@final
class SyncState:
    FreeRun: ClassVar[SyncState]
    Locked: ClassVar[SyncState]
    Holdover: ClassVar[SyncState]
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

@final
class SyncStatus:
    @property
    def state(self) -> SyncState: ...
    @property
    def stopped_by_sync_loss(self) -> bool: ...
    def __eq__(self, other: object) -> bool: ...

@final
class DeviceInfo:
    @property
    def serial_number(self) -> str: ...
    @property
    def bootloader_version(self) -> FirmwareVersion | None: ...
    def __eq__(self, other: object) -> bool: ...

@final
class ReadFirmwareVersion(_Request[FirmwareVersion]):
    def __new__(cls) -> ReadFirmwareVersion: ...

@final
class ReadDeviceInfo(_Request[DeviceInfo]):
    def __new__(cls) -> ReadDeviceInfo: ...

@final
class Heartbeat(_Request[TixelError | None]):
    def __new__(cls) -> Heartbeat: ...

@final
class ReadSyncStatus(_Request[SyncStatus]):
    def __new__(cls) -> ReadSyncStatus: ...

@final
class ReadConfig(_Request[FirmwareConfig]):
    def __new__(cls) -> ReadConfig: ...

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
        phases: PhaseBuffer,
        intensities: IntensityBuffer,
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
class WritePatternPhase:
    def __new__(cls, bank: PatternBank, index: int, phases: PhaseBuffer) -> WritePatternPhase: ...

@final
class WritePatternIntensity:
    def __new__(cls, bank: PatternBank, index: int, intensities: IntensityBuffer) -> WritePatternIntensity: ...

@final
class WritePatternPacked:
    def __new__(
        cls,
        bank: PatternBank,
        index: int,
        phases: PhaseBuffer,
        intensities: IntensityBuffer,
    ) -> WritePatternPacked: ...

@final
class WritePatternFused:
    def __new__(
        cls,
        bank: PatternBank,
        transition_mode: TransitionMode,
        phases: PhaseBuffer,
        intensities: IntensityBuffer,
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
        phases: Sequence[PhaseBuffer],
        intensities: Sequence[IntensityBuffer],
        option: PatternStmOption,
    ) -> PatternStm: ...

@final
class Clear:
    def __new__(cls) -> Clear: ...

@final
class ReleaseFailsafe:
    def __new__(cls) -> ReleaseFailsafe: ...

@final
class Synchronize:
    def __new__(cls) -> Synchronize: ...

@final
class ConfigureFociGeometry:
    def __new__(cls) -> ConfigureFociGeometry: ...

@final
class RestorePhaseCorrection:
    def __new__(cls) -> RestorePhaseCorrection: ...

@final
class StorePhaseCorrection:
    def __new__(cls) -> StorePhaseCorrection: ...

@final
class SetConfig:
    def __new__(cls, config: FirmwareConfig) -> SetConfig: ...

@final
class EnableSync:
    def __new__(cls, enabled: bool) -> EnableSync: ...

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
    def __new__(cls, masks: Sequence[Sequence[bool]]) -> SetOutputMask: ...

@final
class SetPhaseCorrection:
    def __new__(cls, phases: PhaseBuffer) -> SetPhaseCorrection: ...

@final
class SetPulseWidthTable:
    def __new__(cls, table: Sequence[PulseWidth] = ...) -> SetPulseWidthTable: ...
    @staticmethod
    def empty_table() -> list[PulseWidth]: ...
