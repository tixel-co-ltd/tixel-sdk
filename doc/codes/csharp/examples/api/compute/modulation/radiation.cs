using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiComputeModulationRadiation;

internal static class Sample
{
    internal static void Run()
    {
        using var buffer = Modulation.ModulationBuffer();
        Modulation.Sine(
            150 * Hz,
            new SineOption(),
            SamplingConfig.Freq4k,
            buffer
        );

        // ANCHOR: api
        Modulation.RadiationPressure(buffer);
        // ANCHOR_END: api
    }
}
