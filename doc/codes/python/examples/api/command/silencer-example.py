import asyncio

from tixel import Client, TransportOption
from tixel.commands import SetSilencer
from tixel.geometry import Geometry, Tixel


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        await client.send(SetSilencer())


asyncio.run(main())
