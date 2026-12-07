import asyncio

from tixel import Client, TransportOption
from tixel.commands import ActivateModulationBank, ConfigModulation, WriteModulationBuffer
from tixel.geometry import Geometry, Tixel
from tixel.units import Hz
from tixel.value import LoopBehavior, ModulationBank, SamplingConfig, TransitionMode
from tixel_modulation import SineOption, modulation_buffer, sine


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        data = modulation_buffer()
        sine(150 * Hz, SineOption(), SamplingConfig.FREQ_4K, data)

        bank = ModulationBank.B1

        await client.send(
            WriteModulationBuffer(
                bank=bank,
                offset=0,
                data=data,
            )
        )
        await client.send(
            ConfigModulation(
                bank=bank,
                config=SamplingConfig.FREQ_4K,
                size=len(data),
                loop_behavior=LoopBehavior.Infinite,
            )
        )
        await client.send(
            ActivateModulationBank(
                bank=bank,
                transition_mode=TransitionMode.Immediate,
            )
        )


asyncio.run(main())
