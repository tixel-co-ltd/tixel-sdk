import asyncio

from tixel import Client, TransportOption
from tixel.commands import Modulation, Pattern, SetSilencer, each
from tixel.geometry import Device, Geometry, Tixel, offset
from tixel.units import Hz, m, mm, s
from tixel.value import SamplingConfig
from tixel_modulation import SineOption, modulation_buffer, sine
from tixel_pattern import focus, wavelength


async def main() -> None:
    geometry = Geometry([Tixel(), Tixel()])
    option = TransportOption()
    client = await Client.open(geometry, option)

    wl = wavelength(340.0 * m / s)

    left_target = geometry.center() + offset(-40.0 * mm, 0.0 * mm, 150.0 * mm)
    intensities = geometry.intensity_buffer()
    left = geometry.phase_buffer()
    focus(geometry, left_target, wl, left)

    right_target = geometry.center() + offset(40.0 * mm, 0.0 * mm, 150.0 * mm)
    right = geometry.phase_buffer()
    focus(geometry, right_target, wl, right)

    modulation = modulation_buffer()
    sine(150 * Hz, SineOption(), SamplingConfig.FREQ_4K, modulation)

    # ANCHOR: api
    await client.send(SetSilencer())

    await client.send(Pattern(left, intensities))

    await client.send(
        [
            SetSilencer(),
            Pattern(left, intensities),
            Modulation(SamplingConfig.FREQ_4K, modulation),
        ]
    )
    # ANCHOR_END: api

    # ANCHOR: streaming
    pattern_reply = await client.submit(Pattern(left, intensities))
    modulation_reply = await client.submit(Modulation(SamplingConfig.FREQ_4K, modulation))
    await pattern_reply
    await modulation_reply
    # ANCHOR_END: streaming

    # ANCHOR: each
    await client.send(each(lambda device: Pattern(left, intensities) if device.idx() % 2 == 0 else Pattern(right, intensities)))
    # ANCHOR_END: each

    # ANCHOR: each_boxed
    def assign(device: Device) -> Pattern | SetSilencer:
        if device.idx() % 2 == 0:
            return Pattern(left, intensities)
        return SetSilencer()

    await client.send(each(assign))
    # ANCHOR_END: each_boxed


asyncio.run(main())
