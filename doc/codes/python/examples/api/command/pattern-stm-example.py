import asyncio
import math

from tixel import Client, TransportOption
from tixel.commands import PatternStm, PatternStmOption
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, m, mm, s
from tixel.value import SamplingConfig
from tixel_pattern import FocusOption, focus, wavelength


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
        wl = wavelength(340.0 * m / s)
        samples = []
        for i in range(200):
            theta = 2.0 * math.pi * i / 200
            target = center + offset(30.0 * math.cos(theta) * mm, 30.0 * math.sin(theta) * mm, 0.0 * mm)
            buffer = geometry.pattern_buffer()
            focus(geometry, target, wl, FocusOption(), buffer)
            samples.append(buffer)

        await client.send_streaming(
            PatternStm(
                SamplingConfig(1.0 * Hz * len(samples)),
                samples,
                PatternStmOption(),
            )
        )


asyncio.run(main())
