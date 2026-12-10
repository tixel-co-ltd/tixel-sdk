using System;
using System.Linq;
using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.TutorialOutputIntensity;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        using var client = await Client.OpenAsync(geometry, new TransportOption());
        await client.SendAsync(new Clear());
        await client.SendAsync(new Synchronize());
        await client.SendAsync(new SetSilencer());

        var target = geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm);
        var wavelength = Pattern.Wavelength(340.0f * m / s);

        // ANCHOR: pattern_intensity
        using var phases = geometry.PhaseBuffer();
        Pattern.Focus(geometry, target, wavelength, phases);
        using var intensities = geometry.IntensityBuffer();
        intensities.CopyFrom(Enumerable.Repeat(new Intensity(0x80).Value, geometry.NumTransducers).ToArray());
        await client.SendAsync(new Pattern(phases, intensities));
        // ANCHOR_END: pattern_intensity

        // ANCHOR: modulation
        var config = SamplingConfig.Freq4k;
        using var mod = Modulation.ModulationBuffer();
        Modulation.Sine(
            200 * Hz,
            new SineOption { Amplitude = 0xFF, Offset = 0x80 },
            config,
            mod
        );
        await client.SendAsync(new Modulation(config, mod));
        // ANCHOR_END: modulation

        using var empty = geometry.PhaseBuffer();
        using var silent = geometry.IntensityBuffer();
        silent.CopyFrom(Enumerable.Repeat(Intensity.Min.Value, geometry.NumTransducers).ToArray());
        await client.SendAsync(new Pattern(empty, silent));
        // HIDE
    }
}
// HIDE_END
