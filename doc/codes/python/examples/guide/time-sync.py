import asyncio

from tixel import Client, TixelError, TransportOption
from tixel.commands import Synchronize
from tixel.geometry import Geometry, Tixel


async def main() -> None:
    geometry = Geometry([Tixel(), Tixel()])
    client = await Client.open(geometry, TransportOption())

    # ANCHOR: synchronize
    try:
        await client.send(Synchronize())
    except TixelError as e:
        print(f"synchronize failed: {e}")
    # ANCHOR_END: synchronize


asyncio.run(main())
