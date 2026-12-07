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
        internal static extern IntPtr tixel_core_geometry_emission_buffer(GeometryHandle geometry);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern IntPtr tixel_emission_buffer_from_array(Emission[] src, UIntPtr numDevices);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_emission_buffer_num_devices(EmissionBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern UIntPtr tixel_emission_buffer_num_transducers(EmissionBufferHandle buffer, UIntPtr dev);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_emission_buffer_get(EmissionBufferHandle buffer, UIntPtr dev, UIntPtr tr, out Emission @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_emission_buffer_set(EmissionBufferHandle buffer, UIntPtr dev, UIntPtr tr, ref Emission value);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_emission_buffer_copy_to(EmissionBufferHandle buffer, [Out] Emission[] dst, UIntPtr len);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_emission_buffer_copy_from(EmissionBufferHandle buffer, ref Emission src, UIntPtr len);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern void tixel_emission_buffer_free(IntPtr buffer);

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
        internal static extern int tixel_pattern_emission_option_default(out byte intensity, out byte phaseOffset);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_focus(GeometryHandle geometry, float[] target, float wavelengthMm, byte intensity, byte phaseOffset, EmissionBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_focus_transducer(float[] position, float[] target, float wavelengthMm, byte intensity, byte phaseOffset, out Emission @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_plane(GeometryHandle geometry, float[] dir, float wavelengthMm, byte intensity, byte phaseOffset, EmissionBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_plane_transducer(float[] position, float[] dir, float wavelengthMm, byte intensity, byte phaseOffset, out Emission @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_bessel(GeometryHandle geometry, float[] apex, float[] dir, float thetaRad, float wavelengthMm, byte intensity, byte phaseOffset, EmissionBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_bessel_transducer(float[] position, float[] apex, float[] dir, float thetaRad, float wavelengthMm, byte intensity, byte phaseOffset, out Emission @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_laguerre_gaussian_phase(GeometryHandle geometry, float[] target, float[] axis, uint p, int l, float waistMm, float wavelengthMm, EmissionBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_laguerre_gaussian_phase_transducer(float[] position, float[] target, float[] axis, uint p, int l, float waistMm, float wavelengthMm, out byte @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_laguerre_gaussian_intensity(GeometryHandle geometry, float[] target, float[] axis, uint p, int l, float waistMm, float wavelengthMm, EmissionBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_hermite_gaussian_phase(GeometryHandle geometry, float[] target, float[] axis, float[] xDir, uint m, uint n, float waistMm, float wavelengthMm, EmissionBufferHandle buffer);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_hermite_gaussian_phase_transducer(float[] position, float[] target, float[] axis, float[] xDir, uint m, uint n, float waistMm, float wavelengthMm, out byte @out);

        [DllImport(Lib, CallingConvention = CallingConvention.Cdecl)]
        internal static extern int tixel_pattern_hermite_gaussian_intensity(GeometryHandle geometry, float[] target, float[] axis, float[] xDir, uint m, uint n, float waistMm, float wavelengthMm, EmissionBufferHandle buffer);
    }

    internal sealed class EmissionBufferHandle : TixelSafeHandle
    {
        internal EmissionBufferHandle(IntPtr handle) : base(handle)
        {
        }

        protected override bool ReleaseHandle()
        {
            NativePattern.tixel_emission_buffer_free(handle);
            return true;
        }
    }

    public readonly struct DeviceEmissions : IEnumerable<Emission>
    {
        private readonly EmissionBufferHandle _buffer;
        private readonly UIntPtr _dev;

        internal DeviceEmissions(EmissionBufferHandle buffer, UIntPtr dev)
        {
            _buffer = buffer;
            _dev = dev;
        }

        public int NumTransducers => (int)NativePattern.tixel_emission_buffer_num_transducers(_buffer, _dev);

        public Emission this[int tr]
        {
            get
            {
                if (NativePattern.tixel_emission_buffer_get(_buffer, _dev, (UIntPtr)tr, out var v) != 0)
                    throw new ArgumentOutOfRangeException(nameof(tr));
                return v;
            }
            set
            {
                var raw = value;
                if (NativePattern.tixel_emission_buffer_set(_buffer, _dev, (UIntPtr)tr, ref raw) != 0)
                    throw new ArgumentOutOfRangeException(nameof(tr));
            }
        }

        public IEnumerator<Emission> GetEnumerator()
        {
            var count = NumTransducers;
            for (var i = 0; i < count; i++)
            {
                yield return this[i];
            }
        }

        IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
    }

    public sealed class EmissionBuffer : IDisposable, IEnumerable<DeviceEmissions>
    {
        private readonly EmissionBufferHandle _handle;

        internal EmissionBufferHandle Handle => _handle;

        internal EmissionBuffer(IntPtr handle)
        {
            if (handle == IntPtr.Zero)
            {
                throw new TixelException("failed to create emission buffer");
            }
            _handle = new EmissionBufferHandle(handle);
        }

        public static EmissionBuffer FromArray(Emission[][] values)
        {
            var flat = BufferArray.Flatten(values, e => e, "values");
            return new EmissionBuffer(NativePattern.tixel_emission_buffer_from_array(flat, (UIntPtr)values.Length));
        }

        public int NumDevices => (int)NativePattern.tixel_emission_buffer_num_devices(Handle);

        public Emission[][] ToArray()
        {
            var result = new Emission[NumDevices][];
            var total = 0;
            for (var dev = 0; dev < result.Length; dev++)
            {
                result[dev] = new Emission[(int)NativePattern.tixel_emission_buffer_num_transducers(Handle, (UIntPtr)dev)];
                total += result[dev].Length;
            }
            var flat = new Emission[total];
            if (NativePattern.tixel_emission_buffer_copy_to(Handle, flat, (UIntPtr)flat.Length) != 0)
            {
                throw new TixelException("failed to copy the buffer");
            }
            var k = 0;
            foreach (var device in result)
            {
                for (var tr = 0; tr < device.Length; tr++)
                {
                    device[tr] = flat[k++];
                }
            }
            return result;
        }

        public DeviceEmissions this[int dev]
        {
            get
            {
                if (dev < 0 || dev >= NumDevices)
                    throw new ArgumentOutOfRangeException(nameof(dev));
                return new DeviceEmissions(Handle, (UIntPtr)dev);
            }
        }

        public IEnumerator<DeviceEmissions> GetEnumerator()
        {
            var count = NumDevices;
            for (var i = 0; i < count; i++)
            {
                yield return this[i];
            }
        }

        IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();

        public void CopyFrom(ReadOnlySpan<Emission> src)
        {
            if (NativePattern.tixel_emission_buffer_copy_from(Handle, ref MemoryMarshal.GetReference(src), (UIntPtr)src.Length) != 0)
            {
                throw new TixelException("the source must hold one value for every transducer of the buffer", TixelErrorCode.InvalidArgument);
            }
        }

        public void Dispose() => _handle.Dispose();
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
        public static EmissionBuffer EmissionBuffer(this Geometry geometry) =>
            new EmissionBuffer(NativePattern.tixel_core_geometry_emission_buffer(geometry.Handle));

        public static PhaseBuffer PhaseBuffer(this Geometry geometry) =>
            new PhaseBuffer(NativePattern.tixel_core_geometry_phase_buffer(geometry.Handle));
    }

    public readonly struct EmissionOption
    {
        public Intensity Intensity { get; }
        public Phase PhaseOffset { get; }

        public EmissionOption(Intensity intensity, Phase phaseOffset)
        {
            Intensity = intensity;
            PhaseOffset = phaseOffset;
        }

        public static EmissionOption Default
        {
            get
            {
                if (NativePattern.tixel_pattern_emission_option_default(out var intensity, out var phaseOffset) != 0)
                {
                    throw new TixelException("failed to read the default emission option");
                }
                return new EmissionOption(new Intensity(intensity), new Phase(phaseOffset));
            }
        }
    }

    public sealed class Pattern : ICommand
    {
        private readonly PatternBank _bank;
        private readonly EmissionBuffer _emissions;
        private readonly TransitionMode _transitionMode;
        private readonly PatternEncoding _encoding;

        public Pattern(EmissionBuffer emissions, TransitionMode transitionMode = TransitionMode.Immediate, PatternEncoding encoding = PatternEncoding.Full)
            : this(PatternBank.B0, emissions, transitionMode, encoding)
        {
        }

        public Pattern(PatternBank bank, EmissionBuffer emissions, TransitionMode transitionMode = TransitionMode.Immediate, PatternEncoding encoding = PatternEncoding.Full)
        {
            _bank = bank;
            _emissions = emissions ?? throw new ArgumentNullException(nameof(emissions));
            _transitionMode = transitionMode;
            _encoding = encoding;
        }

        IntPtr ICommand.CreateOp(Geometry geometry) =>
            NativePatternOp.tixel_op_pattern((byte)_bank, _emissions.Handle, (byte)_transitionMode, (byte)_encoding);

        private static EmissionOption Opt(EmissionOption? option) => option ?? EmissionOption.Default;

        public static Length Wavelength(Velocity soundSpeed) =>
            new Length(NativePattern.tixel_pattern_wavelength(soundSpeed.MmS));


        public static void Focus(Geometry geometry, Vector3 target, Length wavelength, EmissionBuffer dst, EmissionOption? option = null)
        {
            var opt = Opt(option);
            if (NativePattern.tixel_pattern_focus(geometry.Handle, Coords.PointArray(target), wavelength.Mm, opt.Intensity.Value, opt.PhaseOffset.Value, dst.Handle) != 0)
            {
                throw new TixelException("focus failed (buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }

        public static Emission FocusTransducer(Vector3 position, Vector3 target, Length wavelength, EmissionOption? option = null)
        {
            var opt = Opt(option);
            if (NativePattern.tixel_pattern_focus_transducer(
                Coords.PointArray(position),
                Coords.PointArray(target), wavelength.Mm, opt.Intensity.Value, opt.PhaseOffset.Value, out var e) != 0)
            {
                throw new TixelException("focus_transducer failed", TixelErrorCode.InvalidArgument);
            }
            return e;
        }

        public static void Plane(Geometry geometry, Vector3 dir, Length wavelength, EmissionBuffer dst, EmissionOption? option = null)
        {
            var opt = Opt(option);
            if (NativePattern.tixel_pattern_plane(geometry.Handle, Coords.DirArray(dir), wavelength.Mm, opt.Intensity.Value, opt.PhaseOffset.Value, dst.Handle) != 0)
            {
                throw new TixelException("plane failed (buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }

        public static Emission PlaneTransducer(Vector3 position, Vector3 dir, Length wavelength, EmissionOption? option = null)
        {
            var opt = Opt(option);
            if (NativePattern.tixel_pattern_plane_transducer(
                Coords.PointArray(position),
                Coords.DirArray(dir), wavelength.Mm, opt.Intensity.Value, opt.PhaseOffset.Value, out var e) != 0)
            {
                throw new TixelException("plane_transducer failed", TixelErrorCode.InvalidArgument);
            }
            return e;
        }

        public static void Bessel(Geometry geometry, Vector3 apex, Vector3 dir, Angle theta, Length wavelength, EmissionBuffer dst, EmissionOption? option = null)
        {
            var opt = Opt(option);
            if (NativePattern.tixel_pattern_bessel(geometry.Handle, Coords.PointArray(apex), Coords.DirArray(dir), theta.Rad, wavelength.Mm, opt.Intensity.Value, opt.PhaseOffset.Value, dst.Handle) != 0)
            {
                throw new TixelException("bessel failed (buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }

        public static Emission BesselTransducer(Vector3 position, Vector3 apex, Vector3 dir, Angle theta, Length wavelength, EmissionOption? option = null)
        {
            var opt = Opt(option);
            if (NativePattern.tixel_pattern_bessel_transducer(
                Coords.PointArray(position),
                Coords.PointArray(apex),
                Coords.DirArray(dir), theta.Rad, wavelength.Mm, opt.Intensity.Value, opt.PhaseOffset.Value, out var e) != 0)
            {
                throw new TixelException("bessel_transducer failed", TixelErrorCode.InvalidArgument);
            }
            return e;
        }

        public static void LaguerreGaussianPhase(Geometry geometry, Vector3 target, Vector3 axis, LaguerreGaussianOption option, Length wavelength, EmissionBuffer dst)
        {
            if (NativePattern.tixel_pattern_laguerre_gaussian_phase(geometry.Handle, Coords.PointArray(target), Coords.DirArray(axis),
                option.P, option.L, option.Waist.Mm, wavelength.Mm, dst.Handle) != 0)
            {
                throw new TixelException("laguerre_gaussian_phase failed (waist must be a positive finite length and buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }

        public static Phase LaguerreGaussianPhaseTransducer(Vector3 position, Vector3 target, Vector3 axis, LaguerreGaussianOption option, Length wavelength)
        {
            if (NativePattern.tixel_pattern_laguerre_gaussian_phase_transducer(
                Coords.PointArray(position),
                Coords.PointArray(target),
                Coords.DirArray(axis), option.P, option.L, option.Waist.Mm, wavelength.Mm, out var p) != 0)
            {
                throw new TixelException("laguerre_gaussian_phase_transducer failed (waist must be a positive finite length)", TixelErrorCode.InvalidArgument);
            }
            return new Phase(p);
        }

        public static void LaguerreGaussianIntensity(Geometry geometry, Vector3 target, Vector3 axis, LaguerreGaussianOption option, Length wavelength, EmissionBuffer dst)
        {
            if (NativePattern.tixel_pattern_laguerre_gaussian_intensity(geometry.Handle, Coords.PointArray(target), Coords.DirArray(axis),
                option.P, option.L, option.Waist.Mm, wavelength.Mm, dst.Handle) != 0)
            {
                throw new TixelException("laguerre_gaussian_intensity failed (waist must be a positive finite length and buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }

        public static void HermiteGaussianPhase(Geometry geometry, Vector3 target, Vector3 axis, Vector3 xDir, HermiteGaussianOption option, Length wavelength, EmissionBuffer dst)
        {
            if (NativePattern.tixel_pattern_hermite_gaussian_phase(geometry.Handle, Coords.PointArray(target), Coords.DirArray(axis), Coords.DirArray(xDir),
                option.M, option.N, option.Waist.Mm, wavelength.Mm, dst.Handle) != 0)
            {
                throw new TixelException("hermite_gaussian_phase failed (waist must be a positive finite length and buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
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
                throw new TixelException("hermite_gaussian_phase_transducer failed (waist must be a positive finite length)", TixelErrorCode.InvalidArgument);
            }
            return new Phase(p);
        }

        public static void HermiteGaussianIntensity(Geometry geometry, Vector3 target, Vector3 axis, Vector3 xDir, HermiteGaussianOption option, Length wavelength, EmissionBuffer dst)
        {
            if (NativePattern.tixel_pattern_hermite_gaussian_intensity(geometry.Handle, Coords.PointArray(target), Coords.DirArray(axis), Coords.DirArray(xDir),
                option.M, option.N, option.Waist.Mm, wavelength.Mm, dst.Handle) != 0)
            {
                throw new TixelException("hermite_gaussian_intensity failed (waist must be a positive finite length and buffer device count must match geometry)", TixelErrorCode.InvalidArgument);
            }
        }
    }
}
