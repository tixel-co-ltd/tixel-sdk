using System.Numerics;
using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiComputePatternPlane;

internal static class Sample
{
    internal static void Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });

        var direction = Vector3.UnitZ;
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
        Pattern.Plane(geometry, direction, wavelength, dst, option);
        // ANCHOR_END: api
    }
}
