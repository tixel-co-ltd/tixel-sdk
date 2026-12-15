import asyncio

from tixel import Client, TransportOption
from tixel.commands import (
    RestorePhaseCorrection,
    SetPhaseCorrection,
    StorePhaseCorrection,
    Synchronize,
)
from tixel.geometry import Geometry, Tixel


async def main() -> None:
    geometry = Geometry([Tixel()])
    option = TransportOption()
    with await Client.open(geometry, option) as client:
        phases = geometry.phase_buffer()

        await client.send(SetPhaseCorrection(phases))
        # ANCHOR: store
        await client.send(StorePhaseCorrection())
        await client.send(Synchronize())
        # ANCHOR_END: store

        # ANCHOR: restore
        await client.send(RestorePhaseCorrection())
        # ANCHOR_END: restore


asyncio.run(main())
