using System;

namespace Tixel
{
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

    public static class Params
    {
        public static readonly TimeSpan UltrasoundPeriod = OptionNative.FromNanos(NativeCore.tixel_core_params_ultrasound_period_ns());
        public static readonly uint UltrasoundFreqHz = NativeCore.tixel_core_params_ultrasound_freq_hz();
        public static readonly int ModBufferSamples = (int)NativeCore.tixel_core_params_mod_buffer_samples();
        public static readonly int BufferSizeMin = (int)NativeCore.tixel_core_params_buffer_size_min();
        public static readonly int EmissionMaxIndices = (int)NativeCore.tixel_core_params_emission_max_indices();
        public static readonly byte NumFociMax = NativeCore.tixel_core_params_num_foci_max();
        public static readonly ushort PulseWidthPeriod = NativeCore.tixel_core_params_pulse_width_period();
        public static readonly int PweTableSize = (int)NativeCore.tixel_core_params_pwe_table_size();
        public static readonly ushort Port = NativeCore.tixel_core_params_port();
    }
}
