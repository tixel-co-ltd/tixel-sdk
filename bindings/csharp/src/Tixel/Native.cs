using System;
using System.Runtime.InteropServices;

namespace Tixel
{
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    internal delegate void CompletionCallback(int code, IntPtr value, IntPtr msg, IntPtr userData);

    [StructLayout(LayoutKind.Sequential)]
    internal struct StmControlPointNative
    {
        public float X;
        public float Y;
        public float Z;
        public byte PhaseOffset;
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct FirmwareVersionNative
    {
        public byte Major;
        public byte Minor;
        public ushort Patch;
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct FirmwareConfigNative
    {
        public ulong PtpSyncIntervalNs;
        public ulong PtpStepThresholdNs;
        public uint PtpMaxRatePpb;
        public uint PtpKpMilli;
        public uint PtpKiMilli;
        public byte HasFailsafeHostTimeout;
        public ulong FailsafeHostTimeoutNs;
        public byte HasFailsafePtpUnlockTimeout;
        public ulong FailsafePtpUnlockTimeoutNs;
        public byte HasWatchdogTimeout;
        public ulong WatchdogTimeoutNs;
    }

    internal static class NativeClient
    {
        private const string Lib = "tixelcapi";

        static NativeClient() => NativeAbi.Verify(Lib, tixel_abi_version());

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        private static extern uint tixel_abi_version();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_transport_option_default(out TransportOptionNative option);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_params_default_max_inflight();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern float tixel_foci_stm_option_default_sound_speed();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_silencer_default_completion_time(out ulong intensityNs, out ulong phaseNs, [MarshalAs(UnmanagedType.I1)] out bool strictMode);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_write_foci_buffer(byte bank, uint startIndex, StmControlPointNative[] points, UIntPtr numSamples, byte numFoci, byte[] intensities);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_clear();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_release_failsafe();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_configure_foci_geometry();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_set_silencer_completion_time(ulong intensityNs, ulong phaseNs, [MarshalAs(UnmanagedType.I1)] bool strict);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_set_silencer_update_rate(ushort intensity, ushort phase);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_set_silencer_disable();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_set_output_mask(byte[] masks, UIntPtr[] lens, UIntPtr numDevices);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_set_phase_correction(IntPtr phases);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_set_pulse_width_table(byte[] table);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_set_pulse_width_table_default();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pulse_width_new(byte raw, byte[] outErr, UIntPtr outErrLen);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pulse_width_from_duty(float duty, out byte @out, byte[] outErr, UIntPtr outErrLen);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_foci_stm(ushort configDivide, StmControlPointNative[] points, UIntPtr numSamples, byte numFoci, byte[] intensities, byte bank, float soundSpeedMPerS, ushort loopRep, byte transitionMode);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_pattern_stm(ushort configDivide, IntPtr[] phases, UIntPtr numPhases, IntPtr[] intensities, UIntPtr numIntensities, byte bank, ushort loopRep, byte transitionMode, byte encoding);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_op_free(IntPtr op);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_command_each(IntPtr[] ops, UIntPtr numDevices);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_command_sequence(IntPtr[] ops, UIntPtr len);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_frames_new();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_frames_encode_into(FramesHandle frames, GeometryHandle geometry, IntPtr command, byte[] outErr, UIntPtr outErrLen);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_frames_num_frames(FramesHandle frames);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_frames_free(IntPtr frames);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_firmware_config_default(out FirmwareConfigNative @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_cancel_token_new();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_cancel_token_cancel(IntPtr token);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_cancel_token_free(IntPtr token);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_open(GeometryHandle geometry, byte ifaceKind, [MarshalAs(UnmanagedType.LPUTF8Str)] string? iface, TransportOptionNative option, IntPtr cancel, CompletionCallback cb, IntPtr userData);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_client_num_devices(ClientHandle client);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_send(ClientHandle client, FramesHandle frames, IntPtr cancel, CompletionCallback cb, IntPtr userData);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_send_streaming(ClientHandle client, FramesHandle frames, IntPtr cancel, CompletionCallback cb, IntPtr userData);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_init_arrays(ClientHandle client, IntPtr cancel, CompletionCallback cb, IntPtr userData);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_reset_arrays(ClientHandle client, IntPtr cancel, CompletionCallback cb, IntPtr userData);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_realign(ClientHandle client, IntPtr cancel, CompletionCallback cb, IntPtr userData);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_store_phase_correction(ClientHandle client, IntPtr cancel, CompletionCallback cb, IntPtr userData);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_restore_phase_correction(ClientHandle client, IntPtr cancel, CompletionCallback cb, IntPtr userData);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_set_config(ClientHandle client, FirmwareConfigNative config, IntPtr cancel, CompletionCallback cb, IntPtr userData);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_read_config(ClientHandle client, IntPtr cancel, CompletionCallback cb, IntPtr userData);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_firmware_config_array_len(IntPtr array);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_firmware_config_array_get(IntPtr array, UIntPtr index, out FirmwareConfigNative @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_firmware_config_array_free(IntPtr array);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_read_firmware_version(ClientHandle client, IntPtr cancel, CompletionCallback cb, IntPtr userData);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_read_array_firmware_version(ClientHandle client, IntPtr cancel, CompletionCallback cb, IntPtr userData);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_firmware_version_array_num_units(IntPtr array);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_firmware_version_array_len(IntPtr array, UIntPtr unit);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_firmware_version_array_get(IntPtr array, UIntPtr unit, UIntPtr index, out FirmwareVersionNative @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_firmware_version_array_free(IntPtr array);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_client_free(IntPtr client);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_tracing_option_default([Out] byte[] outDefaultFilter, UIntPtr outDefaultFilterLen, out byte outWriter);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_init_tracing(byte[] defaultFilter, byte writer, [Out] byte[] outErr, UIntPtr outErrLen);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_tracing_guard_free(IntPtr guard);
    }
}
