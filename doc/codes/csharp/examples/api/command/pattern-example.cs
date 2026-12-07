using System.Threading.Tasks;
using System.Linq;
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

        using var phases = geometry.PhaseBuffer();
        using var intensities = geometry.IntensityBuffer();
        Pattern.Focus(
            geometry,
            geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm),
            Pattern.Wavelength(340.0f * m / s),
            phases
        );

        await client.SendAsync(new Pattern(phases, intensities));

        using var empty = geometry.PhaseBuffer();
        using var silent = geometry.IntensityBuffer();
        silent.CopyFrom(Enumerable.Repeat(Intensity.Min.Value, geometry.NumTransducers).ToArray());
        await client.SendAsync(new Pattern(empty, silent));
        // HIDE
    }
}
// HIDE_END
