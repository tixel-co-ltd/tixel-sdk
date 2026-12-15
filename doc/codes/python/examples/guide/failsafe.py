import asyncio

from tixel import Client, Duration, FirmwareConfig, TixelError, TransportOption
from tixel.commands import ReadFirmwareVersion, ReleaseFailsafe, SetConfig
from tixel.geometry import Geometry, Tixel


async def main() -> None:
    geometry = Geometry([Tixel()])
    client = await Client.open(geometry, TransportOption())

    # ANCHOR: config
    await client.send(
        SetConfig(
            FirmwareConfig(
                failsafe_host_timeout=Duration.from_millis(500),
                failsafe_ptp_unlock_timeout=Duration.from_secs(3),
            )
        )
    )
    # ANCHOR_END: config

    # ANCHOR: keepalive
    async def keepalive_loop() -> None:
        while True:
            await asyncio.sleep(0.1)
            try:
                await asyncio.wait_for(client.send(ReadFirmwareVersion()), timeout=0.1)
            except (TixelError, TimeoutError) as e:
                print(f"keepalive failed: {e!r}")

    keepalive = asyncio.create_task(keepalive_loop())
    # ANCHOR_END: keepalive

    # ANCHOR: release
    await client.send(ReleaseFailsafe())
    # ANCHOR_END: release

    keepalive.cancel()


asyncio.run(main())
