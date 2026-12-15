import asyncio

from tixel import Client, Duration, FirmwareConfig, TransportOption
from tixel.commands import ReadConfig, SetConfig
from tixel.geometry import Geometry, Tixel


async def main() -> None:
    geometry = Geometry([Tixel()])
    client = await Client.open(geometry, TransportOption())

    # ANCHOR: api
    config = FirmwareConfig(failsafe_host_timeout=Duration.from_secs(1))
    await client.send(SetConfig(config))

    configs = await client.send(ReadConfig())
    # ANCHOR_END: api

    print(configs)


asyncio.run(main())
