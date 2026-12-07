using System;
using System.Collections.Generic;
using System.Linq;
using System.Numerics;
using System.Threading.Tasks;
using Tixel.Holo;
using Xunit;
using static Tixel.Holo.HoloUnits;
using static Tixel.Units;

namespace Tixel.Tests
{
    public class RustParityTests
    {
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
        public void AnInvalidSamplingPeriodCarriesTheRustMessage()
        {
            var e = Assert.Throws<TixelException>(() => new SamplingConfig(TimeSpan.FromTicks(2501)));
            Assert.Contains("must be a multiple of the ultrasound period", e.Message);
            Assert.Equal(TixelErrorCode.InvalidArgument, e.Code);
        }

        [Fact]
        public void TheSilencerDefaultsAreReadFromTheNativeLibrary()
        {
            var completion = new FixedCompletionTime();
            Assert.Equal(TimeSpan.FromTicks(Params.UltrasoundPeriod.Ticks * 10), completion.Intensity);
            Assert.Equal(TimeSpan.FromTicks(Params.UltrasoundPeriod.Ticks * 40), completion.Phase);
            Assert.True(completion.StrictMode);
            Assert.Equal(completion.Intensity, default(FixedCompletionTime).Intensity);
            Assert.True(default(FixedCompletionTime).StrictMode);
            Assert.False(new FixedCompletionTime { StrictMode = false }.StrictMode);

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
        public void TheDefaultSamplingConfigIsUnset()
        {
            using var geometry = Fixture.SingleDevice();
            var unset = default(SamplingConfig);
            Assert.Equal(TixelErrorCode.InvalidArgument, Assert.Throws<TixelException>(() => unset.Divide()).Code);
            Assert.Equal(TixelErrorCode.InvalidArgument, Assert.Throws<TixelException>(() => unset.Freq()).Code);
            Assert.Equal(TixelErrorCode.InvalidArgument, Assert.Throws<TixelException>(() => unset.Period()).Code);
            Assert.Equal(TixelErrorCode.InvalidArgument, Assert.Throws<TixelException>(() => new SamplingConfig().Divide()).Code);
            Assert.NotEqual(SamplingConfig.Freq4k, unset);
            Assert.Equal(unset, default(SamplingConfig));
            var e = Assert.Throws<TixelException>(() =>
                Frames.Encode(geometry, new ConfigModulation(ModulationBank.B0, unset, 2, LoopBehavior.Infinite)));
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

        [Fact]
        public void TracingIsInitializedOncePerProcess()
        {
            Assert.Equal("info", new TracingOption().DefaultFilter);
            Assert.Equal(LogWriter.Stdout, default(TracingOption).Writer);
            Assert.Equal(LogWriter.Stderr, new TracingOption { Writer = LogWriter.Stderr }.Writer);

            var option = new TracingOption { DefaultFilter = "off", Writer = LogWriter.Stderr };
            using var guard = Tracing.Init(option);
            var e = Assert.Throws<TixelException>(() => Tracing.Init(option));
            Assert.Contains("tracing subscriber", e.Message);
            Assert.Throws<TixelException>(() => Tracing.Init(new TracingOption { DefaultFilter = "a\0b" }));
        }

        [Fact]
        public void ParamsAreReadFromTheNativeLibrary()
        {
            Assert.Equal(TimeSpan.FromTicks(250), Params.UltrasoundPeriod);
            Assert.Equal(40000u, Params.UltrasoundFreqHz);
            Assert.Equal(TixelDevice.GridX * TixelDevice.GridY, TixelDevice.NumTransducers);
            Assert.Equal(Params.PweTableSize, SetPulseWidthTable.TableSize);
            Assert.True(Params.ModBufferSamples > 0);
            Assert.True(Params.NumFociMax > 0);
        }

        [Fact]
        public void ASamplingConfigErrorCarriesTheRustMessage()
        {
            var e = Assert.Throws<TixelException>(() => new SamplingConfig(4001f * Hz));
            Assert.Contains("must divide the ultrasound frequency", e.Message);
            Assert.Equal(TixelErrorCode.InvalidArgument, e.Code);
            Assert.Throws<TixelException>(() => new SamplingConfig(TimeSpan.FromTicks(-1)));
        }

        [Fact]
        public void SamplingConfigsAreEqualWhenTheirDividersAre()
        {
            var byFreq = new SamplingConfig(4000 * Hz);
            var byDivide = new SamplingConfig(10);
            var byPeriod = new SamplingConfig(TimeSpan.FromTicks(2500));
            Assert.Equal(byFreq, byDivide);
            Assert.True(byDivide == byPeriod);
            Assert.Equal(byFreq.GetHashCode(), byPeriod.GetHashCode());
            Assert.True(byFreq != new SamplingConfig(20));
            Assert.Equal(SamplingConfig.Freq4k, byFreq);

            Assert.Equal(SamplingConfig.Freq40k, new SamplingConfig(1));

            Assert.Equal(4000f, byDivide.Freq().Hz);
            Assert.Equal(TimeSpan.FromTicks(2500), byFreq.Period());
        }

        [Theory]
        [InlineData(0.5f, 0)]
        [InlineData(1.5f, 2)]
        [InlineData(2.5f, 2)]
        [InlineData(-0.5f, 0)]
        [InlineData(255.5f, 0)]
        [InlineData(128f, 128)]
        public void AnAngleRoundsToAPhaseLikeRust(float lsb, int expected)
        {
            var angle = Angle.FromRad(lsb * (2f * MathF.PI / 256f));
            Assert.Equal((byte)expected, ((Phase)angle).Value);
        }

        [Fact]
        public void PhaseRadIsComputedWithoutTheNativeLibrary()
        {
            Assert.Equal(0f, Phase.Zero.Rad());
            Assert.Equal(MathF.PI, Phase.Pi.Rad(), 6);
            Assert.Equal(255f / 256f * 2f * MathF.PI, new Phase(255).Rad(), 6);
        }

        [Fact]
        public void AnIntegerFrequencyIsTheSameAsAFloatFrequency()
        {
            Assert.Equal(200f * Hz, 200 * Hz);
            Assert.Equal(200f, Freq.FromHz(200f).Hz);
            Assert.Equal(-1000f, (-1 * kHz).Hz);
        }

        [Fact]
        public void TheInterfaceIsReadable()
        {
            Assert.True(Interface.Auto.IsAuto);
            Assert.Null(Interface.Auto.NameValue);
            Assert.Equal("eth0", Interface.Name("eth0").NameValue);
            Assert.False(Interface.Name("eth0").IsAuto);
            Assert.Null(Interface.Auto.LoopbackPort);
            Assert.Null(Interface.Loopback(8080).NameValue);
            Assert.Equal((ushort)8080, Interface.Loopback(8080).LoopbackPort);
        }

        [Fact]
        public void ANonUnitRotationIsRejected()
        {
            foreach (var rotation in new[]
            {
                new Quaternion(0f, 0f, 0f, 0f),
                new Quaternion(0f, 0f, 0f, 2f),
                new Quaternion(0f, 0f, 0f, 1.002f),
            })
            {
                var e = Assert.Throws<TixelException>(() => new Geometry(new[] { new TixelDevice(Vector3.Zero, rotation) }));
                Assert.Contains("unit quaternion", e.Message);
                Assert.Equal(TixelErrorCode.InvalidArgument, e.Code);
            }
            using var geometry = new Geometry(new[] { new TixelDevice(Vector3.Zero, new Quaternion(0f, 0f, 0f, 1.0005f)) });
            Assert.Equal(1, geometry.NumDevices);
        }

        [Fact]
        public void ADeviceConvertsAPointToItsLocalFrame()
        {
            using var geometry = new Geometry(new[] { new TixelDevice(new Vector3(10f, 20f, 30f)) });
            var local = geometry[0].ToLocal(new Vector3(11f, 22f, 33f));
            Assert.Equal(1f, local.X, 4);
            Assert.Equal(2f, local.Y, 4);
            Assert.Equal(3f, local.Z, 4);
        }

        [Fact]
        public void PositionsMatchTheSingleTransducerGetter()
        {
            using var geometry = new Geometry(new[] { new TixelDevice(new Vector3(10f, 20f, 30f)) });
            var device = geometry[0];
            var positions = device.Positions;
            Assert.Equal(device.NumTransducers, positions.Length);
            for (var tr = 0; tr < positions.Length; tr++)
            {
                Assert.Equal(device.Position(tr), positions[tr]);
            }
        }

        [Fact]
        public void PointAndOffsetTakeLengths()
        {
            Assert.Equal(new Vector3(1f, 2000f, 3f), Point(1 * mm, 2 * m, 3 * mm));
            Assert.Equal(new Vector3(-30f, 0f, 150f), Offset(-30 * mm, 0 * mm, 150 * mm));
        }

        [Fact]
        public void ATransducerMaskReportsItsShape()
        {
            using var geometry = Fixture.Devices(2);
            Assert.True(TransducerMask.AllEnabled.IsEnabled(1, 3));
            Assert.Equal(geometry.NumTransducers, TransducerMask.AllEnabled.NumEnabled(geometry));
            TransducerMask.AllEnabled.Validate(geometry);

            var flags = new[] { new bool[TixelDevice.NumTransducers], new bool[TixelDevice.NumTransducers] };
            flags[1][3] = true;
            var mask = TransducerMask.Masked(flags);
            mask.Validate(geometry);
            Assert.True(mask.IsEnabled(1, 3));
            Assert.False(mask.IsEnabled(0, 3));
            Assert.Equal(1, mask.NumEnabled(geometry));

            var e = Assert.Throws<TixelException>(() => TransducerMask.Masked(new[] { new bool[TixelDevice.NumTransducers] }).Validate(geometry));
            Assert.Contains("the mask has 1 device slots but the geometry has 2 devices", e.Message);
            e = Assert.Throws<TixelException>(() => TransducerMask.Masked(new[] { new bool[TixelDevice.NumTransducers], new bool[3] }).Validate(geometry));
            Assert.Contains("the mask slot for device 1 has 3 transducers", e.Message);
        }

        [Fact]
        public void BuffersCopyOutAsArrays()
        {
            using var geometry = Fixture.Devices(2);
            using var phases = geometry.PhaseBuffer();
            var devicePhases = phases[1];
            devicePhases[2] = new Phase(0x40);
            var phaseArray = phases.ToArray();
            Assert.Equal(2, phaseArray.Length);
            Assert.Equal(TixelDevice.NumTransducers, phaseArray[1].Length);
            Assert.Equal((byte)0x40, phaseArray[1][2].Value);
            Assert.Equal(1, phaseArray.Sum(device => device.Count(p => p.Value != 0)));

            using var emissions = geometry.EmissionBuffer();
            var deviceEmissions = emissions[0];
            deviceEmissions[1] = Emission.Null.WithIntensity(new Intensity(0x80));
            Assert.Equal((byte)0x80, emissions.ToArray()[0][1].Intensity.Value);

            using var modulation = ModulationBuffer.FromBytes(new byte[] { 1, 2, 3 });
            Assert.Equal(new byte[] { 1, 2, 3 }, modulation.ToArray());
        }

        [Fact]
        public void SamplesPerPeriodIsNullWhenItIsNotAnInteger()
        {
            Assert.Equal(20u, Modulation.SamplesPerPeriod(10, 200 * Hz));
            Assert.Null(Modulation.SamplesPerPeriod(10, 3 * Hz));
            Assert.Equal(8000u, Modulation.SamplesPerPeriod(10, 0.5f * Hz));
            Assert.Null(Modulation.SamplesPerPeriod(10, 0 * Hz));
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
                frames.EncodeInto(geometry, new SetOutputMask(new[] { new byte[1] })));
            Assert.Equal(TixelErrorCode.InvalidArgument, e.Code);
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
    }
}
