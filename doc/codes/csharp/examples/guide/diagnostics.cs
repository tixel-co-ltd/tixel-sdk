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
        var gateway = await client.ReadFirmwareVersionAsync();
        for (var unit = 0; unit < gateway.Count; unit++)
        {
            Console.WriteLine($"unit {unit}: gateway = {gateway[unit][0]}");
        }
        var array = await client.ReadArrayFirmwareVersionAsync();
        for (var unit = 0; unit < array.Count; unit++)
        {
            for (var dev = 0; dev < array[unit].Count; dev++)
            {
                Console.WriteLine($"unit {unit} dev {dev}: array = {array[unit][dev]}");
            }
        }
        // ANCHOR_END: version
        // HIDE
    }
}
// HIDE_END
