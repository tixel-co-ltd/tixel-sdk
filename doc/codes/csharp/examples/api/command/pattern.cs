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

        using var emissions = geometry.EmissionBuffer();

        // ANCHOR: api
        new Pattern(emissions);

        new Pattern(bank, emissions);

        new Pattern(
            bank,
            emissions,
            transitionMode: transitionMode,
            encoding: encoding
        );
        // ANCHOR_END: api

        // ANCHOR: equivalent
        new WritePatternFused(
            bank: bank,
            transitionMode: transitionMode,
            emissions: emissions
        );
        // ANCHOR_END: equivalent
    }
}
