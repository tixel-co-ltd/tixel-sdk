using System;
using System.Collections.Generic;
using System.Linq;
using System.Numerics;
using Xunit;
using static Tixel.Units;

namespace Tixel.Tests
{
    public class CommandTests
    {
        private static ICommand Single() => new ActivatePatternBank(PatternBank.B0, TransitionMode.Immediate);

        [Fact]
        public void EachVisitsEveryDeviceWhenEncoded()
        {
            using var geometry = Fixture.Devices(3);
            var visited = new List<int>();
            var command = Command.Each(device =>
            {
                visited.Add(device.Idx);
                return null;
            });
            Assert.Empty(visited);

            using var frames = Frames.Encode(geometry, command);

            Assert.Equal(new[] { 0, 1, 2 }, visited);
            Assert.Equal(0, frames.Length);
        }

        [Fact]
        public void EachTakesOneFrameAndLeavesTheUnassignedDevicesAlone()
        {
            using var geometry = Fixture.Devices(2);

            using var frames = Frames.Encode(geometry, Command.Each(device =>
                device.Idx == 0 ? Single() : (ICommand?)null));

            Assert.Equal(1, frames.Length);
        }

        [Fact]
        public void EachAssignsPerDevice()
        {
            using var geometry = new Geometry(new[]
            {
                new TixelDevice(Vector3.Zero),
                new TixelDevice(new Vector3(TixelDevice.DeviceWidth, 0f, 0f)),
            });
            using var frames = Frames.Encode(geometry,
                Command.Each(device => device.Idx == 0 ? Single() : (ICommand?)null));
            Assert.Equal(1, frames.Length);
        }

        [Fact]
        public void EachTakesMultiFrameCommandsAndOneInstanceMayServeSeveralDevices()
        {
            using var geometry = Fixture.Devices(3);
            using var modulation = ModulationBuffer.FromBytes(new byte[] { 0xFF, 0xFF });
            var shared = new Modulation(SamplingConfig.Freq4k, modulation);
            using var alone = Frames.Encode(geometry, shared);

            using var frames = Frames.Encode(geometry, Command.Each(device =>
                device.Idx == 1 ? Single() : (ICommand)shared));
            using var nested = Frames.Encode(geometry, Command.Each(device =>
                device.Idx == 0 ? Command.Each(_ => Single()) : null));
            using var none = Frames.Encode(geometry, Command.Each(_ => null));

            Assert.Equal(alone.Length, frames.Length);
            Assert.Equal(1, nested.Length);
            Assert.Equal(0, none.Length);
        }

        [Fact]
        public void AFailingEachFactoryFreesTheHandlesItAlreadyCreated()
        {
            using var geometry = Fixture.Devices(3);
            using var modulation = ModulationBuffer.FromBytes(new byte[] { 0xFF, 0xFF });
            var shared = new Modulation(SamplingConfig.Freq4k, modulation);

            Assert.Throws<InvalidOperationException>(() => Frames.Encode(geometry, Command.Each(device =>
                device.Idx < 2 ? shared : throw new InvalidOperationException())));
        }

        [Fact]
        public void EachTakesTheBufferWrites()
        {
            using var geometry = Fixture.Devices(2);
            using var modulation = ModulationBuffer.FromBytes(new byte[] { 0xFF, 0xFF });
            var points = new[] { new ControlPoints(new[] { new ControlPoint(new Vector3(0f, 0f, 150f), Phase.Zero) }, Intensity.Max) };

            using var modulationFrames = Frames.Encode(geometry,
                Command.Each(_ => new WriteModulationBuffer(ModulationBank.B0, 0, modulation)));
            using var fociFrames = Frames.Encode(geometry,
                Command.Each(device => device.Idx == 1 ? new WriteFociBuffer(PatternBank.B0, 0, points) : (ICommand?)null));

            Assert.Equal(1, modulationFrames.Length);
            Assert.Equal(1, fociFrames.Length);
        }

        [Fact]
        public void BufferWritesLongerThanOneFrameAreSplitIntoFrames()
        {
            using var geometry = Fixture.Devices(1);
            using var modulation = ModulationBuffer.FromBytes(new byte[4000]);

            using (var frames = Frames.Encode(geometry, new WriteModulationBuffer(ModulationBank.B0, 0, modulation)))
            {
                Assert.True(frames.Length > 1);
            }

            var point = new ControlPoint(new Vector3(0f, 0f, 150f), Phase.Zero);
            var points = Enumerable.Range(0, 200)
                .Select(_ => new ControlPoints(new[] { point, point }, Intensity.Max))
                .ToArray();
            using (var frames = Frames.Encode(geometry, new WriteFociBuffer(PatternBank.B0, 0, points)))
            {
                Assert.True(frames.Length > 1);
            }
        }

