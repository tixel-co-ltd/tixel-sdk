using System;
using System.Linq;
using System.Collections.Generic;
using System.Numerics;
using Tixel;
using Xunit;
using static Tixel.Holo.HoloUnits;
using static Tixel.Units;

namespace Tixel.Tests
{
    using Tixel.Holo;
    using Holo = Tixel.Holo.Holo;

    public class NewFeatureTests
    {
        [Fact]
        public void PlaneFillsBuffer()
        {
            using var geometry = Fixture.SingleDevice();
            using var buffer = geometry.PhaseBuffer();
            Pattern.Plane(geometry, new Vector3(0f, 0f, 1f), Pattern.Wavelength(340 * m / s), buffer);
            Assert.Equal(1, buffer.NumDevices);
        }

        [Fact]
        public void BesselFillsBuffer()
        {
            using var geometry = Fixture.SingleDevice();
            using var buffer = geometry.PhaseBuffer();
            Pattern.Bessel(geometry, geometry.Center, new Vector3(0f, 0f, 1f), 0.3f * rad, Pattern.Wavelength(340 * m / s), buffer);
            Assert.Equal(1, buffer.NumDevices);
        }

        [Fact]
        public void LaguerreGaussianMatchesFocusAndWritesIntensity()
        {
            using var geometry = Fixture.SingleDevice();
            var wavelength = Pattern.Wavelength(340 * m / s);
            var device = geometry[0];
            var target = device.Center + new Vector3(0f, 0f, 150f);
            var option = new LaguerreGaussianOption(0, 1, 10f * mm);

            using var buffer = geometry.PhaseBuffer();
            Pattern.Focus(geometry, target, wavelength, buffer);
            var focused = buffer.ToArray()[0];

            Pattern.LaguerreGaussianPhase(geometry, target, Vector3.UnitZ, new LaguerreGaussianOption(0, 0, 10f * mm), wavelength, buffer);
            var fundamental = buffer.ToArray()[0];
            var offset = (fundamental[0].Value - focused[0].Value + 256) % 256;
            for (var i = 0; i < TixelDevice.NumTransducers; i++)
            {
                var d = (fundamental[i].Value - focused[i].Value - offset + 512) % 256;
                Assert.True(Math.Min(d, 256 - d) <= 2);
            }

            using var phases = geometry.PhaseBuffer();
            using var intensities = geometry.IntensityBuffer();
            Pattern.LaguerreGaussianPhase(geometry, target, Vector3.UnitZ, option, wavelength, phases);
            Pattern.LaguerreGaussianIntensity(geometry, target, Vector3.UnitZ, option, wavelength, intensities);
            Assert.Equal(phases[0][5], Pattern.LaguerreGaussianPhaseTransducer(device.Position(5), target, Vector3.UnitZ, option, wavelength));
            Assert.Equal(255, intensities[0].Max(i => i.Value));
            Assert.Contains(intensities[0], i => i != Intensity.Max);
        }

        [Fact]
        public void HermiteGaussianFillsBuffersAndRejectsInvalidWaist()
        {
            using var geometry = Fixture.SingleDevice();
            var wavelength = Pattern.Wavelength(340 * m / s);
            var device = geometry[0];
            var target = device.Center + new Vector3(0f, 0f, 150f);
            var option = new HermiteGaussianOption(1, 0, 10f * mm);

            using var phases = geometry.PhaseBuffer();
            using var intensities = geometry.IntensityBuffer();
            Pattern.HermiteGaussianPhase(geometry, target, Vector3.UnitZ, Vector3.UnitX, option, wavelength, phases);
            Pattern.HermiteGaussianIntensity(geometry, target, Vector3.UnitZ, Vector3.UnitX, option, wavelength, intensities);
            var hg = phases.ToArray()[0];
            Assert.Equal(255, intensities[0].Max(i => i.Value));
            using var focusedBuffer = geometry.PhaseBuffer();
            Pattern.Focus(geometry, target, wavelength, focusedBuffer);
            var focusedHg = focusedBuffer.ToArray()[0];
            var baseOffset = (hg[0].Value - focusedHg[0].Value + 256) % 256;
            var flipped = 0;
            for (var i = 0; i < TixelDevice.NumTransducers; i++)
            {
                var d = (hg[i].Value - focusedHg[i].Value - baseOffset + 512) % 256;
                var toSame = Math.Min(d, 256 - d);
                var toFlip = Math.Abs(d - 128);
                Assert.True(toSame <= 2 || toFlip <= 2);
                if (toFlip <= 2) flipped++;
            }
            Assert.True(flipped > 0);
            Assert.Equal(hg[7].Value, Pattern.HermiteGaussianPhaseTransducer(device.Position(7), target, Vector3.UnitZ, Vector3.UnitX, option, wavelength).Value);

            Assert.Throws<TixelException>(() => Pattern.HermiteGaussianPhase(geometry, target, Vector3.UnitZ, Vector3.UnitX, new HermiteGaussianOption(), wavelength, phases));
            Assert.Throws<TixelException>(() => Pattern.LaguerreGaussianIntensity(geometry, target, Vector3.UnitZ, new LaguerreGaussianOption(0, 1, -1f * mm), wavelength, intensities));
        }

