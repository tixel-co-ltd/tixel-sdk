import asyncio

from tixel import Client, TransportOption
from tixel.commands import SetPulseWidthTable
from tixel.geometry import Geometry, Tixel
from tixel.value import PulseWidth


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        table = SetPulseWidthTable.empty_table()
        for i in range(len(table)):
            table[i] = PulseWidth.from_duty(i / 255.0 / 2.0)

        await client.send(SetPulseWidthTable(table))


asyncio.run(main())
