using Tixel;
using Tixel.Holo;
using static Tixel.Units;
using static Tixel.Holo.HoloUnits;

// HIDE
namespace DocSamples.ApiComputeHoloNaiveExample;

internal static class Sample
{
    internal static void Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });

        using var emissions = geometry.EmissionBuffer();

        Holo.Naive(
            geometry,
            new[]
            {
                new AmplitudeTarget(geometry.Center + Offset(-30.0f * mm, 0.0f * mm, 150.0f * mm), 2.5e3f * Pa),
                new AmplitudeTarget(geometry.Center + Offset(30.0f * mm, 0.0f * mm, 150.0f * mm), 2.5e3f * Pa),
            },
            Pattern.Wavelength(340.0f * m / s),
            new NaiveOption
            {
                Constraint = IntensityConstraint.Clamp(Intensity.Min, Intensity.Max),
                Directivity = Directivity.Sphere,
                Mask = TransducerMask.AllEnabled,
            },
            emissions
        );
        // HIDE
    }
}
// HIDE_END
