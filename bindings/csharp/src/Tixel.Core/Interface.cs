using System;

namespace Tixel
{
    public readonly struct Interface : IEquatable<Interface>
    {
        internal const byte KindAuto = 0;
        internal const byte KindName = 1;
        internal const byte KindLoopback = 2;

        private readonly byte _kind;
        private readonly string? _name;
        private readonly ushort _port;

        private Interface(byte kind, string? name, ushort port)
        {
            _kind = kind;
            _name = name;
            _port = port;
        }

        public static Interface Auto => default;

        public static Interface Name(string name) => new Interface(KindName, name ?? throw new ArgumentNullException(nameof(name)), 0);

        public static Interface Loopback(ushort port) => new Interface(KindLoopback, null, port);

        public static Interface Loopback() => Loopback(Params.Port);

        public bool IsAuto => _kind == KindAuto;

        public string? NameValue => _kind == KindName ? _name : null;

        public ushort? LoopbackPort => _kind == KindLoopback ? _port : (ushort?)null;

        internal byte Kind => _kind;

        internal string? NativeValue => _kind switch
        {
            KindName => _name,
            KindLoopback => _port.ToString(System.Globalization.CultureInfo.InvariantCulture),
            _ => null,
        };

        public bool Equals(Interface other) => _kind == other._kind && _port == other._port && string.Equals(_name, other._name, StringComparison.Ordinal);

        public override bool Equals(object? obj) => obj is Interface other && Equals(other);

        public override int GetHashCode() => HashCode.Combine(_kind, _port, _name is null ? 0 : StringComparer.Ordinal.GetHashCode(_name));

        public static bool operator ==(Interface left, Interface right) => left.Equals(right);

        public static bool operator !=(Interface left, Interface right) => !left.Equals(right);
    }
}
