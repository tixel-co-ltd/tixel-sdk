using System;
using System.Linq;
using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.TutorialBank;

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

        ControlPoints[] Circle(float radius, int n) => Enumerable.Range(0, n)
            .Select(i => 2.0f * MathF.PI * i / n)
            .Select(theta => (ControlPoints)(center + Offset(radius * MathF.Cos(theta) * mm, radius * MathF.Sin(theta) * mm, 0.0f * mm)))
            .ToArray();

        var config = new SamplingConfig(50.0f * Hz * 20.0f);

        // ANCHOR: switch
        var small = Circle(20.0f, 20);
        await client.SendAsync(new FociStm(config, small, new FociStmOption { Bank = PatternBank.B0 }));

        var large = Circle(40.0f, 20);
        await client.SendAsync(new FociStm(config, large, new FociStmOption { Bank = PatternBank.B1 }));
        // ANCHOR_END: switch

        using var empty = geometry.PhaseBuffer();
        using var silent = geometry.IntensityBuffer();
        silent.CopyFrom(Enumerable.Repeat(Intensity.Min.Value, geometry.NumTransducers).ToArray());
        await client.SendAsync(new Pattern(empty, silent));
        // HIDE
    }
}
// HIDE_END
