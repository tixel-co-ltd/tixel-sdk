using System.Collections.Generic;
using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiCommandLowlevelBankExample;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        var option = new TransportOption();
        using var client = await Client.OpenAsync(geometry, option);

        var wavelength = Pattern.Wavelength(340.0f * m / s);
        var phases = new List<PhaseBuffer>();
        foreach (var x in new[] { -30.0f, 30.0f })
        {
            var buffer = geometry.PhaseBuffer();
            Pattern.Focus(
                geometry,
                geometry.Center + Offset(x * mm, 0.0f * mm, 150.0f * mm),
                wavelength,
                buffer
            );
            phases.Add(buffer);
        }
        using var intensities = geometry.IntensityBuffer();

        var bank = PatternBank.B1;

        for (var index = 0; index < phases.Count; index++)
        {
            await client.SendAsync(new ICommand[]
            {
                new WritePatternPhase(bank: bank, index: (ushort)index, phases: phases[index]),
                new WritePatternIntensity(bank: bank, index: (ushort)index, intensities: intensities),
            });
        }
        await client.SendAsync(new ConfigPattern(
            bank: bank,
            config: new SamplingConfig(10.0f * Hz),
            size: (uint)phases.Count,
            loopBehavior: LoopBehavior.Infinite
        ));
        await client.SendAsync(new ActivatePatternBank(
            bank: bank,
            transitionMode: TransitionMode.Immediate
        ));
        // HIDE
    }
}
// HIDE_END
