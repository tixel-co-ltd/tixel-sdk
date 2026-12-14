import gc
from typing import Any, cast

import numpy as np
import pytest

import tixel
import tixel_modulation as modulation
import tixel_pattern as pattern
import tixel_pattern_holo as holo
from tixel.units import Hz, kHz, deg, m, mm, rad, s
from tixel_pattern_holo import Pa, dB, kPa


NUM = tixel.geometry.Tixel.NUM_TRANSDUCERS


def geometry() -> tixel.geometry.Geometry:
    return tixel.geometry.Geometry([tixel.geometry.Tixel([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0])])


def test_unit_dsl() -> None:
    assert 2 * kHz == 2000 * Hz
    assert 200 * Hz == 200.0 * Hz
    assert 200 * Hz == 200 * Hz
    assert 200.0 * Hz == 200.0 * Hz
    assert hash(200 * Hz) == hash(200.0 * Hz)
    assert hash(200 * Hz) == hash(200 * Hz)
    assert (200 * Hz) / 2 == 100.0 * Hz
    assert 200 * Hz <= 200.0 * Hz
    assert (200 * Hz).hz == 200.0
    assert (340 * m / s) == (340_000 * mm / s)
    assert (340 * m / s).m_s == 340.0
    assert (340 * m / s).mm_s == 340_000.0
    assert (180 * deg).rad == pytest.approx(np.pi)
    assert (np.pi * rad).deg == pytest.approx(180.0)

    assert (2.5 * kPa).pascal == pytest.approx(2500.0)


def test_phase_from_angle() -> None:
    assert tixel.value.Phase(np.pi * rad) == tixel.value.Phase(128)
    assert tixel.value.Phase(180 * deg) == tixel.value.Phase(128)
    assert tixel.value.Phase(0x80) == tixel.value.Phase.PI
    with pytest.raises(TypeError):
        tixel.value.Phase(cast(Any, "invalid"))
    assert (2500.0 * Pa) == (2.5 * kPa)
    assert (121.5 * dB).pascal == pytest.approx(23.77, abs=1e-2)
    assert (23.77 * Pa).spl == pytest.approx(121.5, abs=1e-2)

    with pytest.raises(TypeError):
        pattern.wavelength(cast(Any, 340_000.0))
    with pytest.raises(TypeError):
        modulation.sine(cast(Any, 200.0), modulation.SineOption(), tixel.value.SamplingConfig.FREQ_4K, modulation.modulation_buffer())


def test_pattern_focus_plane_bessel_write_phase() -> None:
    geo = geometry()
    wavelength = pattern.wavelength(340 * m / s)
    center = geo.center()
    phases = geo.phase_buffer()
    intensities = geo.intensity_buffer()
    for dev in range(len(phases)):
        for tr in range(len(phases[dev])):
            assert phases[dev][tr] == tixel.value.Phase.ZERO
            assert intensities[dev][tr] == tixel.value.Intensity.MAX

    pattern.focus(geo, center + np.array([0.0, 0.0, 150.0]), wavelength, phases)
    focused = [phases[0][tr] for tr in range(len(phases[0]))]
    assert len(set(focused)) > 1
    pattern.plane(geo, [0.0, 0.0, 1.0], wavelength, phases)
    pattern.bessel(geo, center, [0.0, 0.0, 1.0], 0.3 * rad, wavelength, phases)
    assert len(phases) == geo.num_devices()
    with pytest.raises(TypeError):
        pattern.focus(geo, center, wavelength, cast(Any, intensities))
    with pytest.raises(ValueError, match="zero"):
        pattern.plane(geo, [0.0, 0.0, 0.0], wavelength, phases)
    with pytest.raises(ValueError, match="zero"):
        pattern.bessel_transducer(center, center, np.zeros(3), 0.3 * rad, wavelength)


