import asyncio

from tixel import Client, TransportOption
from tixel.commands import ConfigureFociGeometry, Pattern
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

    firmware = await client.read_firmware_version()

    await client.send(Pattern(phases, intensities))
    reply = await client.submit(Pattern(phases, intensities))
    await reply
    # ANCHOR_END: api

    # ANCHOR: controller
    await client.store_phase_correction()
    await client.restore_phase_correction()
    await client.send(ConfigureFociGeometry())
    # ANCHOR_END: controller

    print(num_devices, firmware)


asyncio.run(main())
