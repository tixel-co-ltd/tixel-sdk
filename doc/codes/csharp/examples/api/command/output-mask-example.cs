using System.Threading.Tasks;
using Tixel;

// HIDE
namespace DocSamples.ApiCommandOutputMaskExample;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        using var geometry = new Geometry(new[] { new TixelDevice() });
        var option = new TransportOption();
        using var client = await Client.OpenAsync(geometry, option);

        var masks = geometry.OutputMaskBuffer();
        foreach (var device in geometry)
        {
            var positions = device.Positions;
            for (var i = 0; i < positions.Length; i++)
            {
                if (positions[i].X > device.Center.X)
                {
                    masks[device.Idx][i] = 0x80;
                }
            }
        }

        await client.SendAsync(new SetOutputMask(masks));
        // HIDE
    }
}
// HIDE_END
