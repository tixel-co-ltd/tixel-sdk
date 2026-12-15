using System;
using System.Threading;
using System.Threading.Tasks;
using Tixel;

// HIDE
namespace DocSamples.GuideFailsafe;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        using var client = await Client.OpenAsync(geometry, new TransportOption());

        // ANCHOR: config
        await client.SendAsync(new SetConfig(new FirmwareConfig
        {
            FailsafeHostTimeout = TimeSpan.FromMilliseconds(500),
            FailsafePtpUnlockTimeout = TimeSpan.FromSeconds(3),
        }));
        // ANCHOR_END: config

        // ANCHOR: keepalive
        using var cts = new CancellationTokenSource();
        var keepalive = Task.Run(async () =>
        {
            while (!cts.IsCancellationRequested)
            {
                await Task.Delay(TimeSpan.FromMilliseconds(100));
                using var timeout = new CancellationTokenSource(TimeSpan.FromMilliseconds(100));
                try
                {
                    await client.SendAsync(new ReadFirmwareVersion(), timeout.Token);
                }
                catch (Exception e) when (e is TixelException or OperationCanceledException)
                {
                    Console.WriteLine($"keepalive failed: {e.Message}");
                }
            }
        });
        // ANCHOR_END: keepalive

        // ANCHOR: release
        await client.SendAsync(new ReleaseFailsafe());
        // ANCHOR_END: release

        cts.Cancel();
        await keepalive;
        // HIDE
    }
}
// HIDE_END