def test_pattern_masked_holo() -> None:
    geo = tixel.geometry.Geometry(
        [
            tixel.geometry.Tixel([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
            tixel.geometry.Tixel([200.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
        ]
    )

    def enabled(dev: int, tr: int) -> bool:
        return dev == 1 and tr % 3 == 1

    mask = pattern.TransducerMask.Masked([[enabled(device.idx(), tr) for tr in range(device.num_transducers())] for device in geo])
    holo_phases = geo.phase_buffer()
    holo_intensities = geo.intensity_buffer()
    holo.gspat(
        geo,
        [holo.AmplitudeTarget(point=geo.center() + np.array([0.0, 0.0, 150.0]), amplitude=5e3 * Pa)],
        pattern.wavelength(340 * m / s),
        holo.GspatOption(constraint=holo.IntensityConstraint.Multiply(1.0), mask=mask),
        holo_phases,
        holo_intensities,
    )
    for dev in range(2):
        for tr in range(len(holo_intensities[dev])):
            silent = holo_intensities[dev][tr] == tixel.value.Intensity.MIN
            assert silent != enabled(dev, tr)
    assert holo_intensities.to_numpy().max() == 0xFF


def test_pattern_laguerre_hermite_gaussian() -> None:
    geo = geometry()
    wavelength = pattern.wavelength(340 * m / s)
    target = geo.center() + np.array([0.0, 0.0, 150.0])

    def values(buf: pattern.PhaseBuffer | pattern.IntensityBuffer) -> list[int]:
        return [v.value for v in buf[0]]

    focused = geo.phase_buffer()
    pattern.focus(geo, target, wavelength, focused)

    def near(a: int, b: int) -> bool:
        return min((a - b) % 256, (b - a) % 256) <= 2

    fundamental = geo.phase_buffer()
    pattern.laguerre_gaussian_phase(
        geo, target, [0.0, 0.0, 1.0], pattern.LaguerreGaussianOption(p=0, l=0, waist=10.0 * mm), wavelength, fundamental
    )
    offsets = [(a - b) % 256 for a, b in zip(values(fundamental), values(focused))]
    assert all(near(o, offsets[0]) for o in offsets)

    lg_option = pattern.LaguerreGaussianOption(p=0, l=1, waist=10.0 * mm)
    assert (lg_option.p, lg_option.l, lg_option.waist) == (0, 1, 10.0 * mm)
    lg = geo.phase_buffer()
    pattern.laguerre_gaussian_phase(geo, target, [0.0, 0.0, 1.0], lg_option, wavelength, lg)
    assert values(lg) != values(fundamental)

    lg_i = geo.intensity_buffer()
    lg_i.copy_from(np.zeros_like(lg_i.to_numpy()))
    pattern.laguerre_gaussian_intensity(geo, target, [0.0, 0.0, 1.0], lg_option, wavelength, lg_i)
    assert max(values(lg_i)) == 0xFF
    assert min(values(lg_i)) < 0xFF

    hg_option = pattern.HermiteGaussianOption(m=1, n=0, waist=10.0 * mm)
    hg = geo.phase_buffer()
    hg_i = geo.intensity_buffer()
    pattern.hermite_gaussian_phase(geo, target, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], hg_option, wavelength, hg)
    pattern.hermite_gaussian_intensity(
        geo, target, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], hg_option, wavelength, hg_i
    )
    assert max(values(hg_i)) == 0xFF
    split = [(a - b) % 256 for a, b in zip(values(hg), values(focused))]
    assert all(near(o, split[0]) or near(o, split[0] + 128) for o in split)
    assert any(near(o, split[0] + 128) for o in split)

    zero_waist = pattern.LaguerreGaussianOption(p=0, l=1, waist=0.0 * mm)
    with pytest.raises(tixel.InvalidArgumentError, match="waist"):
        pattern.laguerre_gaussian_phase(geo, target, [0.0, 0.0, 1.0], zero_waist, wavelength, lg)
    nan_waist = pattern.HermiteGaussianOption(m=1, n=0, waist=float("nan") * mm)
    with pytest.raises(tixel.InvalidArgumentError, match="waist"):
        pattern.hermite_gaussian_phase(geo, target, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], nan_waist, wavelength, hg)
    with pytest.raises(tixel.InvalidArgumentError, match="waist"):
        pattern.hermite_gaussian_phase_transducer(target, target, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], nan_waist, wavelength)
    with pytest.raises(TypeError, match="Length"):
        pattern.LaguerreGaussianOption(p=0, l=1, waist=cast(Any, 10.0))
    with pytest.raises(tixel.InvalidArgumentError, match="p must be at most 16"):
        pattern.laguerre_gaussian_phase(
            geo, target, [0.0, 0.0, 1.0], pattern.LaguerreGaussianOption(p=17, l=0, waist=10.0 * mm), wavelength, lg
        )
    with pytest.raises(tixel.InvalidArgumentError, match="n must be at most 16"):
        huge_n = pattern.HermiteGaussianOption(m=0, n=2**32 - 1, waist=10.0 * mm)
        pattern.hermite_gaussian_phase_transducer(target, target, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], huge_n, wavelength)
    with pytest.raises(TypeError, match="Length"):
        pattern.focus(geo, target, cast(Any, 8.5), focused)


