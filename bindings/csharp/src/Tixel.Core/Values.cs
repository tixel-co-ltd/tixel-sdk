using System;
using System.Numerics;

namespace Tixel
{
    public readonly struct Intensity : IEquatable<Intensity>, IComparable<Intensity>
    {
        public byte Value { get; }

        public Intensity(byte value)
        {
            Value = value;
        }

        public bool Equals(Intensity other) => Value == other.Value;

        public override bool Equals(object? obj) => obj is Intensity other && Equals(other);

        public override int GetHashCode() => Value;

        public int CompareTo(Intensity other) => Value.CompareTo(other.Value);

        public static bool operator ==(Intensity left, Intensity right) => left.Equals(right);

        public static bool operator !=(Intensity left, Intensity right) => !left.Equals(right);

        public static bool operator <(Intensity left, Intensity right) => left.Value < right.Value;

        public static bool operator >(Intensity left, Intensity right) => left.Value > right.Value;

        public static bool operator <=(Intensity left, Intensity right) => left.Value <= right.Value;

        public static bool operator >=(Intensity left, Intensity right) => left.Value >= right.Value;

        public static Intensity Max => new Intensity(0xFF);
        public static Intensity Min => new Intensity(0x00);
    }

    public readonly struct Phase : IEquatable<Phase>
    {
        public byte Value { get; }

        public Phase(byte value)
        {
            Value = value;
        }

        public bool Equals(Phase other) => Value == other.Value;

        public override bool Equals(object? obj) => obj is Phase other && Equals(other);

        public override int GetHashCode() => Value;

        public static bool operator ==(Phase left, Phase right) => left.Equals(right);

        public static bool operator !=(Phase left, Phase right) => !left.Equals(right);

        public static Phase Zero => new Phase(0x00);
        public static Phase Pi => new Phase(0x80);

        public float Rad() => Value / 256f * 2f * MathF.PI;

        public static explicit operator Phase(Angle angle) =>
            new Phase(NativeCore.tixel_core_phase_from_rad(angle.Rad));

        public static explicit operator Phase(Complex value) =>
            (Phase)new Angle(MathF.Atan2((float)value.Imaginary, (float)value.Real));

        public static Phase operator +(Phase lhs, Phase rhs) =>
            new Phase(unchecked((byte)(lhs.Value + rhs.Value)));

        public static Phase operator -(Phase lhs, Phase rhs) =>
            new Phase(unchecked((byte)(lhs.Value - rhs.Value)));
    }
}
