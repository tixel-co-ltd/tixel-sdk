using System;
using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiCommandPatternStmExample;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        var option = new TransportOption();
        using var client = await Client.OpenAsync(geometry, option);

        var center = geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm);
        var wavelength = Pattern.Wavelength(340.0f * m / s);
        var phases = new PhaseBuffer[200];
        var intensities = new IntensityBuffer[phases.Length];
        for (var i = 0; i < phases.Length; i++)
        {
            var theta = 2.0f * MathF.PI * i / phases.Length;
            var target = center + Offset(30.0f * MathF.Cos(theta) * mm, 30.0f * MathF.Sin(theta) * mm, 0.0f * mm);
            phases[i] = geometry.PhaseBuffer();
            intensities[i] = geometry.IntensityBuffer();
            Pattern.Focus(geometry, target, wavelength, phases[i]);
        }

        await client.SendStreamingAsync(new PatternStm(
            new SamplingConfig(1.0f * Hz * phases.Length),
            phases,
            intensities,
            new PatternStmOption()
        ));
        // HIDE
    }
}
// HIDE_END
