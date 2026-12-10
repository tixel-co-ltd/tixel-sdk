import asyncio
import math

from tixel import Client, TransportOption
from tixel.commands import Clear, FociStm, FociStmOption, Pattern, SetSilencer, Synchronize
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, mm
from tixel.value import ControlPoints, Intensity, LoopBehavior, PatternBank, SamplingConfig, TransitionMode
from tixel_pattern import IntensityBuffer


async def main() -> None:
    geometry = Geometry([Tixel()])
    with await Client.open(geometry, TransportOption()) as client:
        await client.send(Clear())
        await client.send(Synchronize())
        await client.send(SetSilencer())
        center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
        foci = [
            ControlPoints(
                center
                + offset(
                    30.0 * math.cos(math.tau * i / 20) * mm,
                    30.0 * math.sin(math.tau * i / 20) * mm,
                    0.0 * mm,
                )
            )
            for i in range(20)
        ]
        config = SamplingConfig(50.0 * Hz * len(foci))

        # ANCHOR: infinite
        await client.send(FociStm(config, foci, FociStmOption()))
        # ANCHOR_END: infinite

        # ANCHOR: finite
        await client.send(
            FociStm(
                config,
                foci,
                FociStmOption(
                    bank=PatternBank.B1,
                    loop_behavior=LoopBehavior.Finite(3),
                    transition_mode=TransitionMode.SyncIdx,
                ),
            )
        )
        # ANCHOR_END: finite

        silent = IntensityBuffer.from_array([[Intensity.MIN] * Tixel.NUM_TRANSDUCERS] * geometry.num_devices())
        await client.send(Pattern(geometry.phase_buffer(), silent))


asyncio.run(main())
