import asyncio
import math

from tixel import Client, TransportOption
from tixel.geometry import Geometry, Tixel


async def main() -> None:
    # ANCHOR: translation
    geometry = Geometry(
        [
            Tixel([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
            Tixel([Tixel.DEVICE_WIDTH, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
        ]
    )
    # ANCHOR_END: translation

    # ANCHOR: global
    Geometry(
        [
            Tixel([-Tixel.DEVICE_WIDTH, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
            Tixel([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
        ]
    )
    # ANCHOR_END: global

    # ANCHOR: rotation
    Geometry(
        [
            Tixel([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
            Tixel(
                [0.0, 0.0, Tixel.DEVICE_WIDTH],
                [math.cos(math.pi / 4), 0.0, math.sin(math.pi / 4), 0.0],
            ),
        ]
    )
    # ANCHOR_END: rotation

    # ANCHOR: realign
    client = await Client.open(geometry, TransportOption())
    await client.realign()
    # ANCHOR_END: realign


asyncio.run(main())
