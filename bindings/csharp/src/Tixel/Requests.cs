using System;
using System.Collections.Generic;
using System.Linq;

namespace Tixel
{
    public interface IRequest
    {
        internal RequestNative Native { get; }
    }

    public interface IDeviceRequest : IRequest
    {
    }

    public interface IRequest<out TReply>
    {
        internal RequestNative Native { get; }
        internal TReply Decode(IntPtr reply, int index);
    }

    public sealed class SetConfig : IDeviceRequest
    {
        public FirmwareConfig Config { get; }

        public SetConfig(FirmwareConfig config) => Config = config;

        RequestNative IRequest.Native => new RequestNative { Kind = 5, Config = Config.ToNative() };
    }

    public sealed class RestorePhaseCorrection : IDeviceRequest
    {
        RequestNative IRequest.Native => RequestNative.Of(6);
    }

    public sealed class Synchronize : IRequest
    {
        RequestNative IRequest.Native => RequestNative.Of(7);
    }

    public sealed class StorePhaseCorrection : IDeviceRequest
    {
        RequestNative IRequest.Native => RequestNative.Of(8);
    }

    public sealed class EnableSync : IRequest
    {
        public bool Enabled { get; }

        public EnableSync(bool enabled) => Enabled = enabled;

        RequestNative IRequest.Native => new RequestNative { Kind = 9, Enabled = Enabled ? (byte)1 : (byte)0 };
    }

    public enum SyncState
    {
        FreeRun = 0,
        Locked = 1,
        Holdover = 2,
    }

    public readonly struct SyncStatus
    {
        public SyncState State { get; }
        public bool StoppedBySyncLoss { get; }

        internal SyncStatus(SyncState state, bool stoppedBySyncLoss)
        {
            State = state;
            StoppedBySyncLoss = stoppedBySyncLoss;
        }

        public override string ToString() => $"{State} (stopped by sync loss: {StoppedBySyncLoss})";
    }

    public readonly struct DeviceInfo
    {
        public string SerialNumber { get; }
        public FirmwareVersion? BootloaderVersion { get; }

        internal DeviceInfo(string serialNumber, FirmwareVersion? bootloaderVersion)
        {
            SerialNumber = serialNumber;
            BootloaderVersion = bootloaderVersion;
        }

        public override string ToString() => $"{SerialNumber} (bootloader {BootloaderVersion?.ToString() ?? "unknown"})";
    }

    public sealed class ReadFirmwareVersion : IRequest<FirmwareVersion>
    {
        RequestNative IRequest<FirmwareVersion>.Native => RequestNative.Of(0);

        FirmwareVersion IRequest<FirmwareVersion>.Decode(IntPtr reply, int index)
        {
            Replies.Check(NativeClient.tixel_reply_firmware_version(reply, (UIntPtr)index, out var native));
            return new FirmwareVersion(native.Major, native.Minor, native.Patch);
        }
    }

    public sealed class ReadDeviceInfo : IRequest<DeviceInfo>
    {
        RequestNative IRequest<DeviceInfo>.Native => RequestNative.Of(1);

        DeviceInfo IRequest<DeviceInfo>.Decode(IntPtr reply, int index)
        {
            Replies.Check(NativeClient.tixel_reply_device_info(reply, (UIntPtr)index, out var native));
            var serial = string.Concat(native.SerialNumber.Select(b => b.ToString("x2")));
            FirmwareVersion? bootloader = native.HasBootloaderVersion != 0
                ? new FirmwareVersion(native.BootloaderVersion.Major, native.BootloaderVersion.Minor, native.BootloaderVersion.Patch)
                : null;
            return new DeviceInfo(serial, bootloader);
        }
    }

    public sealed class Heartbeat : IRequest<TixelException?>
    {
        RequestNative IRequest<TixelException?>.Native => RequestNative.Of(2);

        TixelException? IRequest<TixelException?>.Decode(IntPtr reply, int index)
        {
            var err = new byte[NativeAbi.ErrorBufferLength];
            Replies.Check(NativeClient.tixel_reply_heartbeat(reply, (UIntPtr)index, out var code, err, (UIntPtr)err.Length));
            return code == 0 ? null : TixelException.FromNative(code, err);
        }
    }

    public sealed class ReadSyncStatus : IRequest<SyncStatus>
    {
        RequestNative IRequest<SyncStatus>.Native => RequestNative.Of(3);

        SyncStatus IRequest<SyncStatus>.Decode(IntPtr reply, int index)
        {
            Replies.Check(NativeClient.tixel_reply_sync_status(reply, (UIntPtr)index, out var native));
            return new SyncStatus((SyncState)native.State, native.StoppedBySyncLoss != 0);
        }
    }

    public sealed class ReadConfig : IRequest<FirmwareConfig>
    {
        RequestNative IRequest<FirmwareConfig>.Native => RequestNative.Of(4);

        FirmwareConfig IRequest<FirmwareConfig>.Decode(IntPtr reply, int index)
        {
            Replies.Check(NativeClient.tixel_reply_config(reply, (UIntPtr)index, out var native));
            return FirmwareConfig.FromNative(native);
        }
    }

    internal static class Replies
    {
        internal static void Check(int code)
        {
            if (code != 0)
            {
                throw new TixelException("failed to read the reply", TixelErrorCode.InvalidArgument);
            }
        }

        internal static IReadOnlyList<TReply> Decode<TReply>(IRequest<TReply> request, IntPtr reply)
        {
            try
            {
                var replies = new TReply[(int)NativeClient.tixel_reply_len(reply)];
                for (var i = 0; i < replies.Length; i++)
                {
                    replies[i] = request.Decode(reply, i);
                }
                return replies;
            }
            finally
            {
                NativeClient.tixel_reply_free(reply);
            }
        }
    }
}
