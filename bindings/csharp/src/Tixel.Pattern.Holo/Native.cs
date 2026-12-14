using System;
using System.Runtime.InteropServices;

namespace Tixel.Holo
{
    [StructLayout(LayoutKind.Sequential)]
    internal struct IntensityConstraintNative
    {
        public byte Kind;
        public byte Min;
        public byte Max;
        public float Multiply;
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct HoloAmplitudeTargetNative
    {
        public float X;
        public float Y;
        public float Z;
        public float AmplitudePa;
    }

    internal static class NativeHolo
    {
        private const string Lib = "tixel_pattern_holo";

        static NativeHolo() => NativeAbi.Verify(Lib, tixel_abi_version());

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        private static extern uint tixel_abi_version();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern float tixel_holo_amplitude_pascal(float value);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern float tixel_holo_amplitude_kilo_pascal(float value);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern float tixel_holo_amplitude_from_db(float value);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_holo_naive_option_default(out IntensityConstraintNative constraint, out byte directivity);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_holo_gs_option_default(out UIntPtr repeat, out IntensityConstraintNative constraint, out byte directivity);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_holo_gspat_option_default(out UIntPtr repeat, out IntensityConstraintNative constraint, out byte directivity);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_holo_greedy_option_default(out byte phaseQuantizationLevels, out byte directivity);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_holo_naive(GeometryHandle geometry, HoloAmplitudeTargetNative[] foci, UIntPtr numFoci, float wavelengthMm, in IntensityConstraintNative constraint, byte directivity, byte[]? mask, PhaseBufferHandle phases, IntensityBufferHandle intensities, byte[] outErr, UIntPtr outErrLen);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_holo_gs(GeometryHandle geometry, HoloAmplitudeTargetNative[] foci, UIntPtr numFoci, float wavelengthMm, UIntPtr repeat, in IntensityConstraintNative constraint, byte directivity, byte[]? mask, PhaseBufferHandle phases, IntensityBufferHandle intensities, byte[] outErr, UIntPtr outErrLen);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_holo_gspat(GeometryHandle geometry, HoloAmplitudeTargetNative[] foci, UIntPtr numFoci, float wavelengthMm, UIntPtr repeat, in IntensityConstraintNative constraint, byte directivity, byte[]? mask, PhaseBufferHandle phases, IntensityBufferHandle intensities, byte[] outErr, UIntPtr outErrLen);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_holo_greedy(GeometryHandle geometry, HoloAmplitudeTargetNative[] foci, UIntPtr numFoci, float wavelengthMm, IntensityBufferHandle intensities, uint[] order, UIntPtr orderLen, byte phaseQuantizationLevels, byte directivity, PhaseBufferHandle dst, byte[] outErr, UIntPtr outErrLen);
    }
}
