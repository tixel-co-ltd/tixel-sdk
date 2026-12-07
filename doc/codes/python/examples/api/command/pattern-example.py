import asyncio

from tixel import Client, TransportOption
from tixel.commands import Pattern
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel.value import Intensity
from tixel_pattern import IntensityBuffer, focus, wavelength


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        phases = geometry.phase_buffer()
        intensities = geometry.intensity_buffer()
        focus(
            geometry,
            geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm),
            wavelength(340.0 * m / s),
            phases,
        )

        await client.send(Pattern(phases, intensities))

        silent = IntensityBuffer.from_array([[Intensity.MIN] * Tixel.NUM_TRANSDUCERS] * geometry.num_devices())
        await client.send(Pattern(geometry.phase_buffer(), silent))


asyncio.run(main())
