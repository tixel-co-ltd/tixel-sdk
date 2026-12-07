import asyncio

from tixel import Client, TransportOption
from tixel.geometry import Geometry, Tixel


async def main() -> None:
    geometry = Geometry([Tixel()])
    client = await Client.open(geometry, TransportOption())

    # ANCHOR: version
    gateway = await client.read_firmware_version()
    for unit, fw in enumerate(gateway):
        print(f"unit {unit}: gateway = {fw}")
    array = await client.read_array_firmware_version()
    for unit, devices in enumerate(array):
        for dev, fw in enumerate(devices):
            print(f"unit {unit} dev {dev}: array = {fw}")
    # ANCHOR_END: version


asyncio.run(main())
