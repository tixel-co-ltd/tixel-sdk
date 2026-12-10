using System;
using System.Linq;
using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.TutorialSilencer;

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
        var radius = 30.0f;

        // ANCHOR: disable
        ControlPoints[] Circle(float radius, int n) => Enumerable.Range(0, n)
            .Select(i => 2.0f * MathF.PI * i / n)
            .Select(theta => (ControlPoints)(center + Offset(radius * MathF.Cos(theta) * mm, radius * MathF.Sin(theta) * mm, 0.0f * mm)))
            .ToArray();

        var foci = Circle(radius, 20);
        await client.SendAsync(new ICommand[]
        {
            SetSilencer.Disable(),
            new FociStm(new SamplingConfig(50.0f * Hz * foci.Length), foci, new FociStmOption()),
        });
        // ANCHOR_END: disable

        // ANCHOR: workaround
        foci = Circle(radius, 40);
        await client.SendAsync(new ICommand[]
        {
            new SetSilencer(new FixedCompletionTime
            {
                Intensity = TimeSpan.FromMicroseconds(500),
                Phase = TimeSpan.FromMicroseconds(500),
                StrictMode = true,
            }),
            new FociStm(new SamplingConfig(50.0f * Hz * foci.Length), foci, new FociStmOption()),
        });
        // ANCHOR_END: workaround

        using var empty = geometry.PhaseBuffer();
        using var silent = geometry.IntensityBuffer();
        silent.CopyFrom(Enumerable.Repeat(Intensity.Min.Value, geometry.NumTransducers).ToArray());
        await client.SendAsync(new Pattern(empty, silent));

        // ANCHOR: err
        foci = Circle(radius, 40);
        await client.SendAsync(new ICommand[]
        {
            new SetSilencer(),
            new FociStm(new SamplingConfig(50.0f * Hz * foci.Length), foci, new FociStmOption()),
        });
        // ANCHOR_END: err
        // HIDE
    }
}
// HIDE_END