        [Fact]
        public void AFailingEachFactoryPropagatesItsException()
        {
            using var geometry = Fixture.Devices(2);

            Assert.Throws<InvalidOperationException>(() => Frames.Encode(geometry, Command.Each(device =>
                device.Idx == 0 ? new Clear() : throw new InvalidOperationException())));
        }

        [Fact]
        public void NullArgumentsAreRejectedBeforeReachingTheNativeLayer()
        {
            using var geometry = Fixture.SingleDevice();

            Assert.Throws<ArgumentNullException>(() => Command.Each(null!));
            Assert.Throws<ArgumentNullException>(() => Frames.Encode(geometry, (ICommand)null!));
            Assert.Throws<ArgumentNullException>(() => Frames.Encode(geometry, (IEnumerable<ICommand>)null!));
            Assert.Throws<ArgumentNullException>(() => Frames.Encode(geometry, new List<ICommand> { new Clear(), null! }));
            Assert.Throws<ArgumentNullException>(() => Frames.Encode(null!, new Clear()));
        }

        [Fact]
        public void AListOfCommandsExpandsInOrder()
        {
            using var geometry = Fixture.Devices(2);
            using var phases = geometry.PhaseBuffer();
            using var intensities = geometry.IntensityBuffer();

            using var pattern = Frames.Encode(geometry, new Pattern(phases, intensities));
            using var frames = Frames.Encode(geometry, new List<ICommand>
            {
                Single(),
                Command.Each(device => device.Idx == 0 ? Single() : null),
                Command.Each(device => device.Idx == 1 ? Single() : null),
                new Pattern(phases, intensities),
                Single(),
            });

            Assert.Equal(4 + pattern.Length, frames.Length);
        }

        [Fact]
        public void AnEmptyListEncodesToNoFrames()
        {
            using var geometry = Fixture.SingleDevice();
            using var frames = Frames.Encode(geometry, new List<ICommand>());
            Assert.Equal(0, frames.Length);
        }

        [Fact]
        public void AListIsEncodedIntoExistingFramesInPlace()
        {
            using var geometry = Fixture.SingleDevice();
            using var frames = Frames.Encode(geometry, Single());

            frames.EncodeInto(geometry, new ICommand[] { Single(), Single() });

            Assert.Equal(2, frames.Length);
        }

        [Fact]
        public void AFailingMemberFailsTheWholeList()
        {
            using var geometry = Fixture.SingleDevice();

            Assert.Throws<TixelException>(() => Frames.Encode(geometry, new List<ICommand>
            {
                Single(),
                new SetOutputMask(new[] { new bool[1] }),
            }));
        }

        [Fact]
        public void CommandsBuildDatagrams()
        {
            using var geometry = Fixture.SingleDevice();
            var commands = new ICommand[]
            {
                new Clear(),
                new ReleaseFailsafe(),
                new ConfigureFociGeometry(),
                new SetSilencer(new FixedUpdateRate(256, 256)),
                new SetSilencer(),
                SetSilencer.Disable(),
            };
            foreach (var command in commands)
            {
                using var frames = Frames.Encode(geometry, command);
                Assert.False(frames.IsEmpty);
            }
        }

        [Fact]
        public void BuildDatagramsFromCommands()
        {
            using var geometry = Fixture.SingleDevice();
            using var modulation = Modulation.ModulationBuffer();
            Modulation.Sine(200 * Hz, new SineOption(), SamplingConfig.Freq4k, modulation);

            using var frames = Frames.Encode(geometry, new Modulation(SamplingConfig.Freq4k, modulation));

            Assert.True(frames.Length > 0);
        }

        [Fact]
        public void BuildDatagramsFromLowLevelOps()
        {
            using var geometry = Fixture.SingleDevice();
            using var phases = geometry.PhaseBuffer();
            using var intensities = geometry.IntensityBuffer();

            using var frames = Frames.Encode(geometry, new ICommand[]
            {
                new WritePatternPhase(PatternBank.B0, 0, phases),
                new WritePatternIntensity(PatternBank.B0, 0, intensities),
                new WritePatternPacked(PatternBank.B1, 0, phases, intensities),
                new WritePatternFused(PatternBank.B0, TransitionMode.Immediate, phases, intensities),
                new ConfigPattern(PatternBank.B0, SamplingConfig.Freq4k, 2, LoopBehavior.Infinite),
                new ActivatePatternBank(PatternBank.B0, TransitionMode.SyncIdx),
            });

            Assert.True(frames.Length >= 6);
        }

