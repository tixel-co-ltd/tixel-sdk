using System;

namespace Tixel.Holo
{
    public readonly struct NaiveOption
    {
        private readonly IntensityConstraint? _constraint;
        public IntensityConstraint Constraint { get => _constraint ?? HoloOptionDefaults.NaiveConstraint; init => _constraint = value; }
        private readonly Directivity? _directivity;
        public Directivity Directivity { get => _directivity ?? HoloOptionDefaults.NaiveDirectivity; init => _directivity = value; }
        public TransducerMask Mask { get; init; }
    }

    public readonly struct GsOption
    {
        private readonly uint? _repeat;
        public uint Repeat { get => _repeat ?? HoloOptionDefaults.GsRepeat; init => _repeat = value; }
        private readonly IntensityConstraint? _constraint;
        public IntensityConstraint Constraint { get => _constraint ?? HoloOptionDefaults.GsConstraint; init => _constraint = value; }
        private readonly Directivity? _directivity;
        public Directivity Directivity { get => _directivity ?? HoloOptionDefaults.GsDirectivity; init => _directivity = value; }
        public TransducerMask Mask { get; init; }
    }

    public readonly struct GspatOption
    {
        private readonly uint? _repeat;
        public uint Repeat { get => _repeat ?? HoloOptionDefaults.GspatRepeat; init => _repeat = value; }
        private readonly IntensityConstraint? _constraint;
        public IntensityConstraint Constraint { get => _constraint ?? HoloOptionDefaults.GspatConstraint; init => _constraint = value; }
        private readonly Directivity? _directivity;
        public Directivity Directivity { get => _directivity ?? HoloOptionDefaults.GspatDirectivity; init => _directivity = value; }
        public TransducerMask Mask { get; init; }
    }

    public readonly struct GreedyOption
    {
        private readonly byte? _phaseQuantizationLevels;
        public byte PhaseQuantizationLevels { get => _phaseQuantizationLevels ?? HoloOptionDefaults.GreedyPhaseQuantizationLevels; init => _phaseQuantizationLevels = value; }
        private readonly Directivity? _directivity;
        public Directivity Directivity { get => _directivity ?? HoloOptionDefaults.GreedyDirectivity; init => _directivity = value; }
    }

    public readonly struct IntensityConstraint : IEquatable<IntensityConstraint>
    {
        private const byte KindUnset = 0;
        private const byte KindMultiply = 1;
        private const byte KindClamp = 2;

        private readonly byte _kind;
        private readonly byte _min;
        private readonly byte _max;
        private readonly float _multiply;

        private IntensityConstraint(byte kind, byte min, byte max, float multiply)
        {
            _kind = kind;
            _min = min;
            _max = max;
            _multiply = multiply;
        }

        public static IntensityConstraint Multiply(float value) => new IntensityConstraint(KindMultiply, 0, 0, value);
        public static IntensityConstraint Clamp(Intensity min, Intensity max) => new IntensityConstraint(KindClamp, min.Value, max.Value, 0);

        internal IntensityConstraintNative ToNative()
        {
            if (_kind == KindUnset)
            {
                throw new TixelException("the intensity constraint is not set (default(IntensityConstraint) has no value)", TixelErrorCode.InvalidArgument);
            }
            return new IntensityConstraintNative { Kind = (byte)(_kind - 1), Min = _min, Max = _max, Multiply = _multiply };
        }

        internal static IntensityConstraint FromNative(IntensityConstraintNative native) =>
            native.Kind <= KindClamp - 1
                ? new IntensityConstraint((byte)(native.Kind + 1), native.Min, native.Max, native.Multiply)
                : throw new TixelException($"unknown intensity constraint {native.Kind}");

        public bool Equals(IntensityConstraint other) =>
            _kind == other._kind && _min == other._min && _max == other._max && _multiply.Equals(other._multiply);

        public override bool Equals(object? obj) => obj is IntensityConstraint other && Equals(other);

        public override int GetHashCode() => HashCode.Combine(_kind, _min, _max, _multiply);

        public static bool operator ==(IntensityConstraint left, IntensityConstraint right) => left.Equals(right);

        public static bool operator !=(IntensityConstraint left, IntensityConstraint right) => !left.Equals(right);
    }

    public enum Directivity : byte
    {
        Sphere = 0,
    }

    internal static class HoloOptionDefaults
    {
        internal static readonly IntensityConstraint NaiveConstraint;
        internal static readonly Directivity NaiveDirectivity;
        internal static readonly uint GsRepeat;
        internal static readonly IntensityConstraint GsConstraint;
        internal static readonly Directivity GsDirectivity;
        internal static readonly uint GspatRepeat;
        internal static readonly IntensityConstraint GspatConstraint;
        internal static readonly Directivity GspatDirectivity;
        internal static readonly byte GreedyPhaseQuantizationLevels;
        internal static readonly Directivity GreedyDirectivity;

        static HoloOptionDefaults()
        {
            OptionNative.ThrowIfOutOfRange("preset", NativeHolo.tixel_holo_naive_option_default(out var naiveConstraint, out var naiveDirectivity));
            NaiveConstraint = IntensityConstraint.FromNative(naiveConstraint);
            NaiveDirectivity = (Directivity)naiveDirectivity;
            OptionNative.ThrowIfOutOfRange("preset", NativeHolo.tixel_holo_gs_option_default(out var gsRepeat, out var gsConstraint, out var gsDirectivity));
            GsRepeat = (uint)gsRepeat;
            GsConstraint = IntensityConstraint.FromNative(gsConstraint);
            GsDirectivity = (Directivity)gsDirectivity;
            OptionNative.ThrowIfOutOfRange("preset", NativeHolo.tixel_holo_gspat_option_default(out var gspatRepeat, out var gspatConstraint, out var gspatDirectivity));
            GspatRepeat = (uint)gspatRepeat;
            GspatConstraint = IntensityConstraint.FromNative(gspatConstraint);
            GspatDirectivity = (Directivity)gspatDirectivity;
            OptionNative.ThrowIfOutOfRange("preset", NativeHolo.tixel_holo_greedy_option_default(out GreedyPhaseQuantizationLevels, out var greedyDirectivity));
            GreedyDirectivity = (Directivity)greedyDirectivity;
        }
    }
}
