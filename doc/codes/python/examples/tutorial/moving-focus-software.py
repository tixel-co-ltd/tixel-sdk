import asyncio

import tixel_pattern as pattern
from tixel import Client, TransportOption
from tixel.commands import Clear, Pattern, SetSilencer, Synchronize
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s


async def main() -> None:
    geometry = Geometry([Tixel()])
    with await Client.open(geometry, TransportOption()) as client:
        await client.send(Clear())
        await client.send(Synchronize())
        await client.send(SetSilencer())
        center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
        wavelength = pattern.wavelength(340.0 * m / s)

        # ANCHOR: loop
        phases = geometry.phase_buffer()
        intensities = geometry.intensity_buffer()
        while True:
            for sign in [1.0, -1.0]:
                target = center + offset((sign * 20.0) * mm, 0.0 * mm, 0.0 * mm)
                pattern.focus(
                    geometry,
                    target,
                    wavelength,
                    phases,
                )
                await client.send(Pattern(phases, intensities))
                await asyncio.sleep(1.0)
        # ANCHOR_END: loop


asyncio.run(main())
