import asyncio
import math

from tixel import Client, TransportOption
from tixel.commands import FociStm, FociStmOption
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, mm
from tixel.value import ControlPoints, SamplingConfig


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
        points = [
            ControlPoints(
                center
                + offset(
                    30.0 * math.cos(2.0 * math.pi * i / 200) * mm,
                    30.0 * math.sin(2.0 * math.pi * i / 200) * mm,
                    0.0 * mm,
                )
            )
            for i in range(200)
        ]

        await client.send(
            FociStm(
                SamplingConfig(1.0 * Hz * len(points)),
                points,
                FociStmOption(),
            )
        )


asyncio.run(main())
