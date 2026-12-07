using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiCommandPatternExample;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        var option = new TransportOption();
        using var client = await Client.OpenAsync(geometry, option);

        using var emissions = geometry.EmissionBuffer();
        Pattern.Focus(
            geometry,
            geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm),
            Pattern.Wavelength(340.0f * m / s),
            emissions
        );

        await client.SendAsync(new Pattern(emissions));

        using var empty = geometry.EmissionBuffer();
        await client.SendAsync(new Pattern(empty));
        // HIDE
    }
}
// HIDE_END
