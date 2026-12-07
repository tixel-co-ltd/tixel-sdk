using System.Numerics;
using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiComputePatternBessel;

internal static class Sample
{
    internal static void Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });

        var apex = geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm);
        var direction = Vector3.UnitZ;
        var theta = 18.0f * deg;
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
        Pattern.Bessel(geometry, apex, direction, theta, wavelength, dst, option);
        // ANCHOR_END: api
    }
}
