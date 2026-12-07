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
        using var phases = geometry.PhaseBuffer();

        // ANCHOR: api
        Pattern.Plane(geometry, direction, wavelength, phases);
        // ANCHOR_END: api
    }
}
