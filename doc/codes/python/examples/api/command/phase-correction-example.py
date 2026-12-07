import asyncio

from tixel import Client, TransportOption
from tixel.commands import SetPhaseCorrection
from tixel.geometry import Geometry, Tixel


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        phases = geometry.phase_buffer()

        await client.send(SetPhaseCorrection(phases))
        # ANCHOR: store
        await client.store_phase_correction()
        await client.init_arrays()
        # ANCHOR_END: store

        # ANCHOR: restore
        await client.restore_phase_correction()
        # ANCHOR_END: restore


asyncio.run(main())
