using System;
using Tixel;

namespace DocSamples.ApiBasicsTransportOption;

internal static class Sample
{
    internal static void Run()
    {
        var iface = Interface.Auto;
        var realignAttempts = 3;
        var maxInflight = 4;
        var initArraysOnOpen = true;
        // ANCHOR: api
        _ = new TransportOption
        {
            Iface = iface,
            RealignAttempts = realignAttempts,
            MaxInflight = maxInflight,
            InitArraysOnOpen = initArraysOnOpen,
        };
        // ANCHOR_END: api

        // ANCHOR: iface
        _ = Interface.Auto;
        _ = Interface.Name("eth0");
        _ = Interface.Loopback(34997);
        // ANCHOR_END: iface
    }
}
