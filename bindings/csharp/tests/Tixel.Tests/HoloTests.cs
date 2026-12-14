using System;
using System.Linq;
using System.Numerics;
using Tixel.Holo;
using Xunit;
using static Tixel.Holo.HoloUnits;
using static Tixel.Units;

namespace Tixel.Tests
{
    using Holo = Tixel.Holo.Holo;

    public class HoloTests
    {
        [Fact]
        public void HoloNaiveFillsBuffer()
        {
            using var geometry = Fixture.SingleDevice();
            using var phases = geometry.PhaseBuffer();
            using var intensities = geometry.IntensityBuffer();
            var foci = new[]
            {
                new AmplitudeTarget(geometry.Center + new Vector3(0f, 0f, 150f), 150 * dB),
            };
            Holo.Naive(geometry, foci, Pattern.Wavelength(340 * m / s), new NaiveOption { Constraint = IntensityConstraint.Clamp(Intensity.Min, Intensity.Max) }, phases, intensities);
            Assert.Contains(phases[0], p => p != Phase.Zero);
            Assert.Contains(intensities[0], i => i != Intensity.Min);

            using var gsPhases = geometry.PhaseBuffer();
            using var gsIntensities = geometry.IntensityBuffer();
            Holo.Gs(geometry, foci, Pattern.Wavelength(340 * m / s), new GsOption(), gsPhases, gsIntensities);
            Assert.Contains(gsIntensities[0], i => i != Intensity.Min);

            using var gspatPhases = geometry.PhaseBuffer();
            using var gspatIntensities = geometry.IntensityBuffer();
            Holo.Gspat(geometry, foci, Pattern.Wavelength(340 * m / s), new GspatOption(), gspatPhases, gspatIntensities);
            Assert.Contains(gspatIntensities[0], i => i != Intensity.Min);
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
        public void AnUnsetIntensityConstraintIsAnInvalidArgument()
        {
            using var geometry = Fixture.SingleDevice();
            using var phases = geometry.PhaseBuffer();
            using var intensities = geometry.IntensityBuffer();
            var foci = new[] { new AmplitudeTarget(geometry.Center + new Vector3(0, 0, 150), 5 * kPa) };
            var option = new NaiveOption { Constraint = default };
            var error = Assert.Throws<TixelException>(() =>
                Holo.Naive(geometry, foci, Pattern.Wavelength(340 * m / s), option, phases, intensities));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
            Assert.NotEqual(IntensityConstraint.Multiply(0f), default(IntensityConstraint));
        }

        [Fact]
        public void AHoloErrorKeepsItsCode()
        {
            using var geometry = Fixture.SingleDevice();
            using var other = Fixture.Devices(2);
            using var phases = other.PhaseBuffer();
            using var intensities = other.IntensityBuffer();
            var foci = new[] { new AmplitudeTarget(geometry.Center + new Vector3(0, 0, 150), 5 * kPa) };
            var error = Assert.Throws<TixelException>(() =>
                Holo.Gspat(geometry, foci, Pattern.Wavelength(340 * m / s), new GspatOption(), phases, intensities));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
            Assert.Contains("2 device slots", error.Message);
        }

        [Fact]
        public void HoloGreedyFillsThePhases()
        {
            using var geometry = Fixture.SingleDevice();
            var foci = new[]
            {
                new AmplitudeTarget(geometry.Center + new Vector3(0f, 0f, 150f), 150 * dB),
            };

            using var intensities = geometry.IntensityBuffer();
            using var dst = geometry.PhaseBuffer();
            Holo.Greedy(geometry, foci, Pattern.Wavelength(340 * m / s), intensities, AscendingOrder(geometry), new GreedyOption(), dst);
            Assert.Contains(dst[0], p => p.Value != 0);
        }

        [Fact]
        public void HoloGreedyFollowsTheGivenOrder()
        {
            using var geometry = Fixture.SingleDevice();
            var foci = new[]
            {
                new AmplitudeTarget(geometry.Center + new Vector3(0f, 0f, 150f), 150 * dB),
            };
            var order = AscendingOrder(geometry);
            new Random(0).Shuffle(order);

            using var intensities = geometry.IntensityBuffer();
            using var first = geometry.PhaseBuffer();
            Holo.Greedy(geometry, foci, Pattern.Wavelength(340 * m / s), intensities, order, new GreedyOption(), first);
            using var second = geometry.PhaseBuffer();
            Holo.Greedy(geometry, foci, Pattern.Wavelength(340 * m / s), intensities, order, new GreedyOption(), second);
            Assert.Contains(first[0], p => p.Value != 0);
            Assert.Equal(first[0], second[0]);
        }

        [Fact]
        public void HoloGreedyRejectsAFocusOnAnEmittingTransducer()
        {
            using var geometry = Fixture.SingleDevice();
            var foci = new[]
            {
                new AmplitudeTarget(geometry[0].Position(5), 150 * dB),
            };

            using var intensities = geometry.IntensityBuffer();
            using var dst = geometry.PhaseBuffer();
            var error = Assert.Throws<TixelException>(() => Holo.Greedy(geometry, foci, Pattern.Wavelength(340 * m / s), intensities, AscendingOrder(geometry), new GreedyOption(), dst));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
        }

        private static uint[] AscendingOrder(Geometry geometry) => Enumerable.Range(0, geometry.NumTransducers).Select(i => (uint)i).ToArray();
    }
}
