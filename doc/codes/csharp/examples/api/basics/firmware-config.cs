using System;
using System.Threading.Tasks;
using Tixel;

namespace DocSamples.ApiBasicsFirmwareConfig;

internal static class Sample
{
    internal static async Task Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });
        using var client = await Client.OpenAsync(geometry, new TransportOption());

        // ANCHOR: api
        var config = new FirmwareConfig
        {
            FailsafeHostTimeout = TimeSpan.FromSeconds(1),
        };
        await client.SendAsync(new SetConfig(config));

        var configs = await client.SendAsync(new ReadConfig());
        // ANCHOR_END: api
    }
}
