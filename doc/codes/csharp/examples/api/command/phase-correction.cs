using Tixel;

namespace DocSamples.ApiCommandPhaseCorrection;

internal static class Sample
{
    internal static void Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });

        using var phases = geometry.PhaseBuffer();

        // ANCHOR: api
        new SetPhaseCorrection(phases);
        // ANCHOR_END: api
    }
}
