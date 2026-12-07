using System;
using System.Linq;
using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiCommandFociStmExample;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        var option = new TransportOption();
        using var client = await Client.OpenAsync(geometry, option);

        var center = geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm);
        var points = Enumerable.Range(0, 200)
            .Select(i => 2.0f * MathF.PI * i / 200.0f)
            .Select(theta => (ControlPoints)(center + Offset(30.0f * MathF.Cos(theta) * mm, 30.0f * MathF.Sin(theta) * mm, 0.0f * mm)))
            .ToArray();

        await client.SendAsync(new FociStm(
            new SamplingConfig(1.0f * Hz * points.Length),
            points,
            new FociStmOption()
        ));
        // HIDE
    }
}
// HIDE_END
