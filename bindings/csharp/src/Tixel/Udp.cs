using System;

namespace Tixel
{
    internal static class TransportOptionDefaults
    {
        internal static readonly TransportOptionNative Native;

        static TransportOptionDefaults()
        {
            OptionNative.ThrowIfOutOfRange("preset", NativeClient.tixel_transport_option_default(out Native));
        }
    }

    public readonly struct TransportOption
    {
        public Interface Iface { get; init; }

        public int? SendBufferBytes { get; init; }

        private readonly bool? _initOnOpen;
        public bool InitOnOpen { get => _initOnOpen ?? TransportOptionDefaults.Native.InitOnOpen != 0; init => _initOnOpen = value; }

        internal TransportOptionNative ToNative() => new TransportOptionNative
        {
            SendBufferBytes = SendBufferBytes switch
            {
                null => 0,
                > 0 and var bytes => (ulong)bytes,
                _ => throw OptionNative.OutOfRange("sendBufferBytes"),
            },
            InitOnOpen = OptionNative.Flag(InitOnOpen),
        };
    }
}
