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

        // ANCHOR: realign
        try
        {
            await client.RealignAsync();
        }
        catch (TixelException e)
        {
            Console.WriteLine($"realign failed: {e.Message}");
        }
        // ANCHOR_END: realign
        // HIDE
    }
}
// HIDE_END
