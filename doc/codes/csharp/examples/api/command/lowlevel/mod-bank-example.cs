using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiCommandLowlevelModBankExample;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        var option = new TransportOption();
        using var client = await Client.OpenAsync(geometry, option);

        using var data = Modulation.ModulationBuffer();
        Modulation.Sine(150 * Hz, new SineOption(), SamplingConfig.Freq4k, data);

        var bank = ModulationBank.B1;

        await client.SendAsync(new WriteModulationBuffer(
            bank: bank,
            offset: 0,
            data: data
        ));
        await client.SendAsync(new ConfigModulation(
            bank: bank,
            config: SamplingConfig.Freq4k,
            size: (uint)data.Length,
            loopBehavior: LoopBehavior.Infinite
        ));
        await client.SendAsync(new ActivateModulationBank(
            bank: bank,
            transitionMode: TransitionMode.Immediate
        ));
        // HIDE
    }
}
// HIDE_END
