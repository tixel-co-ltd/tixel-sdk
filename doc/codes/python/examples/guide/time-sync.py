import asyncio

from tixel import Client, TixelError, TransportOption
from tixel.geometry import Geometry, Tixel


async def main() -> None:
    geometry = Geometry([Tixel(), Tixel()])
    client = await Client.open(geometry, TransportOption())

    # ANCHOR: realign
    try:
        await client.realign()
    except TixelError as e:
        print(f"realign failed: {e}")
    # ANCHOR_END: realign


asyncio.run(main())
