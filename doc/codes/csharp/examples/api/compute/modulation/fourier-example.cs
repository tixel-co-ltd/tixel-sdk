using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiComputeModulationFourierExample;

internal static class Sample
{
    internal static void Run()
    {
        // HIDE_END
        using var dst = Modulation.ModulationBuffer();

        Modulation.Fourier(
            new[]
            {
                new SineComponent(100 * Hz, new SineOption()),
                new SineComponent(150 * Hz, new SineOption()),
            },
            new FourierOption
            {
                ScaleFactor = null,
                Clamp = false,
                Offset = 0x00,
            },
            SamplingConfig.Freq4k,
            dst
        );
        // HIDE
    }
}
// HIDE_END
