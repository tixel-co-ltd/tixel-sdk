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
        var samples = new List<EmissionBuffer>();
        foreach (var x in new[] { -30.0f, 30.0f })
        {
            var buffer = geometry.EmissionBuffer();
            Pattern.Focus(
                geometry,
                geometry.Center + Offset(x * mm, 0.0f * mm, 150.0f * mm),
                wavelength,
                buffer
            );
            samples.Add(buffer);
        }

        var bank = PatternBank.B1;

        for (var index = 0; index < samples.Count; index++)
        {
            foreach (var component in new[] { EmissionComponent.Phase, EmissionComponent.Intensity })
            {
                await client.SendAsync(new WritePatternComponent(
                    component: component,
                    bank: bank,
                    index: (ushort)index,
                    emissions: samples[index]
                ));
            }
        }
        await client.SendAsync(new ConfigPattern(
            bank: bank,
            config: new SamplingConfig(10.0f * Hz),
            size: (uint)samples.Count,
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
