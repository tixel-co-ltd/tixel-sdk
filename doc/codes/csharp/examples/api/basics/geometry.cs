using System.Numerics;
using Tixel;

namespace DocSamples.ApiBasicsGeometry;

internal static class Sample
{
    internal static void Run()
    {
        // ANCHOR: api
        new Geometry(new[] { new TixelDevice(Vector3.Zero, Quaternion.Identity) });
        // ANCHOR_END: api

        using var geometry = new Geometry(new[] { new TixelDevice() });

        // ANCHOR: access
        var numDevices = geometry.NumDevices;
        var totalTransducers = geometry.NumTransducers;
        var arrayCenter = geometry.Center;

        foreach (var dev in geometry)
        {
        }

        var first = geometry[0];
        // ANCHOR_END: access

        var device = geometry[0];
        // ANCHOR: device
        var idx = device.Idx;
        var numTransducers = device.NumTransducers;
        var center = device.Center;
        var rotation = device.Rotation;
        var x = device.XDirection;
        var y = device.YDirection;
        var axial = device.AxialDirection;
        var positions = device.Positions;
        var pos0 = device.Position(0);
        var local = device.ToLocal(center);
        // ANCHOR_END: device
    }
}
