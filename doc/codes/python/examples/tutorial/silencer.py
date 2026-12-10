import asyncio
import math

from tixel import Client, Duration, TransportOption
from tixel.commands import Clear, FixedCompletionTime, FociStm, FociStmOption, Pattern, SetSilencer, Synchronize
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, mm
from tixel.value import ControlPoints, Intensity, SamplingConfig
from tixel_pattern import IntensityBuffer


async def main() -> None:
    geometry = Geometry([Tixel()])
    with await Client.open(geometry, TransportOption()) as client:
        await client.send(Clear())
        await client.send(Synchronize())
        await client.send(SetSilencer())
        center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
        radius = 30.0

        # ANCHOR: disable
        def circle(n: int) -> list[ControlPoints]:
            return [
                ControlPoints(
                    center
                    + offset(
                        radius * math.cos(math.tau * i / n) * mm,
                        radius * math.sin(math.tau * i / n) * mm,
                        0.0 * mm,
                    )
                )
                for i in range(n)
            ]

        foci = circle(20)
        await client.send(
            [
                SetSilencer.disable(),
                FociStm(SamplingConfig(50.0 * Hz * len(foci)), foci, FociStmOption()),
            ]
        )
        # ANCHOR_END: disable

        # ANCHOR: workaround
        foci = circle(40)
        await client.send(
            [
                SetSilencer(
                    FixedCompletionTime(
                        intensity=Duration.from_micros(500),
                        phase=Duration.from_micros(500),
                        strict_mode=True,
                    )
                ),
                FociStm(SamplingConfig(50.0 * Hz * len(foci)), foci, FociStmOption()),
            ]
        )
        # ANCHOR_END: workaround

        silent = IntensityBuffer.from_array([[Intensity.MIN] * Tixel.NUM_TRANSDUCERS] * geometry.num_devices())
        await client.send(Pattern(geometry.phase_buffer(), silent))

        # ANCHOR: err
        foci = circle(40)
        await client.send(
            [
                SetSilencer(),
                FociStm(SamplingConfig(50.0 * Hz * len(foci)), foci, FociStmOption()),
            ]
        )
        # ANCHOR_END: err


asyncio.run(main())