        [Fact]
        public void ZeroDirectionsAndExcessiveOrdersAreRejected()
        {
            using var geometry = Fixture.SingleDevice();
            var wavelength = Pattern.Wavelength(340 * m / s);
            var target = geometry.Center + new Vector3(0f, 0f, 150f);
            using var phases = geometry.PhaseBuffer();

            Assert.Throws<TixelException>(() => Pattern.Plane(geometry, Vector3.Zero, wavelength, phases));
            Assert.Throws<TixelException>(() => Pattern.BesselTransducer(target, target, Vector3.Zero, 0.3f * rad, wavelength));
            Assert.Throws<TixelException>(() => Pattern.LaguerreGaussianPhase(geometry, target, Vector3.UnitZ, new LaguerreGaussianOption(17, 0, 10f * mm), wavelength, phases));
            Assert.Throws<TixelException>(() => Pattern.HermiteGaussianPhaseTransducer(target, target, Vector3.UnitZ, Vector3.UnitX, new HermiteGaussianOption(0, uint.MaxValue, 10f * mm), wavelength));
            Pattern.LaguerreGaussianPhase(geometry, target, Vector3.UnitZ, new LaguerreGaussianOption(16, 0, 10f * mm), wavelength, phases);
        }

        [Fact]
        public void BuffersStartAtZeroPhaseAndFullIntensity()
        {
            using var geometry = Fixture.SingleDevice();
            using var phases = geometry.PhaseBuffer();
            using var intensities = geometry.IntensityBuffer();
            Assert.All(phases[0], p => Assert.Equal(Phase.Zero, p));
            Assert.All(intensities[0], i => Assert.Equal(Intensity.Max, i));
        }

        [Fact]
        public void BuffersFromArray()
        {
            var n = TixelDevice.NumTransducers;
            var phases = new[] { Enumerable.Range(0, n).Select(i => new Phase((byte)i)).ToArray() };
            var intensities = new[] { Enumerable.Range(0, n).Select(i => new Intensity((byte)(255 - i))).ToArray() };
            using var phaseBuffer = PhaseBuffer.FromArray(phases);
            using var intensityBuffer = IntensityBuffer.FromArray(intensities);
            Assert.Equal(1, phaseBuffer.NumDevices);
            Assert.Equal(1, intensityBuffer.NumDevices);
            Assert.Equal(new Phase(5), phaseBuffer[0][5]);
            Assert.Equal(new Intensity(250), intensityBuffer[0][5]);
            Assert.Equal(intensities, intensityBuffer.ToArray());
            Assert.Throws<TixelException>(() => PhaseBuffer.FromArray(new[] { new Phase[10] }));
        }

