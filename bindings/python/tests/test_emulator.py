from collections.abc import Callable
from typing import Any

import pytest

pytest.importorskip("polars")

import polars as pl

import tixel
import tixel_emulator as emu
import tixel_modulation as modulation
import tixel_pattern as pattern
from tixel.params import ULTRASOUND_PERIOD
from tixel.units import Hz, m, mm, s
from tixel_core import Duration

NUM_TRANSDUCERS = 280


def loose(value: object) -> Any:
    return value


def geometry() -> tixel.geometry.Geometry:
    return tixel.geometry.Geometry([tixel.geometry.Tixel([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0])])


def focus(geo: tixel.geometry.Geometry) -> tixel.commands.Pattern:
    target = geo.center() + tixel.geometry.offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
    emissions = geo.pattern_buffer()
    pattern.focus(geo, target, pattern.wavelength(340 * m / s), pattern.FocusOption(), emissions)
    return tixel.commands.Pattern(emissions)


def recorded(geo: tixel.geometry.Geometry) -> emu.Record:
    def record(r: emu.Recorder) -> None:
        r.send(tixel.commands.SetSilencer.disable())
        r.send(focus(geo))
        r.tick(Duration.from_micros(1000))

    return emu.Emulator(geo).record(record)


def test_transducer_table() -> None:
    table = emu.Emulator(geometry()).transducer_table()
    assert isinstance(table, pl.DataFrame)
    assert table.shape == (NUM_TRANSDUCERS, 8)
    assert table.columns == ["dev_idx", "tr_idx", "x[mm]", "y[mm]", "z[mm]", "nx", "ny", "nz"]
    assert table["dev_idx"].dtype == pl.UInt16
    assert table["tr_idx"].dtype == pl.UInt16
    assert table["tr_idx"][NUM_TRANSDUCERS - 1] == NUM_TRANSDUCERS - 1
    assert table["nz"][0] == 1.0


def test_record_emission() -> None:
    record = recorded(geometry())
    assert record.num_transducers() == NUM_TRANSDUCERS
    assert record.num_samples() == 40

    phase = record.phase()
    assert isinstance(phase, pl.DataFrame)
    assert phase.shape == (NUM_TRANSDUCERS, 40)
    assert phase.dtypes[0] == pl.UInt8

    pulse_width = record.pulse_width()
    assert pulse_width.shape == (NUM_TRANSDUCERS, 40)
    assert pulse_width.dtypes[0] == pl.UInt8
    assert pulse_width[:, -1].max() == 128
    assert record.output_voltage().shape == (NUM_TRANSDUCERS, 40 * 256)
    assert record.output_ultrasound().shape == (NUM_TRANSDUCERS, 40 * 256)


def test_record_option_sound_speed_is_velocity() -> None:
    assert emu.RmsRecordOption().sound_speed.m_s == pytest.approx(340.0)
    assert emu.RmsRecordOption(sound_speed=350 * m / s).sound_speed.m_s == pytest.approx(350.0)
    assert emu.InstantRecordOption(sound_speed=350 * m / s).sound_speed.m_s == pytest.approx(350.0)

    option = emu.RmsRecordOption()
    option.sound_speed = 350 * m / s
    assert option.sound_speed.m_s == pytest.approx(350.0)

    with pytest.raises(TypeError):
        emu.RmsRecordOption(sound_speed=loose(340e3))


def test_grid_order_is_required() -> None:
    with pytest.raises(TypeError):
        loose(emu.Grid)(x=0.0, y=0.0, z=150.0, resolution=1.0)


def test_sound_field_rms() -> None:
    record = recorded(geometry())
    rng = emu.Grid(x=(-10.0, 10.0), y=(-10.0, 10.0), z=150.0, resolution=10.0, order="xyz")
    rms = record.sound_field(rng, emu.RmsRecordOption())

    points = rms.observe_points()
    assert isinstance(points, pl.DataFrame)
    assert points.shape == (9, 3)

    field = rms.next(ULTRASOUND_PERIOD)
    assert isinstance(field, pl.DataFrame)
    assert field.shape == (9, 1)


def test_rms_peaks_at_the_focus() -> None:
    geo = geometry()
    record = recorded(geo)
    target = geo.center() + tixel.geometry.offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
    rng = emu.Grid(
        x=(float(target[0]) - 20.0, float(target[0]) + 20.0),
        y=float(target[1]),
        z=float(target[2]),
        resolution=20.0,
        order="xyz",
    )
    rms = record.sound_field(rng, emu.RmsRecordOption())
    rms.skip(Duration.from_micros(975))
    field = rms.next(ULTRASOUND_PERIOD).to_series(0)
    assert field[1] > field[0]
    assert field[1] > field[2]


def test_sound_field_instant() -> None:
    record = recorded(geometry())
    rng = emu.Grid(x=(-10.0, 10.0), y=(-10.0, 10.0), z=150.0, resolution=10.0, order="xyz")
    instant = record.sound_field(rng, emu.InstantRecordOption(time_step=Duration.from_micros(5)))
    instant.skip(Duration.from_micros(500))
    field = instant.next(ULTRASOUND_PERIOD)
    assert isinstance(field, pl.DataFrame)
    assert field.shape == (9, 5)
    with pytest.raises(tixel.InvalidArgumentError):
        instant.next(Duration.from_secs(1))


