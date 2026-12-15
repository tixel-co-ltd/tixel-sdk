using System;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;

namespace Tixel
{
    internal static class AsyncOps
    {
        internal static readonly CompletionCallback Callback = OnComplete;

        internal static Task<IntPtr> InvokeAsync(Action<CompletionCallback, IntPtr> call)
        {
            var tcs = new TaskCompletionSource<IntPtr>(TaskCreationOptions.RunContinuationsAsynchronously);
            var handle = GCHandle.Alloc(tcs);
            try
            {
                call(Callback, GCHandle.ToIntPtr(handle));
            }
            catch
            {
                handle.Free();
                throw;
            }
            return tcs.Task;
        }

        internal static async Task<IntPtr> InvokeAsync(Action<IntPtr, CompletionCallback, IntPtr> call, CancellationToken cancellationToken)
        {
            if (!cancellationToken.CanBeCanceled)
            {
                return await InvokeAsync((cb, ud) => call(IntPtr.Zero, cb, ud)).ConfigureAwait(false);
            }
            var token = NativeClient.tixel_cancel_token_new();
            try
            {
                using (cancellationToken.Register(() => NativeClient.tixel_cancel_token_cancel(token)))
                {
                    try
                    {
                        return await InvokeAsync((cb, ud) => call(token, cb, ud)).ConfigureAwait(false);
                    }
                    catch (TixelException e) when (e.Code == TixelErrorCode.Aborted && cancellationToken.IsCancellationRequested)
                    {
                        throw new OperationCanceledException(e.Message, e, cancellationToken);
                    }
                }
            }
            finally
            {
                NativeClient.tixel_cancel_token_free(token);
            }
        }

        internal static async Task<Task<IntPtr>> InvokeWithReplyAsync(Action<IntPtr, CompletionCallback, IntPtr, CompletionCallback, IntPtr> call, CancellationToken cancellationToken)
        {
            var reply = new TaskCompletionSource<IntPtr>(TaskCreationOptions.RunContinuationsAsynchronously);
            var handle = GCHandle.Alloc(reply);
            var called = false;
            try
            {
                await InvokeAsync((cancel, cb, ud) =>
                {
                    call(cancel, cb, ud, Callback, GCHandle.ToIntPtr(handle));
                    called = true;
                }, cancellationToken).ConfigureAwait(false);
            }
            finally
            {
                if (!called)
                {
                    handle.Free();
                }
            }
            return reply.Task;
        }

        [MonoPInvokeCallback(typeof(CompletionCallback))]
        private static void OnComplete(int code, IntPtr value, IntPtr msg, IntPtr userData)
        {
            var handle = GCHandle.FromIntPtr(userData);
            var tcs = (TaskCompletionSource<IntPtr>)handle.Target!;
            handle.Free();
            if (code == 0)
            {
                tcs.SetResult(value);
            }
            else
            {
                tcs.SetException(TixelException.FromNative(code, NativeUtil.PtrToString(msg)));
            }
        }
    }
}
