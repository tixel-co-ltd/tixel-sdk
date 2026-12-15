using System;
using System.Threading;
using System.Collections.Generic;
using System.Threading.Tasks;

namespace Tixel
{
    public readonly struct FirmwareVersion : IEquatable<FirmwareVersion>
    {
        public byte Major { get; }
        public byte Minor { get; }
        public ushort Patch { get; }

        public FirmwareVersion(byte major, byte minor, ushort patch)
        {
            Major = major;
            Minor = minor;
            Patch = patch;
        }

        public override string ToString() => $"{Major}.{Minor}.{Patch}";

        public bool Equals(FirmwareVersion other) => Major == other.Major && Minor == other.Minor && Patch == other.Patch;

        public override bool Equals(object? obj) => obj is FirmwareVersion other && Equals(other);

        public override int GetHashCode() => HashCode.Combine(Major, Minor, Patch);

        public static bool operator ==(FirmwareVersion left, FirmwareVersion right) => left.Equals(right);

        public static bool operator !=(FirmwareVersion left, FirmwareVersion right) => !left.Equals(right);
    }

    internal static class FirmwareConfigDefaults
    {
        internal static readonly FirmwareConfigNative Native;

        static FirmwareConfigDefaults()
        {
            OptionNative.ThrowIfOutOfRange("preset", NativeClient.tixel_firmware_config_default(out Native));
        }
    }

    public sealed record FirmwareConfig
    {
        public TimeSpan PtpSyncInterval { get; init; } = OptionNative.FromNanos(FirmwareConfigDefaults.Native.PtpSyncIntervalNs);
        public TimeSpan PtpStepThreshold { get; init; } = OptionNative.FromNanos(FirmwareConfigDefaults.Native.PtpStepThresholdNs);
        public uint PtpMaxRatePpb { get; init; } = FirmwareConfigDefaults.Native.PtpMaxRatePpb;
        public uint PtpKpMilli { get; init; } = FirmwareConfigDefaults.Native.PtpKpMilli;
        public uint PtpKiMilli { get; init; } = FirmwareConfigDefaults.Native.PtpKiMilli;
        public TimeSpan? FailsafeHostTimeout { get; init; } = OptionNative.FromOptionalNanos(FirmwareConfigDefaults.Native.HasFailsafeHostTimeout, FirmwareConfigDefaults.Native.FailsafeHostTimeoutNs);
        public TimeSpan? FailsafePtpUnlockTimeout { get; init; } = OptionNative.FromOptionalNanos(FirmwareConfigDefaults.Native.HasFailsafePtpUnlockTimeout, FirmwareConfigDefaults.Native.FailsafePtpUnlockTimeoutNs);
        public TimeSpan? WatchdogTimeout { get; init; } = OptionNative.FromOptionalNanos(FirmwareConfigDefaults.Native.HasWatchdogTimeout, FirmwareConfigDefaults.Native.WatchdogTimeoutNs);

        public static FirmwareConfig Default => new FirmwareConfig();

        internal static FirmwareConfig FromNative(FirmwareConfigNative native) => new FirmwareConfig
        {
            PtpSyncInterval = OptionNative.FromNanos(native.PtpSyncIntervalNs),
            PtpStepThreshold = OptionNative.FromNanos(native.PtpStepThresholdNs),
            PtpMaxRatePpb = native.PtpMaxRatePpb,
            PtpKpMilli = native.PtpKpMilli,
            PtpKiMilli = native.PtpKiMilli,
            FailsafeHostTimeout = OptionNative.FromOptionalNanos(native.HasFailsafeHostTimeout, native.FailsafeHostTimeoutNs),
            FailsafePtpUnlockTimeout = OptionNative.FromOptionalNanos(native.HasFailsafePtpUnlockTimeout, native.FailsafePtpUnlockTimeoutNs),
            WatchdogTimeout = OptionNative.FromOptionalNanos(native.HasWatchdogTimeout, native.WatchdogTimeoutNs),
        };