def test_grid_axes_and_order() -> None:
    record = recorded(geometry())

    def points(grid: emu.Grid) -> list[tuple[float, float, float]]:
        return record.sound_field(grid, emu.RmsRecordOption()).observe_points().rows()

    assert points(emu.Grid(x=(0.0, 1.0), y=(10.0, 11.0), z=150.0, resolution=1.0, order="xyz")) == [
        (0.0, 10.0, 150.0),
        (1.0, 10.0, 150.0),
        (0.0, 11.0, 150.0),
        (1.0, 11.0, 150.0),
    ]
    assert points(emu.Grid(x=(0.0, 1.0), y=(10.0, 11.0), z=150.0, resolution=1.0, order="yxz")) == [
        (0.0, 10.0, 150.0),
        (0.0, 11.0, 150.0),
        (1.0, 10.0, 150.0),
        (1.0, 11.0, 150.0),
    ]
    assert points(emu.Grid(x=3.0, y=4.0, z=(150.0, 152.0), resolution=1.0, order="xyz")) == [
        (3.0, 4.0, 150.0),
        (3.0, 4.0, 151.0),
        (3.0, 4.0, 152.0),
    ]

    with pytest.raises(tixel.InvalidArgumentError):
        emu.Grid(x=0.0, y=0.0, z=150.0, resolution=1.0, order=loose("xy"))
    with pytest.raises(TypeError):
        emu.Grid(x=loose("0"), y=0.0, z=150.0, resolution=1.0, order="xyz")
    with pytest.raises(TypeError):
        record.sound_field(loose((0.0, 0.0, 150.0)), emu.RmsRecordOption())


def test_sound_field_rejects_an_invalid_grid() -> None:
    record = recorded(geometry())
    computations: list[Callable[[emu.Grid], object]] = [
        lambda grid: record.sound_field(grid, emu.RmsRecordOption()),
        lambda grid: record.sound_field(grid, emu.InstantRecordOption()),
    ]

    for resolution in [0.0, -1.0, float("nan"), float("inf"), float("-inf")]:
        grid = emu.Grid(x=(-10.0, 10.0), y=0.0, z=150.0, resolution=resolution, order="xyz")
        for compute in computations:
            with pytest.raises(tixel.TixelError, match="invalid grid: resolution"):
                compute(grid)

    reversed_axis = emu.Grid(x=(10.0, -10.0), y=0.0, z=150.0, resolution=1.0, order="xyz")
    non_finite = emu.Grid(x=0.0, y=(0.0, float("inf")), z=150.0, resolution=1.0, order="xyz")
    for compute in computations:
        with pytest.raises(tixel.TixelError, match="invalid grid: the start of the x axis"):
            compute(reversed_axis)
        with pytest.raises(tixel.TixelError, match="invalid grid: the bounds of the y axis"):
            compute(non_finite)

    single = emu.Grid(x=0.0, y=0.0, z=150.0, resolution=1.0, order="xyz")
    assert record.sound_field(single, emu.RmsRecordOption()).observe_points().rows() == [(0.0, 0.0, 150.0)]


def test_a_recorder_sends_commands_and_encoded_frames() -> None:
    geo = geometry()
    command = focus(geo)

    def by_command(r: emu.Recorder) -> None:
        r.send(tixel.commands.SetSilencer())
        r.send(command)
        r.tick(Duration.from_micros(1000))

    def by_frame(r: emu.Recorder) -> None:
        for c in (tixel.commands.SetSilencer(), command):
            for frame in tixel.Frames.encode(geo, c):
                r.send_frame(frame)
        r.tick(Duration.from_micros(1000))

    def by_each(r: emu.Recorder) -> None:
        r.send(tixel.commands.SetSilencer())
        r.send(tixel.commands.each(lambda _: command))
        r.tick(Duration.from_micros(1000))

    expected = emu.Emulator(geo).record(by_command).phase()
    assert emu.Emulator(geo).record(by_frame).phase().equals(expected)
    assert emu.Emulator(geo).record(by_each).phase().equals(expected)


def test_modulation_and_stm_are_recorded() -> None:
    geo = geometry()
    buf = modulation.modulation_buffer()
    modulation.sine(150 * Hz, modulation.SineOption(), tixel.value.SamplingConfig.FREQ_4K, buf)
    target = geo.center() + tixel.geometry.offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
    point = tixel.value.ControlPoint(target, tixel.value.Phase.ZERO)

    def record(r: emu.Recorder) -> None:
        r.send(tixel.commands.Modulation(tixel.value.SamplingConfig.FREQ_4K, buf))
        r.send(
            tixel.commands.FociStm(
                tixel.value.SamplingConfig.FREQ_4K,
                [tixel.value.ControlPoints([point])] * 4,
                tixel.commands.FociStmOption(),
            )
        )
        r.tick(Duration.from_millis(2))

    assert emu.Emulator(geo).record(record).num_samples() == 80


def test_a_recorder_reports_a_frame_the_firmware_rejects() -> None:
    geo = geometry()
    buf = modulation.modulation_buffer()
    modulation.sine(150 * Hz, modulation.SineOption(), tixel.value.SamplingConfig.FREQ_4K, buf)
    strict = tixel.commands.SetSilencer(
        tixel.commands.FixedCompletionTime(
            intensity=Duration.from_micros(500),
            phase=Duration.from_micros(1000),
            strict_mode=True,
        )
    )

    def record(r: emu.Recorder) -> None:
        r.send(tixel.commands.Modulation(tixel.value.SamplingConfig.FREQ_4K, buf))
        r.send(strict)

    with pytest.raises(tixel.DeviceError):
        emu.Emulator(geo).record(record)


def test_a_bad_tick_is_an_invalid_argument() -> None:
    def bad_tick(r: emu.Recorder) -> None:
        r.tick(Duration.from_micros(1))

    with pytest.raises(tixel.InvalidArgumentError, match="tick"):
        emu.Emulator(geometry()).record(bad_tick)


def test_an_exception_in_the_callback_propagates() -> None:
    class Marker(Exception):
        pass

    def record(_: emu.Recorder) -> None:
        raise Marker

    with pytest.raises(Marker):
        emu.Emulator(geometry()).record(record)
