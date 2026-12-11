import asyncio

from tixel import Client, TransportOption
from tixel.geometry import Geometry, Tixel


async def main() -> None:
    geometry = Geometry([Tixel()])
    client = await Client.open(geometry, TransportOption())

    # ANCHOR: version
    versions = await client.read_firmware_version()
    for device, fw in enumerate(versions):
        print(f"device {device}: firmware = {fw}")
    # ANCHOR_END: version


asyncio.run(main())