def test_modulation_sine_square_fourier_radiation() -> None:
    buf = modulation.modulation_buffer()
    modulation.sine(200 * Hz, modulation.SineOption(), tixel.value.SamplingConfig.FREQ_4K, buf)
    assert len(buf) > 0

    sq = modulation.modulation_buffer()
    modulation.square(150 * Hz, modulation.SquareOption(), tixel.value.SamplingConfig.FREQ_4K, sq)
    assert len(sq) > 0

    c = modulation.modulation_buffer()
    modulation.constant(0xFF, c)
    assert len(c) == 2

    fo = modulation.modulation_buffer()
    modulation.fourier(
        [modulation.SineComponent(100 * Hz, modulation.SineOption()),
         modulation.SineComponent(200 * Hz, modulation.SineOption())],
        modulation.FourierOption(),
        tixel.value.SamplingConfig.FREQ_4K,
        fo,
    )
    assert len(fo) > 0

    rp = modulation.modulation_buffer()
    modulation.sine(200 * Hz, modulation.SineOption(), tixel.value.SamplingConfig.FREQ_4K, rp)
    before = len(rp)

    modulation.radiation_pressure(rp)
    assert len(rp) == before


def test_custom_pattern_indexing() -> None:
    geo = geometry()
    phases = geo.phase_buffer()
    intensities = geo.intensity_buffer()

    assert len(phases) == geo.num_devices()
    assert len(intensities) == geo.num_devices()
    for slot, islot, device in zip(phases, intensities, geo):
        assert len(slot) == device.num_transducers()
        for t in range(len(slot)):
            slot[t] = tixel.value.Phase(t & 0xFF)
            islot[t] = tixel.value.Intensity(0x80)

    slot0 = phases[0]
    assert slot0[3] == tixel.value.Phase(3)
    assert intensities[0][3] == tixel.value.Intensity(0x80)

    with pytest.raises(IndexError):
        _ = phases[geo.num_devices()]
    with pytest.raises(IndexError):
        slot0[len(slot0)] = tixel.value.Phase(0)

    tixel.commands.Pattern(phases, intensities)


