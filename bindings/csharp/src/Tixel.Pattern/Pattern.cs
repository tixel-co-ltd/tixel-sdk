using System;

namespace Tixel
{
    public sealed class Pattern : ICommand
    {
        private readonly PatternBank _bank;
        private readonly PhaseBuffer _phases;
        private readonly IntensityBuffer _intensities;
        private readonly TransitionMode _transitionMode;
        private readonly PatternEncoding _encoding;

        public Pattern(PhaseBuffer phases, IntensityBuffer intensities, TransitionMode transitionMode = TransitionMode.Immediate, PatternEncoding encoding = PatternEncoding.Full)
            : this(PatternBank.B0, phases, intensities, transitionMode, encoding)
        {
        }

        public Pattern(PatternBank bank, PhaseBuffer phases, IntensityBuffer intensities, TransitionMode transitionMode = TransitionMode.Immediate, PatternEncoding encoding = PatternEncoding.Full)
        {
            _bank = bank;
            _phases = phases ?? throw new ArgumentNullException(nameof(phases));
            _intensities = intensities ?? throw new ArgumentNullException(nameof(intensities));
            _transitionMode = transitionMode;
            _encoding = encoding;
        }

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativePatternOp.tixel_op_pattern((byte)_bank, _phases.Handle, _intensities.Handle, (byte)_transitionMode, (byte)_encoding);

        public static Length Wavelength(Velocity soundSpeed) =>
            new Length(NativePattern.tixel_pattern_wavelength(soundSpeed.MmS));

