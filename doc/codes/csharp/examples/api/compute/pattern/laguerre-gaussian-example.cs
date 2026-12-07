using System.Numerics;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiComputePatternLaguerreGaussianExample;

internal static class Sample
{
    internal static void Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });

        using var phases = geometry.PhaseBuffer();
        using var intensities = geometry.IntensityBuffer();

        var target = geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm);
        var option = new LaguerreGaussianOption(p: 0, l: 1, waist: 10.0f * mm);
        var wavelength = Pattern.Wavelength(340.0f * m / s);
        Pattern.LaguerreGaussianPhase(
            geometry,
            target,
            Vector3.UnitZ,
            option,
            wavelength,
            phases
        );
        Pattern.LaguerreGaussianIntensity(
            geometry,
            target,
            Vector3.UnitZ,
            option,
            wavelength,
            intensities
        );
        // HIDE
    }
}
// HIDE_END
