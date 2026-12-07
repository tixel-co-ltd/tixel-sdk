using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiCommandLowlevelModBank;

internal static class Sample
{
    internal static void Run()
    {
        var bank = ModulationBank.B0;
        uint offset = 0;
        using var data = Modulation.ModulationBuffer();
        Modulation.Sine(150 * Hz, new SineOption(), SamplingConfig.Freq4k, data);
        // ANCHOR: write
        new WriteModulationBuffer(bank: bank, offset: offset, data: data);
        // ANCHOR_END: write
        var config = SamplingConfig.Freq4k;
        var size = (uint)data.Length;
        var loopBehavior = LoopBehavior.Infinite;
        // ANCHOR: config
        new ConfigModulation(
            bank: bank,
            config: config,
            size: size,
            loopBehavior: loopBehavior
        );
        // ANCHOR_END: config
        var transitionMode = TransitionMode.Immediate;
        // ANCHOR: change
        new ActivateModulationBank(
            bank: bank,
            transitionMode: transitionMode
        );
        // ANCHOR_END: change
    }
}
