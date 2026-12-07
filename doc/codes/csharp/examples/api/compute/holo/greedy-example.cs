using System;
using System.Linq;
using Tixel;
using Tixel.Holo;
using static Tixel.Units;
using static Tixel.Holo.HoloUnits;

// HIDE
namespace DocSamples.ApiComputeHoloGreedyExample;

internal static class Sample
{
    internal static void Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });

        var order = Enumerable.Range(0, geometry.NumTransducers).Select(i => (uint)i).ToArray();
        Random.Shared.Shuffle(order);

        using var emissions = geometry.EmissionBuffer();
        foreach (var device in emissions)
        {
            for (var i = 0; i < device.NumTransducers; i++)
            {
                device[i] = new Emission(device[i].Phase, Intensity.Max);
            }
        }

        Holo.Greedy(
            geometry,
            new[]
            {
                new AmplitudeTarget(geometry.Center + Offset(-30.0f * mm, 0.0f * mm, 150.0f * mm), 2.5e3f * Pa),
                new AmplitudeTarget(geometry.Center + Offset(30.0f * mm, 0.0f * mm, 150.0f * mm), 2.5e3f * Pa),
            },
            Pattern.Wavelength(340.0f * m / s),
            order,
            new GreedyOption
            {
                PhaseQuantizationLevels = 16,
                Directivity = Directivity.Sphere,
            },
            emissions
        );
        // HIDE
    }
}
// HIDE_END
