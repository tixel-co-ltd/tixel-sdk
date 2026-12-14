using System;
using System.Linq;
using Xunit;

namespace Tixel.Tests
{
    public class BufferTests
    {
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
        public void ANewIntensityBufferIsFullScale()
        {
            using var geometry = Fixture.SingleDevice();
            using var intensities = geometry.IntensityBuffer();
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

            using var intensities = geometry.IntensityBuffer();
            var deviceIntensities = intensities[0];
            deviceIntensities[1] = new Intensity(0x80);
            Assert.Equal((byte)0x80, intensities.ToArray()[0][1].Value);

            using var modulation = ModulationBuffer.FromBytes(new byte[] { 1, 2, 3 });
            Assert.Equal(new byte[] { 1, 2, 3 }, modulation.ToArray());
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
    }
}
