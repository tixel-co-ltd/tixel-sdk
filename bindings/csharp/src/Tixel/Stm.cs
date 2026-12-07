using System;
using System.Collections.Generic;
using System.Numerics;
using System.Runtime.InteropServices;

namespace Tixel
{
    internal static class FociPoints
    {
        internal static (StmControlPointNative[] Points, byte[] Intensities, byte NumFoci) Flatten(IReadOnlyList<ControlPoints> samples, string command)
        {
            if (samples.Count == 0)
            {
                throw new TixelException($"{command} requires at least one sample", TixelErrorCode.InvalidArgument);
            }
            var firstFoci = samples[0].Points?.Length ?? 0;
            if (firstFoci < 1 || firstFoci > Params.NumFociMax)
            {
                throw new TixelException($"number of foci per sample must be 1..={Params.NumFociMax}", TixelErrorCode.InvalidArgument);
            }
            var numFoci = (byte)firstFoci;
            var points = new StmControlPointNative[samples.Count * numFoci];
            var intensities = new byte[samples.Count];
            for (var i = 0; i < samples.Count; i++)
            {
                if ((samples[i].Points?.Length ?? 0) != numFoci)
                {
                    throw new TixelException($"all {command} samples must have the same number of foci", TixelErrorCode.InvalidArgument);
                }
                intensities[i] = samples[i].Intensity.Value;
                for (var j = 0; j < numFoci; j++)
                {
                    var cp = samples[i].Points[j];
                    var p = Coords.Point(cp.Point);
                    points[i * numFoci + j] = new StmControlPointNative
                    {
                        X = p.X,
                        Y = p.Y,
                        Z = p.Z,
                        PhaseOffset = cp.PhaseOffset.Value,
                    };
                }
            }
            return (points, intensities, numFoci);
        }
    }

    public readonly struct ControlPoint
    {
        public Vector3 Point { get; }
        public Phase PhaseOffset { get; }

        public ControlPoint(Vector3 point, Phase phaseOffset)
        {
            Point = point;
            PhaseOffset = phaseOffset;
        }

        public static explicit operator ControlPoint(Vector3 point) => new ControlPoint(point, Phase.Zero);
    }

    public readonly struct ControlPoints
    {
        public ControlPoint[] Points { get; }
        public Intensity Intensity { get; }

        public ControlPoints(ControlPoint[] points, Intensity intensity)
        {
            Points = points;
            Intensity = intensity;
        }

        public static explicit operator ControlPoints(Vector3 point) => (ControlPoints)(ControlPoint)point;

        public static explicit operator ControlPoints(ControlPoint point) => new ControlPoints(new[] { point }, Intensity.Max);

        public static explicit operator ControlPoints(Vector3[] points)
        {
            if (points == null)
            {
                throw new ArgumentNullException(nameof(points));
            }
            var controlPoints = new ControlPoint[points.Length];
            for (var i = 0; i < points.Length; i++)
            {
                controlPoints[i] = (ControlPoint)points[i];
            }
            return new ControlPoints(controlPoints, Intensity.Max);
        }
    }

    internal static class FociStmDefaults
    {
        internal static readonly Velocity SoundSpeed = Velocity.FromMS(NativeClient.tixel_foci_stm_option_default_sound_speed());
    }

    public readonly struct FociStmOption
    {
        public PatternBank Bank { get; init; }
        private readonly Velocity? _soundSpeed;
        public Velocity SoundSpeed { get => _soundSpeed ?? FociStmDefaults.SoundSpeed; init => _soundSpeed = value; }
        public LoopBehavior LoopBehavior { get; init; }
        public TransitionMode TransitionMode { get; init; }
    }

    public readonly struct PatternStmOption
    {
        public PatternBank Bank { get; init; }
        public PatternEncoding Encoding { get; init; }
        public LoopBehavior LoopBehavior { get; init; }
        public TransitionMode TransitionMode { get; init; }
    }

    public sealed class FociStm : ICommand
    {
        private readonly SamplingConfig _config;
        private readonly IReadOnlyList<ControlPoints> _points;
        private readonly FociStmOption _option;

        public FociStm(SamplingConfig config, IReadOnlyList<ControlPoints> points, FociStmOption option)
        {
            _config = config;
            _points = points;
            _option = option;
        }

        IntPtr ICommand.CreateOp(Geometry geometry)
        {
            var (points, intensities, numFoci) = FociPoints.Flatten(_points, "FociStm");
            return NativeClient.tixel_op_foci_stm(_config.DivideForNative(), points, (UIntPtr)_points.Count, numFoci, intensities,
                (byte)_option.Bank, _option.SoundSpeed.MS, _option.LoopBehavior.Wire, (byte)_option.TransitionMode);
        }
    }

    public sealed class PatternStm : ICommand
    {
        private readonly SamplingConfig _config;
        private readonly PhaseBuffer[] _phases;
        private readonly IntensityBuffer[] _intensities;
        private readonly PatternStmOption _option;

        public PatternStm(SamplingConfig config, PhaseBuffer[] phases, IntensityBuffer[] intensities, PatternStmOption option)
        {
            _config = config;
            _phases = phases ?? throw new ArgumentNullException(nameof(phases));
            _intensities = intensities ?? throw new ArgumentNullException(nameof(intensities));
            _option = option;
        }

        IntPtr ICommand.CreateOp(Geometry geometry)
        {
            var phaseHandles = new SafeHandle[_phases.Length];
            for (var i = 0; i < _phases.Length; i++)
            {
                phaseHandles[i] = (_phases[i] ?? throw new ArgumentNullException(nameof(_phases))).Handle;
            }
            var intensityHandles = new SafeHandle[_intensities.Length];
            for (var i = 0; i < _intensities.Length; i++)
            {
                intensityHandles[i] = (_intensities[i] ?? throw new ArgumentNullException(nameof(_intensities))).Handle;
            }
            using var phaseLease = new HandleArray(phaseHandles);
            using var intensityLease = new HandleArray(intensityHandles);
            return NativeClient.tixel_op_pattern_stm(_config.DivideForNative(), phaseLease.Pointers, (UIntPtr)phaseLease.Pointers.Length,
                intensityLease.Pointers, (UIntPtr)intensityLease.Pointers.Length, (byte)_option.Bank, _option.LoopBehavior.Wire, (byte)_option.TransitionMode, (byte)_option.Encoding);
        }
    }

    public sealed class WriteFociBuffer : ICommand
    {
        private readonly PatternBank _bank;
        private readonly uint _startIndex;
        private readonly IReadOnlyList<ControlPoints> _points;

        public WriteFociBuffer(PatternBank bank, uint startIndex, IReadOnlyList<ControlPoints> points)
        {
            _bank = bank;
            _startIndex = startIndex;
            _points = points;
        }

        IntPtr ICommand.CreateOp(Geometry geometry)
        {
            var (points, intensities, numFoci) = FociPoints.Flatten(_points, "WriteFociBuffer");
            return NativeClient.tixel_op_write_foci_buffer((byte)_bank, _startIndex, points, (UIntPtr)_points.Count, numFoci, intensities);
        }
    }
}
