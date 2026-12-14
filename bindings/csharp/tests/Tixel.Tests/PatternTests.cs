using System;
using System.Linq;
using System.Numerics;
using Xunit;
using static Tixel.Units;

namespace Tixel.Tests
{
    public class PatternTests
    {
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
        public void PatternGeometryAndTransducerVariants()
        {
            using var geometry = Fixture.SingleDevice();
            var wavelength = Pattern.Wavelength(340 * m / s);
            var device = geometry[0];
            var target = device.Center + new Vector3(0f, 0f, 150f);

            using var dst = geometry.PhaseBuffer();
            Pattern.Focus(geometry, target, wavelength, dst);
            var e = Pattern.FocusTransducer(device.Position(0), target, wavelength);
            Assert.Equal(e, dst[0][0]);

            Pattern.Plane(geometry, new Vector3(0f, 0f, 1f), wavelength, dst);
            var pe = Pattern.PlaneTransducer(device.Position(0), new Vector3(0f, 0f, 1f), wavelength);
            Assert.Equal(pe, dst[0][0]);

            Pattern.Bessel(geometry, device.Center, new Vector3(0f, 0f, 1f), 0.3f * rad, wavelength, dst);
            var be = Pattern.BesselTransducer(device.Position(0), device.Center, new Vector3(0f, 0f, 1f), 0.3f * rad, wavelength);
            Assert.Equal(be, dst[0][0]);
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
    }
}
