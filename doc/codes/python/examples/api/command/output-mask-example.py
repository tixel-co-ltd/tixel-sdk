import asyncio

from tixel import Client, TransportOption
from tixel.commands import SetOutputMask
from tixel.geometry import Geometry, Tixel


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        masks = [bytearray(mask) for mask in geometry.output_mask_buffer()]
        for mask, device in zip(masks, geometry):
            for i, position in enumerate(device.positions()):
                if position[0] > device.center()[0]:
                    mask[i] = 0x80

        await client.send(SetOutputMask(masks))


asyncio.run(main())
