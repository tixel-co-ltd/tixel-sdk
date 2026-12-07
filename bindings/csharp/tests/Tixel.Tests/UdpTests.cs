using System;
using System.Diagnostics;
using System.Linq;
using System.Numerics;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using Xunit;
using static Tixel.Units;

namespace Tixel.Tests
{
    public class UdpTests
    {
        [Fact]
        public void EveryFieldReachesTheNativeOption()
        {
            var native = new TransportOption
            {
                Timeout = TimeSpan.FromMilliseconds(1),
                OpenTimeout = TimeSpan.FromMilliseconds(2),
                RealignTimeout = TimeSpan.FromMilliseconds(3),
                RealignAttempts = 4,
                MaxInflight = 5,
                InitArraysOnOpen = false,
            }.ToNative();
            Assert.Equal(1_000_000ul, native.TimeoutNs);
            Assert.Equal(2_000_000ul, native.OpenTimeoutNs);
            Assert.Equal(3_000_000ul, native.RealignTimeoutNs);
            Assert.Equal(4ul, native.RealignAttempts);
            Assert.Equal(5ul, native.MaxInflight);
            Assert.Equal((byte)0, native.InitArraysOnOpen);
            Assert.Equal((byte)1, new TransportOption().ToNative().InitArraysOnOpen);
            Assert.Throws<TixelException>(() => new TransportOption { Timeout = TimeSpan.FromTicks(-1) }.ToNative());
            Assert.Throws<TixelException>(() => new TransportOption { MaxInflight = -1 }.ToNative());
        }

        [Fact]
        public void TheInterfaceKindsReachTheNativeOpen()
        {
            Assert.NotEqual(Interface.Auto, Interface.Loopback(40000));
            Assert.NotEqual(Interface.Loopback(40000), Interface.Loopback(40001));
            Assert.Equal((byte)0, Interface.Auto.Kind);
            Assert.Null(Interface.Auto.NativeValue);
            Assert.Equal((byte)1, Interface.Name("eth0").Kind);
            Assert.Equal("eth0", Interface.Name("eth0").NativeValue);
            Assert.Equal((byte)2, Interface.Loopback(40000).Kind);
            Assert.Equal("40000", Interface.Loopback(40000).NativeValue);
        }

        [Fact]
        public async Task AClientDrivesTheUdpEmulator()
        {
            const int units = 2;
            using var emulator = UdpEmulator.Start(units);
            using var geometry = Fixture.Devices(units);
            using var client = await Client.OpenAsync(geometry, new TransportOption { Iface = Interface.Loopback(emulator.Port) });
            Assert.Equal(units, client.NumDevices);

            using var emissions = geometry.EmissionBuffer();
            Pattern.Focus(geometry, geometry.Center + new Vector3(0f, 0f, 150f), Pattern.Wavelength(340 * m / s), emissions);
            using var modulation = Modulation.ModulationBuffer();
            Modulation.Sine(150 * Hz, new SineOption(), SamplingConfig.Freq4k, modulation);
            var center = geometry.Center + new Vector3(0f, 0f, 150f);
            var points = Enumerable.Range(0, 4)
                .Select(i => 2f * MathF.PI * i / 4)
                .Select(theta => (ControlPoints)(center + 20f * new Vector3(MathF.Cos(theta), MathF.Sin(theta), 0f)))
                .ToArray();

            await client.SendAsync(new ICommand[]
            {
                SetSilencer.Disable(),
                new SetSilencer(),
                new Pattern(emissions),
                new Modulation(SamplingConfig.Freq4k, modulation),
            });
            await client.SendAsync(new FociStm(new SamplingConfig(1 * Hz * points.Length), points, new FociStmOption { Bank = PatternBank.B1 }));
            await client.SendStreamingAsync(new PatternStm(new SamplingConfig(1 * Hz * 2), new[] { emissions, emissions }, new PatternStmOption { Encoding = PatternEncoding.Packed62 }));
            await client.SendAsync(new Clear());

            var gateways = await client.ReadFirmwareVersionAsync();
            Assert.Equal(units, gateways.Count);
            var arrays = await client.ReadArrayFirmwareVersionAsync();
            Assert.Equal(units, arrays.Count);
            Assert.All(arrays, unit => Assert.NotEmpty(unit));
            var configs = await client.ReadConfigAsync();
            Assert.Equal(units, configs.Count);
        }

        private sealed class UdpEmulator : IDisposable
        {
            private readonly Process _process;

            internal ushort Port { get; }

            private UdpEmulator(Process process, ushort port)
            {
                _process = process;
                Port = port;
            }

            internal static UdpEmulator Start(int units)
            {
                var path = Environment.GetEnvironmentVariable("TIXEL_UDP_EMULATOR");
                if (string.IsNullOrEmpty(path))
                {
                    throw new InvalidOperationException("TIXEL_UDP_EMULATOR must point at the udp-emulator binary (`cargo xtask cs test` sets it)");
                }
                var process = Process.Start(new ProcessStartInfo(path, $"--units {units} --port 0")
                {
                    RedirectStandardOutput = true,
                    UseShellExecute = false,
                })!;
                var line = process.StandardOutput.ReadLine() ?? string.Empty;
                var match = Regex.Match(line, @"\[::1\]:(\d+) ");
                if (!match.Success)
                {
                    process.Kill();
                    throw new InvalidOperationException($"unexpected udp-emulator banner: {line}");
                }
                return new UdpEmulator(process, ushort.Parse(match.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture));
            }

            public void Dispose()
            {
                if (!_process.HasExited)
                {
                    _process.Kill();
                    _process.WaitForExit();
                }
                _process.Dispose();
            }
        }
    }
}
