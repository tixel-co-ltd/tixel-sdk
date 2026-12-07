using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiComputePatternFocusExample;

internal static class Sample
{
    internal static void Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });

        using var emissions = geometry.EmissionBuffer();

        Pattern.Focus(
            geometry,
            geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm),
            Pattern.Wavelength(340.0f * m / s),
            emissions
        );
        // HIDE
    }
}
// HIDE_END
