using System;
using System.Runtime.InteropServices;
using System.Text;

namespace Tixel
{
    internal static class NativeCore
    {
        private const string Lib = "tixel_core";

        static NativeCore() => NativeAbi.Verify(Lib, tixel_abi_version());

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        private static extern uint tixel_abi_version();

        [StructLayout(LayoutKind.Sequential)]
        internal struct DeviceNative
        {
            public float Ox, Oy, Oz;
            public float Rw, Rx, Ry, Rz;
        }

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_core_geometry_new(DeviceNative[] devices, UIntPtr len, byte[] outErr, UIntPtr outErrLen);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_core_geometry_num_devices(GeometryHandle geometry);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_core_geometry_center(GeometryHandle geometry, [Out] float[] outXyz);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_core_geometry_num_transducers(GeometryHandle geometry);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_core_device_num_transducers(GeometryHandle geometry, UIntPtr dev);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_core_device_idx(GeometryHandle geometry, UIntPtr dev);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_core_device_rotation(GeometryHandle geometry, UIntPtr dev, [Out] float[] outWijk);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_core_device_center(GeometryHandle geometry, UIntPtr dev, [Out] float[] outXyz);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_core_device_direction_x(GeometryHandle geometry, UIntPtr dev, [Out] float[] outXyz);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_core_device_direction_y(GeometryHandle geometry, UIntPtr dev, [Out] float[] outXyz);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_core_device_direction_axial(GeometryHandle geometry, UIntPtr dev, [Out] float[] outXyz);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_core_transducer_position(GeometryHandle geometry, UIntPtr dev, UIntPtr tr, [Out] float[] outXyz);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_core_geometry_clone(GeometryHandle geometry);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_core_geometry_free(IntPtr geometry);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_core_device_positions(GeometryHandle geometry, UIntPtr dev, [Out] float[] dst, UIntPtr len);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_core_device_to_local(GeometryHandle geometry, UIntPtr dev, float[] point, [Out] float[] outXyz);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern byte tixel_core_phase_from_rad(float radian);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern ulong tixel_core_params_ultrasound_period_ns();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern uint tixel_core_params_ultrasound_freq_hz();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_core_params_mod_buffer_samples();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_core_params_buffer_size_min();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_core_params_emission_max_indices();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern byte tixel_core_params_num_foci_max();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern ushort tixel_core_params_pulse_width_period();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern ushort tixel_core_params_port();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern float tixel_core_params_rotation_norm_tolerance();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_core_params_num_transducers();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_core_params_grid_x();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_core_params_grid_y();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern float tixel_core_params_pitch_mm();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern float tixel_core_params_device_width_mm();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern float tixel_core_params_device_height_mm();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_core_params_pwe_table_size();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern ushort tixel_core_sampling_config_freq_4k();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern ushort tixel_core_sampling_config_freq_40k();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_core_sampling_config_from_freq(float hz, out ushort @out, byte[] outErr, UIntPtr outErrLen);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_core_sampling_config_from_period(ulong nanos, out ushort @out, byte[] outErr, UIntPtr outErrLen);
    }

    internal static class NativeAbi
    {
        internal const ushort Major = 0;
        internal const ushort Minor = 0;
        internal const ushort Patch = 2;

        internal const int ErrorBufferLength = 1024;

        internal static void Verify(string library, uint actual)
        {
            var expected = ((uint)Major << 20) | ((uint)Minor << 10) | Patch;
            if (actual == expected)
            {
                return;
            }
            throw new TixelException(
                $"native library '{library}' reports C ABI version {actual >> 20}.{(actual >> 10) & 0x3FF}.{actual & 0x3FF}, " +
                $"but this binding requires exactly {Major}.{Minor}.{Patch}. " +
                "The managed package and the native library are from different releases.");
        }

        internal static void Check(Func<byte[], UIntPtr, int> call)
        {
            var err = new byte[ErrorBufferLength];
            var code = call(err, (UIntPtr)err.Length);
            if (code != 0)
            {
                throw TixelException.FromNative(code, err);
            }
        }
    }

    internal static class OptionNative
    {
        internal static TixelException OutOfRange(string field) =>
            new TixelException($"`{field}` is out of the range the native library accepts", TixelErrorCode.InvalidArgument);

        internal static void ThrowIfOutOfRange(string field, int code)
        {
            if (code != 0)
            {
                throw OutOfRange(field);
            }
        }

        internal static ulong RequiredNanos(string field, TimeSpan value) =>
            value < TimeSpan.Zero ? throw OutOfRange(field) : ToNanos(value);

        internal static ulong OptionalNanos(string field, TimeSpan? value) =>
            value is { } duration ? RequiredNanos(field, duration) : 0;

        internal static TimeSpan? FromOptionalNanos(byte hasValue, ulong ns) =>
            hasValue != 0 ? FromNanos(ns) : (TimeSpan?)null;

        internal static byte Flag(bool value) => (byte)(value ? 1 : 0);

        internal static ulong ToNanos(TimeSpan value) =>
            (ulong)value.Ticks > ulong.MaxValue / 100UL ? ulong.MaxValue : (ulong)value.Ticks * 100UL;

        internal static TimeSpan FromNanos(ulong ns) => TimeSpan.FromTicks((long)(ns / 100));
    }

    internal static class NativeUtil
    {
        internal static string Utf8(byte[] buffer)
        {
            var n = Array.IndexOf<byte>(buffer, 0);
            if (n < 0)
            {
                n = buffer.Length;
            }
            return Encoding.UTF8.GetString(buffer, 0, n);
        }

        internal static string PtrToString(IntPtr ptr)
        {
            return ptr == IntPtr.Zero ? string.Empty : Marshal.PtrToStringUTF8(ptr) ?? string.Empty;
        }
    }
}
