using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiComputeModulationSquareExample;

internal static class Sample
{
    internal static void Run()
    {
        // HIDE_END
        using var dst = Modulation.ModulationBuffer();

        Modulation.Square(
            150 * Hz,
            new SquareOption
            {
                Low = 0x00,
                High = 0xFF,
                Duty = 0.5f,
            },
            SamplingConfig.Freq4k,
            dst
        );
        // HIDE
    }
}
// HIDE_END
