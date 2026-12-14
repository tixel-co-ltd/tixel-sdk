namespace Tixel
{
    public readonly struct TransducerMask
    {
        private bool[][]? Mask { get; }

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

        internal byte[]? ToNative(int numDevices)
        {
            if (Mask == null)
            {
                return null;
            }
            if (Mask.Length != numDevices)
            {
                throw new TixelException($"the mask has {Mask.Length} device slots but the geometry has {numDevices} devices", TixelErrorCode.InvalidArgument);
            }
            return BufferArray.Flatten(Mask, m => (byte)(m ? 1 : 0), "mask values");
        }
    }
}
