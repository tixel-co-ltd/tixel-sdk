import datetime
import subprocess
import sys
from collections.abc import Callable
from typing import Any

import numpy as np
import numpy.typing as npt
import pytest

import tixel
import tixel_modulation as modulation
import tixel_pattern as pattern
import tixel_pattern_holo as holo
from tixel.commands import FixedCompletionTime, FixedUpdateRate, SetSilencer
from tixel.geometry import Tixel, EulerAngles, Geometry, offset, point
from tixel.units import Hz, deg, m, mm, s
from tixel.value import ControlPoint, Emission, Phase
from tixel_pattern_holo import Pa


def loose(value: object) -> Any:
    return value


class NanosLookalike:
    def as_nanos(self) -> int:
        return 1_000_000


def two_devices() -> Geometry:
    return Geometry(
        [
            Tixel([0.0, 0.0, 0.0]),
            Tixel([Tixel.DEVICE_WIDTH, 0.0, 0.0], EulerAngles.ZYZ(0 * deg, 30 * deg, 0 * deg)),
        ]
    )


def test_fixed_update_rate_has_no_defaults() -> None:
    with pytest.raises(TypeError):
        loose(FixedUpdateRate)()
    with pytest.raises(TypeError):
        loose(FixedUpdateRate)(intensity=256)
    with pytest.raises(TypeError):
        loose(FixedUpdateRate)(phase=256)
    SetSilencer(FixedUpdateRate(256, 256))
    SetSilencer(FixedUpdateRate(intensity=1, phase=2))
    SetSilencer(FixedCompletionTime())


def test_a_masked_transducer_mask_is_validated_on_use_not_on_construction() -> None:
    geometry = two_devices()
    short_row = pattern.TransducerMask.Masked([[True] * 3, [True] * Tixel.NUM_TRANSDUCERS])
    with pytest.raises(tixel.TixelError, match="transducers"):
        short_row.validate(geometry)
    one_device = pattern.TransducerMask.Masked([[True] * Tixel.NUM_TRANSDUCERS])
    with pytest.raises(tixel.TixelError, match="device slots"):
        one_device.validate(geometry)

    foci = [holo.AmplitudeTarget(point=geometry.center() + offset(0 * mm, 0 * mm, 150 * mm), amplitude=5e3 * Pa)]
    wavelength = pattern.wavelength(340 * m / s)
    for mask in (short_row, one_device):
        dst = geometry.pattern_buffer()
        with pytest.raises(tixel.InvalidArgumentError):
            holo.naive(geometry, foci, wavelength, holo.NaiveOption(mask=mask), dst)
        with pytest.raises(tixel.InvalidArgumentError):
            holo.gs(geometry, foci, wavelength, holo.GsOption(mask=mask), dst)
        with pytest.raises(tixel.InvalidArgumentError):
            holo.gspat(geometry, foci, wavelength, holo.GspatOption(mask=mask), dst)


@pytest.mark.parametrize(
    "value",
    [NanosLookalike(), datetime.timedelta(milliseconds=1), 1_000_000, 0.001, "1ms", None],
    ids=["as_nanos-lookalike", "timedelta", "int", "float", "str", "none"],
)
def test_time_arguments_accept_only_a_duration(value: object) -> None:
    with pytest.raises(TypeError, match="expected a Duration"):
        FixedCompletionTime(intensity=loose(value), phase=tixel.Duration.from_micros(1000))
    with pytest.raises(TypeError, match="expected a Duration"):
        tixel.TransportOption(timeout=loose(value))
    if value is not None:
        with pytest.raises(TypeError, match="expected a Duration"):
            tixel.GatewayConfig(watchdog_timeout=loose(value))


@pytest.mark.parametrize(
    "value",
    [NanosLookalike(), datetime.timedelta(milliseconds=1)],
    ids=["as_nanos-lookalike", "timedelta"],
)
def test_sampling_periods_accept_only_a_duration(value: object) -> None:
    with pytest.raises(TypeError):
        tixel.value.SamplingConfig(loose(value))


def test_a_duration_is_accepted_wherever_time_is_taken() -> None:
    period = tixel.Duration.from_millis(1)
    assert tixel.value.SamplingConfig(period) == tixel.value.SamplingConfig(40)
    FixedCompletionTime(intensity=period, phase=period)
    tixel.TransportOption(timeout=period)
    tixel.GatewayConfig(watchdog_timeout=period)


