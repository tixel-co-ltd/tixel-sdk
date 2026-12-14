using System;

namespace Tixel
{
    public enum PatternBank : byte
    {
        B0 = 0,
        B1 = 1,
    }

    public sealed class WritePatternPhase : ICommand
    {
        private readonly PatternBank _bank;
        private readonly ushort _index;
        private readonly PhaseBuffer _phases;

        public WritePatternPhase(PatternBank bank, ushort index, PhaseBuffer phases)
        {
            _bank = bank;
            _index = index;
            _phases = phases ?? throw new ArgumentNullException(nameof(phases));
        }

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativePatternOp.tixel_op_write_pattern_phase((byte)_bank, _index, _phases.Handle);
    }

    public sealed class WritePatternIntensity : ICommand
    {
        private readonly PatternBank _bank;
        private readonly ushort _index;
        private readonly IntensityBuffer _intensities;

        public WritePatternIntensity(PatternBank bank, ushort index, IntensityBuffer intensities)
        {
            _bank = bank;
            _index = index;
            _intensities = intensities ?? throw new ArgumentNullException(nameof(intensities));
        }

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativePatternOp.tixel_op_write_pattern_intensity((byte)_bank, _index, _intensities.Handle);
    }

    public sealed class WritePatternPacked : ICommand
    {
        private readonly PatternBank _bank;
        private readonly ushort _index;
        private readonly PhaseBuffer _phases;
        private readonly IntensityBuffer _intensities;

        public WritePatternPacked(PatternBank bank, ushort index, PhaseBuffer phases, IntensityBuffer intensities)
        {
            _bank = bank;
            _index = index;
            _phases = phases ?? throw new ArgumentNullException(nameof(phases));
            _intensities = intensities ?? throw new ArgumentNullException(nameof(intensities));
        }

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativePatternOp.tixel_op_write_pattern_packed((byte)_bank, _index, _phases.Handle, _intensities.Handle);
    }

    public sealed class WritePatternFused : ICommand
    {
        private readonly PatternBank _bank;
        private readonly TransitionMode _transitionMode;
        private readonly PhaseBuffer _phases;
        private readonly IntensityBuffer _intensities;

        public WritePatternFused(PatternBank bank, TransitionMode transitionMode, PhaseBuffer phases, IntensityBuffer intensities)
        {
            _bank = bank;
            _transitionMode = transitionMode;
            _phases = phases ?? throw new ArgumentNullException(nameof(phases));
            _intensities = intensities ?? throw new ArgumentNullException(nameof(intensities));
        }

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativePatternOp.tixel_op_write_pattern_fused((byte)_bank, (byte)_transitionMode, _phases.Handle, _intensities.Handle);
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
            NativePatternOp.tixel_op_config_pattern((byte)_bank, _config.Divide(), _size, _loopBehavior.Wire);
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
