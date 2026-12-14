using System;

namespace Tixel.Holo
{
    public readonly struct Amplitude : IEquatable<Amplitude>
    {
        internal const float AbsoluteThresholdOfHearing = 20e-6f;

        public float Pascal { get; }

        private Amplitude(float pascal)
        {
            Pascal = pascal;
        }

        public static Amplitude FromPascal(float value) =>
            new Amplitude(NativeHolo.tixel_holo_amplitude_pascal(value));

        public static Amplitude FromKiloPascal(float value) =>
            new Amplitude(NativeHolo.tixel_holo_amplitude_kilo_pascal(value));

        public static Amplitude FromSpl(float value) =>
            new Amplitude(NativeHolo.tixel_holo_amplitude_from_db(value));

        public float Spl => 20f * MathF.Log10(Pascal / AbsoluteThresholdOfHearing);

        public static Amplitude operator *(Amplitude lhs, float rhs) => new Amplitude(lhs.Pascal * rhs);

        public static Amplitude operator *(float lhs, Amplitude rhs) => new Amplitude(lhs * rhs.Pascal);

        public static Amplitude operator /(Amplitude lhs, float rhs) => new Amplitude(lhs.Pascal / rhs);

        public bool Equals(Amplitude other) => Pascal.Equals(other.Pascal);

        public override bool Equals(object? obj) => obj is Amplitude other && Equals(other);

        public override int GetHashCode() => Pascal.GetHashCode();

        public static bool operator ==(Amplitude left, Amplitude right) => left.Pascal == right.Pascal;

        public static bool operator !=(Amplitude left, Amplitude right) => left.Pascal != right.Pascal;

        public static bool operator <(Amplitude left, Amplitude right) => left.Pascal < right.Pascal;

        public static bool operator >(Amplitude left, Amplitude right) => left.Pascal > right.Pascal;

        public static bool operator <=(Amplitude left, Amplitude right) => left.Pascal <= right.Pascal;

        public static bool operator >=(Amplitude left, Amplitude right) => left.Pascal >= right.Pascal;
    }

    public readonly struct PressureUnit
    {
        internal float PaPerUnit { get; }

        internal PressureUnit(float paPerUnit)
        {
            PaPerUnit = paPerUnit;
        }

        public static Amplitude operator *(float value, PressureUnit unit) => Amplitude.FromPascal(value * unit.PaPerUnit);

        public static Amplitude operator *(int value, PressureUnit unit) => Amplitude.FromPascal(value * unit.PaPerUnit);
    }

    public readonly struct SplUnit
    {
        public static Amplitude operator *(float value, SplUnit unit)
        {
            _ = unit;
            return Amplitude.FromSpl(value);
        }

        public static Amplitude operator *(int value, SplUnit unit)
        {
            _ = unit;
            return Amplitude.FromSpl(value);
        }
    }

    public static class HoloUnits
    {
        public static readonly PressureUnit Pa = new PressureUnit(1f);
        public static readonly PressureUnit kPa = new PressureUnit(1000f);
        public static readonly SplUnit dB = default;
    }
}
