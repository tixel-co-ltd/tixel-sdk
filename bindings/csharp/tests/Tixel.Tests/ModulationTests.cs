using Xunit;
using static Tixel.Units;

namespace Tixel.Tests
{
    public class ModulationTests
    {
        [Fact]
        public void SineProducesSamples()
        {
            using var modulation = Modulation.ModulationBuffer();
            Modulation.Sine(200 * Hz, new SineOption(), SamplingConfig.Freq4k, modulation);
            Assert.True(modulation.Length > 0);
        }

        [Fact]
        public void IntAndFloatFreqBothDriveSine()
        {
            using var intMod = Modulation.ModulationBuffer();
            Modulation.Sine(200 * Hz, new SineOption(), SamplingConfig.Freq4k, intMod);
            Assert.True(intMod.Length > 0);

            using var floatMod = Modulation.ModulationBuffer();
            Modulation.Sine(200.0f * Hz, new SineOption(), SamplingConfig.Freq4k, floatMod);
            Assert.True(floatMod.Length > 0);
        }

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
        public void ConstantFillsTwoSamples()
        {
            using var modulation = Modulation.ModulationBuffer();
            Modulation.Constant(0xFF, modulation);
            Assert.Equal(2, modulation.Length);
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
        public void SamplesPerPeriodIsNullWhenItIsNotAnInteger()
        {
            Assert.Equal(20u, Modulation.SamplesPerPeriod(10, 200 * Hz));
            Assert.Null(Modulation.SamplesPerPeriod(10, 3 * Hz));
            Assert.Equal(8000u, Modulation.SamplesPerPeriod(10, 0.5f * Hz));
            Assert.Null(Modulation.SamplesPerPeriod(10, 0 * Hz));
        }

        [Fact]
        public void AnUnresolvableModulationSamplingConfigCarriesTheRustMessage()
        {
            using var geometry = Fixture.SingleDevice();
            using var data = ModulationBuffer.FromBytes(new byte[] { 0xFF, 0xFF });
            var error = Assert.Throws<TixelException>(() => new Modulation(new SamplingConfig(39999f * Hz), data));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
            Assert.Contains("must divide the ultrasound frequency", error.Message);
        }
    }
}
