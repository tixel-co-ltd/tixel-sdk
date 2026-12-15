import asyncio

from tixel import Client, TransportOption
from tixel.commands import (
    ConfigureFociGeometry,
    Pattern,
    ReadFirmwareVersion,
    RestorePhaseCorrection,
    StorePhaseCorrection,
)
from tixel.geometry import Geometry, Tixel


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    # ANCHOR: open
    client = await Client.open(geometry, option)
    # ANCHOR_END: open

    phases = geometry.phase_buffer()
    intensities = geometry.intensity_buffer()
    # ANCHOR: api
    num_devices = client.num_devices()
    geometry = client.geometry()

    await client.send(Pattern(phases, intensities))
    reply = await client.submit(Pattern(phases, intensities))
    await reply

    firmware = await client.send(ReadFirmwareVersion())
    firmware_0 = await client.device(0).send(ReadFirmwareVersion())
    # ANCHOR_END: api

    # ANCHOR: controller
    await client.send(StorePhaseCorrection())
    await client.send(RestorePhaseCorrection())
    await client.send(ConfigureFociGeometry())
    # ANCHOR_END: controller

    print(num_devices, firmware, firmware_0)


asyncio.run(main())
