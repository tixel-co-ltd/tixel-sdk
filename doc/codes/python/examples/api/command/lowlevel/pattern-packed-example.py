import asyncio

from tixel import Client, TransportOption
from tixel.commands import ActivatePatternBank, ConfigPattern, WritePatternPacked
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, m, mm, s
from tixel.value import LoopBehavior, PatternBank, SamplingConfig, TransitionMode
from tixel_pattern import FocusOption, focus, wavelength


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        wl = wavelength(340.0 * m / s)
        samples = []
        for x in [-30.0, -10.0, 10.0, 30.0]:
            buffer = geometry.pattern_buffer()
            focus(
                geometry,
                geometry.center() + offset(x * mm, 0.0 * mm, 150.0 * mm),
                wl,
                FocusOption(),
                buffer,
            )
            samples.append(buffer)

        bank = PatternBank.B0

        await client.send(
            [
                WritePatternPacked(
                    bank=bank,
                    index=index,
                    emissions=emissions,
                )
                for index, emissions in enumerate(samples)
            ]
        )
        await client.send(
            ConfigPattern(
                bank=bank,
                config=SamplingConfig(1.0 * Hz * len(samples)),
                size=len(samples),
                loop_behavior=LoopBehavior.Infinite,
            )
        )
        await client.send(
            ActivatePatternBank(
                bank=bank,
                transition_mode=TransitionMode.Immediate,
            )
        )


asyncio.run(main())
