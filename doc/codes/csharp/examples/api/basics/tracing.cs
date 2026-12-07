using Tixel;

namespace DocSamples.ApiBasicsTracing;

internal static class Sample
{
    internal static void Run()
    {
        // ANCHOR: api
        using var guard = Tracing.Init(new TracingOption { DefaultFilter = "info" });
        // ANCHOR_END: api
    }
}
