using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiCommandLowlevelPatternPackedExample;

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
        foreach (var x in new[] { -30.0f, -10.0f, 10.0f, 30.0f })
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

        var bank = PatternBank.B0;

        await client.SendAsync(samples.Select((emissions, index) => (ICommand)new WritePatternPacked(
            bank: bank,
            index: (ushort)index,
            emissions: emissions
        )));
        await client.SendAsync(new ConfigPattern(
            bank: bank,
            config: new SamplingConfig(1.0f * Hz * samples.Count),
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
