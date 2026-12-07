using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiComputePatternFocus;

internal static class Sample
{
    internal static void Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });

        var target = geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm);
        var wavelength = Pattern.Wavelength(340.0f * m / s);
        var intensity = Intensity.Max;
        var phaseOffset = Phase.Zero;
        var option =
            // ANCHOR: option
            new EmissionOption(
                intensity: intensity,
                phaseOffset: phaseOffset
            )
            // ANCHOR_END: option
            ;
        using var dst = geometry.EmissionBuffer();

        // ANCHOR: api
        Pattern.Focus(geometry, target, wavelength, dst, option);
        // ANCHOR_END: api
    }
}
