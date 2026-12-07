using System;
using System.Linq;
using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiCommandLowlevelFociBuffer;

internal static class Sample
{
    internal static void Run()
    {
        var bank = PatternBank.B0;
        var buffer = Enumerable.Range(0, 200)
            .Select(i => 2.0f * MathF.PI * i / 200.0f)
            .Select(theta => (ControlPoints)(Point(0.0f * mm, 0.0f * mm, 0.0f * mm) + Offset(30.0f * MathF.Cos(theta) * mm, 30.0f * MathF.Sin(theta) * mm, 0.0f * mm)))
            .ToArray();

        uint startIndex = 0;
        var points = buffer;
        // ANCHOR: write
        new WriteFociBuffer(
            bank: bank,
            startIndex: startIndex,
            points: points
        );
        // ANCHOR_END: write
        byte numFoci = 1;
        byte coordShift = 0;
        var soundSpeed = 340.0f * m / s;
        // ANCHOR: config
        new ConfigFociPattern(
            numFoci: numFoci,
            coordShift: coordShift,
            soundSpeed: soundSpeed
        );
        // ANCHOR_END: config
    }
}
