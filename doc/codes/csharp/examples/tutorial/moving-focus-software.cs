using System;
using System.Linq;
using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.TutorialMovingFocusSoftware;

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

        var center = geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm);
        var wavelength = Pattern.Wavelength(340.0f * m / s);

        // ANCHOR: loop
        using var phases = geometry.PhaseBuffer();
        using var intensities = geometry.IntensityBuffer();
        while (true)
        {
            foreach (var sign in new[] { 1.0f, -1.0f })
            {
                var target = center + Offset(sign * 20.0f * mm, 0.0f * mm, 0.0f * mm);
                Pattern.Focus(geometry, target, wavelength, phases);
                await client.SendAsync(new Pattern(phases, intensities));
                await Task.Delay(TimeSpan.FromSeconds(1));
            }
        }
        // ANCHOR_END: loop
        // HIDE
    }
}
// HIDE_END
