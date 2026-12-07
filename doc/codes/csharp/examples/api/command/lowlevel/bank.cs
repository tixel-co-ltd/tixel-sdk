using Tixel;

namespace DocSamples.ApiCommandLowlevelBank;

internal static class Sample
{
    internal static void Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });

        var bank = PatternBank.B0;
        ushort index = 0;
        using var phases = geometry.PhaseBuffer();
        using var intensities = geometry.IntensityBuffer();
        // ANCHOR: write
        new WritePatternPhase(
            bank: bank,
            index: index,
            phases: phases
        );
        new WritePatternIntensity(
            bank: bank,
            index: index,
            intensities: intensities
        );
        // ANCHOR_END: write

        // ANCHOR: packed
        new WritePatternPacked(
            bank: bank,
            index: index,
            phases: phases,
            intensities: intensities
        );
        // ANCHOR_END: packed

        var transitionMode = TransitionMode.Immediate;
        // ANCHOR: fused
        new WritePatternFused(
            bank: bank,
            transitionMode: transitionMode,
            phases: phases,
            intensities: intensities
        );
        // ANCHOR_END: fused

        var config = SamplingConfig.Freq4k;
        uint size = 1;
        var loopBehavior = LoopBehavior.Infinite;
        // ANCHOR: config
        new ConfigPattern(
            bank: bank,
            config: config,
            size: size,
            loopBehavior: loopBehavior
        );
        // ANCHOR_END: config

        // ANCHOR: change
        new ActivatePatternBank(
            bank: bank,
            transitionMode: transitionMode
        );
        // ANCHOR_END: change
    }
}
