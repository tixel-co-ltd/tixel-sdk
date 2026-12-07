using Tixel;
using Tixel.Holo;
using static Tixel.Units;
using static Tixel.Holo.HoloUnits;

// HIDE
namespace DocSamples.ApiComputeHoloGspatExample;

internal static class Sample
{
    internal static void Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });

        using var phases = geometry.PhaseBuffer();
        using var intensities = geometry.IntensityBuffer();

        Holo.Gspat(
            geometry,
            new[]
            {
                new AmplitudeTarget(geometry.Center + Offset(-30.0f * mm, 0.0f * mm, 150.0f * mm), 2.5e3f * Pa),
                new AmplitudeTarget(geometry.Center + Offset(30.0f * mm, 0.0f * mm, 150.0f * mm), 2.5e3f * Pa),
            },
            Pattern.Wavelength(340.0f * m / s),
            new GspatOption
            {
                Repeat = 100,
                Constraint = IntensityConstraint.Clamp(Intensity.Min, Intensity.Max),
                Directivity = Directivity.Sphere,
                Mask = TransducerMask.AllEnabled,
            },
            phases,
            intensities
        );
        // HIDE
    }
}
// HIDE_END
