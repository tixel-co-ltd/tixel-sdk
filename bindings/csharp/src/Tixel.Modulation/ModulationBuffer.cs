using System;
using System.Collections;
using System.Collections.Generic;

namespace Tixel
{
    public sealed class ModulationBuffer : IDisposable, IEnumerable<byte>
    {
        private readonly ModulationBufferHandle _handle;

        internal ModulationBufferHandle Handle => _handle;

        private ModulationBuffer(IntPtr handle)
        {
            if (handle == IntPtr.Zero)
            {
                throw new TixelException("failed to create modulation buffer");
            }
            _handle = new ModulationBufferHandle(handle);
        }

        internal ModulationBuffer() : this(NativeModulation.tixel_modulation_buffer_new())
        {
        }

        public ModulationBuffer(int length) : this(length == 0
            ? NativeModulation.tixel_modulation_buffer_new()
            : NativeModulation.tixel_modulation_buffer_from_bytes(new byte[length], (UIntPtr)length))
        {
        }

        public static ModulationBuffer FromBytes(byte[] data) =>
            new ModulationBuffer(NativeModulation.tixel_modulation_buffer_from_bytes(data, (UIntPtr)data.Length));

        public int Length => (int)NativeModulation.tixel_modulation_buffer_len(Handle);

        public byte[] ToArray()
        {
            var data = new byte[Length];
            if (NativeModulation.tixel_modulation_buffer_copy_to(Handle, data, (UIntPtr)data.Length) != 0)
            {
                throw new TixelException("failed to copy the modulation buffer");
            }
            return data;
        }

        public byte this[int index]
        {
            get
            {
                if (NativeModulation.tixel_modulation_buffer_get(Handle, (UIntPtr)index, out var value) != 0)
                    throw new ArgumentOutOfRangeException(nameof(index));
                return value;
            }
            set
            {
                if (NativeModulation.tixel_modulation_buffer_set(Handle, (UIntPtr)index, value) != 0)
                    throw new ArgumentOutOfRangeException(nameof(index));
            }
        }

        public IEnumerator<byte> GetEnumerator()
        {
            var length = Length;
            for (var i = 0; i < length; i++)
            {
                yield return this[i];
            }
        }

        IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();

        public void Dispose() => _handle.Dispose();
    }

    internal sealed class ModulationBufferHandle : TixelSafeHandle
    {
        internal ModulationBufferHandle(IntPtr handle) : base(handle)
        {
        }

        protected override bool ReleaseHandle()
        {
            NativeModulation.tixel_modulation_buffer_free(handle);
            return true;
        }
    }
}
