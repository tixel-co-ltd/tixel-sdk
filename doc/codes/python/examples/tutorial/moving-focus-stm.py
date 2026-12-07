import asyncio

from tixel import Client, TransportOption
from tixel.commands import FociStm, FociStmOption, Pattern
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, mm
from tixel.value import ControlPoints, SamplingConfig


async def main() -> None:
    geometry = Geometry([Tixel()])
    with await Client.open(geometry, TransportOption()) as client:
        center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)

        # ANCHOR: stm
        points = [
            ControlPoints(center + offset(20.0 * mm, 0.0 * mm, 0.0 * mm)),
            ControlPoints(center + offset(-20.0 * mm, 0.0 * mm, 0.0 * mm)),
        ]
        config = SamplingConfig(1.0 * Hz)
        await client.send(FociStm(config, points, FociStmOption()))
        # ANCHOR_END: stm

        try:
            await asyncio.Event().wait()
        finally:
            await client.send(Pattern(geometry.pattern_buffer()))


asyncio.run(main())
