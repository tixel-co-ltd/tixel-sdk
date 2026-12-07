using System;
using System.Linq;
using Tixel;
using Tixel.Holo;
using static Tixel.Units;
using static Tixel.Holo.HoloUnits;

namespace DocSamples.ApiComputeHoloGreedy;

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
        byte phaseQuantizationLevels = 16;
        var directivity = Directivity.Sphere;
        var option =
            // ANCHOR: option
            new GreedyOption
            {
                PhaseQuantizationLevels = phaseQuantizationLevels,
                Directivity = directivity,
            }
            // ANCHOR_END: option
            ;
        var order = Enumerable.Range(0, geometry.NumTransducers).Select(i => (uint)i).ToArray();
        Random.Shared.Shuffle(order);
        using var dst = geometry.EmissionBuffer();
        foreach (var device in dst)
        {
            for (var i = 0; i < device.NumTransducers; i++)
            {
                device[i] = new Emission(device[i].Phase, Intensity.Max);
            }
        }
        // ANCHOR: api
        Holo.Greedy(geometry, foci, wavelength, order, option, dst);
        // ANCHOR_END: api
    }
}
