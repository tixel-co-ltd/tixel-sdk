using System;
using System.Linq;
using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiCommandLowlevelFociBufferExample;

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

        var bank = PatternBank.B0;

        await client.SendAsync(new ConfigFociPattern(
            numFoci: 1,
            coordShift: 0,
            soundSpeed: 340.0f * m / s
        ));
        await client.SendAsync(new WriteFociBuffer(
            bank: bank,
            startIndex: 0,
            points: points
        ));
        await client.SendAsync(new ConfigPattern(
            bank: bank,
            config: new SamplingConfig(1.0f * Hz * points.Length),
            size: (uint)points.Length,
            loopBehavior: LoopBehavior.Infinite
        ));
        await client.SendAsync(new ActivatePatternBank(
            bank: bank,
            transitionMode: TransitionMode.Immediate
        ));
        // HIDE
    }
}
// HIDE_END
