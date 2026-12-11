using System;
using System.Numerics;
using System.Threading.Tasks;
using Tixel;

// HIDE
namespace DocSamples.TutorialMultipleDevices;

internal static class Sample
{
    internal static async Task Run()
    {
        // HIDE_END
        // ANCHOR: translation
        using var geometry = new Geometry(new[]
        {
            new TixelDevice(new Vector3(0.0f, 0.0f, 0.0f), Quaternion.Identity),
            new TixelDevice(new Vector3(TixelDevice.DeviceWidth, 0.0f, 0.0f), Quaternion.Identity),
        });
        // ANCHOR_END: translation

        // ANCHOR: global
        new Geometry(new[]
        {
            new TixelDevice(new Vector3(-TixelDevice.DeviceWidth, 0.0f, 0.0f), Quaternion.Identity),
            new TixelDevice(new Vector3(0.0f, 0.0f, 0.0f), Quaternion.Identity),
        });
        // ANCHOR_END: global

        // ANCHOR: rotation
        new Geometry(new[]
        {
            new TixelDevice(new Vector3(0.0f, 0.0f, 0.0f), Quaternion.Identity),
            new TixelDevice(
                new Vector3(0.0f, 0.0f, TixelDevice.DeviceWidth),
                Quaternion.CreateFromAxisAngle(Vector3.UnitY, MathF.PI / 2.0f)
            ),
        });
        // ANCHOR_END: rotation

        // ANCHOR: synchronize
        using var client = await Client.OpenAsync(geometry, new TransportOption());
        await client.SendAsync(new Clear());
        await client.SendAsync(new Synchronize());
        await client.SendAsync(new SetSilencer());
        // ANCHOR_END: synchronize
        // HIDE
    }
}
// HIDE_END
