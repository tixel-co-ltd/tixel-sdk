using System.Numerics;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiComputePatternPlaneExample;

internal static class Sample
{
    internal static void Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });

        using var phases = geometry.PhaseBuffer();

        Pattern.Plane(
            geometry,
            Vector3.UnitZ,
            Pattern.Wavelength(340.0f * m / s),
            phases
        );
        // HIDE
    }
}
// HIDE_END
