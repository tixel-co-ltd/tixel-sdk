using System.Threading.Tasks;
using Tixel;

namespace DocSamples.ApiBasicsClient;

internal static class Sample
{
    internal static async Task Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });
        var option = new TransportOption();
        // ANCHOR: open
        using var client = await Client.OpenAsync(geometry, option);
        // ANCHOR_END: open

        using var emissions = geometry.EmissionBuffer();
        // ANCHOR: api
        var numDevices = client.NumDevices;
        var clientGeometry = client.Geometry;

        var firmware = await client.ReadFirmwareVersionAsync();
        var arrayFirmware = await client.ReadArrayFirmwareVersionAsync();

        await client.SendAsync(new Pattern(emissions));
        await client.SendStreamingAsync(new Pattern(emissions));
        // ANCHOR_END: api

        // ANCHOR: controller
        await client.StorePhaseCorrectionAsync();
        await client.RestorePhaseCorrectionAsync();
        await client.SendAsync(new ConfigureFociGeometry());
        // ANCHOR_END: controller
    }
}
