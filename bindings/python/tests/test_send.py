from typing import Any

import pytest

import tixel
import tixel_modulation as modulation
from tixel.commands import each
from tixel.units import Hz

DEVICES = 2


def loose(value: object) -> Any:
    return value


def geometry(n: int = DEVICES) -> tixel.geometry.Geometry:
    return tixel.geometry.Geometry(
        [tixel.geometry.Tixel([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]) for _ in range(n)]
    )


def sine() -> tixel.commands.Modulation:
    buf = modulation.modulation_buffer()
    modulation.sine(150 * Hz, modulation.SineOption(), tixel.value.SamplingConfig.FREQ_4K, buf)
    return tixel.commands.Modulation(tixel.value.SamplingConfig.FREQ_4K, buf)


def nop() -> tixel.commands.ReleaseFailsafe:
    return tixel.commands.ReleaseFailsafe()


def activate() -> tixel.commands.ActivatePatternBank:
    return tixel.commands.ActivatePatternBank(tixel.value.PatternBank.B1, tixel.value.TransitionMode.Immediate)


def test_each_asks_every_device_and_leaves_the_unassigned_ones_out() -> None:
    geo = geometry()
    seen: list[int] = []

    def assign(device: tixel.geometry.Device) -> tixel.commands.Operation | None:
        seen.append(device.idx())
        return activate() if device.idx() == 0 else None

    command = each(assign)
    assert seen == []
    frames = tixel.Frames.encode(geo, command)
    assert seen == [0, 1]
    assert len(frames) == 1

    mixed = each(lambda device: activate() if device.idx() == 0 else nop())
    assert len(tixel.Frames.encode(geo, mixed)) == 1

    assert len(tixel.Frames.encode(geo, each(lambda _: None))) == 0


def test_each_takes_multi_frame_commands_and_pads_the_shorter_devices() -> None:
    geo = geometry(3)
    alone = len(tixel.Frames.encode(geo, sine()))

    def assign(device: tixel.geometry.Device) -> tixel.commands.Command | None:
        commands: list[tixel.commands.Command] = [sine(), sine(), nop()]
        return commands[device.idx()]

    assert len(tixel.Frames.encode(geo, each(assign))) == alone
    assert len(tixel.Frames.encode(geo, each(lambda device: [nop(), nop()] if device.idx() == 0 else None))) == 2
    nested = each(lambda device: each(lambda _: nop()) if device.idx() == 1 else None)
    assert len(tixel.Frames.encode(geo, nested)) == 1


def test_each_takes_the_buffer_writes() -> None:
    geo = geometry()
    data = modulation.ModulationBuffer(4)
    points = [tixel.value.ControlPoints([tixel.value.ControlPoint([0.0, 0.0, 150.0], tixel.value.Phase.ZERO)], 0xFF)]
    write_modulation = each(lambda _: tixel.commands.WriteModulationBuffer(tixel.value.ModulationBank.B0, 0, data))
    write_foci = each(
        lambda device: tixel.commands.WriteFociBuffer(tixel.value.PatternBank.B0, 0, points) if device.idx() == 1 else None
    )
    assert len(tixel.Frames.encode(geo, write_modulation)) == 1
    assert len(tixel.Frames.encode(geo, write_foci)) == 1


def test_buffer_writes_longer_than_one_frame_are_split_into_frames() -> None:
    geo = geometry()
    bank = tixel.value.ModulationBank.B0
    data = modulation.ModulationBuffer(4000)
    assert len(tixel.Frames.encode(geo, tixel.commands.WriteModulationBuffer(bank, 0, data))) > 1

    point = tixel.value.ControlPoint([0.0, 0.0, 150.0], tixel.value.Phase.ZERO)
    points = [tixel.value.ControlPoints([point, point], 0xFF) for _ in range(200)]
    pattern_bank = tixel.value.PatternBank.B0
    assert len(tixel.Frames.encode(geo, tixel.commands.WriteFociBuffer(pattern_bank, 0, points))) > 1


def test_a_pattern_write_takes_one_frame_per_write() -> None:
    geo = geometry()
    phases = geo.phase_buffer()
    intensities = geo.intensity_buffer()
    bank = tixel.value.PatternBank.B0
    immediate = tixel.value.TransitionMode.Immediate
    for write in (
        tixel.commands.WritePatternPhase(bank, 1, phases),
        tixel.commands.WritePatternIntensity(bank, 1, intensities),
        tixel.commands.WritePatternPacked(bank, 1, phases, intensities),
        tixel.commands.WritePatternFused(bank, immediate, phases, intensities),
        tixel.commands.Pattern(phases, intensities),
    ):
        assert len(tixel.Frames.encode(geo, write)) == 1
    packed = tixel.commands.Pattern(phases, intensities, encoding=tixel.value.PatternEncoding.Packed62)
    assert len(tixel.Frames.encode(geo, packed)) > 1
    per_device = each(lambda _: tixel.commands.WritePatternPacked(bank, 0, phases, intensities))
    assert len(tixel.Frames.encode(geo, per_device)) == 1


def test_each_rejects_what_is_not_a_command() -> None:
    geo = geometry()
    with pytest.raises(TypeError):
        each(loose(1))
    with pytest.raises(TypeError):
        tixel.Frames.encode(geo, each(lambda _: loose(1)))

    class Marker(Exception):
        pass

    def failing(_: tixel.geometry.Device) -> tixel.commands.Operation | None:
        raise Marker

    with pytest.raises(Marker):
        tixel.Frames.encode(geo, each(failing))


def test_a_list_expands_its_commands_in_order() -> None:
    geo = geometry()
    single = len(tixel.Frames.encode(geo, sine()))

    assert len(tixel.Frames.encode(geo, [nop(), sine()])) == 1 + single
    assert len(tixel.Frames.encode(geo, [nop(), [sine(), [nop(), nop()]], each(lambda _: nop())])) == 4 + single
    assert len(tixel.Frames.encode(geo, [])) == 0


def test_anything_but_a_command_each_or_a_list_is_rejected() -> None:
    geo = geometry()
    for command in ((nop(), nop()), (), 1, iter([nop()]), [nop(), "nop"]):
        with pytest.raises(TypeError, match="expected a command, each"):
            tixel.Frames.encode(geo, loose(command))


def test_a_self_referential_list_is_a_recursion_error() -> None:
    cyclic: list[object] = []
    cyclic.append(cyclic)

    with pytest.raises(RecursionError):
        tixel.Frames.encode(geometry(), loose(cyclic))


def test_a_self_referential_each_is_a_recursion_error() -> None:
    cyclic: tixel.commands.Each = each(lambda _: loose(cyclic))

    with pytest.raises(RecursionError):
        tixel.Frames.encode(geometry(), cyclic)
