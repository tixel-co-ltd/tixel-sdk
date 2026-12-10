import asyncio
import math

from tixel import Client, TransportOption
from tixel.commands import Clear, FociStm, FociStmOption, Pattern, SetSilencer, Synchronize
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, mm
from tixel.value import ControlPoints, Intensity, PatternBank, SamplingConfig
from tixel_pattern import IntensityBuffer


async def main() -> None:
    geometry = Geometry([Tixel()])
    with await Client.open(geometry, TransportOption()) as client:
        await client.send(Clear())
        await client.send(Synchronize())
        await client.send(SetSilencer())
        center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)

        def circle(radius: float) -> list[ControlPoints]:
            return [
                ControlPoints(
                    center
                    + offset(
                        radius * math.cos(math.tau * i / 20) * mm,
                        radius * math.sin(math.tau * i / 20) * mm,
                        0.0 * mm,
                    )
                )
                for i in range(20)
            ]

        config = SamplingConfig(50.0 * Hz * 20.0)

        # ANCHOR: switch
        small = circle(20.0)
        await client.send(FociStm(config, small, FociStmOption(bank=PatternBank.B0)))

        large = circle(40.0)
        await client.send(FociStm(config, large, FociStmOption(bank=PatternBank.B1)))
        # ANCHOR_END: switch

        silent = IntensityBuffer.from_array([[Intensity.MIN] * Tixel.NUM_TRANSDUCERS] * geometry.num_devices())
        await client.send(Pattern(geometry.phase_buffer(), silent))


asyncio.run(main())
