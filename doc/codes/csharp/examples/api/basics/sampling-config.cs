using System;
using Tixel;
using static Tixel.Units;

namespace DocSamples.ApiBasicsSamplingConfig;

internal static class Sample
{
    internal static void Run()
    {
        // ANCHOR: api
        new SamplingConfig(10);
        new SamplingConfig(4.0f * kHz);
        new SamplingConfig(TimeSpan.FromMicroseconds(250));
        _ = SamplingConfig.Freq4k;
        // ANCHOR_END: api

        // ANCHOR: query
        var config = SamplingConfig.Freq4k;
        var divide = config.Divide();
        var freq = config.Freq();
        var period = config.Period();
        // ANCHOR_END: query
    }
}
