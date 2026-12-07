using System;
using System.Numerics;

namespace Tixel
{
    public enum TixelErrorCode
    {
        Error = -1,
        Timeout = -2,
        Device = -3,
        Network = -4,
        InvalidArgument = -5,
        Aborted = -7,
    }

    public sealed class TixelException : Exception
    {
        public TixelErrorCode Code { get; }

        public TixelException(string message) : this(message, TixelErrorCode.Error)
        {
        }

        public TixelException(string message, TixelErrorCode code) : base(message)
        {
            Code = code;
        }

        internal static TixelException FromNative(int code, string message) =>
            new TixelException(message, Enum.IsDefined(typeof(TixelErrorCode), code) ? (TixelErrorCode)code : TixelErrorCode.Error);

        internal static TixelException FromNative(int code, byte[] err) => FromNative(code, NativeUtil.Utf8(err));
    }

    public static class Params
    {
        public static readonly TimeSpan UltrasoundPeriod = OptionNative.FromNanos(NativeCore.tixel_core_params_ultrasound_period_ns());
        public static readonly uint UltrasoundFreqHz = NativeCore.tixel_core_params_ultrasound_freq_hz();
        public static readonly int ModBufferSamples = (int)NativeCore.tixel_core_params_mod_buffer_samples();
        public static readonly int BufferSizeMin = (int)NativeCore.tixel_core_params_buffer_size_min();
        public static readonly int EmissionMaxIndices = (int)NativeCore.tixel_core_params_emission_max_indices();
        public static readonly byte NumFociMax = NativeCore.tixel_core_params_num_foci_max();
        public static readonly ushort PulseWidthPeriod = NativeCore.tixel_core_params_pulse_width_period();
        public static readonly byte OutputMaskUnity = NativeCore.tixel_core_params_output_mask_unity();
        public static readonly int PweTableSize = (int)NativeCore.tixel_core_params_pwe_table_size();
        public static readonly ushort Port = NativeCore.tixel_core_params_port();
    }

    public readonly struct TixelDevice : IEquatable<TixelDevice>
    {
        public static readonly int NumTransducers = (int)NativeCore.tixel_core_params_num_transducers();
        public static readonly int GridX = (int)NativeCore.tixel_core_params_grid_x();
        public static readonly int GridY = (int)NativeCore.tixel_core_params_grid_y();
        public static readonly float PitchMm = NativeCore.tixel_core_params_pitch_mm();
#if UNITY_5_3_OR_NEWER || TIXEL_UNITY
        public static readonly float DeviceWidth = NativeCore.tixel_core_params_device_width_mm() * 0.001f;
        public static readonly float DeviceHeight = NativeCore.tixel_core_params_device_height_mm() * 0.001f;
#else
        public static readonly float DeviceWidth = NativeCore.tixel_core_params_device_width_mm();
        public static readonly float DeviceHeight = NativeCore.tixel_core_params_device_height_mm();
#endif
        public static readonly float RotationNormTolerance = NativeCore.tixel_core_params_rotation_norm_tolerance();

        private readonly Quaternion? _rotation;

        public Vector3 Origin { get; }
        public Quaternion Rotation => _rotation ?? Coords.IdentityRotation;

        public TixelDevice(Vector3 origin)
        {
            Origin = origin;
            _rotation = null;
        }

        public TixelDevice(Vector3 origin, Quaternion rotation)
        {
            Origin = origin;
            _rotation = rotation;
        }

        public bool Equals(TixelDevice other) => Origin.Equals(other.Origin) && Rotation.Equals(other.Rotation);

        public override bool Equals(object? obj) => obj is TixelDevice other && Equals(other);

        public override int GetHashCode() => HashCode.Combine(Origin, Rotation);

        public static bool operator ==(TixelDevice left, TixelDevice right) => left.Equals(right);

        public static bool operator !=(TixelDevice left, TixelDevice right) => !left.Equals(right);

        internal NativeCore.DeviceNative ToNative()
        {
            var o = Coords.Point(Origin);
            var r = Coords.Rotation(Rotation);
            return new NativeCore.DeviceNative
            {
                Ox = o.X,
                Oy = o.Y,
                Oz = o.Z,
                Rw = r.W,
                Rx = r.X,
                Ry = r.Y,
                Rz = r.Z,
            };
        }
    }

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

    [System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]
    public readonly struct Emission : IEquatable<Emission>
    {
        public Phase Phase { get; }
        public Intensity Intensity { get; }

        public Emission(Phase phase, Intensity intensity)
        {
            Phase = phase;
            Intensity = intensity;
        }

        public static Emission Null => default;

        public Emission WithPhase(Phase phase) => new Emission(phase, Intensity);

        public Emission WithIntensity(Intensity intensity) => new Emission(Phase, intensity);

        public bool Equals(Emission other) => Phase == other.Phase && Intensity == other.Intensity;

        public override bool Equals(object? obj) => obj is Emission other && Equals(other);

        public override int GetHashCode() => HashCode.Combine(Phase, Intensity);

        public override string ToString() => $"Emission {{ phase: {Phase.Value}, intensity: {Intensity.Value} }}";

        public static bool operator ==(Emission left, Emission right) => left.Equals(right);

        public static bool operator !=(Emission left, Emission right) => !left.Equals(right);
    }
}
