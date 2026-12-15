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

        public async Task SendAsync(ICommand command, CancellationToken cancellationToken = default)
        {
            using var frames = Frames.Encode(_geometry, command);
            await AsyncOps.InvokeAsync((cancel, cb, ud) =>
                NativeClient.tixel_client_send(Handle, frames.Handle, cancel, cb, ud), cancellationToken).ConfigureAwait(false);
        }

        public Task SendAsync(IEnumerable<ICommand> commands, CancellationToken cancellationToken = default) =>
            SendAsync(SequenceCommand.Of(commands), cancellationToken);

        public Task<Task> SubmitAsync(IEnumerable<ICommand> commands, CancellationToken cancellationToken = default) =>
            SubmitAsync(SequenceCommand.Of(commands), cancellationToken);

        public async Task<Task> SubmitAsync(ICommand command, CancellationToken cancellationToken = default)
        {
            using var frames = Frames.Encode(_geometry, command);
            return await AsyncOps.InvokeWithReplyAsync((cancel, cb, ud, replyCb, replyUd) =>
                NativeClient.tixel_client_submit(Handle, frames.Handle, cancel, cb, ud, replyCb, replyUd), cancellationToken).ConfigureAwait(false);
        }

        private Task UnitCallAsync(Action<ClientHandle, IntPtr, CompletionCallback, IntPtr> call, CancellationToken cancellationToken) =>
            AsyncOps.InvokeAsync((cancel, cb, ud) => call(Handle, cancel, cb, ud), cancellationToken);

        public Task StorePhaseCorrectionAsync(CancellationToken cancellationToken = default) =>
            UnitCallAsync(NativeClient.tixel_client_store_phase_correction, cancellationToken);

        public Task RestorePhaseCorrectionAsync(CancellationToken cancellationToken = default) =>
            UnitCallAsync(NativeClient.tixel_client_restore_phase_correction, cancellationToken);

        public Task SetConfigAsync(FirmwareConfig config, CancellationToken cancellationToken = default)
        {
            var native = config.ToNative();
            return AsyncOps.InvokeAsync((cancel, cb, ud) =>
                NativeClient.tixel_client_set_config(Handle, native, cancel, cb, ud), cancellationToken);
        }

        public async Task<IReadOnlyList<FirmwareConfig>> ReadConfigAsync(CancellationToken cancellationToken = default)
        {
            var array = await AsyncOps.InvokeAsync((cancel, cb, ud) =>
                NativeClient.tixel_client_read_config(Handle, cancel, cb, ud), cancellationToken).ConfigureAwait(false);
            try
            {
                var configs = new FirmwareConfig[(int)NativeClient.tixel_firmware_config_array_len(array)];
                for (var i = 0; i < configs.Length; i++)
                {
                    if (NativeClient.tixel_firmware_config_array_get(array, (UIntPtr)i, out var native) != 0)
                    {
                        throw new TixelException("failed to read the firmware config");
                    }
                    configs[i] = FirmwareConfig.FromNative(native);
                }
                return configs;
            }
            finally
            {
                NativeClient.tixel_firmware_config_array_free(array);
            }
        }

        public async Task<IReadOnlyList<FirmwareVersion>> ReadFirmwareVersionAsync(CancellationToken cancellationToken = default)
        {
            var array = await AsyncOps.InvokeAsync((cancel, cb, ud) =>
                NativeClient.tixel_client_read_firmware_version(Handle, cancel, cb, ud), cancellationToken).ConfigureAwait(false);
            try
            {
                var devices = new FirmwareVersion[(int)NativeClient.tixel_firmware_version_array_num_units(array)];
                for (var device = 0; device < devices.Length; device++)
                {
                    if (NativeClient.tixel_firmware_version_array_get(array, (UIntPtr)device, UIntPtr.Zero, out var native) != 0)
                    {
                        throw new TixelException("failed to read the firmware version");
                    }
                    devices[device] = new FirmwareVersion(native.Major, native.Minor, native.Patch);
                }
                return devices;
            }
            finally
            {
                NativeClient.tixel_firmware_version_array_free(array);
            }
        }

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
