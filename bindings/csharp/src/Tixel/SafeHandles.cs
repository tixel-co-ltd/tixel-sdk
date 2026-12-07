using System;

namespace Tixel
{
    internal sealed class FramesHandle : TixelSafeHandle
    {
        internal FramesHandle(IntPtr handle) : base(handle)
        {
        }

        protected override bool ReleaseHandle()
        {
            NativeClient.tixel_frames_free(handle);
            return true;
        }
    }

    internal sealed class ClientHandle : TixelSafeHandle
    {
        internal ClientHandle(IntPtr handle) : base(handle)
        {
        }

        protected override bool ReleaseHandle()
        {
            NativeClient.tixel_client_free(handle);
            return true;
        }
    }

    internal sealed class TracingGuardHandle : TixelSafeHandle
    {
        internal TracingGuardHandle(IntPtr handle) : base(handle)
        {
        }

        protected override bool ReleaseHandle()
        {
            NativeClient.tixel_tracing_guard_free(handle);
            return true;
        }
    }
}
