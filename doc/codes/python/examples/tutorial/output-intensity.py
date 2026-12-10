import asyncio

import tixel_modulation as modulation
import tixel_pattern as pattern
from tixel import Client, TransportOption
from tixel.commands import Clear, Modulation, Pattern, SetSilencer, Synchronize
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, m, mm, s
from tixel.value import Intensity, SamplingConfig


async def main() -> None:
    geometry = Geometry([Tixel()])
    with await Client.open(geometry, TransportOption()) as client:
        await client.send(Clear())
        await client.send(Synchronize())
        await client.send(SetSilencer())
        target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
        wavelength = pattern.wavelength(340.0 * m / s)

        # ANCHOR: pattern_intensity
        phases = geometry.phase_buffer()
        pattern.focus(geometry, target, wavelength, phases)
        intensities = pattern.IntensityBuffer.from_array(
            [[Intensity(0x80)] * Tixel.NUM_TRANSDUCERS] * geometry.num_devices()
        )
        await client.send(Pattern(phases, intensities))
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
        await client.send(Modulation(config, mod))
        # ANCHOR_END: modulation

        silent = pattern.IntensityBuffer.from_array([[Intensity.MIN] * Tixel.NUM_TRANSDUCERS] * geometry.num_devices())
        await client.send(Pattern(geometry.phase_buffer(), silent))


asyncio.run(main())