        public static void Focus(Geometry geometry, Vector3 target, Length wavelength, PhaseBuffer dst)
        {
            if (NativePattern.tixel_pattern_focus(geometry.Handle, Coords.PointArray(target), wavelength.Mm, dst.Handle) != 0)
            {
                throw new TixelException("focus failed (buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }

        public static Phase FocusTransducer(Vector3 position, Vector3 target, Length wavelength)
        {
            if (NativePattern.tixel_pattern_focus_transducer(
                Coords.PointArray(position),
                Coords.PointArray(target), wavelength.Mm, out var p) != 0)
            {
                throw new TixelException("focus_transducer failed", TixelErrorCode.InvalidArgument);
            }
            return new Phase(p);
        }

        public static void Plane(Geometry geometry, Vector3 dir, Length wavelength, PhaseBuffer dst)
        {
            if (NativePattern.tixel_pattern_plane(geometry.Handle, Coords.DirArray(dir), wavelength.Mm, dst.Handle) != 0)
            {
                throw new TixelException("plane failed (dir must be non-zero and buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }

        public static Phase PlaneTransducer(Vector3 position, Vector3 dir, Length wavelength)
        {
            if (NativePattern.tixel_pattern_plane_transducer(
                Coords.PointArray(position),
                Coords.DirArray(dir), wavelength.Mm, out var p) != 0)
            {
                throw new TixelException("plane_transducer failed (dir must be non-zero)", TixelErrorCode.InvalidArgument);
            }
            return new Phase(p);
        }

        public static void Bessel(Geometry geometry, Vector3 apex, Vector3 dir, Angle theta, Length wavelength, PhaseBuffer dst)
        {
            if (NativePattern.tixel_pattern_bessel(geometry.Handle, Coords.PointArray(apex), Coords.DirArray(dir), theta.Rad, wavelength.Mm, dst.Handle) != 0)
            {
                throw new TixelException("bessel failed (dir must be non-zero and buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }

        public static Phase BesselTransducer(Vector3 position, Vector3 apex, Vector3 dir, Angle theta, Length wavelength)
        {
            if (NativePattern.tixel_pattern_bessel_transducer(
                Coords.PointArray(position),
                Coords.PointArray(apex),
                Coords.DirArray(dir), theta.Rad, wavelength.Mm, out var p) != 0)
            {
                throw new TixelException("bessel_transducer failed (dir must be non-zero)", TixelErrorCode.InvalidArgument);
            }
            return new Phase(p);
        }

        public static void LaguerreGaussianPhase(Geometry geometry, Vector3 target, Vector3 axis, LaguerreGaussianOption option, Length wavelength, PhaseBuffer dst)
        {
            if (NativePattern.tixel_pattern_laguerre_gaussian_phase(geometry.Handle, Coords.PointArray(target), Coords.DirArray(axis),
                option.P, option.L, option.Waist.Mm, wavelength.Mm, dst.Handle) != 0)
            {
                throw new TixelException("laguerre_gaussian_phase failed (axis must be non-zero, p must be at most 16, waist must be a positive finite length and buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }

        public static Phase LaguerreGaussianPhaseTransducer(Vector3 position, Vector3 target, Vector3 axis, LaguerreGaussianOption option, Length wavelength)
        {
            if (NativePattern.tixel_pattern_laguerre_gaussian_phase_transducer(
                Coords.PointArray(position),
                Coords.PointArray(target),
                Coords.DirArray(axis), option.P, option.L, option.Waist.Mm, wavelength.Mm, out var p) != 0)
            {
                throw new TixelException("laguerre_gaussian_phase_transducer failed (axis must be non-zero, p must be at most 16 and waist must be a positive finite length)", TixelErrorCode.InvalidArgument);
            }
            return new Phase(p);
        }

        public static void LaguerreGaussianIntensity(Geometry geometry, Vector3 target, Vector3 axis, LaguerreGaussianOption option, Length wavelength, IntensityBuffer dst)
        {
            if (NativePattern.tixel_pattern_laguerre_gaussian_intensity(geometry.Handle, Coords.PointArray(target), Coords.DirArray(axis),
                option.P, option.L, option.Waist.Mm, wavelength.Mm, dst.Handle) != 0)
            {
                throw new TixelException("laguerre_gaussian_intensity failed (axis must be non-zero, p must be at most 16, waist must be a positive finite length and buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }

        public static void HermiteGaussianPhase(Geometry geometry, Vector3 target, Vector3 axis, Vector3 xDir, HermiteGaussianOption option, Length wavelength, PhaseBuffer dst)
        {
            if (NativePattern.tixel_pattern_hermite_gaussian_phase(geometry.Handle, Coords.PointArray(target), Coords.DirArray(axis), Coords.DirArray(xDir),
                option.M, option.N, option.Waist.Mm, wavelength.Mm, dst.Handle) != 0)
            {
                throw new TixelException("hermite_gaussian_phase failed (axis and x_dir must be non-zero, m and n must be at most 16, waist must be a positive finite length and buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }

        public static Phase HermiteGaussianPhaseTransducer(Vector3 position, Vector3 target, Vector3 axis, Vector3 xDir, HermiteGaussianOption option, Length wavelength)
        {
            if (NativePattern.tixel_pattern_hermite_gaussian_phase_transducer(
                Coords.PointArray(position),
                Coords.PointArray(target),
                Coords.DirArray(axis),
                Coords.DirArray(xDir), option.M, option.N, option.Waist.Mm, wavelength.Mm, out var p) != 0)
            {
                throw new TixelException("hermite_gaussian_phase_transducer failed (axis and x_dir must be non-zero, m and n must be at most 16 and waist must be a positive finite length)", TixelErrorCode.InvalidArgument);
            }
            return new Phase(p);
        }

        public static void HermiteGaussianIntensity(Geometry geometry, Vector3 target, Vector3 axis, Vector3 xDir, HermiteGaussianOption option, Length wavelength, IntensityBuffer dst)
        {
            if (NativePattern.tixel_pattern_hermite_gaussian_intensity(geometry.Handle, Coords.PointArray(target), Coords.DirArray(axis), Coords.DirArray(xDir),
                option.M, option.N, option.Waist.Mm, wavelength.Mm, dst.Handle) != 0)
            {
                throw new TixelException("hermite_gaussian_intensity failed (axis and x_dir must be non-zero, m and n must be at most 16, waist must be a positive finite length and buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }
    }

    public readonly struct LaguerreGaussianOption
    {
        public uint P { get; }
        public int L { get; }
        public Length Waist { get; }

        public LaguerreGaussianOption(uint p, int l, Length waist)
        {
            P = p;
            L = l;
            Waist = waist;
        }
    }

    public readonly struct HermiteGaussianOption
    {
        public uint M { get; }
        public uint N { get; }
        public Length Waist { get; }

        public HermiteGaussianOption(uint m, uint n, Length waist)
        {
            M = m;
            N = n;
            Waist = waist;
        }
    }
}
