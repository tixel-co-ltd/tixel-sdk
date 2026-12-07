using System.Threading.Tasks;
using Tixel;
using static Tixel.Units;

// HIDE
namespace DocSamples.ApiCommandModulationExample;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        var option = new TransportOption();
        using var client = await Client.OpenAsync(geometry, option);

        var config = SamplingConfig.Freq4k;
        using var data = Modulation.ModulationBuffer();
        Modulation.Sine(150 * Hz, new SineOption(), config, data);

        await client.SendAsync(new Modulation(config, data));
        // HIDE
    }
}
// HIDE_END
