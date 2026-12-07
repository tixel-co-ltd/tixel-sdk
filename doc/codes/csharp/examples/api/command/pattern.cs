using Tixel;

namespace DocSamples.ApiCommandPattern;

internal static class Sample
{
    internal static void Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });

        var bank = PatternBank.B0;
        var transitionMode = TransitionMode.Immediate;
        var encoding = PatternEncoding.Full;

        using var phases = geometry.PhaseBuffer();
        using var intensities = geometry.IntensityBuffer();

        // ANCHOR: api
        new Pattern(phases, intensities);

        new Pattern(bank, phases, intensities);

        new Pattern(
            bank,
            phases,
            intensities,
            transitionMode: transitionMode,
            encoding: encoding
        );
        // ANCHOR_END: api

        // ANCHOR: equivalent
        new WritePatternFused(
            bank: bank,
            transitionMode: transitionMode,
            phases: phases,
            intensities: intensities
        );
        // ANCHOR_END: equivalent
    }
}