        [Fact]
        public void APatternIsEncodedInEitherEncoding()
        {
            using var geometry = Fixture.SingleDevice();
            using var phases = geometry.PhaseBuffer();
            using var intensities = geometry.IntensityBuffer();

            using var full = Frames.Encode(geometry, new Pattern(phases, intensities));
            using var packed = Frames.Encode(geometry, new Pattern(PatternBank.B1, phases, intensities, TransitionMode.Immediate, PatternEncoding.Packed62));

            Assert.False(full.IsEmpty);
            Assert.False(packed.IsEmpty);
        }

        [Fact]
        public void ConfigFociPatternBuildsDatagram()
        {
            using var geometry = Fixture.SingleDevice();
            using var frames = Frames.Encode(geometry, new ConfigFociPattern(1, 0, Velocity.FromMS(340f)));
            Assert.True(frames.Length > 0);
        }

        [Fact]
        public void FociStmBuildsDatagrams()
        {
            using var geometry = Fixture.SingleDevice();
            var center = geometry.Center + new Vector3(0f, 0f, 150f);
            var points = Enumerable.Range(0, 4)
                .Select(i => 2f * MathF.PI * i / 4)
                .Select(theta => new ControlPoints(new[] { new ControlPoint(center + 30f * new Vector3(MathF.Cos(theta), MathF.Sin(theta), 0f), Phase.Zero) }, Intensity.Max))
                .ToList();
            using var frames = Frames.Encode(geometry, new FociStm(new SamplingConfig(1 * Hz * points.Count), points.ToArray(), new FociStmOption()));
            Assert.True(frames.Length > 0);
        }

        [Theory]
        [InlineData(100.0, 4, 1000)]
        [InlineData(333.0, 3, 4440)]
        [InlineData(1.0, 2, 20)]
        public void AnStmPeriodKeepsNanosecondPrecision(double millis, int size, int divide)
        {
            var config = new SamplingConfig(TimeSpan.FromMilliseconds(millis) / size);
            Assert.Equal((ushort)divide, config.Divide());

            using var geometry = Fixture.SingleDevice();
            var center = geometry.Center + new Vector3(0f, 0f, 150f);
            var points = Enumerable.Range(0, size)
                .Select(i => 2f * MathF.PI * i / size)
                .Select(theta => new ControlPoints(new[] { new ControlPoint(center + 30f * new Vector3(MathF.Cos(theta), MathF.Sin(theta), 0f), Phase.Zero) }, Intensity.Max))
                .ToList();
            using var frames = Frames.Encode(geometry, new FociStm(config, points, new FociStmOption()));
            Assert.True(frames.Length > 0);
        }

        [Fact]
        public void ControlPointsConvertFromPointsLikeRustFrom()
        {
            var point = new Vector3(1, 2, 3);
            var cp = (ControlPoint)point;
            Assert.Equal(point, cp.Point);
            Assert.Equal(Phase.Zero, cp.PhaseOffset);
            var cps = (ControlPoints)point;
            Assert.Equal(Intensity.Max, cps.Intensity);
            Assert.Single(cps.Points);
            Assert.Equal(2, ((ControlPoints)new[] { point, point }).Points.Length);
        }

        [Fact]
        public void TheUpdateRateHasNoDefault()
        {
            using var geometry = Fixture.SingleDevice();
            var rate = new FixedUpdateRate(256, 8);
            Assert.Equal((ushort)256, rate.Intensity);
            Assert.Equal((ushort)8, rate.Phase);
            using var frames = Frames.Encode(geometry, new SetSilencer(rate));
            Assert.Equal(1, frames.Length);

            Assert.Equal((ushort)0, default(FixedUpdateRate).Intensity);
            Assert.Equal((ushort)0, new FixedUpdateRate().Phase);
            var e = Assert.Throws<TixelException>(() => Frames.Encode(geometry, new SetSilencer(default(FixedUpdateRate))));
            Assert.Equal(TixelErrorCode.InvalidArgument, e.Code);
            Assert.Throws<TixelException>(() => Frames.Encode(geometry, new SetSilencer(new FixedUpdateRate(256, 0))));
        }

        [Fact]
        public void ANegativeCompletionTimeIsRejected()
        {
            using var geometry = Fixture.SingleDevice();
            var error = Assert.Throws<TixelException>(() =>
                Frames.Encode(geometry, new SetSilencer(new FixedCompletionTime { Intensity = TimeSpan.FromTicks(-1) })));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
            Assert.Contains("intensity", error.Message);
        }