def assert_float32(array: npt.NDArray[Any], shape: tuple[int, ...]) -> None:
    assert isinstance(array, np.ndarray)
    assert array.dtype == np.float32
    assert array.shape == shape


def test_coordinates_and_rotations_are_float32() -> None:
    unit = Tixel([1.0, 2.0, 3.0], [np.cos(np.pi / 8), 0.0, 0.0, np.sin(np.pi / 8)])
    assert_float32(unit.origin, (3,))
    assert_float32(unit.rotation, (4,))
    assert_float32(point(1 * mm, 2 * mm, 3 * mm), (3,))
    assert_float32(offset(1 * mm, 2 * mm, 3 * mm), (3,))

    geometry = Geometry([unit])
    assert_float32(geometry.center(), (3,))
    device = geometry[0]
    assert_float32(device.center(), (3,))
    assert_float32(device.position(0), (3,))
    assert_float32(device.positions(), (Tixel.NUM_TRANSDUCERS, 3))
    assert_float32(device.rotation(), (4,))
    assert_float32(device.x_direction(), (3,))
    assert_float32(device.y_direction(), (3,))
    assert_float32(device.axial_direction(), (3,))
    assert_float32(device.to_local([1.0, 2.0, 3.0]), (3,))
    assert_float32(ControlPoint([1.0, 2.0, 3.0], 0).point, (3,))

    np.testing.assert_array_equal(device.position(5), device.positions()[5])


def test_tixel_rotation_is_a_scalar_first_quaternion() -> None:
    np.testing.assert_array_equal(Tixel([0.0, 0.0, 0.0]).rotation, [1.0, 0.0, 0.0, 0.0])
    quaternion = np.array([np.cos(np.pi / 8), 0.0, 0.0, np.sin(np.pi / 8)])
    unit = Tixel([0.0, 0.0, 0.0], quaternion)
    np.testing.assert_allclose(unit.rotation, quaternion, atol=1e-6)
    np.testing.assert_array_equal(Geometry([unit])[0].rotation(), unit.rotation)
    assert Tixel([0.0, 0.0, 0.0], unit.rotation) == unit
    assert Tixel(unit.origin, unit.rotation) == unit
    np.testing.assert_allclose(
        Tixel([0.0, 0.0, 0.0], EulerAngles.ZYZ(45 * deg, 0 * deg, 0 * deg)).rotation, quaternion, atol=1e-6
    )

    with pytest.raises(TypeError):
        Tixel([0.0, 0.0, 0.0], loose(None))


def test_rust_defaults_are_available_without_arguments() -> None:
    assert Phase() == Phase.ZERO
    assert tixel.value.Intensity() == tixel.value.Intensity.MIN
    geometry = Geometry([Tixel()])
    assert Emission() == Emission(Phase.ZERO, tixel.value.Intensity.MIN)
    for command in (
        tixel.commands.SetSilencer(),
        tixel.commands.SetPulseWidthTable(),
        tixel.commands.PatternStmOption(),
        tixel.commands.FociStmOption(),
    ):
        assert command is not None
    assert len(tixel.Frames.encode(geometry, tixel.commands.SetSilencer())) == 1


def emission_cases() -> list[
    tuple[
        str,
        Callable[[Geometry, pattern.EmissionBuffer], None],
        Callable[[npt.NDArray[np.float32]], Emission],
    ]
]:
    wavelength = pattern.wavelength(340 * m / s)
    target = [30.0, 40.0, 150.0]
    direction = [0.0, 0.2, 1.0]
    theta = 20 * deg
    focus = pattern.FocusOption(intensity=0x80, phase_offset=0x10)
    plane = pattern.PlaneOption(intensity=0x40)
    bessel = pattern.BesselOption(phase_offset=0x20)
    return [
        (
            "focus",
            lambda geometry, dst: pattern.focus(geometry, target, wavelength, focus, dst),
            lambda position: pattern.focus_transducer(position, target, wavelength, focus),
        ),
        (
            "plane",
            lambda geometry, dst: pattern.plane(geometry, direction, wavelength, plane, dst),
            lambda position: pattern.plane_transducer(position, direction, wavelength, plane),
        ),
        (
            "bessel",
            lambda geometry, dst: pattern.bessel(geometry, target, direction, theta, wavelength, bessel, dst),
            lambda position: pattern.bessel_transducer(position, target, direction, theta, wavelength, bessel),
        ),
    ]


