using System;
using System.Collections.Generic;
using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiCommandPatternStm;

internal static class Sample
{
    private const int NumPoints = 200;
    private const float RadiusMm = 30.0f;

    internal static void Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });

        var center = geometry.Center + Offset(0.0f * mm, 0.0f * mm, 150.0f * mm);
        var wavelength = Pattern.Wavelength(340.0f * m / s);
        var samples = new EmissionBuffer[NumPoints];
        for (var i = 0; i < NumPoints; i++)
        {
            var theta = 2.0f * MathF.PI * i / NumPoints;
            var target = center + Offset(RadiusMm * MathF.Cos(theta) * mm, RadiusMm * MathF.Sin(theta) * mm, 0.0f * mm);
            samples[i] = geometry.EmissionBuffer();
            Pattern.Focus(geometry, target, wavelength, samples[i]);
        }
        var config = new SamplingConfig(1.0f * Hz * NumPoints);
        var bank = PatternBank.B0;
        var loopBehavior = LoopBehavior.Infinite;
        var transitionMode = TransitionMode.Immediate;
        var encoding = PatternEncoding.Full;
        var option =
            // ANCHOR: option
            new PatternStmOption
            {
                Bank = bank,
                LoopBehavior = loopBehavior,
                TransitionMode = transitionMode,
                Encoding = encoding,
            }
            // ANCHOR_END: option
            ;
        // ANCHOR: api
        new PatternStm(config, samples, option);
        // ANCHOR_END: api

        // ANCHOR: equivalent
        var commands = new List<ICommand>();
        for (var index = 0; index < samples.Length; index++)
        {
            foreach (var component in new[] { EmissionComponent.Phase, EmissionComponent.Intensity })
            {
                commands.Add(new WritePatternComponent(
                    component: component,
                    bank: option.Bank,
                    index: (ushort)index,
                    emissions: samples[index]
                ));
            }
        }
        commands.Add(new ConfigPattern(
            bank: option.Bank,
            config: config,
            size: (uint)samples.Length,
            loopBehavior: option.LoopBehavior
        ));
        commands.Add(new ActivatePatternBank(
            bank: option.Bank,
            transitionMode: option.TransitionMode
        ));
        // ANCHOR_END: equivalent
    }
}