        internal FirmwareConfigNative ToNative() => new FirmwareConfigNative
        {
            PtpSyncIntervalNs = OptionNative.RequiredNanos("ptpSyncInterval", PtpSyncInterval),
            PtpStepThresholdNs = OptionNative.RequiredNanos("ptpStepThreshold", PtpStepThreshold),
            PtpMaxRatePpb = PtpMaxRatePpb,
            PtpKpMilli = PtpKpMilli,
            PtpKiMilli = PtpKiMilli,
            HasFailsafeHostTimeout = OptionNative.Flag(FailsafeHostTimeout.HasValue),
            FailsafeHostTimeoutNs = OptionNative.OptionalNanos("failsafeHostTimeout", FailsafeHostTimeout),
            HasFailsafePtpUnlockTimeout = OptionNative.Flag(FailsafePtpUnlockTimeout.HasValue),
            FailsafePtpUnlockTimeoutNs = OptionNative.OptionalNanos("failsafePtpUnlockTimeout", FailsafePtpUnlockTimeout),
            HasWatchdogTimeout = OptionNative.Flag(WatchdogTimeout.HasValue),
            WatchdogTimeoutNs = OptionNative.OptionalNanos("watchdogTimeout", WatchdogTimeout),
        };
    }

    public readonly struct DeviceClient
    {
        private readonly Client _client;
        private readonly int _device;

        internal DeviceClient(Client client, int device)
        {
            _client = client;
            _device = device;
        }

        public Task SendAsync(ICommand command, CancellationToken cancellationToken = default) =>
            _client.SendToAsync(_device, command, cancellationToken);

        public Task SendAsync(IEnumerable<ICommand> commands, CancellationToken cancellationToken = default) =>
            _client.SendToAsync(_device, SequenceCommand.Of(commands), cancellationToken);

        public Task SendAsync(IDeviceRequest request, CancellationToken cancellationToken = default) =>
            _client.SendToAsync(_device, request, cancellationToken);

        public async Task<TReply> SendAsync<TReply>(IRequest<TReply> request, CancellationToken cancellationToken = default) =>
            (await _client.SendToAsync(_device, request, cancellationToken).ConfigureAwait(false))[0];

        public Task<Task> SubmitAsync(ICommand command, CancellationToken cancellationToken = default) =>
            _client.SubmitToAsync(_device, command, cancellationToken);

        public Task<Task> SubmitAsync(IEnumerable<ICommand> commands, CancellationToken cancellationToken = default) =>
            _client.SubmitToAsync(_device, SequenceCommand.Of(commands), cancellationToken);

        public Task<Task> SubmitAsync(IDeviceRequest request, CancellationToken cancellationToken = default) =>
            _client.SubmitToAsync(_device, request, cancellationToken);

        public async Task<Task<TReply>> SubmitAsync<TReply>(IRequest<TReply> request, CancellationToken cancellationToken = default)
        {
            var pending = await _client.SubmitToAsync(_device, request, cancellationToken).ConfigureAwait(false);
            return FirstAsync(pending);
        }

        private static async Task<TReply> FirstAsync<TReply>(Task<IReadOnlyList<TReply>> pending) =>
            (await pending.ConfigureAwait(false))[0];
    }

    public sealed class Client : IDisposable
    {
        private readonly ClientHandle _handle;
        private readonly Geometry _geometry;

        internal ClientHandle Handle => _handle;

        internal Client(IntPtr handle, Geometry geometry)
        {
            _handle = new ClientHandle(handle);
            _geometry = geometry;
        }

        public static async Task<Client> OpenAsync(Geometry geometry, TransportOption option = default, CancellationToken cancellationToken = default)
        {
            var native = option.ToNative();
            var owned = geometry.Clone();
            try
            {
                var value = await AsyncOps.InvokeAsync((cancel, cb, ud) =>
                    NativeClient.tixel_client_open(geometry.Handle, option.Iface.Kind, option.Iface.NativeValue, native, cancel, cb, ud), cancellationToken).ConfigureAwait(false);
                return new Client(value, owned);
            }
            catch
            {
                owned.Dispose();
                throw;
            }
        }

        public int NumDevices => (int)NativeClient.tixel_client_num_devices(Handle);

        public Geometry Geometry => _geometry;

        public DeviceClient Device(int device)
        {
            if (device < 0 || device >= NumDevices)
            {
                throw new ArgumentOutOfRangeException(nameof(device), device, $"device index {device} is out of range for {NumDevices} devices");
            }
            return new DeviceClient(this, device);
        }

        public Task SendAsync(ICommand command, CancellationToken cancellationToken = default) =>
            SendToAsync(AllDevices, command, cancellationToken);

