using System;
using System.Runtime.InteropServices;

namespace Tixel
{
    public enum PatternBank : byte
    {
        B0 = 0,
        B1 = 1,
    }

    internal static class NativePatternOp
    {
        private const string Lib = "tixelcapi";

        static NativePatternOp() => NativeAbi.Verify(Lib, tixel_abi_version());

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        private static extern uint tixel_abi_version();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_pattern(byte bank, EmissionBufferHandle emissions, byte transitionMode, byte encoding);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_write_pattern_component(byte component, byte bank, ushort index, EmissionBufferHandle emissions);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_write_pattern_packed(byte bank, ushort index, EmissionBufferHandle emissions);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_write_pattern_fused(byte bank, byte transitionMode, EmissionBufferHandle emissions);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_config_pattern(byte bank, ushort samplingDivide, uint size, ushort loopRep);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_config_foci_pattern(byte numFoci, byte coordShift, float soundSpeedMPerS);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_op_activate_pattern_bank(byte bank, byte transitionMode);
    }

    public sealed class WritePatternComponent : ICommand
    {
        private readonly EmissionComponent _component;
        private readonly PatternBank _bank;
        private readonly ushort _index;
        private readonly EmissionBuffer _emissions;

        public WritePatternComponent(EmissionComponent component, PatternBank bank, ushort index, EmissionBuffer emissions)
        {
            _component = component;
            _bank = bank;
            _index = index;
            _emissions = emissions ?? throw new ArgumentNullException(nameof(emissions));
        }

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativePatternOp.tixel_op_write_pattern_component((byte)_component, (byte)_bank, _index, _emissions.Handle);
    }

    public sealed class WritePatternPacked : ICommand
    {
        private readonly PatternBank _bank;
        private readonly ushort _index;
        private readonly EmissionBuffer _emissions;

        public WritePatternPacked(PatternBank bank, ushort index, EmissionBuffer emissions)
        {
            _bank = bank;
            _index = index;
            _emissions = emissions ?? throw new ArgumentNullException(nameof(emissions));
        }

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativePatternOp.tixel_op_write_pattern_packed((byte)_bank, _index, _emissions.Handle);
    }

    public sealed class WritePatternFused : ICommand
    {
        private readonly PatternBank _bank;
        private readonly TransitionMode _transitionMode;
        private readonly EmissionBuffer _emissions;

        public WritePatternFused(PatternBank bank, TransitionMode transitionMode, EmissionBuffer emissions)
        {
            _bank = bank;
            _transitionMode = transitionMode;
            _emissions = emissions ?? throw new ArgumentNullException(nameof(emissions));
        }

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativePatternOp.tixel_op_write_pattern_fused((byte)_bank, (byte)_transitionMode, _emissions.Handle);
    }

    public sealed class ConfigPattern : ICommand
    {
        private readonly PatternBank _bank;
        private readonly SamplingConfig _config;
        private readonly uint _size;
        private readonly LoopBehavior _loopBehavior;

        public ConfigPattern(PatternBank bank, SamplingConfig config, uint size, LoopBehavior loopBehavior)
        {
            _bank = bank;
            _config = config;
            _size = size;
            _loopBehavior = loopBehavior;
        }

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativePatternOp.tixel_op_config_pattern((byte)_bank, _config.DivideForNative(), _size, _loopBehavior.Wire);
    }

    public sealed class ConfigFociPattern : ICommand
    {
        private readonly byte _numFoci;
        private readonly byte _coordShift;
        private readonly Velocity _soundSpeed;

        public ConfigFociPattern(byte numFoci, byte coordShift, Velocity soundSpeed)
        {
            _numFoci = numFoci;
            _coordShift = coordShift;
            _soundSpeed = soundSpeed;
        }

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativePatternOp.tixel_op_config_foci_pattern(_numFoci, _coordShift, _soundSpeed.MS);
    }

    public sealed class ActivatePatternBank : ICommand
    {
        private readonly PatternBank _bank;
        private readonly TransitionMode _transitionMode;

        public ActivatePatternBank(PatternBank bank, TransitionMode transitionMode)
        {
            _bank = bank;
            _transitionMode = transitionMode;
        }

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativePatternOp.tixel_op_activate_pattern_bank((byte)_bank, (byte)_transitionMode);
    }
}
