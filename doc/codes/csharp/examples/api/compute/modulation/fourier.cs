using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiComputeModulationFourier;

internal static class Sample
{
    internal static void Run()
    {
        float? scaleFactor = null;
        var clamp = false;
        byte offset = 0x00;
        var option =
            // ANCHOR: option
            new FourierOption
            {
                ScaleFactor = scaleFactor,
                Clamp = clamp,
                Offset = offset,
            }
            // ANCHOR_END: option
            ;
        using var dst = Modulation.ModulationBuffer();

        // ANCHOR: components
        new SineComponent(100 * Hz, new SineOption());
        // ANCHOR_END: components

        var components = new[]
        {
            new SineComponent(100 * Hz, new SineOption()),
            new SineComponent(150 * Hz, new SineOption()),
        };
        var config = SamplingConfig.Freq4k;
        // ANCHOR: api
        Modulation.Fourier(components, option, config, dst);
        // ANCHOR_END: api
    }
}
