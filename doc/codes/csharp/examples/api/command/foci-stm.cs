using System;
using System.Linq;
using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiCommandFociStm;

internal static class Sample
{
    internal static void Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });
        var center = geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm);
        var radius = 30.0f * mm;
        var numPoints = 200;
        // ANCHOR: circle
        var points = Enumerable.Range(0, numPoints)
            .Select(i => 2.0f * MathF.PI * i / numPoints)
            .Select(theta => (ControlPoints)(center + Offset(radius * MathF.Cos(theta), radius * MathF.Sin(theta), 0.0f * mm)))
            .ToArray();
        // ANCHOR_END: circle
        var config = new SamplingConfig(1.0f * Hz * numPoints);
        var bank = PatternBank.B0;
        var soundSpeed = 340.0f * m / s;
        var loopBehavior = LoopBehavior.Infinite;
        var transitionMode = TransitionMode.Immediate;
        var option =
            // ANCHOR: option
            new FociStmOption
            {
                Bank = bank,
                SoundSpeed = soundSpeed,
                LoopBehavior = loopBehavior,
                TransitionMode = transitionMode,
            }
            // ANCHOR_END: option
            ;
        // ANCHOR: api
        new FociStm(config, points, option);
        // ANCHOR_END: api

        byte numFoci = 1;
        byte coordShift = 0;
        // ANCHOR: equivalent
        _ = new ICommand[]
        {
            new ConfigFociPattern(
                numFoci: numFoci,
                coordShift: coordShift,
                soundSpeed: option.SoundSpeed
            ),
            new WriteFociBuffer(
                bank: option.Bank,
                startIndex: 0,
                points: points
            ),
            new ConfigPattern(
                bank: option.Bank,
                config: config,
                size: (uint)points.Length,
                loopBehavior: option.LoopBehavior
            ),
            new ActivatePatternBank(
                bank: option.Bank,
                transitionMode: option.TransitionMode
            ),
        };
        // ANCHOR_END: equivalent
    }
}