def two_devices() -> tixel.geometry.Geometry:
    return tixel.geometry.Geometry(
        [
            tixel.geometry.Tixel([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
            tixel.geometry.Tixel([192.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
        ]
    )


@pytest.mark.parametrize("buffer_type", [pattern.PhaseBuffer, pattern.IntensityBuffer])
def test_buffer_numpy_round_trip(buffer_type: type[pattern.PhaseBuffer] | type[pattern.IntensityBuffer]) -> None:
    values = (np.arange(2 * NUM) & 0xFF).astype(np.uint8).reshape(2, NUM)

    buf = buffer_type.from_array(values)
    assert len(buf) == 2
    assert int(buf[1][3]) == values[1, 3]
    out = buf.to_numpy()
    assert out.dtype == np.uint8
    assert out.shape == (2, NUM)
    np.testing.assert_array_equal(out, values)

    out[0, 0] = 0xAA
    assert int(buf[0][0]) == values[0, 0]

    reversed_view = values[:, ::-1]
    assert not reversed_view.flags.c_contiguous
    buf.copy_from(reversed_view)
    np.testing.assert_array_equal(buf.to_numpy(), reversed_view)

    empty = buffer_type.from_array(np.zeros((0, NUM), dtype=np.uint8))
    assert len(empty) == 0
    assert empty.to_numpy().shape == (0, NUM)


@pytest.mark.parametrize("buffer_type", [pattern.PhaseBuffer, pattern.IntensityBuffer])
def test_buffer_numpy_rejects_mismatch(buffer_type: type[pattern.PhaseBuffer] | type[pattern.IntensityBuffer]) -> None:
    buf = buffer_type.from_array(np.zeros((2, NUM), dtype=np.uint8))
    values = np.zeros((2, NUM), dtype=np.uint8)

    with pytest.raises(TypeError, match="uint8"):
        buf.copy_from(cast(Any, values.astype(np.int64)))
    with pytest.raises(TypeError, match="uint8"):
        buffer_type.from_array(cast(Any, values.astype(np.float32)))
    with pytest.raises(tixel.InvalidArgumentError, match="shape"):
        buf.copy_from(values[:1])
    with pytest.raises(tixel.InvalidArgumentError, match="shape"):
        buf.copy_from(np.zeros((NUM, 2), dtype=np.uint8))
    with pytest.raises(tixel.InvalidArgumentError, match=rf"expected shape \(n, {NUM}\), got \({NUM},\)"):
        buffer_type.from_array(np.zeros(NUM, dtype=np.uint8))
    with pytest.raises(tixel.InvalidArgumentError, match=rf"expected shape \(n, {NUM}\)"):
        buffer_type.from_array(np.zeros((2, NUM, 1), dtype=np.uint8))
    with pytest.raises(TypeError, match="ndarray"):
        buf.copy_from(cast(Any, values.tolist()))
    with pytest.raises(TypeError, match="masked"):
        buf.copy_from(np.ma.masked_array(values, mask=values > 0))
    with pytest.raises(TypeError):
        buffer_type.from_array(cast(Any, "abc"))

    before = buf.to_numpy()
    with pytest.raises(tixel.InvalidArgumentError):
        buf.copy_from(np.full((1, NUM), 7, dtype=np.uint8))
    np.testing.assert_array_equal(buf.to_numpy(), before)


def test_buffer_from_array_list_is_unchanged() -> None:
    values = [[tixel.value.Phase(t & 0xFF) for t in range(NUM)] for _ in range(2)]
    buf = pattern.PhaseBuffer.from_array(values)
    assert buf[1][5] == tixel.value.Phase(5)
    with pytest.raises(tixel.InvalidArgumentError):
        pattern.PhaseBuffer.from_array([[0] * (NUM - 1)])


def test_positions_and_directions_are_float32_arrays() -> None:
    geo = tixel.geometry.Geometry(
        [tixel.geometry.Tixel([10.0, 20.0, 30.0], [np.cos(np.pi / 4), 0.0, np.sin(np.pi / 4), 0.0])]
    )
    dev = geo[0]
    positions = dev.positions()
    assert positions.dtype == np.float32
    assert dev.axial_direction().dtype == np.float32
    assert positions.shape == (dev.num_transducers(), 3)
    for t in (0, 17, dev.num_transducers() - 1):
        np.testing.assert_allclose(positions[t], dev.position(t), atol=1e-4)
    np.testing.assert_allclose(dev.axial_direction(), [1.0, 0.0, 0.0], atol=1e-6)


def test_numpy_focus_matches_native_focus() -> None:
    geo = two_devices()
    wavelength = pattern.wavelength(340 * m / s)
    target = geo.center() + np.array([10.0, -20.0, 150.0])

    native = geo.phase_buffer()
    pattern.focus(geo, target, wavelength, native)

    positions = np.stack([device.positions() for device in geo])
    dist = np.linalg.norm(positions - target.astype(np.float32), axis=2)
    phases = (np.rint(-dist / wavelength.mm * 256.0).astype(np.int64) & 0xFF).astype(np.uint8)
    custom = geo.phase_buffer()
    custom.copy_from(phases)

    diff = (custom.to_numpy().astype(np.int16) - native.to_numpy().astype(np.int16)) & 0xFF
    assert np.all((diff == 0) | (diff == 1) | (diff == 0xFF))


def test_custom_modulation_indexing() -> None:
    buf = modulation.ModulationBuffer(10)
    assert len(buf) == 10
    assert all(buf[i] == 0x00 for i in range(len(buf)))

    buf[0] = 0xFF
    assert buf[0] == 0xFF
    assert list(buf) == [0xFF, *([0x00] * 9)]

    with pytest.raises(IndexError):
        _ = buf[10]
    with pytest.raises(IndexError):
        buf[10] = 0x01

    tixel.commands.Modulation(tixel.value.SamplingConfig.FREQ_4K, buf)


def test_holo_algorithms() -> None:
    geo = geometry()
    wavelength = pattern.wavelength(340 * m / s)
    center = geo.center()
    foci = [
        holo.AmplitudeTarget(center + np.array([-20.0, 0.0, 150.0]), 5e3 * Pa),
        holo.AmplitudeTarget(center + np.array([20.0, 0.0, 150.0]), 150 * dB),
    ]
    phases = geo.phase_buffer()
    intensities = geo.intensity_buffer()
    holo.naive(geo, foci, wavelength, holo.NaiveOption(), phases, intensities)
    holo.gs(geo, foci, wavelength, holo.GsOption(repeat=10), phases, intensities)
    holo.gspat(geo, foci, wavelength, holo.GspatOption(repeat=10), phases, intensities)
    assert intensities.to_numpy().max() > 0
    order = np.random.default_rng(0).permutation(geo.num_transducers())
    holo.greedy(geo, foci, wavelength, intensities, order, holo.GreedyOption(), phases)
    holo.greedy(geo, foci, wavelength, intensities, list(range(geo.num_transducers())), holo.GreedyOption(), phases)
    assert len(phases) == geo.num_devices()
    assert len(intensities) == geo.num_devices()


def test_holo_focus_on_a_transducer_is_an_invalid_argument() -> None:
    geo = geometry()
    wavelength = pattern.wavelength(340 * m / s)
    foci = [holo.AmplitudeTarget(geo[0].position(5), 5e3 * Pa)]
    match = "focus 0 is at the position of transducer 5 of device 0"
    with pytest.raises(tixel.InvalidArgumentError, match=match):
        holo.gspat(geo, foci, wavelength, holo.GspatOption(), geo.phase_buffer(), geo.intensity_buffer())


def test_holo_greedy_follows_the_given_order() -> None:
    geo = geometry()
    wavelength = pattern.wavelength(340 * m / s)
    foci = [holo.AmplitudeTarget(geo.center() + np.array([0.0, 0.0, 150.0]), 5e3 * Pa)]
    order = np.random.default_rng(0).permutation(geo.num_transducers())

    def run(order: Any) -> Any:
        phases = geo.phase_buffer()
        holo.greedy(geo, foci, wavelength, geo.intensity_buffer(), order, holo.GreedyOption(), phases)
        return phases.to_numpy()

    first = run(order)
    assert len(np.unique(first)) > 1
    np.testing.assert_array_equal(first, run(order))


def test_holo_greedy_rejects_a_focus_on_an_emitting_transducer() -> None:
    geo = geometry()
    wavelength = pattern.wavelength(340 * m / s)
    foci = [holo.AmplitudeTarget(geo[0].position(5), 5e3 * Pa)]
    order = list(range(geo.num_transducers()))
    with pytest.raises(tixel.InvalidArgumentError, match="focus 0 is at the position of transducer 5 of device 0"):
        holo.greedy(geo, foci, wavelength, geo.intensity_buffer(), order, holo.GreedyOption(), geo.phase_buffer())


def test_stm_foci_and_pattern() -> None:
    geo = geometry()
    commands: list[tixel.commands.Command] = []

    points = [
        tixel.value.ControlPoints(
            [tixel.value.ControlPoint([30.0 * np.cos(theta), 30.0 * np.sin(theta), 150.0], tixel.value.Phase.ZERO)],
            tixel.value.Intensity.MAX,
        )
        for theta in np.linspace(0.0, 2.0 * np.pi, 8, endpoint=False)
    ]
    stm_config = tixel.value.SamplingConfig(1.0 * Hz * len(points))
    commands.append(tixel.commands.FociStm(stm_config, points, tixel.commands.FociStmOption()))
    with pytest.raises(TypeError):
        cast(Any, tixel.commands.FociStm)(stm_config, points)
    with pytest.raises(TypeError, match="SamplingConfig"):
        tixel.commands.FociStm(cast(Any, 1.0 * Hz), points, tixel.commands.FociStmOption())

    wavelength = pattern.wavelength(340 * m / s)
    frames = []
    for x in (-20.0, 20.0):
        buf = geo.phase_buffer()
        pattern.focus(geo, geo.center() + np.array([x, 0.0, 150.0]), wavelength, buf)
        frames.append(buf)
    amps = [geo.intensity_buffer() for _ in frames]
    stm_config = tixel.value.SamplingConfig(1.0 * Hz * len(frames))
    commands.append(tixel.commands.PatternStm(stm_config, frames, amps, tixel.commands.PatternStmOption()))
    packed = tixel.commands.PatternStmOption(encoding=tixel.value.PatternEncoding.Packed62)
    commands.append(tixel.commands.PatternStm(stm_config, frames, amps, packed))
    with pytest.raises(TypeError, match="SamplingConfig"):
        tixel.commands.PatternStm(cast(Any, 1.0 * Hz), frames, amps, tixel.commands.PatternStmOption())

    for command in commands:
        assert len(tixel.Frames.encode(geo, command)) > 0


def test_each() -> None:
    geo = tixel.geometry.Geometry([
        tixel.geometry.Tixel([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
        tixel.geometry.Tixel([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
    ])
    wavelength = pattern.wavelength(340 * m / s)
    left = geo.phase_buffer()
    pattern.focus(geo, geo.center() + np.array([-40.0, 0.0, 150.0]), wavelength, left)
    right = geo.phase_buffer()
    pattern.focus(geo, geo.center() + np.array([40.0, 0.0, 150.0]), wavelength, right)
    amps = geo.intensity_buffer()

    homogeneous = tixel.commands.each(lambda device: tixel.commands.Pattern(left if device.idx() % 2 == 0 else right, amps))
    assert len(tixel.Frames.encode(geo, homogeneous)) > 0

    heterogeneous = tixel.commands.each(
        lambda device: tixel.commands.Pattern(left, amps) if device.idx() % 2 == 0 else tixel.commands.SetSilencer()
    )
    assert len(tixel.Frames.encode(geo, heterogeneous)) > 0

    partial = tixel.commands.each(lambda device: tixel.commands.Pattern(left, amps) if device.idx() == 0 else None)
    assert len(tixel.Frames.encode(geo, partial)) > 0


def test_commands_build() -> None:
    geo = geometry()
    commands: list[tixel.commands.Command] = []
    commands.append(tixel.commands.Clear())
    commands.append(tixel.commands.ReleaseFailsafe())
    commands.append(tixel.commands.ConfigureFociGeometry())
    commands.append(tixel.commands.SetSilencer(tixel.commands.FixedCompletionTime()))
    commands.append(tixel.commands.SetSilencer(tixel.commands.FixedUpdateRate(intensity=256, phase=256)))
    commands.append(tixel.commands.SetSilencer.disable())
    commands.append(tixel.commands.SetOutputMask(geo.output_mask_buffer()))
    commands.append(tixel.commands.SetPhaseCorrection(geo.phase_buffer()))
    commands.append(tixel.commands.ConfigFociPattern(1, 0, 340 * m / s))
    for command in commands:
        assert len(tixel.Frames.encode(geo, command)) >= 1


def test_pulse_width_table_and_pulse_width() -> None:
    geo = geometry()
    commands: list[tixel.commands.Command] = []

    table = tixel.commands.SetPulseWidthTable.empty_table()
    assert table == [tixel.value.PulseWidth(0)] * tixel.params.PWE_TABLE_SIZE
    commands.append(tixel.commands.SetPulseWidthTable(table))
    commands.append(tixel.commands.SetPulseWidthTable())
    for command in commands:
        assert len(tixel.Frames.encode(geo, command)) >= 1
    with pytest.raises(tixel.InvalidArgumentError):
        tixel.commands.SetPulseWidthTable(table[:-1])
    with pytest.raises(TypeError):
        tixel.commands.SetPulseWidthTable(cast(Any, [0] * tixel.params.PWE_TABLE_SIZE))

    half = tixel.value.PulseWidth.from_duty(0.5)
    assert half.pulse_width() == tixel.params.PULSE_WIDTH_PERIOD // 2
    assert tixel.value.PulseWidth.from_duty(0.0).pulse_width() == 0
    assert tixel.value.PulseWidth(12).pulse_width() == 12
    assert tixel.value.PulseWidth(12) == tixel.value.PulseWidth(12)
    assert tixel.value.PulseWidth(12) != tixel.value.PulseWidth(13)
    assert half == tixel.value.PulseWidth.from_duty(0.5)
    assert hash(half) == hash(tixel.value.PulseWidth.from_duty(0.5))
    max_width = tixel.params.PULSE_WIDTH_PERIOD // 2
    assert tixel.value.PulseWidth(max_width).pulse_width() == max_width
    with pytest.raises(tixel.InvalidArgumentError, match="duty ratio"):
        tixel.value.PulseWidth.from_duty(1.0)
    with pytest.raises(tixel.InvalidArgumentError, match="duty ratio"):
        tixel.value.PulseWidth.from_duty(-0.5)
    with pytest.raises(tixel.InvalidArgumentError, match="pulse width"):
        tixel.value.PulseWidth(max_width + 1)
    with pytest.raises(OverflowError):
        tixel.value.PulseWidth(-1)


def test_device_accessors() -> None:
    geo = geometry()
    assert geo.num_transducers() == geo[0].num_transducers()
    dev = geo[0]
    assert dev.idx() == 0
    assert len(dev.rotation()) == 4
    assert len(dev.x_direction()) == 3
    assert len(dev.y_direction()) == 3
    assert len(dev.axial_direction()) == 3
    assert len(dev.center()) == 3


def test_transport_options_construct() -> None:
    tixel.TransportOption()
    tixel.TransportOption(iface="eth0")


def test_loop_behavior_and_transition_mode() -> None:
    geo = geometry()
    wavelength = pattern.wavelength(340 * m / s)
    buf = geo.phase_buffer()
    pattern.focus(geo, geo.center() + np.array([0.0, 0.0, 150.0]), wavelength, buf)
    amps = geo.intensity_buffer()
    bank = tixel.value.PatternBank.B1

    commands: list[tixel.commands.Command] = []
    commands.append(tixel.commands.WritePatternPhase(bank, 0, buf))
    commands.append(tixel.commands.WritePatternIntensity(bank, 0, amps))
    commands.append(tixel.commands.WritePatternPacked(bank, 1, buf, amps))
    commands.append(
        tixel.commands.ConfigPattern(
            bank,
            tixel.value.SamplingConfig.FREQ_4K,
            2,
            loop_behavior=tixel.value.LoopBehavior.Finite(5),
        )
    )
    commands.append(tixel.commands.ActivatePatternBank(bank, transition_mode=tixel.value.TransitionMode.SyncIdx))
    commands.append(tixel.commands.WritePatternFused(bank, tixel.value.TransitionMode.Ext, buf, amps))
    commands.append(
        tixel.commands.ConfigModulation(
            tixel.value.ModulationBank.B1,
            tixel.value.SamplingConfig.FREQ_4K,
            2,
            tixel.value.LoopBehavior.Once,
        )
    )
    commands.append(
        tixel.commands.ActivateModulationBank(tixel.value.ModulationBank.B1, tixel.value.TransitionMode.Immediate)
    )
    for command in commands:
        assert len(tixel.Frames.encode(geo, command)) == 1


def test_an_unresolvable_sampling_config_is_rejected_when_constructed() -> None:
    class ZeroDivider:
        def divide(self) -> int:
            return 0

    buf = modulation.modulation_buffer()
    modulation.sine(150 * Hz, modulation.SineOption(), tixel.value.SamplingConfig.FREQ_4K, buf)
    with pytest.raises(TypeError, match="SamplingConfig"):
        tixel.commands.Modulation(cast(Any, ZeroDivider()), buf)

    with pytest.raises(tixel.InvalidArgumentError, match="must divide the ultrasound frequency"):
        tixel.value.SamplingConfig(3000.5 * Hz)


class _ProbingWavelength:
    def __init__(self, probe: Any) -> None:
        self.probe = probe
        self.error: Exception | None = None

    @property
    def mm(self) -> float:
        try:
            self.probe()
        except RuntimeError as e:
            self.error = e
        return 8.5


def test_a_buffer_being_written_rejects_other_access() -> None:
    geo = geometry()
    dst = geo.phase_buffer()
    view = dst[0]
    target = geo.center() + tixel.geometry.offset(0.0 * mm, 0.0 * mm, 150.0 * mm)

    reads = _ProbingWavelength(lambda: view[0])
    pattern.focus(geo, target, cast(Any, reads), dst)
    assert isinstance(reads.error, RuntimeError)

    writes = _ProbingWavelength(lambda: view.__setitem__(0, tixel.value.Phase(1)))
    pattern.focus(geo, target, cast(Any, writes), dst)
    assert isinstance(writes.error, RuntimeError)

    copies = _ProbingWavelength(lambda: dst.to_numpy())
    pattern.focus(geo, target, cast(Any, copies), dst)
    assert isinstance(copies.error, RuntimeError)

    view[0] = tixel.value.Phase(1)
    assert view[0] == tixel.value.Phase(1)


def test_the_mutable_capsule_keeps_its_buffer_alive() -> None:
    geo = geometry()
    phases = geo.phase_buffer()
    intensities = geo.intensity_buffer()
    phase_capsule = cast(Any, phases._capsule())
    intensity_capsule = cast(Any, intensities._capsule())
    del phases
    del intensities
    gc.collect()

    holo.naive(
        geo,
        [holo.AmplitudeTarget(np.array([0.0, 0.0, 150.0]), 5e3 * Pa)],
        pattern.wavelength(340 * tixel.units.m / tixel.units.s),
        holo.NaiveOption(),
        phase_capsule,
        intensity_capsule,
    )
