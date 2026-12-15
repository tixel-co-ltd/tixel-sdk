using System;
using System.Threading.Tasks;
using Tixel;

// HIDE
namespace DocSamples.GuideDiagnostics;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        using var client = await Client.OpenAsync(geometry, new TransportOption());

        // ANCHOR: version
        var versions = await client.SendAsync(new ReadFirmwareVersion());
        for (var device = 0; device < versions.Count; device++)
        {
            Console.WriteLine($"device {device}: firmware = {versions[device]}");
        }
        // ANCHOR_END: version
        // HIDE
    }
}
// HIDE_END
