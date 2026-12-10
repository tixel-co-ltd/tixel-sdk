using System.Threading;
using System;
using System.Linq;
using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.TutorialMovingFocusStm;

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

        // ANCHOR: stm
        var points = new[]
        {
            (ControlPoints)(center + Offset(20.0f * mm, 0.0f * mm, 0.0f * mm)),
            (ControlPoints)(center + Offset(-20.0f * mm, 0.0f * mm, 0.0f * mm)),
        };
        var config = new SamplingConfig(1.0f * Hz);
        await client.SendAsync(new FociStm(config, points, new FociStmOption()));
        // ANCHOR_END: stm

        try
        {
            await Task.Delay(Timeout.Infinite);
        }
        finally
        {
            using var empty = geometry.PhaseBuffer();
            using var silent = geometry.IntensityBuffer();
            silent.CopyFrom(Enumerable.Repeat(Intensity.Min.Value, geometry.NumTransducers).ToArray());
            await client.SendAsync(new Pattern(empty, silent));
        }
        // HIDE
    }
}
// HIDE_END
