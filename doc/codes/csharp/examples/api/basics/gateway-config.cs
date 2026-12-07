using System;
using System.Threading.Tasks;
using Tixel;

namespace DocSamples.ApiBasicsGatewayConfig;

internal static class Sample
{
    internal static async Task Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });
        using var client = await Client.OpenAsync(geometry, new TransportOption());

        // ANCHOR: api
        var config = new GatewayConfig
        {
            FailsafeHostTimeout = TimeSpan.FromSeconds(1),
        };
        await client.SetConfigAsync(config);

        var configs = await client.ReadConfigAsync();
        // ANCHOR_END: api
    }
}
