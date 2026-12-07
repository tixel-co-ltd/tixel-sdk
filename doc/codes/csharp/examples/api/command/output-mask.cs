using Tixel;

namespace DocSamples.ApiCommandOutputMask;

internal static class Sample
{
    internal static void Run()
    {
        using var geometry = new Geometry(new[] { new TixelDevice() });

        var masks = geometry.OutputMaskBuffer();

        // ANCHOR: api
        new SetOutputMask(masks);
        // ANCHOR_END: api
    }
}
