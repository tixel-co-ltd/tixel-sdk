using Tixel;

namespace DocSamples.ApiComputeModulationConstant;

internal static class Sample
{
    internal static void Run()
    {
        using var dst = Modulation.ModulationBuffer();
        byte amplitude = 0xFF;
        // ANCHOR: api
        Modulation.Constant(amplitude, dst);
        // ANCHOR_END: api
    }
}
