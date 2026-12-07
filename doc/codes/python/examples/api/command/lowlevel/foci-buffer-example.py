import asyncio
import math

from tixel import Client, TransportOption
from tixel.commands import ActivatePatternBank, ConfigFociPattern, ConfigPattern, WriteFociBuffer
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, m, mm, s
from tixel.value import ControlPoints, LoopBehavior, PatternBank, SamplingConfig, TransitionMode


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

        bank = PatternBank.B0

        await client.send(
            ConfigFociPattern(
                num_foci=1,
                coord_shift=0,
                sound_speed=340.0 * m / s,
            )
        )
        await client.send(
            WriteFociBuffer(
                bank=bank,
                start_index=0,
                points=points,
            )
        )
        await client.send(
            ConfigPattern(
                bank=bank,
                config=SamplingConfig(1.0 * Hz * len(points)),
                size=len(points),
                loop_behavior=LoopBehavior.Infinite,
            )
        )
        await client.send(
            ActivatePatternBank(
                bank=bank,
                transition_mode=TransitionMode.Immediate,
            )
        )


asyncio.run(main())
