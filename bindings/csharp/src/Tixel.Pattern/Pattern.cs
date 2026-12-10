using System;
using System.Threading;
using System.Collections;
using System.Collections.Generic;
using System.Numerics;
using System.Runtime.InteropServices;

namespace Tixel
{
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

    public readonly struct TransducerMask
    {
        internal bool[][]? Mask { get; }

        private TransducerMask(bool[][]? mask)
        {
            Mask = mask;
        }

        public static TransducerMask AllEnabled => new TransducerMask(null);

        public static TransducerMask Masked(bool[][] mask) => new TransducerMask(mask);

        public void Validate(Geometry geometry)
        {
            if (Mask is null)
            {
                return;
            }
            if (Mask.Length != geometry.NumDevices)
            {
                throw new TixelException(
                    $"the mask has {Mask.Length} device slots but the geometry has {geometry.NumDevices} devices",
                    TixelErrorCode.InvalidArgument);
            }
            var dev = 0;
            foreach (var device in geometry)
            {
                var got = Mask[dev]?.Length ?? 0;
                if (got != device.NumTransducers)
                {
                    throw new TixelException(
                        $"the mask slot for device {dev} has {got} transducers but the device has {device.NumTransducers}",
                        TixelErrorCode.InvalidArgument);
                }
                dev++;
            }
        }

        public bool IsEnabled(int device, int transducer) => Mask is null || Mask[device][transducer];

        public int NumEnabled(Geometry geometry)
        {
            if (Mask is null)
            {
                return geometry.NumTransducers;
            }
            var count = 0;
            foreach (var device in Mask)
            {
                foreach (var enabled in device)
                {
                    if (enabled)
                    {
                        count++;
                    }
                }
            }
            return count;
        }
    }

    internal static class NativePattern
    {
        private const string Lib = "tixel_pattern";

