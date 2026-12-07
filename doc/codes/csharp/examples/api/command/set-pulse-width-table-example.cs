using System.Threading.Tasks;
using Tixel;

// HIDE
namespace DocSamples.ApiCommandSetPulseWidthTableExample;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        var option = new TransportOption();
        using var client = await Client.OpenAsync(geometry, option);

        var table = SetPulseWidthTable.EmptyTable();
        for (var i = 0; i < table.Length; i++)
        {
            table[i] = PulseWidth.FromDuty(i / 255.0f / 2.0f);
        }

        await client.SendAsync(new SetPulseWidthTable(table));
        // HIDE
    }
}
// HIDE_END
