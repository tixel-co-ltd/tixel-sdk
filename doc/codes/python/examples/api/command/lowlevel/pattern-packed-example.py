import asyncio

from tixel import Client, TransportOption
from tixel.commands import ActivatePatternBank, ConfigPattern, WritePatternPacked
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, m, mm, s
from tixel.value import LoopBehavior, PatternBank, SamplingConfig, TransitionMode
from tixel_pattern import focus, wavelength


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        wl = wavelength(340.0 * m / s)
        phases = []
        for x in [-30.0, -10.0, 10.0, 30.0]:
            buffer = geometry.phase_buffer()
            focus(
                geometry,
                geometry.center() + offset(x * mm, 0.0 * mm, 150.0 * mm),
                wl,
                buffer,
            )
            phases.append(buffer)
        intensities = geometry.intensity_buffer()

        bank = PatternBank.B0

        await client.send(
            [
                WritePatternPacked(
                    bank=bank,
                    index=index,
                    phases=p,
                    intensities=intensities,
                )
                for index, p in enumerate(phases)
            ]
        )
        await client.send(
            ConfigPattern(
                bank=bank,
                config=SamplingConfig(1.0 * Hz * len(phases)),
                size=len(phases),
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
