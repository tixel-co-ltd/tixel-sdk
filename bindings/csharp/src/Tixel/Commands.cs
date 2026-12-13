using System;
using System.Collections.Generic;
using System.Linq;

namespace Tixel
{
    public interface ISilencerConfig
    {
        internal IntPtr CreateOp();
    }

    internal static class SilencerDefaults
    {
        internal static readonly TimeSpan CompletionIntensity;
        internal static readonly TimeSpan CompletionPhase;
        internal static readonly bool StrictMode;

        static SilencerDefaults()
        {
            OptionNative.Apply("preset", NativeClient.tixel_silencer_default_completion_time(out var intensity, out var phase, out StrictMode));
            CompletionIntensity = OptionNative.FromNanos(intensity);
            CompletionPhase = OptionNative.FromNanos(phase);
        }
    }

    public readonly struct FixedCompletionTime : ISilencerConfig
    {
        private readonly TimeSpan? _intensity;
        public TimeSpan Intensity { get => _intensity ?? SilencerDefaults.CompletionIntensity; init => _intensity = value; }
        private readonly TimeSpan? _phase;
        public TimeSpan Phase { get => _phase ?? SilencerDefaults.CompletionPhase; init => _phase = value; }
        private readonly bool? _strictMode;
        public bool StrictMode { get => _strictMode ?? SilencerDefaults.StrictMode; init => _strictMode = value; }

        IntPtr ISilencerConfig.CreateOp()
        {
            OptionNative.Apply("intensity", Intensity < TimeSpan.Zero ? -1 : 0);
            OptionNative.Apply("phase", Phase < TimeSpan.Zero ? -1 : 0);
            return NativeClient.tixel_op_set_silencer_completion_time(
                OptionNative.ToNanos(Intensity), OptionNative.ToNanos(Phase), StrictMode);
        }
    }

    public readonly struct FixedUpdateRate : ISilencerConfig
    {
        public ushort Intensity { get; }
        public ushort Phase { get; }

        public FixedUpdateRate(ushort intensity, ushort phase)
        {
            Intensity = intensity;
            Phase = phase;
        }

        IntPtr ISilencerConfig.CreateOp()
        {
            var op = NativeClient.tixel_op_set_silencer_update_rate(Intensity, Phase);
            if (op == IntPtr.Zero)
            {
                throw new TixelException("silencer update rate must be >= 1", TixelErrorCode.InvalidArgument);
            }
            return op;
        }
    }

    public sealed class SetSilencer : ICommand
    {
        private readonly ISilencerConfig? _config;
        private readonly bool _disable;

        public SetSilencer() : this(new FixedCompletionTime())
        {
        }

        public SetSilencer(ISilencerConfig config)
        {
            _config = config;
        }

        private SetSilencer(bool disable)
        {
            _disable = disable;
        }

        public static SetSilencer Disable() => new SetSilencer(true);

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            _disable ? NativeClient.tixel_op_set_silencer_disable() : _config!.CreateOp();
    }

    public sealed class SetOutputMask : ICommand
    {
        private readonly bool[][] _masks;

        public SetOutputMask(bool[][] masks)
        {
            _masks = masks ?? throw new ArgumentNullException(nameof(masks));
        }

        IntPtr ICommand.CreateOp(Geometry geometry)
        {
            var lens = new UIntPtr[_masks.Length];
            var flat = new List<byte>();
            for (var i = 0; i < _masks.Length; i++)
            {
                var mask = _masks[i] ?? throw new ArgumentNullException(nameof(_masks));
                lens[i] = (UIntPtr)mask.Length;
                foreach (var on in mask)
                {
                    flat.Add(on ? (byte)1 : (byte)0);
                }
            }
            return NativeClient.tixel_op_set_output_mask(flat.ToArray(), lens, (UIntPtr)_masks.Length);
        }
    }

    public readonly struct PulseWidth : IEquatable<PulseWidth>
    {
        private readonly byte _value;

        public PulseWidth(byte pulseWidth)
        {
            var err = new byte[NativeAbi.ErrorBufferLength];
            if (NativeClient.tixel_pulse_width_new(pulseWidth, err, (UIntPtr)err.Length) != 0)
            {
                throw new TixelException(NativeUtil.Utf8(err), TixelErrorCode.InvalidArgument);
            }
            _value = pulseWidth;
        }

        public static PulseWidth FromDuty(float duty)
        {
            var err = new byte[NativeAbi.ErrorBufferLength];
            if (NativeClient.tixel_pulse_width_from_duty(duty, out var value, err, (UIntPtr)err.Length) != 0)
            {
                throw new TixelException(NativeUtil.Utf8(err), TixelErrorCode.InvalidArgument);
            }
            return new PulseWidth(value);
        }

        public byte Value => _value;

        public bool Equals(PulseWidth other) => _value == other._value;

        public override bool Equals(object? obj) => obj is PulseWidth other && Equals(other);

        public override int GetHashCode() => _value;

        public static bool operator ==(PulseWidth left, PulseWidth right) => left.Equals(right);

        public static bool operator !=(PulseWidth left, PulseWidth right) => !left.Equals(right);
    }

    public sealed class SetPulseWidthTable : ICommand
    {
        public static readonly int TableSize = Params.PweTableSize;

