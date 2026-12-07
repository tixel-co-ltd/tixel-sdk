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
            using var intensities = geometry.IntensityBuffer();
            var n = TixelDevice.NumTransducers;
            var flat = Enumerable.Range(0, 3 * 2 * n).Select(i => (byte)(i % 251)).ToArray();

            phases.CopyFrom(flat.AsSpan(2 * n, 2 * n));
            intensities.CopyFrom(flat.AsSpan(0, 2 * n));

            Assert.Equal(new Phase(flat[2 * n + n + 3]), phases[1][3]);
            Assert.Equal(new Intensity(flat[n + 5]), intensities[1][5]);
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
            using var phases = geometry.PhaseBuffer();
            var wavelength = Pattern.Wavelength(340 * m / s);
            Pattern.Focus(geometry, geometry.Center + new Vector3(0f, 0f, 150f), wavelength, phases);
            Assert.Equal(1, phases.NumDevices);
            Assert.Contains(phases[0], p => p != phases[0][0]);
        }

        [Fact]
        public void ANewIntensityBufferIsFullScale()
        {
            using var geometry = Fixture.SingleDevice();
            using var intensities = geometry.IntensityBuffer();
            Assert.All(intensities[0], i => Assert.Equal(Intensity.Max, i));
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
            using var phases = geometry.PhaseBuffer();
            using var intensities = geometry.IntensityBuffer();
            var foci = new[] { new Tixel.Holo.AmplitudeTarget(geometry.Center + new Vector3(0f, 0f, 150f), 5e3f * Tixel.Holo.HoloUnits.Pa) };

            Tixel.Holo.Holo.Naive(geometry, foci, Pattern.Wavelength(340 * m / s), new Tixel.Holo.NaiveOption { Constraint = Tixel.Holo.IntensityConstraint.Multiply(1f), Mask = mask }, phases, intensities);

            for (var dev = 0; dev < 2; dev++)
            {
                var transducers = intensities[dev];
                for (var tr = 0; tr < transducers.NumTransducers; tr++)
                {
                    if (dev == 1 && tr % 3 == 1)
                    {
                        Assert.NotEqual(Intensity.Min, transducers[tr]);
                    }
                    else
                    {
                        Assert.Equal(Intensity.Min, transducers[tr]);
                    }
                }
            }
            Assert.Equal(Intensity.Max, intensities[1].Max());

            using var single = Fixture.SingleDevice();
            using var singlePhases = single.PhaseBuffer();
            using var singleIntensities = single.IntensityBuffer();
            Assert.Throws<TixelException>(() => Tixel.Holo.Holo.Naive(single, foci, Pattern.Wavelength(340 * m / s), new Tixel.Holo.NaiveOption { Mask = mask }, singlePhases, singleIntensities));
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
    }
}