@pytest.mark.parametrize("case", emission_cases(), ids=[name for name, *_ in emission_cases()])
def test_transducer_emission_functions_match_the_geometry_function(
    case: tuple[
        str,
        Callable[[Geometry, pattern.EmissionBuffer], None],
        Callable[[npt.NDArray[np.float32]], Emission],
    ],
) -> None:
    _, whole, per_transducer = case
    geometry = two_devices()
    expected = geometry.pattern_buffer()
    whole(geometry, expected)
    assert len(np.unique(expected.to_numpy()[:, :, 0])) > 2

    for device in geometry:
        for tr in (0, 17, Tixel.NUM_TRANSDUCERS - 1):
            emission = per_transducer(device.position(tr))
            assert isinstance(emission, Emission)
            assert emission == expected[device.idx()][tr]


def phase_cases() -> list[
    tuple[
        str,
        Callable[[Geometry, pattern.EmissionBuffer], None],
        Callable[[npt.NDArray[np.float32]], Phase],
    ]
]:
    wavelength = pattern.wavelength(340 * m / s)
    target = [30.0, 40.0, 150.0]
    direction = [0.0, 0.2, 1.0]
    x_dir = [1.0, 0.0, 0.0]
    lg = pattern.LaguerreGaussianOption(1, 2, 8 * mm)
    hg = pattern.HermiteGaussianOption(1, 2, 8 * mm)
    return [
        (
            "laguerre_gaussian_phase",
            lambda geometry, dst: pattern.laguerre_gaussian_phase(geometry, target, direction, lg, wavelength, dst),
            lambda position: pattern.laguerre_gaussian_phase_transducer(position, target, direction, lg, wavelength),
        ),
        (
            "hermite_gaussian_phase",
            lambda geometry, dst: pattern.hermite_gaussian_phase(
                geometry, target, direction, x_dir, hg, wavelength, dst
            ),
            lambda position: pattern.hermite_gaussian_phase_transducer(
                position, target, direction, x_dir, hg, wavelength
            ),
        ),
    ]


@pytest.mark.parametrize("case", phase_cases(), ids=[name for name, *_ in phase_cases()])
def test_transducer_phase_functions_match_the_geometry_function(
    case: tuple[
        str,
        Callable[[Geometry, pattern.EmissionBuffer], None],
        Callable[[npt.NDArray[np.float32]], Phase],
    ],
) -> None:
    _, whole, per_transducer = case
    geometry = two_devices()
    expected = geometry.pattern_buffer()
    whole(geometry, expected)
    assert len(np.unique(expected.to_numpy()[:, :, 0])) > 2

    for device in geometry:
        for tr in (0, 17, Tixel.NUM_TRANSDUCERS - 1):
            phase = per_transducer(device.position(tr))
            assert isinstance(phase, Phase)
            assert phase == expected[device.idx()][tr].phase


def run_python(code: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=60, check=False)


def test_init_tracing_installs_once_and_reports_the_second_call() -> None:
    result = run_python(
        """
import tixel

guard = tixel.init_tracing()
assert isinstance(guard, tixel.TracingGuard)
try:
    tixel.init_tracing()
except tixel.TixelError as e:
    print("second:", e)
guard.close()
guard.close()
try:
    tixel.init_tracing(default_filter="debug", writer=tixel.LogWriter.Stderr)
except tixel.TixelError as e:
    print("after close:", e)
"""
    )
    assert result.returncode == 0, result.stderr
    assert "second: tracing is already initialized" in result.stdout
    assert "after close: tracing is already initialized" in result.stdout


def test_a_tracing_guard_is_a_context_manager() -> None:
    result = run_python(
        """
import tixel

with tixel.init_tracing(writer=tixel.LogWriter.Stderr) as guard:
    assert isinstance(guard, tixel.TracingGuard)
assert tixel.LogWriter.Stdout != tixel.LogWriter.Stderr
assert len({tixel.LogWriter.Stdout, tixel.LogWriter.Stdout}) == 1
assert repr(tixel.LogWriter.Stderr) == "LogWriter.Stderr"
"""
    )
    assert result.returncode == 0, result.stderr