        [Fact]
        public void BufferIndexerAndIterator()
        {
            using var geometry = Fixture.SingleDevice();
            using var phases = geometry.PhaseBuffer();
            using var intensities = geometry.IntensityBuffer();
            Assert.Equal(1, phases.NumDevices);

            var slot = phases[0];
            Assert.Equal(TixelDevice.NumTransducers, slot.NumTransducers);
            slot[0] = Phase.Pi;
            Assert.Equal(Phase.Pi, slot[0]);

            var intensitySlot = intensities[0];
            intensitySlot[0] = Intensity.Min;
            Assert.Equal(Intensity.Min, intensitySlot[0]);

            var total = 0;
            foreach (var device in phases)
            {
                foreach (var phase in device)
                {
                    total++;
                    _ = phase;
                }
            }
            Assert.Equal(TixelDevice.NumTransducers, total);

            Assert.Throws<System.ArgumentOutOfRangeException>(() => phases[1]);
            Assert.Throws<System.ArgumentOutOfRangeException>(() => slot[TixelDevice.NumTransducers]);
            Assert.Throws<System.ArgumentOutOfRangeException>(() => { slot[TixelDevice.NumTransducers] = Phase.Zero; });
            Assert.Throws<System.ArgumentOutOfRangeException>(() => { intensitySlot[TixelDevice.NumTransducers] = Intensity.Min; });
        }

        [Fact]
        public void ModulationBufferIndexerAndIterator()
        {
            using var buffer = new ModulationBuffer(10);
            Assert.Equal(10, buffer.Length);
            Assert.All(buffer, b => Assert.Equal(0, b));

            buffer[0] = 0xFF;
            Assert.Equal(0xFF, buffer[0]);

            var total = 0;
            foreach (var sample in buffer)
            {
                total += sample;
            }
            Assert.Equal(0xFF, total);

            Assert.Throws<System.ArgumentOutOfRangeException>(() => buffer[10]);
            Assert.Throws<System.ArgumentOutOfRangeException>(() => { buffer[10] = 0x01; });
        }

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

        private static readonly ICommand Single = new ActivatePatternBank(PatternBank.B0, TransitionMode.Immediate);

        private static uint[] AscendingOrder(Geometry geometry) => Enumerable.Range(0, geometry.NumTransducers).Select(i => (uint)i).ToArray();

        [Fact]
        public void SquareProducesSamples()
        {
            using var modulation = Modulation.ModulationBuffer();
            Modulation.Square(200 * Hz, new SquareOption(), SamplingConfig.Freq4k, modulation);
            Assert.True(modulation.Length > 0);
        }

        [Fact]
        public void FourierProducesSamples()
        {
            using var modulation = Modulation.ModulationBuffer();
            Modulation.Fourier(new[]
            {
                new SineComponent(100 * Hz, new SineOption()),
                new SineComponent(200 * Hz, new SineOption()),
            }, new FourierOption(), SamplingConfig.Freq4k, modulation);
            Assert.True(modulation.Length > 0);
        }

        [Fact]
        public void RadiationPressureKeepsLength()
        {
            using var modulation = Modulation.ModulationBuffer();
            Modulation.Sine(200 * Hz, new SineOption(), SamplingConfig.Freq4k, modulation);
            var before = modulation.Length;

            Modulation.RadiationPressure(modulation);
            Assert.Equal(before, modulation.Length);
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
        public void EachAssignsPerDevice()
        {
            using var geometry = new Geometry(new[]
            {
                new TixelDevice(Vector3.Zero),
                new TixelDevice(new Vector3(TixelDevice.DeviceWidth, 0f, 0f)),
            });
            using var frames = Frames.Encode(geometry,
                Command.Each(device => device.Idx == 0 ? Single : (ICommand?)null));
            Assert.Equal(1, frames.Length);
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
        public void DeviceAccessors()
        {
            using var geometry = Fixture.SingleDevice();
            Assert.True(geometry.NumTransducers > 0);
            var device = geometry[0];
            Assert.Equal(0, device.Idx);
            Assert.True(device.NumTransducers > 0);
            Assert.Equal(geometry.NumTransducers, device.NumTransducers);
            var rotation = device.Rotation;
            Assert.Equal(Quaternion.Identity, rotation);
            Assert.Equal(1f, device.XDirection.Length(), 3);
            Assert.Equal(1f, device.YDirection.Length(), 3);
            Assert.Equal(1f, device.AxialDirection.Length(), 3);
        }
    }
}