        private readonly PulseWidth[]? _table;

        public SetPulseWidthTable()
        {
            _table = null;
        }

        public SetPulseWidthTable(PulseWidth[] table)
        {
            if (table.Length != TableSize)
            {
                throw new TixelException($"pulse width table requires {TableSize} values", TixelErrorCode.InvalidArgument);
            }
            _table = table;
        }

        public static PulseWidth[] EmptyTable() => new PulseWidth[TableSize];

        IntPtr ICommand.CreateOp(Geometry geometry)
        {
            if (_table is null)
            {
                return NativeClient.tixel_op_set_pulse_width_table_default();
            }
            var native = new byte[TableSize];
            for (var i = 0; i < TableSize; i++)
            {
                native[i] = _table[i].Value;
            }
            return NativeClient.tixel_op_set_pulse_width_table(native);
        }
    }

    public sealed class Clear : ICommand
    {
        IntPtr ICommand.CreateOp(Geometry geometry) => NativeClient.tixel_op_clear();
    }

    public sealed class ReleaseFailsafe : ICommand
    {
        IntPtr ICommand.CreateOp(Geometry geometry) => NativeClient.tixel_op_release_failsafe();
    }

    public sealed class Synchronize : ICommand
    {
        IntPtr ICommand.CreateOp(Geometry geometry) => NativeClient.tixel_op_synchronize();
    }

    public sealed class ConfigureFociGeometry : ICommand
    {
        IntPtr ICommand.CreateOp(Geometry geometry) => NativeClient.tixel_op_configure_foci_geometry();
    }

    public sealed class SetPhaseCorrection : ICommand
    {
        private readonly PhaseBuffer _phases;

        public SetPhaseCorrection(PhaseBuffer phases)
        {
            _phases = phases;
        }

        IntPtr ICommand.CreateOp(Geometry geometry)
        {
            using var lease = new HandleLease(_phases.Handle);
            return NativeClient.tixel_op_set_phase_correction(lease.Pointer);
        }
    }

    public static class Command
    {
        public static ICommand Each(Func<Device, ICommand?> factory)
        {
            if (factory == null)
            {
                throw new ArgumentNullException(nameof(factory));
            }
            return new EachCommand(factory);
        }
    }

    internal sealed class EachCommand : ICommand
    {
        private readonly Func<Device, ICommand?> _factory;

        internal EachCommand(Func<Device, ICommand?> factory)
        {
            _factory = factory;
        }

        IntPtr ICommand.CreateOp(Geometry geometry)
        {
            var ops = new IntPtr[geometry.NumDevices];
            var created = new List<(ICommand Command, IntPtr Op)>();
            try
            {
                for (var i = 0; i < ops.Length; i++)
                {
                    var command = _factory(geometry[i]);
                    if (command == null)
                    {
                        continue;
                    }
                    var index = created.FindIndex(entry => ReferenceEquals(entry.Command, command));
                    if (index < 0)
                    {
                        var op = command.CreateOp(geometry);
                        if (op == IntPtr.Zero)
                        {
                            throw new TixelException("failed to create the command", TixelErrorCode.InvalidArgument);
                        }
                        created.Add((command, op));
                        index = created.Count - 1;
                    }
                    ops[i] = created[index].Op;
                }
                var handle = NativeClient.tixel_command_each(ops, (UIntPtr)ops.Length);
                if (handle == IntPtr.Zero)
                {
                    throw new TixelException("failed to compose the commands", TixelErrorCode.InvalidArgument);
                }
                return handle;
            }
            catch
            {
                foreach (var entry in created)
                {
                    NativeClient.tixel_op_free(entry.Op);
                }
                throw;
            }
        }
    }

    internal sealed class SequenceCommand : ICommand
    {
        private readonly ICommand[] _commands;

        private SequenceCommand(ICommand[] commands)
        {
            _commands = commands;
        }

        internal static SequenceCommand Of(IEnumerable<ICommand> commands)
        {
            if (commands == null)
            {
                throw new ArgumentNullException(nameof(commands));
            }
            var snapshot = commands.ToArray();
            if (snapshot.Any(command => command == null))
            {
                throw new ArgumentNullException(nameof(commands));
            }
            return new SequenceCommand(snapshot);
        }

        IntPtr ICommand.CreateOp(Geometry geometry)
        {
            var ops = new IntPtr[_commands.Length];
            try
            {
                for (var i = 0; i < ops.Length; i++)
                {
                    ops[i] = _commands[i].CreateOp(geometry);
                    if (ops[i] == IntPtr.Zero)
                    {
                        throw new TixelException("failed to create the command", TixelErrorCode.InvalidArgument);
                    }
                }
                var handle = NativeClient.tixel_command_sequence(ops, (UIntPtr)ops.Length);
                if (handle == IntPtr.Zero)
                {
                    throw new TixelException("failed to compose the commands", TixelErrorCode.InvalidArgument);
                }
                return handle;
            }
            catch
            {
                foreach (var op in ops)
                {
                    if (op != IntPtr.Zero)
                    {
                        NativeClient.tixel_op_free(op);
                    }
                }
                throw;
            }
        }
    }

}
