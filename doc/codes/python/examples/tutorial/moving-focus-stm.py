import asyncio

from tixel import Client, TransportOption
from tixel.commands import Clear, FociStm, FociStmOption, Pattern, SetSilencer, Synchronize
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
            silent = IntensityBuffer.from_array([[Intensity.MIN] * Tixel.NUM_TRANSDUCERS] * geometry.num_devices())
            await client.send(Pattern(geometry.phase_buffer(), silent))


asyncio.run(main())