        public Task SendAsync(IEnumerable<ICommand> commands, CancellationToken cancellationToken = default) =>
            SendToAsync(AllDevices, SequenceCommand.Of(commands), cancellationToken);

        public Task SendAsync(IRequest request, CancellationToken cancellationToken = default) =>
            SendToAsync(AllDevices, request, cancellationToken);

        public Task<IReadOnlyList<TReply>> SendAsync<TReply>(IRequest<TReply> request, CancellationToken cancellationToken = default) =>
            SendToAsync(AllDevices, request, cancellationToken);

        public Task<Task> SubmitAsync(ICommand command, CancellationToken cancellationToken = default) =>
            SubmitToAsync(AllDevices, command, cancellationToken);

        public Task<Task> SubmitAsync(IEnumerable<ICommand> commands, CancellationToken cancellationToken = default) =>
            SubmitToAsync(AllDevices, SequenceCommand.Of(commands), cancellationToken);

        public Task<Task> SubmitAsync(IRequest request, CancellationToken cancellationToken = default) =>
            SubmitToAsync(AllDevices, request, cancellationToken);

        public Task<Task<IReadOnlyList<TReply>>> SubmitAsync<TReply>(IRequest<TReply> request, CancellationToken cancellationToken = default) =>
            SubmitToAsync(AllDevices, request, cancellationToken);

        private const int AllDevices = -1;

        internal async Task SendToAsync(int device, ICommand command, CancellationToken cancellationToken)
        {
            using var frames = Frames.Encode(_geometry, command);
            await AsyncOps.InvokeAsync((cancel, cb, ud) =>
                NativeClient.tixel_client_send(Handle, device, frames.Handle, cancel, cb, ud), cancellationToken).ConfigureAwait(false);
        }

        internal async Task SendToAsync(int device, IRequest request, CancellationToken cancellationToken)
        {
            var native = request.Native;
            await AsyncOps.InvokeAsync((cancel, cb, ud) =>
                NativeClient.tixel_client_send_request(Handle, device, native, cancel, cb, ud), cancellationToken).ConfigureAwait(false);
        }

        internal async Task<IReadOnlyList<TReply>> SendToAsync<TReply>(int device, IRequest<TReply> request, CancellationToken cancellationToken)
        {
            var native = request.Native;
            var reply = await AsyncOps.InvokeAsync((cancel, cb, ud) =>
                NativeClient.tixel_client_send_request(Handle, device, native, cancel, cb, ud), cancellationToken).ConfigureAwait(false);
            return Replies.Decode(request, reply);
        }

        internal async Task<Task> SubmitToAsync(int device, ICommand command, CancellationToken cancellationToken)
        {
            using var frames = Frames.Encode(_geometry, command);
            return await AsyncOps.InvokeWithReplyAsync((cancel, cb, ud, replyCb, replyUd) =>
                NativeClient.tixel_client_submit(Handle, device, frames.Handle, cancel, cb, ud, replyCb, replyUd), cancellationToken).ConfigureAwait(false);
        }

        internal async Task<Task> SubmitToAsync(int device, IRequest request, CancellationToken cancellationToken)
        {
            var native = request.Native;
            return await AsyncOps.InvokeWithReplyAsync((cancel, cb, ud, replyCb, replyUd) =>
                NativeClient.tixel_client_submit_request(Handle, device, native, cancel, cb, ud, replyCb, replyUd), cancellationToken).ConfigureAwait(false);
        }

        internal async Task<Task<IReadOnlyList<TReply>>> SubmitToAsync<TReply>(int device, IRequest<TReply> request, CancellationToken cancellationToken)
        {
            var native = request.Native;
            var pending = await AsyncOps.InvokeWithReplyAsync((cancel, cb, ud, replyCb, replyUd) =>
                NativeClient.tixel_client_submit_request(Handle, device, native, cancel, cb, ud, replyCb, replyUd), cancellationToken).ConfigureAwait(false);
            return DecodeAsync(request, pending);
        }

        private static async Task<IReadOnlyList<TReply>> DecodeAsync<TReply>(IRequest<TReply> request, Task<IntPtr> pending) =>
            Replies.Decode(request, await pending.ConfigureAwait(false));

        public void Dispose()
        {
            if (_handle.IsClosed)
            {
                return;
            }
            _handle.Dispose();
            _geometry.Dispose();
        }
    }
}
