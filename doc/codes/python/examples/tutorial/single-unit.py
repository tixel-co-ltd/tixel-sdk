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
        phases = geometry.phase_buffer()
        intensities = geometry.intensity_buffer()
        pattern.focus(geometry, target, wavelength, phases)

        config = SamplingConfig.FREQ_4K
        mod = modulation.modulation_buffer()
        modulation.sine(
            200 * Hz,
            modulation.SineOption(),
            config,
            mod,
        )

        await client.send(
            [
                Pattern(phases, intensities),
                Modulation(config, mod),
            ]
        )

        try:
            await asyncio.Event().wait()
        finally:
            silent = pattern.IntensityBuffer.from_array([[Intensity.MIN] * Tixel.NUM_TRANSDUCERS] * geometry.num_devices())
            await client.send(Pattern(geometry.phase_buffer(), silent))


asyncio.run(main())
