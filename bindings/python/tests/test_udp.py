import asyncio
import inspect
from collections.abc import Iterator
from typing import Any

import pytest

import tixel
import tixel_emulator
import tixel_modulation as modulation
import tixel_pattern as pattern
from tixel.commands import (
    FixedUpdateRate,
    FociStm,
    FociStmOption,
    Modulation,
    Pattern,
    PatternStm,
    PatternStmOption,
    SetSilencer,
)
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, m, mm, s
from tixel.value import ControlPoint, ControlPoints, Phase, SamplingConfig


def geometry(n: int) -> Geometry:
    return Geometry([Tixel([i * Tixel.DEVICE_WIDTH, 0.0, 0.0]) for i in range(n)])


def loose(value: object) -> Any:
    return value


@pytest.fixture
def emulator() -> Iterator[tixel_emulator.UdpEmulator]:
    with tixel_emulator.UdpEmulator(1) as emu:
        yield emu


def option(emu: tixel_emulator.UdpEmulator) -> tixel.TransportOption:
    return tixel.TransportOption(iface=emu.interface, timeout=tixel.Duration.from_millis(500))


def test_defaults_follow_the_spec() -> None:
    option = tixel.TransportOption()
    assert option.iface == tixel.Interface.Auto
    assert option.max_inflight == tixel.params.DEFAULT_MAX_INFLIGHT
    assert option.init_arrays_on_open is True
    with pytest.raises(tixel.InvalidArgumentError, match="max_inflight"):
        tixel.TransportOption(max_inflight=0)


def test_fields_round_trip() -> None:
    assert tixel.TransportOption(iface="eth1").iface == tixel.Interface.Name("eth1")
    assert tixel.TransportOption(iface="loopback:5000").iface == tixel.Interface.Loopback(5000)
    assert tixel.TransportOption(max_inflight=3).max_inflight == 3
    assert tixel.TransportOption(timeout=tixel.Duration.from_millis(7)).timeout == tixel.Duration.from_millis(7)
    assert tixel.TransportOption(realign_attempts=2).realign_attempts == 2
    assert tixel.TransportOption(init_arrays_on_open=False).init_arrays_on_open is False
    for removed in ("send_buffer_bytes", "sync_on_open", "heartbeat_interval"):
        with pytest.raises(TypeError):
            loose(tixel.TransportOption)(**{removed: 1})


def test_the_interface_selects_where_to_connect() -> None:
    with pytest.raises(TypeError):
        tixel.TransportOption(iface=loose(None))
    named = tixel.TransportOption(iface=tixel.Interface.Name("eth0"))
    assert named.iface == tixel.Interface.Name("eth0")
    assert named.iface != tixel.Interface.Name("eth1")
    assert named.iface != tixel.Interface.Auto
    assert tixel.Interface.Loopback() == tixel.Interface.Loopback(tixel.params.PORT)
    assert len({tixel.Interface.Auto, tixel.Interface.Name("eth0"), tixel.Interface.Auto}) == 2
    with pytest.raises(TypeError):
        tixel.TransportOption(iface=loose(1))


def test_the_client_hides_the_low_level_socket() -> None:
    for name in ("send", "send_streaming", "read_firmware_version", "init_arrays", "realign", "set_config"):
        assert callable(getattr(tixel.Client, name, None))
    for removed in ("send_frame", "recv", "close", "read_state"):
        assert not hasattr(tixel.Client, removed)


def test_client_open_takes_a_transport_option() -> None:
    with pytest.raises(TypeError):
        tixel.Client.open(geometry(1), loose(tixel.Interface.Auto))


def test_client_is_a_synchronous_context_manager() -> None:
    assert callable(getattr(tixel.Client, "__enter__", None))
    assert callable(getattr(tixel.Client, "__exit__", None))
    assert not hasattr(tixel.Client, "__aenter__")
    assert inspect.isdatadescriptor(tixel_emulator.UdpEmulator.port)


def test_the_emulator_listens_on_a_loopback_port(emulator: tixel_emulator.UdpEmulator) -> None:
    assert emulator.port > 0
    assert emulator.interface == f"loopback:{emulator.port}"


def focus_pattern(geo: Geometry, z: float) -> Pattern:
    buffer = geo.pattern_buffer()
    wavelength = pattern.wavelength(340 * m / s)
    pattern.focus(geo, geo.center() + offset(0 * mm, 0 * mm, z * mm), wavelength, pattern.FocusOption(), buffer)
    return Pattern(buffer)


def sine() -> Modulation:
    buf = modulation.modulation_buffer()
    modulation.sine(150 * Hz, modulation.SineOption(), SamplingConfig.FREQ_4K, buf)
    return Modulation(SamplingConfig.FREQ_4K, buf)


def test_a_client_sends_every_command_kind_to_the_emulator(emulator: tixel_emulator.UdpEmulator) -> None:
    async def scenario() -> None:
        geo = geometry(1)
        with await tixel.Client.open(geo, option(emulator)) as client:
            assert client.num_devices() == 1
            assert len(await client.read_firmware_version()) == 1
            await client.send(SetSilencer(FixedUpdateRate(intensity=256, phase=256)))
            await client.send(focus_pattern(geo, 150.0))
            await client.send(sine())
            await client.send([SetSilencer.disable(), focus_pattern(geo, 100.0)])
            point = ControlPoint(geo.center() + offset(0 * mm, 0 * mm, 150 * mm), Phase.ZERO)
            await client.send(FociStm(SamplingConfig.FREQ_4K, [ControlPoints([point])] * 4, FociStmOption()))
            samples = [geo.pattern_buffer() for _ in range(4)]
            await client.send(PatternStm(SamplingConfig.FREQ_4K, samples, PatternStmOption()))
            await client.send_streaming(focus_pattern(geo, 120.0))

    asyncio.run(scenario())


def test_a_device_rejection_is_a_device_error(emulator: tixel_emulator.UdpEmulator) -> None:
    async def scenario() -> None:
        with await tixel.Client.open(geometry(1), option(emulator)) as client:
            with pytest.raises(tixel.TixelError):
                await client.send(tixel.commands.SetOutputMask([[0xFF]]))

    asyncio.run(scenario())


def test_a_closed_client_rejects_further_calls(emulator: tixel_emulator.UdpEmulator) -> None:
    async def scenario() -> tixel.Client:
        with await tixel.Client.open(geometry(1), option(emulator)) as client:
            pass
        return client

    client = asyncio.run(scenario())
    with pytest.raises(RuntimeError, match="released"):
        client.num_devices()
