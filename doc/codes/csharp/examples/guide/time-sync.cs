using System;
using System.Threading.Tasks;
using Tixel;

// HIDE
namespace DocSamples.GuideTimeSync;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice(), new TixelDevice() });
        using var client = await Client.OpenAsync(geometry, new TransportOption());

        // ANCHOR: synchronize
        try
        {
            await client.SendAsync(new Synchronize());
        }
        catch (TixelException e)
        {
            Console.WriteLine($"synchronize failed: {e.Message}");
        }
        // ANCHOR_END: synchronize
        // HIDE
    }
}
// HIDE_END
