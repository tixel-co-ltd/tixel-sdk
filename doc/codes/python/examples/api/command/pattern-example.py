import asyncio

from tixel import Client, TransportOption
from tixel.commands import Pattern
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel_pattern import FocusOption, focus, wavelength


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        emissions = geometry.pattern_buffer()
        focus(
            geometry,
            geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm),
            wavelength(340.0 * m / s),
            FocusOption(),
            emissions,
        )

        await client.send(Pattern(emissions))

        await client.send(Pattern(geometry.pattern_buffer()))


asyncio.run(main())
