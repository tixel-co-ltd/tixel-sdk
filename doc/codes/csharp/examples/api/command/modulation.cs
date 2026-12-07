using System.Linq;
using Tixel;

namespace DocSamples.ApiCommandModulation;

internal static class Sample
{
    internal static void Run()
    {
        var bank = ModulationBank.B0;
        var config = SamplingConfig.Freq4k;
        var loopBehavior = LoopBehavior.Infinite;
        var transitionMode = TransitionMode.Immediate;

        using var data = ModulationBuffer.FromBytes(Enumerable.Repeat((byte)0xFF, 10).ToArray());

        // ANCHOR: api
        new Modulation(config, data);

        new Modulation(bank, config, data);

        new Modulation(
            bank,
            config,
            data,
            loopBehavior: loopBehavior,
            transitionMode: transitionMode
        );
        // ANCHOR_END: api

        // ANCHOR: equivalent
        _ = new ICommand[]
        {
            new WriteModulationBuffer(
                bank: bank,
                offset: 0,
                data: data
            ),
            new ConfigModulation(
                bank: bank,
                config: config,
                size: (uint)data.Length,
                loopBehavior: loopBehavior
            ),
            new ActivateModulationBank(
                bank: bank,
                transitionMode: transitionMode
            ),
        };
        // ANCHOR_END: equivalent
    }
}
