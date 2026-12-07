using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiComputeModulationSine;

internal static class Sample
{
    internal static void Run()
    {
        var freq = 150 * Hz;
        byte amplitude = 0xFF;
        byte offset = 0x80;
        var phase = 0.0f * rad;
        var clamp = false;
        var option =
            // ANCHOR: option
            new SineOption
            {
                Amplitude = amplitude,
                Offset = offset,
                Phase = phase,
                Clamp = clamp,
            }
            // ANCHOR_END: option
            ;
        var config = SamplingConfig.Freq4k;
        using var dst = Modulation.ModulationBuffer();
        // ANCHOR: api
        Modulation.Sine(freq, option, config, dst);
        // ANCHOR_END: api
    }
}
