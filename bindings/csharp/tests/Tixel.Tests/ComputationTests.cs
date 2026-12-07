using System;
using System.Linq;
using System.Numerics;
using Tixel;
using Xunit;
using static Tixel.Units;

namespace Tixel.Tests
{
    public class ComputationTests
    {
        [Fact]
        public void GeometryReportsDeviceCount()
        {
            using var geometry = new Geometry(new[]
            {
                new TixelDevice(Vector3.Zero),
                new TixelDevice(new Vector3(192f, 0f, 0f)),
            });
            Assert.Equal(2, geometry.NumDevices);
        }

        [Fact]
        public void BuffersAreFilledFromAFlatSpanOrLeftUntouched()
        {
            using var geometry = Fixture.Devices(2);
            using var phases = geometry.PhaseBuffer();
            using var emissions = geometry.EmissionBuffer();
            var n = TixelDevice.NumTransducers;
            var flat = Enumerable.Range(0, 3 * 2 * n).Select(i => (byte)(i % 251)).ToArray();
            var flatEmissions = flat.Select(b => new Emission(new Phase(b), new Intensity((byte)(255 - b)))).ToArray();

            phases.CopyFrom(flat.AsSpan(2 * n, 2 * n));
            emissions.CopyFrom(flatEmissions.AsSpan(0, 2 * n));

            Assert.Equal(new Phase(flat[2 * n + n + 3]), phases[1][3]);
            Assert.Equal(flatEmissions[n + 5], emissions[1][5]);
            var before = phases.ToArray();
            var error = Assert.Throws<TixelException>(() => phases.CopyFrom(flat.AsSpan(0, 2 * n - 1)));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
            Assert.Equal(before, phases.ToArray());
        }

        [Fact]
        public void WavelengthMatchesSoundSpeed()
        {
            var wavelength = Pattern.Wavelength(340 * m / s);
            Assert.InRange(wavelength.Mm, 8.4f, 8.6f);
        }

        [Fact]
        public void FocusFillsBufferForEveryDevice()
        {
            using var geometry = Fixture.SingleDevice();
            using var emissions = geometry.EmissionBuffer();
            var wavelength = Pattern.Wavelength(340 * m / s);
            Pattern.Focus(geometry, geometry.Center + new Vector3(0f, 0f, 150f), wavelength, emissions, new EmissionOption(new Intensity(0x80), Phase.Zero));
            Assert.Equal(1, emissions.NumDevices);
            foreach (var e in emissions[0])
            {
                Assert.Equal(new Intensity(0x80), e.Intensity);
            }
            Assert.Contains(emissions[0], e => e.Phase != emissions[0][0].Phase);

            Pattern.Focus(geometry, geometry.Center + new Vector3(0f, 0f, 150f), wavelength, emissions);
            Assert.All(emissions[0], e => Assert.Equal(EmissionOption.Default.Intensity, e.Intensity));
        }

        [Fact]
        public void MaskedRestrictsHoloToTheEnabledTransducers()
        {
            using var geometry = new Geometry(new[] { new TixelDevice(Vector3.Zero), new TixelDevice(new Vector3(TixelDevice.DeviceWidth * 2f, 0f, 0f)) });
            var flags = new bool[geometry.NumDevices][];
            for (var dev = 0; dev < flags.Length; dev++)
            {
                flags[dev] = new bool[geometry[dev].NumTransducers];
                for (var tr = 0; tr < flags[dev].Length; tr++)
                {
                    flags[dev][tr] = dev == 1 && tr % 3 == 1;
                }
            }
            var mask = TransducerMask.Masked(flags);
            using var emissions = geometry.EmissionBuffer();
            var foci = new[] { new Tixel.Holo.AmplitudeTarget(geometry.Center + new Vector3(0f, 0f, 150f), 5e3f * Tixel.Holo.HoloUnits.Pa) };

            Tixel.Holo.Holo.Naive(geometry, foci, Pattern.Wavelength(340 * m / s), new Tixel.Holo.NaiveOption { Constraint = Tixel.Holo.IntensityConstraint.Multiply(1f), Mask = mask }, emissions);

            for (var dev = 0; dev < 2; dev++)
            {
                var transducers = emissions[dev];
                for (var tr = 0; tr < transducers.NumTransducers; tr++)
                {
                    if (dev == 1 && tr % 3 == 1)
                    {
                        Assert.NotEqual(Intensity.Min, transducers[tr].Intensity);
                    }
                    else
                    {
                        Assert.Equal(Intensity.Min, transducers[tr].Intensity);
                    }
                }
            }
            Assert.Equal(Intensity.Max, emissions[1].Max(e => e.Intensity));

            using var single = Fixture.SingleDevice();
            using var singleEmissions = single.EmissionBuffer();
            Assert.Throws<TixelException>(() => Tixel.Holo.Holo.Naive(single, foci, Pattern.Wavelength(340 * m / s), new Tixel.Holo.NaiveOption { Mask = mask }, singleEmissions));
        }

        [Fact]
        public void SineProducesSamples()
        {
            using var modulation = Modulation.ModulationBuffer();
            Modulation.Sine(200 * Hz, new SineOption(), SamplingConfig.Freq4k, modulation);
            Assert.True(modulation.Length > 0);
        }

        [Fact]
        public void ConstantFillsTwoSamples()
        {
            using var modulation = Modulation.ModulationBuffer();
            Modulation.Constant(0xFF, modulation);
            Assert.Equal(2, modulation.Length);
        }

        [Fact]
        public void SamplingConfigResolvesDivider()
        {
            Assert.True(SamplingConfig.Freq4k.Divide() > 0);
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
            using var emissions = geometry.EmissionBuffer();

            using var frames = Frames.Encode(geometry, new ICommand[]
            {
                new WritePatternComponent(EmissionComponent.Phase, PatternBank.B0, 0, emissions),
                new WritePatternPacked(PatternBank.B1, 0, emissions),
                new WritePatternFused(PatternBank.B0, TransitionMode.Immediate, emissions),
                new ConfigPattern(PatternBank.B0, SamplingConfig.Freq4k, 2, LoopBehavior.Infinite),
                new ActivatePatternBank(PatternBank.B0, TransitionMode.SyncIdx),
            });

            Assert.True(frames.Length >= 5);
        }

        [Fact]
        public void APatternIsEncodedInEitherEncoding()
        {
            using var geometry = Fixture.SingleDevice();
            using var emissions = geometry.EmissionBuffer();

            using var full = Frames.Encode(geometry, new Pattern(emissions));
            using var packed = Frames.Encode(geometry, new Pattern(PatternBank.B1, emissions, TransitionMode.Immediate, PatternEncoding.Packed62));

            Assert.False(full.IsEmpty);
            Assert.False(packed.IsEmpty);
        }
    }
}
