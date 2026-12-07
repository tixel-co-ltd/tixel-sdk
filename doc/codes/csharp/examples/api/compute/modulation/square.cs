using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiComputeModulationSquare;

internal static class Sample
{
    internal static void Run()
    {
        var freq = 150 * Hz;
        byte low = 0x00;
        byte high = 0xFF;
        var duty = 0.5f;
        var option =
            // ANCHOR: option
            new SquareOption
            {
                Low = low,
                High = high,
                Duty = duty,
            }
            // ANCHOR_END: option
            ;
        var config = SamplingConfig.Freq4k;
        using var dst = Modulation.ModulationBuffer();
        // ANCHOR: api
        Modulation.Square(freq, option, config, dst);
        // ANCHOR_END: api
    }
}
