using System;
using System.Numerics;
using Tixel;
using static Tixel.Units;

namespace DocSamples.GuideCustomPattern;

internal static class Sample
{
    internal static void Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });

        var target = geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm);
        var wavelength = Pattern.Wavelength(340.0f * m / s);

        // ANCHOR: api
        using var phases = geometry.PhaseBuffer();
        foreach (var device in geometry)
        {
            var slot = phases[device.Idx];
            var positions = device.Positions;
            for (var i = 0; i < positions.Length; i++)
            {
                var dist = Vector3.Distance(target, positions[i]);
                slot[i] = (Phase)(-dist / wavelength.Mm * 2.0f * MathF.PI * rad);
            }
        }

        using var intensities = geometry.IntensityBuffer();

        new Pattern(phases, intensities);
        // ANCHOR_END: api
    }
}
