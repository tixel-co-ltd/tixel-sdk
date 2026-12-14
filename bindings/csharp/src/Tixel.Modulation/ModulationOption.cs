namespace Tixel
{
    public readonly struct SineOption
    {
        private readonly byte? _amplitude;
        public byte Amplitude { get => _amplitude ?? ModulationOptionDefaults.SineAmplitude; init => _amplitude = value; }
        private readonly byte? _offset;
        public byte Offset { get => _offset ?? ModulationOptionDefaults.SineOffset; init => _offset = value; }
        private readonly Angle? _phase;
        public Angle Phase { get => _phase ?? ModulationOptionDefaults.SinePhase; init => _phase = value; }
        private readonly bool? _clamp;
        public bool Clamp { get => _clamp ?? ModulationOptionDefaults.SineClamp; init => _clamp = value; }

        internal SineOptionNative ToNative() => new SineOptionNative
        {
            Amplitude = Amplitude,
            Offset = Offset,
            PhaseRad = Phase.Rad,
            Clamp = OptionNative.Flag(Clamp),
        };
    }

    public readonly struct SquareOption
    {
        private readonly byte? _low;
        public byte Low { get => _low ?? ModulationOptionDefaults.SquareLow; init => _low = value; }
        private readonly byte? _high;
        public byte High { get => _high ?? ModulationOptionDefaults.SquareHigh; init => _high = value; }
        private readonly float? _duty;
        public float Duty { get => _duty ?? ModulationOptionDefaults.SquareDuty; init => _duty = value; }

        internal SquareOptionNative ToNative() => new SquareOptionNative
        {
            Low = Low,
            High = High,
            Duty = Duty,
        };
    }

    public readonly struct FourierOption
    {
        private readonly bool _scaleFactorSet;
        private readonly float? _scaleFactor;

        public float? ScaleFactor
        {
            get => _scaleFactorSet ? _scaleFactor : ModulationOptionDefaults.FourierScaleFactor;
            init
            {
                _scaleFactor = value;
                _scaleFactorSet = true;
            }
        }

        private readonly bool? _clamp;
        public bool Clamp { get => _clamp ?? ModulationOptionDefaults.FourierClamp; init => _clamp = value; }
        private readonly byte? _offset;
        public byte Offset { get => _offset ?? ModulationOptionDefaults.FourierOffset; init => _offset = value; }

        internal FourierOptionNative ToNative() => new FourierOptionNative
        {
            HasScaleFactor = OptionNative.Flag(ScaleFactor.HasValue),
            ScaleFactor = ScaleFactor ?? 0f,
            Clamp = OptionNative.Flag(Clamp),
            Offset = Offset,
        };
    }

    public readonly struct SineComponent
    {
        public Freq Freq { get; }
        public SineOption Option { get; }

        public SineComponent(Freq freq, SineOption option)
        {
            Freq = freq;
            Option = option;
        }
    }

    internal static class ModulationOptionDefaults
    {
        internal static readonly byte SineAmplitude;
        internal static readonly byte SineOffset;
        internal static readonly Angle SinePhase;
        internal static readonly bool SineClamp;
        internal static readonly byte SquareLow;
        internal static readonly byte SquareHigh;
        internal static readonly float SquareDuty;
        internal static readonly float? FourierScaleFactor;
        internal static readonly bool FourierClamp;
        internal static readonly byte FourierOffset;

        static ModulationOptionDefaults()
        {
            OptionNative.ThrowIfOutOfRange("preset", NativeModulation.tixel_modulation_sine_option_default(out SineAmplitude, out SineOffset, out var phase, out SineClamp));
            SinePhase = Angle.FromRad(phase);
            OptionNative.ThrowIfOutOfRange("preset", NativeModulation.tixel_modulation_square_option_default(out SquareLow, out SquareHigh, out SquareDuty));
            OptionNative.ThrowIfOutOfRange("preset", NativeModulation.tixel_modulation_fourier_option_default(out var hasScaleFactor, out var scaleFactor, out FourierClamp, out FourierOffset));
            FourierScaleFactor = hasScaleFactor ? scaleFactor : (float?)null;
        }
    }
}
