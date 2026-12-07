using System;

namespace Tixel
{
    public readonly struct LoopBehavior : IEquatable<LoopBehavior>
    {
        private readonly ushort _count;

        private LoopBehavior(ushort count)
        {
            _count = count;
        }

        internal ushort Wire => _count;

        public static LoopBehavior Infinite => default;

        public static LoopBehavior Once => new LoopBehavior(1);

        public static LoopBehavior Finite(ushort count)
        {
            if (count == 0)
            {
                throw new TixelException("loop count must be >= 1", TixelErrorCode.InvalidArgument);
            }
            return new LoopBehavior(count);
        }

        public bool Equals(LoopBehavior other) => _count == other._count;

        public override bool Equals(object? obj) => obj is LoopBehavior other && Equals(other);

        public override int GetHashCode() => _count;

        public static bool operator ==(LoopBehavior left, LoopBehavior right) => left.Equals(right);

        public static bool operator !=(LoopBehavior left, LoopBehavior right) => !left.Equals(right);
    }

    public enum TransitionMode : byte
    {
        Immediate = 0,
        SyncIdx = 1,
        Ext = 2,
    }

    public enum PatternEncoding : byte
    {
        Full = 0,
        Packed62 = 1,
    }

    public enum EmissionComponent : byte
    {
        Phase = 0,
        Intensity = 1,
    }
}
