import asyncio
import inspect
from collections.abc import Iterator
from typing import Any, cast

import pytest

import tixel
import tixel_emulator
import tixel_modulation as modulation
import tixel_pattern as pattern
from tixel.commands import (
    FixedUpdateRate,
    FociStm,
    FociStmOption,
    EnableSync,
    Heartbeat,
    Modulation,
    Pattern,
    PatternStm,
    PatternStmOption,
    ReadConfig,
    ReadDeviceInfo,
    ReadFirmwareVersion,
    ReadSyncStatus,
    RestorePhaseCorrection,
    SetConfig,
    SetSilencer,
    StorePhaseCorrection,
    Synchronize,
)
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, m, mm, s
from tixel.value import ControlPoint, ControlPoints, Phase, SamplingConfig


def geometry(n: int) -> Geometry:
    return Geometry([Tixel([i * Tixel.DEVICE_WIDTH, 0.0, 0.0]) for i in range(n)])


@pytest.fixture
def emulator() -> Iterator[tixel_emulator.UdpEmulator]:
    with tixel_emulator.UdpEmulator(1) as emu:
        yield emu


def option(emu: tixel_emulator.UdpEmulator) -> tixel.TransportOption:
    return tixel.TransportOption(iface=emu.interface)


def test_defaults_follow_the_spec() -> None:
    option = tixel.TransportOption()
    assert option.iface == tixel.Interface.Auto
    assert option.send_buffer_bytes is None
    assert option.init_on_open is True
    with pytest.raises(tixel.InvalidArgumentError, match="send_buffer_bytes"):
        tixel.TransportOption(send_buffer_bytes=0)


def test_fields_round_trip() -> None:
    assert tixel.TransportOption(iface="eth1").iface == tixel.Interface.Name("eth1")
    assert tixel.TransportOption(iface="loopback:5000").iface == tixel.Interface.Loopback(5000)
    assert tixel.TransportOption(send_buffer_bytes=8192).send_buffer_bytes == 8192
    assert tixel.TransportOption(init_on_open=False).init_on_open is False
    for removed in ("max_inflight", "sync_on_open", "heartbeat_interval", "realign_attempts"):
        with pytest.raises(TypeError):
            cast(Any, tixel.TransportOption)(**{removed: 1})


def test_the_interface_selects_where_to_connect() -> None:
    with pytest.raises(TypeError):
        tixel.TransportOption(iface=cast(Any, None))
    named = tixel.TransportOption(iface=tixel.Interface.Name("eth0"))
    assert named.iface == tixel.Interface.Name("eth0")
    assert named.iface != tixel.Interface.Name("eth1")
    assert named.iface != tixel.Interface.Auto
    assert tixel.Interface.Loopback() == tixel.Interface.Loopback(tixel.params.PORT)
    assert len({tixel.Interface.Auto, tixel.Interface.Name("eth0"), tixel.Interface.Auto}) == 2
    with pytest.raises(TypeError):
        tixel.TransportOption(iface=cast(Any, 1))


def test_the_client_hides_the_low_level_socket() -> None:
    for name in ("send", "submit", "device"):
        assert callable(getattr(tixel.Client, name, None))
    for removed in (
        "send_frame",
        "recv",
        "close",
        "read_state",
        "init_arrays",
        "reset_arrays",
        "read_array_firmware_version",
        "read_firmware_version",
        "read_config",
        "set_config",
        "store_phase_correction",
        "restore_phase_correction",
    ):
        assert not hasattr(tixel.Client, removed)


def test_client_open_takes_a_transport_option() -> None:
    with pytest.raises(TypeError):
        tixel.Client.open(geometry(1), cast(Any, tixel.Interface.Auto))


def test_client_is_a_synchronous_context_manager() -> None:
    assert callable(getattr(tixel.Client, "__enter__", None))
    assert callable(getattr(tixel.Client, "__exit__", None))
    assert not hasattr(tixel.Client, "__aenter__")
    assert inspect.isdatadescriptor(tixel_emulator.UdpEmulator.port)


