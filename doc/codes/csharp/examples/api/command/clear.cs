using Tixel;

namespace DocSamples.ApiCommandClear;

internal static class Sample
{
    internal static void Run()
    {
        // ANCHOR: api
        new Clear();
        // ANCHOR_END: api

        // ANCHOR: foci_geometry
        new ConfigureFociGeometry();
        // ANCHOR_END: foci_geometry
    }
}
