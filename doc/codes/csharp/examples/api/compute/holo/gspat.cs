using Tixel;
using Tixel.Holo;
using static Tixel.Units;
using static Tixel.Holo.HoloUnits;

namespace DocSamples.ApiComputeHoloGspat;

internal static class Sample
{
    internal static void Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });

        var center = geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm);
        var foci = new[]
        {
            new AmplitudeTarget(center + Offset(-30.0f * mm, 0.0f * mm, 0.0f * mm), 2.5e3f * Pa),
            new AmplitudeTarget(center + Offset(30.0f * mm, 0.0f * mm, 0.0f * mm), 2.5e3f * Pa),
        };

        var wavelength = Pattern.Wavelength(340.0f * m / s);
        uint repeat = 100;
        var constraint = IntensityConstraint.Clamp(Intensity.Min, Intensity.Max);
        var directivity = Directivity.Sphere;
        var mask = TransducerMask.AllEnabled;
        var option =
            // ANCHOR: option
            new GspatOption
            {
                Repeat = repeat,
                Constraint = constraint,
                Directivity = directivity,
                Mask = mask,
            }
            // ANCHOR_END: option
            ;
        using var phases = geometry.PhaseBuffer();
        using var intensities = geometry.IntensityBuffer();
        // ANCHOR: api
        Holo.Gspat(geometry, foci, wavelength, option, phases, intensities);
        // ANCHOR_END: api
    }
}