def test_the_emulator_listens_on_a_loopback_port(emulator: tixel_emulator.UdpEmulator) -> None:
    assert emulator.port > 0
    assert emulator.interface == f"loopback:{emulator.port}"


def focus_pattern(geo: Geometry, z: float) -> Pattern:
    phases = geo.phase_buffer()
    wavelength = pattern.wavelength(340 * m / s)
    pattern.focus(geo, geo.center() + offset(0 * mm, 0 * mm, z * mm), wavelength, phases)
    return Pattern(phases, geo.intensity_buffer())


def sine() -> Modulation:
    buf = modulation.modulation_buffer()
    modulation.sine(150 * Hz, modulation.SineOption(), SamplingConfig.FREQ_4K, buf)
    return Modulation(SamplingConfig.FREQ_4K, buf)


def test_a_client_sends_every_command_kind_to_the_emulator(emulator: tixel_emulator.UdpEmulator) -> None:
    async def scenario() -> None:
        geo = geometry(1)
        with await tixel.Client.open(geo, option(emulator)) as client:
            assert client.num_devices() == 1
            versions = await client.send(ReadFirmwareVersion())
            assert len(versions) == 1
            assert await client.device(0).send(ReadFirmwareVersion()) == versions[0]
            assert await (await client.device(0).submit(ReadFirmwareVersion())) == versions[0]
            configs = await client.send(ReadConfig())
            await client.send(SetConfig(configs[0]))
            assert await client.send(Heartbeat()) == [None]
            assert len(await client.send(ReadSyncStatus())) == 1
            assert len((await client.device(0).send(ReadDeviceInfo())).serial_number) == 24
            with pytest.raises(IndexError):
                client.device(1)
            await client.send(StorePhaseCorrection())
            await client.device(0).send(RestorePhaseCorrection())
            await client.send(Synchronize())
            await (await client.submit(EnableSync(True)))
            await client.device(0).send(StorePhaseCorrection())
            for all_only in (Synchronize(), EnableSync(True)):
                with pytest.raises(TypeError, match="cannot be sent to a single device"):
                    client.device(0).send(cast(Any, all_only))
            with pytest.raises(TypeError):
                client.send(cast(Any, [Synchronize()]))
            await client.send(SetSilencer(FixedUpdateRate(intensity=256, phase=256)))
            await client.send(focus_pattern(geo, 150.0))
            await client.send(sine())
            await client.send([SetSilencer.disable(), focus_pattern(geo, 100.0)])
            point = ControlPoint(geo.center() + offset(0 * mm, 0 * mm, 150 * mm), Phase.ZERO)
            await client.send(FociStm(SamplingConfig.FREQ_4K, [ControlPoints([point])] * 4, FociStmOption()))
            phases = [geo.phase_buffer() for _ in range(4)]
            intensities = [geo.intensity_buffer() for _ in range(4)]
            await client.send(PatternStm(SamplingConfig.FREQ_4K, phases, intensities, PatternStmOption()))
            first = await client.submit(focus_pattern(geo, 120.0))
            second = await client.submit(focus_pattern(geo, 130.0))
            await first
            await second

    asyncio.run(scenario())


def test_a_device_rejection_is_a_device_error(emulator: tixel_emulator.UdpEmulator) -> None:
    async def scenario() -> None:
        with await tixel.Client.open(geometry(1), option(emulator)) as client:
            with pytest.raises(tixel.TixelError):
                await client.send(tixel.commands.SetOutputMask([[True]]))

    asyncio.run(scenario())


def test_a_closed_client_rejects_further_calls(emulator: tixel_emulator.UdpEmulator) -> None:
    async def scenario() -> tixel.Client:
        with await tixel.Client.open(geometry(1), option(emulator)) as client:
            pass
        return client

    client = asyncio.run(scenario())
    with pytest.raises(RuntimeError, match="released"):
        client.num_devices()
