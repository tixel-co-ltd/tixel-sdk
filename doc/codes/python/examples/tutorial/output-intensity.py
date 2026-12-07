import asyncio

import tixel_modulation as modulation
import tixel_pattern as pattern
from tixel import Client, TransportOption
from tixel.commands import Modulation, Pattern, SetSilencer
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, m, mm, s
from tixel.value import Intensity, SamplingConfig


async def main() -> None:
    geometry = Geometry([Tixel()])
    with await Client.open(geometry, TransportOption()) as client:
        target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
        wavelength = pattern.wavelength(340.0 * m / s)

        # ANCHOR: pattern_intensity
        emissions = geometry.pattern_buffer()
        pattern.focus(
            geometry,
            target,
            wavelength,
            pattern.FocusOption(intensity=Intensity(0x80)),
            emissions,
        )
        await client.send(Pattern(emissions))
        # ANCHOR_END: pattern_intensity

        # ANCHOR: modulation
        config = SamplingConfig.FREQ_4K
        mod = modulation.modulation_buffer()
        modulation.sine(
            200 * Hz,
            modulation.SineOption(amplitude=0xFF, offset=0x80),
            config,
            mod,
        )
        await client.send([SetSilencer(), Modulation(config, mod)])
        # ANCHOR_END: modulation

        await client.send(Pattern(geometry.pattern_buffer()))


asyncio.run(main())
