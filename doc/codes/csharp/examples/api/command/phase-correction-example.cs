using System.Threading.Tasks;
using Tixel;

// HIDE
namespace DocSamples.ApiCommandPhaseCorrectionExample;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        var option = new TransportOption();
        using var client = await Client.OpenAsync(geometry, option);

        using var phases = geometry.PhaseBuffer();

        await client.SendAsync(new SetPhaseCorrection(phases));
        // ANCHOR: store
        await client.StorePhaseCorrectionAsync();
        await client.InitArraysAsync();
        // ANCHOR_END: store

        // ANCHOR: restore
        await client.RestorePhaseCorrectionAsync();
        // ANCHOR_END: restore
        // HIDE
    }
}
// HIDE_END
