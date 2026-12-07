using System;

namespace Tixel
{
    public readonly struct SamplingConfig : IEquatable<SamplingConfig>
    {
        private readonly ushort _divide;

        private const string UnsetMessage = "the sampling config is not set (default(SamplingConfig) has no value)";

        public SamplingConfig(ushort divide)
        {
            if (divide == 0)
            {
                throw new TixelException("sampling divide must be >= 1", TixelErrorCode.InvalidArgument);
            }
            _divide = divide;
        }

        public SamplingConfig(Freq freq)
        {
            var err = new byte[NativeAbi.ErrorBufferLength];
            _divide = Checked(NativeCore.tixel_core_sampling_config_from_freq(freq.Hz, out var divide, err, (UIntPtr)err.Length), divide, err);
        }

        public SamplingConfig(TimeSpan period)
        {
            var err = new byte[NativeAbi.ErrorBufferLength];
            _divide = Checked(NativeCore.tixel_core_sampling_config_from_period(PeriodNanos(period), out var divide, err, (UIntPtr)err.Length), divide, err);
        }

        private static ushort Checked(int code, ushort divide, byte[] err)
        {
            if (code != 0)
            {
                throw new TixelException(NativeUtil.Utf8(err), TixelErrorCode.InvalidArgument);
            }
            return divide;
        }

        private static ulong PeriodNanos(TimeSpan period)
        {
            if (period < TimeSpan.Zero)
            {
                throw new TixelException("a sampling period must not be negative", TixelErrorCode.InvalidArgument);
            }
            return OptionNative.ToNanos(period);
        }

        public static SamplingConfig Freq4k => new SamplingConfig(NativeCore.tixel_core_sampling_config_freq_4k());

        public static SamplingConfig Freq40k => new SamplingConfig(NativeCore.tixel_core_sampling_config_freq_40k());

        public ushort Divide()
        {
            if (_divide == 0)
            {
                throw new TixelException(UnsetMessage, TixelErrorCode.InvalidArgument);
            }
            return _divide;
        }

        internal ushort DivideForNative() => Divide();

        public Freq Freq() => (float)Params.UltrasoundFreqHz / Divide() * Units.Hz;

        public TimeSpan Period() => TimeSpan.FromTicks(Params.UltrasoundPeriod.Ticks * Divide());

        public bool Equals(SamplingConfig other) => _divide == other._divide;

        public override bool Equals(object? obj) => obj is SamplingConfig other && Equals(other);

        public override int GetHashCode() => _divide;

        public static bool operator ==(SamplingConfig left, SamplingConfig right) => left.Equals(right);

        public static bool operator !=(SamplingConfig left, SamplingConfig right) => !left.Equals(right);
    }
}