        [Fact]
        public void SetPulseWidthTableBuildsDatagram()
        {
            using var geometry = Fixture.SingleDevice();
            var table = SetPulseWidthTable.EmptyTable();
            Assert.Equal(SetPulseWidthTable.TableSize, table.Length);
            using var frames = Frames.Encode(geometry, new SetPulseWidthTable(table));
            using var defaultFrames = Frames.Encode(geometry, new SetPulseWidthTable());
            Assert.True(frames.Length > 0);
        }

        [Fact]
        public void PulseWidthFromDuty()
        {
            Assert.Equal(0, PulseWidth.FromDuty(0f).Value);
            Assert.True(PulseWidth.FromDuty(0.5f).Value > 0);
            var error = Assert.Throws<TixelException>(() => PulseWidth.FromDuty(1f));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
            Assert.Contains("duty", error.Message);
        }

        [Fact]
        public void APulseWidthIsValidatedWhenItIsConstructed()
        {
            var error = Assert.Throws<TixelException>(() => new PulseWidth(129));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
            Assert.Contains("129", error.Message);

            using var geometry = Fixture.SingleDevice();
            var table = SetPulseWidthTable.EmptyTable();
            table[1] = new PulseWidth(128);
            using var frames = Frames.Encode(geometry, new SetPulseWidthTable(table));
            Assert.False(frames.IsEmpty);

            Assert.Equal((byte)64, PulseWidth.FromDuty(0.25f).Value);
            Assert.Equal(PulseWidth.FromDuty(0.25f), new PulseWidth(64));
            Assert.Equal(new PulseWidth(64), new PulseWidth(64));
            Assert.NotEqual(new PulseWidth(63), new PulseWidth(64));
            Assert.Equal(new PulseWidth(64).GetHashCode(), PulseWidth.FromDuty(0.25f).GetHashCode());
            Assert.Equal(new PulseWidth(0), default(PulseWidth));
        }

        [Fact]
        public void ArgumentErrorsAreInvalidArguments()
        {
            Assert.Equal(TixelErrorCode.InvalidArgument, Assert.Throws<TixelException>(() => new SetPulseWidthTable(new PulseWidth[1])).Code);

            using var geometry = Fixture.SingleDevice();
            var tooMany = Enumerable.Range(0, Params.NumFociMax + 1).Select(_ => (ControlPoint)Vector3.Zero).ToArray();
            var foci = Assert.Throws<TixelException>(() =>
                Frames.Encode(geometry, new FociStm(new SamplingConfig(1 * Hz), new[] { new ControlPoints(tooMany, Intensity.Max) }, new FociStmOption())));
            Assert.Equal(TixelErrorCode.InvalidArgument, foci.Code);
            Assert.Contains($"1..={Params.NumFociMax}", foci.Message);
        }

        [Fact]
        public void SetPhaseCorrectionTakesAPhaseBufferOfTheGeometry()
        {
            using var geometry = Fixture.SingleDevice();
            using var frames = new Frames();
            using var phases = geometry.PhaseBuffer();
            frames.EncodeInto(geometry, new SetPhaseCorrection(phases));
            Assert.Equal(1, frames.Length);

            using var two = Fixture.Devices(2);
            var e = Assert.Throws<TixelException>(() =>
                frames.EncodeInto(two, new SetPhaseCorrection(phases)));
            Assert.Equal(TixelErrorCode.InvalidArgument, e.Code);
        }

        [Fact]
        public void FramesAreReEncodedInPlace()
        {
            using var geometry = Fixture.SingleDevice();
            using var frames = new Frames();
            Assert.Equal(0, frames.Length);
            frames.EncodeInto(geometry, new ActivatePatternBank(PatternBank.B0, TransitionMode.Immediate));
            Assert.Equal(1, frames.Length);
            frames.EncodeInto(geometry, Command.Each(_ => new ActivatePatternBank(PatternBank.B1, TransitionMode.Immediate)));
            Assert.Equal(1, frames.Length);

            var e = Assert.Throws<TixelException>(() =>
                frames.EncodeInto(geometry, new SetOutputMask(new[] { new bool[1] })));
            Assert.Equal(TixelErrorCode.InvalidArgument, e.Code);
        }

        [Fact]
        public void EncodeFailuresCarryTheRustErrorCode()
        {
            using var empty = new Geometry(Array.Empty<TixelDevice>());
            var encode = Assert.Throws<TixelException>(() => Frames.Encode(empty, new Clear()));
            using var frames = new Frames();
            var encodeInto = Assert.Throws<TixelException>(() => frames.EncodeInto(empty, new Clear()));
            Assert.Equal(encodeInto.Code, encode.Code);
            Assert.Equal(encodeInto.Message, encode.Message);
        }
    }
}
