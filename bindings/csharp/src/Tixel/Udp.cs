using System;
using System.Runtime.InteropServices;

namespace Tixel
{
    [StructLayout(LayoutKind.Sequential)]
    internal struct TransportOptionNative
    {
        public ulong RealignAttempts;
        public ulong MaxInflight;
        public byte InitArraysOnOpen;
    }

    internal static class TransportOptionDefaults
    {
        internal static readonly TransportOptionNative Native;

        static TransportOptionDefaults()
        {
            OptionNative.Apply("preset", NativeClient.tixel_transport_option_default(out Native));
        }
    }

    public readonly struct TransportOption
    {
        public Interface Iface { get; init; }

        private readonly int? _realignAttempts;
        public int RealignAttempts { get => _realignAttempts ?? (int)TransportOptionDefaults.Native.RealignAttempts; init => _realignAttempts = value; }

        private readonly int? _maxInflight;
        public int MaxInflight { get => _maxInflight ?? (int)TransportOptionDefaults.Native.MaxInflight; init => _maxInflight = value; }

        private readonly bool? _initArraysOnOpen;
        public bool InitArraysOnOpen { get => _initArraysOnOpen ?? TransportOptionDefaults.Native.InitArraysOnOpen != 0; init => _initArraysOnOpen = value; }

        internal TransportOptionNative ToNative() => new TransportOptionNative
        {
            RealignAttempts = RealignAttempts >= 0 ? (ulong)RealignAttempts : throw OptionNative.OutOfRange("realignAttempts"),
            MaxInflight = MaxInflight >= 0 ? (ulong)MaxInflight : throw OptionNative.OutOfRange("maxInflight"),
            InitArraysOnOpen = OptionNative.Flag(InitArraysOnOpen),
        };
    }
}
