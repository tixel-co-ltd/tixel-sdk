using System;
using System.Runtime.InteropServices;

namespace Tixel
{
    [StructLayout(LayoutKind.Sequential)]
    internal struct TransportOptionNative
    {
        public ulong SendBufferBytes;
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

        public int? SendBufferBytes { get; init; }

        private readonly bool? _initArraysOnOpen;
        public bool InitArraysOnOpen { get => _initArraysOnOpen ?? TransportOptionDefaults.Native.InitArraysOnOpen != 0; init => _initArraysOnOpen = value; }

        internal TransportOptionNative ToNative() => new TransportOptionNative
        {
            SendBufferBytes = SendBufferBytes switch
            {
                null => 0,
                > 0 and var bytes => (ulong)bytes,
                _ => throw OptionNative.OutOfRange("sendBufferBytes"),
            },
            InitArraysOnOpen = OptionNative.Flag(InitArraysOnOpen),
        };
    }
}
