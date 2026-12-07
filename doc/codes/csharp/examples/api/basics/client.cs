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

        using var phases = geometry.PhaseBuffer();
        using var intensities = geometry.IntensityBuffer();
        // ANCHOR: api
        var numDevices = client.NumDevices;
        var clientGeometry = client.Geometry;

        var firmware = await client.ReadFirmwareVersionAsync();
        var arrayFirmware = await client.ReadArrayFirmwareVersionAsync();

        await client.SendAsync(new Pattern(phases, intensities));
        await client.SendStreamingAsync(new Pattern(phases, intensities));
        // ANCHOR_END: api

        // ANCHOR: controller
        await client.StorePhaseCorrectionAsync();
        await client.RestorePhaseCorrectionAsync();
        await client.SendAsync(new ConfigureFociGeometry());
        // ANCHOR_END: controller
    }
}