        static NativePattern() => NativeAbi.Verify(Lib, tixel_abi_version());

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        private static extern uint tixel_abi_version();

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern float tixel_pattern_wavelength(float soundSpeedMmPerS);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_core_geometry_phase_buffer(GeometryHandle geometry);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_phase_buffer_from_array(byte[] src, UIntPtr numDevices);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_phase_buffer_num_devices(PhaseBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_phase_buffer_num_transducers(PhaseBufferHandle buffer, UIntPtr dev);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_phase_buffer_get(PhaseBufferHandle buffer, UIntPtr dev, UIntPtr tr, out byte @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_phase_buffer_set(PhaseBufferHandle buffer, UIntPtr dev, UIntPtr tr, ref byte value);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_phase_buffer_copy_to(PhaseBufferHandle buffer, [Out] byte[] dst, UIntPtr len);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_phase_buffer_copy_from(PhaseBufferHandle buffer, ref byte src, UIntPtr len);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_phase_buffer_free(IntPtr buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_core_geometry_intensity_buffer(GeometryHandle geometry);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_intensity_buffer_from_array(byte[] src, UIntPtr numDevices);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_intensity_buffer_num_devices(IntensityBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_intensity_buffer_num_transducers(IntensityBufferHandle buffer, UIntPtr dev);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_intensity_buffer_get(IntensityBufferHandle buffer, UIntPtr dev, UIntPtr tr, out byte @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_intensity_buffer_set(IntensityBufferHandle buffer, UIntPtr dev, UIntPtr tr, ref byte value);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_intensity_buffer_copy_to(IntensityBufferHandle buffer, [Out] byte[] dst, UIntPtr len);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_intensity_buffer_copy_from(IntensityBufferHandle buffer, ref byte src, UIntPtr len);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_intensity_buffer_free(IntPtr buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_focus(GeometryHandle geometry, float[] target, float wavelengthMm, PhaseBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_focus_transducer(float[] position, float[] target, float wavelengthMm, out byte @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_plane(GeometryHandle geometry, float[] dir, float wavelengthMm, PhaseBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_plane_transducer(float[] position, float[] dir, float wavelengthMm, out byte @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_bessel(GeometryHandle geometry, float[] apex, float[] dir, float thetaRad, float wavelengthMm, PhaseBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_bessel_transducer(float[] position, float[] apex, float[] dir, float thetaRad, float wavelengthMm, out byte @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_laguerre_gaussian_phase(GeometryHandle geometry, float[] target, float[] axis, uint p, int l, float waistMm, float wavelengthMm, PhaseBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_laguerre_gaussian_phase_transducer(float[] position, float[] target, float[] axis, uint p, int l, float waistMm, float wavelengthMm, out byte @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_laguerre_gaussian_intensity(GeometryHandle geometry, float[] target, float[] axis, uint p, int l, float waistMm, float wavelengthMm, IntensityBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_hermite_gaussian_phase(GeometryHandle geometry, float[] target, float[] axis, float[] xDir, uint m, uint n, float waistMm, float wavelengthMm, PhaseBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_hermite_gaussian_phase_transducer(float[] position, float[] target, float[] axis, float[] xDir, uint m, uint n, float waistMm, float wavelengthMm, out byte @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_hermite_gaussian_intensity(GeometryHandle geometry, float[] target, float[] axis, float[] xDir, uint m, uint n, float waistMm, float wavelengthMm, IntensityBufferHandle buffer);
    }

    internal sealed class PhaseBufferHandle : TixelSafeHandle
    {
        internal PhaseBufferHandle(IntPtr handle) : base(handle)
        {
        }

        protected override bool ReleaseHandle()
        {
            NativePattern.tixel_phase_buffer_free(handle);
            return true;
        }
    }

    public readonly struct DevicePhases : IEnumerable<Phase>
    {
        private readonly PhaseBufferHandle _buffer;
        private readonly UIntPtr _dev;

        internal DevicePhases(PhaseBufferHandle buffer, UIntPtr dev)
        {
            _buffer = buffer;
            _dev = dev;
        }

        public int NumTransducers => (int)NativePattern.tixel_phase_buffer_num_transducers(_buffer, _dev);

        public Phase this[int tr]
        {
            get
            {
                if (NativePattern.tixel_phase_buffer_get(_buffer, _dev, (UIntPtr)tr, out var v) != 0)
                    throw new ArgumentOutOfRangeException(nameof(tr));
                return new Phase(v);
            }
            set
            {
                var raw = value.Value;
                if (NativePattern.tixel_phase_buffer_set(_buffer, _dev, (UIntPtr)tr, ref raw) != 0)
                    throw new ArgumentOutOfRangeException(nameof(tr));
            }
        }

        public IEnumerator<Phase> GetEnumerator()
        {
            var count = NumTransducers;
            for (var i = 0; i < count; i++)
            {
                yield return this[i];
            }
        }

        IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
    }

    public sealed class PhaseBuffer : IDisposable, IEnumerable<DevicePhases>
    {
        private readonly PhaseBufferHandle _handle;

        internal PhaseBufferHandle Handle => _handle;

        internal PhaseBuffer(IntPtr handle)
        {
            if (handle == IntPtr.Zero)
            {
                throw new TixelException("failed to create phase buffer");
            }
            _handle = new PhaseBufferHandle(handle);
        }

        public static PhaseBuffer FromArray(Phase[][] values)
        {
            var flat = BufferArray.Flatten(values, p => p.Value, "values");
            return new PhaseBuffer(NativePattern.tixel_phase_buffer_from_array(flat, (UIntPtr)values.Length));
        }

        public int NumDevices => (int)NativePattern.tixel_phase_buffer_num_devices(Handle);

        public Phase[][] ToArray()
        {
            var result = new Phase[NumDevices][];
            var total = 0;
            for (var dev = 0; dev < result.Length; dev++)
            {
                result[dev] = new Phase[(int)NativePattern.tixel_phase_buffer_num_transducers(Handle, (UIntPtr)dev)];
                total += result[dev].Length;
            }
            var flat = new byte[total];
            if (NativePattern.tixel_phase_buffer_copy_to(Handle, flat, (UIntPtr)flat.Length) != 0)
            {
                throw new TixelException("failed to copy the buffer");
            }
            var k = 0;
            foreach (var device in result)
            {
                for (var tr = 0; tr < device.Length; tr++)
                {
                    device[tr] = new Phase(flat[k++]);
                }
            }
            return result;
        }

        public DevicePhases this[int dev]
        {
            get
            {
                if (dev < 0 || dev >= NumDevices)
                    throw new ArgumentOutOfRangeException(nameof(dev));
                return new DevicePhases(Handle, (UIntPtr)dev);
            }
        }

        public IEnumerator<DevicePhases> GetEnumerator()
        {
            var count = NumDevices;
            for (var i = 0; i < count; i++)
            {
                yield return this[i];
            }
        }

        IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();

        public void CopyFrom(ReadOnlySpan<byte> src)
        {
            if (NativePattern.tixel_phase_buffer_copy_from(Handle, ref MemoryMarshal.GetReference(src), (UIntPtr)src.Length) != 0)
            {
                throw new TixelException("the source must hold one value for every transducer of the buffer", TixelErrorCode.InvalidArgument);
            }
        }

        public void Dispose() => _handle.Dispose();
    }

    internal sealed class IntensityBufferHandle : TixelSafeHandle
    {
        internal IntensityBufferHandle(IntPtr handle) : base(handle)
        {
        }

        protected override bool ReleaseHandle()
        {
            NativePattern.tixel_intensity_buffer_free(handle);
            return true;
        }
    }

    public readonly struct DeviceIntensities : IEnumerable<Intensity>
    {
        private readonly IntensityBufferHandle _buffer;
        private readonly UIntPtr _dev;

        internal DeviceIntensities(IntensityBufferHandle buffer, UIntPtr dev)
        {
            _buffer = buffer;
            _dev = dev;
        }

        public int NumTransducers => (int)NativePattern.tixel_intensity_buffer_num_transducers(_buffer, _dev);

        public Intensity this[int tr]
        {
            get
            {
                if (NativePattern.tixel_intensity_buffer_get(_buffer, _dev, (UIntPtr)tr, out var v) != 0)
                    throw new ArgumentOutOfRangeException(nameof(tr));
                return new Intensity(v);
            }
            set
            {
                var raw = value.Value;
                if (NativePattern.tixel_intensity_buffer_set(_buffer, _dev, (UIntPtr)tr, ref raw) != 0)
                    throw new ArgumentOutOfRangeException(nameof(tr));
            }
        }

        public IEnumerator<Intensity> GetEnumerator()
        {
            var count = NumTransducers;
            for (var i = 0; i < count; i++)
            {
                yield return this[i];
            }
        }

        IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
    }

    public sealed class IntensityBuffer : IDisposable, IEnumerable<DeviceIntensities>
    {
        private readonly IntensityBufferHandle _handle;

        internal IntensityBufferHandle Handle => _handle;

        internal IntensityBuffer(IntPtr handle)
        {
            if (handle == IntPtr.Zero)
            {
                throw new TixelException("failed to create intensity buffer");
            }
            _handle = new IntensityBufferHandle(handle);
        }

        public static IntensityBuffer FromArray(Intensity[][] values)
        {
            var flat = BufferArray.Flatten(values, i => i.Value, "values");
            return new IntensityBuffer(NativePattern.tixel_intensity_buffer_from_array(flat, (UIntPtr)values.Length));
        }

        public int NumDevices => (int)NativePattern.tixel_intensity_buffer_num_devices(Handle);

        public Intensity[][] ToArray()
        {
            var result = new Intensity[NumDevices][];
            var total = 0;
            for (var dev = 0; dev < result.Length; dev++)
            {
                result[dev] = new Intensity[(int)NativePattern.tixel_intensity_buffer_num_transducers(Handle, (UIntPtr)dev)];
                total += result[dev].Length;
            }
            var flat = new byte[total];
            if (NativePattern.tixel_intensity_buffer_copy_to(Handle, flat, (UIntPtr)flat.Length) != 0)
            {
                throw new TixelException("failed to copy the buffer");
            }
            var k = 0;
            foreach (var device in result)
            {
                for (var tr = 0; tr < device.Length; tr++)
                {
                    device[tr] = new Intensity(flat[k++]);
                }
            }
            return result;
        }

        public DeviceIntensities this[int dev]
        {
            get
            {
                if (dev < 0 || dev >= NumDevices)
                    throw new ArgumentOutOfRangeException(nameof(dev));
                return new DeviceIntensities(Handle, (UIntPtr)dev);
            }
        }

        public IEnumerator<DeviceIntensities> GetEnumerator()
        {
            var count = NumDevices;
            for (var i = 0; i < count; i++)
            {
                yield return this[i];
            }
        }

        IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();

        public void CopyFrom(ReadOnlySpan<byte> src)
        {
            if (NativePattern.tixel_intensity_buffer_copy_from(Handle, ref MemoryMarshal.GetReference(src), (UIntPtr)src.Length) != 0)
            {
                throw new TixelException("the source must hold one value for every transducer of the buffer", TixelErrorCode.InvalidArgument);
            }
        }

        public void Dispose() => _handle.Dispose();
    }

    internal static class BufferArray
    {
        internal static TOut[] Flatten<T, TOut>(T[][] src, Func<T, TOut> value, string name)
        {
            if (src == null)
            {
                throw new ArgumentNullException(name);
            }
            var flat = new TOut[src.Length * TixelDevice.NumTransducers];
            for (var d = 0; d < src.Length; d++)
            {
                if (src[d] == null || src[d].Length != TixelDevice.NumTransducers)
                {
                    throw new TixelException($"each device requires {TixelDevice.NumTransducers} {name}", TixelErrorCode.InvalidArgument);
                }
                for (var t = 0; t < TixelDevice.NumTransducers; t++)
                {
                    flat[d * TixelDevice.NumTransducers + t] = value(src[d][t]);
                }
            }
            return flat;
        }
    }

    public static class GeometryPatternBufferExtensions
    {
        public static PhaseBuffer PhaseBuffer(this Geometry geometry) =>
            new PhaseBuffer(NativePattern.tixel_core_geometry_phase_buffer(geometry.Handle));

        public static IntensityBuffer IntensityBuffer(this Geometry geometry) =>
            new IntensityBuffer(NativePattern.tixel_core_geometry_intensity_buffer(geometry.Handle));
    }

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
}
