using System.Threading.Tasks;
using Tixel;

// HIDE
namespace DocSamples.ApiCommandReleaseFailsafeExample;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        var option = new TransportOption();
        using var client = await Client.OpenAsync(geometry, option);

        await client.SendAsync(new ReleaseFailsafe());
        // HIDE
    }
}
// HIDE_END
