using System;
using System.Runtime.InteropServices;

namespace Tixel
{
    [StructLayout(LayoutKind.Sequential)]
    internal struct SineOptionNative
    {
        public byte Amplitude;
        public byte Offset;
        public float PhaseRad;
        public byte Clamp;
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct SquareOptionNative
    {
        public byte Low;
        public byte High;
        public float Duty;
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct FourierOptionNative
    {
        public byte HasScaleFactor;
        public float ScaleFactor;
        public byte Clamp;
        public byte Offset;
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct SineComponentNative
    {
        public float Freq;
        public SineOptionNative Option;
    }

    internal static class NativeModulation
    {
        private const string Lib = "tixel_modulation";

        static NativeModulation() => NativeAbi.Verify(Lib, tixel_abi_version());

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        private static extern uint tixel_abi_version();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_modulation_buffer_new();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_modulation_buffer_from_bytes(byte[] data, UIntPtr len);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_modulation_buffer_len(ModulationBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_modulation_buffer_get(ModulationBufferHandle buffer, UIntPtr index, out byte @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_modulation_buffer_set(ModulationBufferHandle buffer, UIntPtr index, byte value);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_modulation_buffer_free(IntPtr buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        [return: MarshalAs(UnmanagedType.I1)]
        internal static extern bool tixel_modulation_samples_per_period(ushort divider, float freqHz, out uint outValue);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_modulation_sine_option_default(out byte amplitude, out byte offset, out float phaseRad, [MarshalAs(UnmanagedType.I1)] out bool clamp);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_modulation_square_option_default(out byte low, out byte high, out float duty);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_modulation_fourier_option_default([MarshalAs(UnmanagedType.I1)] out bool hasScaleFactor, out float scaleFactor, [MarshalAs(UnmanagedType.I1)] out bool clamp, out byte offset);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_modulation_sine(float freq, SineOptionNative option, ushort samplingDivide, ModulationBufferHandle buffer, byte[] outErr, UIntPtr outErrLen);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_modulation_square(float freq, SquareOptionNative option, ushort samplingDivide, ModulationBufferHandle buffer, byte[] outErr, UIntPtr outErrLen);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_modulation_fourier(SineComponentNative[] components, UIntPtr numComponents, FourierOptionNative option, ushort samplingDivide, ModulationBufferHandle buffer, byte[] outErr, UIntPtr outErrLen);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_modulation_buffer_copy_to(ModulationBufferHandle buffer, [Out] byte[] dst, UIntPtr len);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_modulation_constant(byte amplitude, ModulationBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_modulation_radiation_pressure(ModulationBufferHandle buffer);
    }

    internal static class NativeModulationOp
    {
        private const string Lib = "tixelcapi";

        static NativeModulationOp() => NativeAbi.Verify(Lib, tixel_abi_version());

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        private static extern uint tixel_abi_version();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_modulation(byte bank, ushort samplingDivide, ModulationBufferHandle modulationBuffer, ushort loopRep, byte transitionMode);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_write_modulation_buffer(byte bank, uint offset, ModulationBufferHandle modulationBuffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_config_modulation(byte bank, ushort samplingDivide, uint size, ushort rep);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_activate_modulation_bank(byte bank, byte transitionMode);
    }
}
