using System;
using System.Collections;
using System.Collections.Generic;
using System.Runtime.InteropServices;

namespace Tixel
{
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
}
