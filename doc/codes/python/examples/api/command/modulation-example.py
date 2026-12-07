import asyncio

from tixel import Client, TransportOption
from tixel.commands import Modulation
from tixel.geometry import Geometry, Tixel
from tixel.units import Hz
from tixel.value import SamplingConfig
from tixel_modulation import SineOption, modulation_buffer, sine


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        config = SamplingConfig.FREQ_4K
        data = modulation_buffer()
        sine(150 * Hz, SineOption(), config, data)

        await client.send(Modulation(config, data))


asyncio.run(main())
