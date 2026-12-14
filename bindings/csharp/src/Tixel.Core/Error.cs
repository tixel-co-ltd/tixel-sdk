using System;

namespace Tixel
{
    public enum TixelErrorCode
    {
        Error = -1,
        Timeout = -2,
        Device = -3,
        Network = -4,
        InvalidArgument = -5,
        Aborted = -7,
    }

    public sealed class TixelException : Exception
    {
        public TixelErrorCode Code { get; }

        public TixelException(string message) : this(message, TixelErrorCode.Error)
        {
        }

        public TixelException(string message, TixelErrorCode code) : base(message)
        {
            Code = code;
        }

        internal static TixelException FromNative(int code, string message) =>
            new TixelException(message, Enum.IsDefined(typeof(TixelErrorCode), code) ? (TixelErrorCode)code : TixelErrorCode.Error);

        internal static TixelException FromNative(int code, byte[] err) => FromNative(code, NativeUtil.Utf8(err));
    }
}
