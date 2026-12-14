using System;
using System.Numerics;
using Tixel.Holo;
using Xunit;
using static Tixel.Holo.HoloUnits;
using static Tixel.Units;

namespace Tixel.Tests
{
    public class ValueTypeTests
    {
        [Fact]
        public void FreqFromInt()
        {
            Assert.Equal(200f, (200 * Hz).Hz);
            Assert.Equal(2000f, (2 * kHz).Hz);
        }

        [Fact]
        public void FreqFromFloat()
        {
            Assert.Equal(200.5f, (200.5f * Hz).Hz);
        }

        [Fact]
        public void AnIntegerFrequencyIsTheSameAsAFloatFrequency()
        {
            Assert.Equal(200f * Hz, 200 * Hz);
            Assert.Equal(200f, Freq.FromHz(200f).Hz);
            Assert.Equal(-1000f, (-1 * kHz).Hz);
        }

        [Fact]
        public void VelocityNoParentheses()
        {
            Assert.Equal(340000f, (340 * m / s).MmS);
        }

        [Fact]
        public void LengthConversions()
        {
            Assert.Equal(5f, (5 * mm).Mm);
            Assert.Equal(5000f, (5 * m).Mm);
        }

        [Fact]
        public void AngleConversions()
        {
            Assert.Equal((float)(Math.PI / 2.0), (90 * deg).Rad, 4);
            Assert.Equal(1f, (1 * rad).Rad);
        }

        [Fact]
        public void UnitAccessors()
        {
            Assert.Equal(1f, (1000 * mm).M);
            Assert.Equal(90f, Angle.FromDeg(90f).Deg, 3);
            Assert.Equal((MathF.PI * rad).Rad, Angle.FromRad(MathF.PI).Rad);
            Assert.Equal(0f, Angle.Zero.Rad);
            Assert.Equal(340f, Velocity.FromMS(340f).MS);
            Assert.Equal(340000f, Velocity.FromMmS(340000f).MmS);
            Assert.Equal(5f, Length.FromMm(5f).Mm);
            Assert.Equal(300f, ((200 * Hz) + (100 * Hz)).Hz);
            Assert.Equal(100f, ((200 * Hz) - (100 * Hz)).Hz);
            Assert.Equal(400f, ((200 * Hz) * 2u).Hz);
            Assert.Equal(100f, ((200 * Hz) / 2u).Hz);
        }

        [Fact]
        public void PointAndOffsetTakeLengths()
        {
            Assert.Equal(new Vector3(1f, 2000f, 3f), Point(1 * mm, 2 * m, 3 * mm));
            Assert.Equal(new Vector3(-30f, 0f, 150f), Offset(-30 * mm, 0 * mm, 150 * mm));
        }

        [Fact]
        public void AmplitudeSplRoundTrips()
        {
            var amp = Amplitude.FromSpl(121.5f);
            Assert.Equal(121.5f, amp.Spl, 2);
        }

        [Fact]
        public void PhaseAndIntensityOperators()
        {
            Assert.Equal(Phase.Zero.Value, (Phase.Pi + Phase.Pi).Value);
            Assert.Equal(Phase.Pi.Value, ((Phase)(MathF.PI * rad)).Value);
            Assert.True(Intensity.Min < Intensity.Max);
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
        public void TheDefaultValueOfAValueTypeIsTheRustDefault()
        {
            Assert.Equal(LoopBehavior.Infinite, default(LoopBehavior));
            Assert.Equal((ushort)0, default(LoopBehavior).Wire);
            Assert.Equal((ushort)1, LoopBehavior.Once.Wire);
            Assert.Equal((ushort)10, LoopBehavior.Finite(10).Wire);
            Assert.Equal(TransitionMode.Immediate, default(TransitionMode));
            Assert.Equal(Intensity.Min, default(Intensity));
            Assert.Equal(0, default(Intensity).Value);
            Assert.Equal(0x12, new Intensity(0x12).Value);
            Assert.Equal(PatternEncoding.Full, default(PatternEncoding));
        }

        [Fact]
        public void AZeroLoopCountIsAnInvalidArgument()
        {
            var error = Assert.Throws<TixelException>(() => LoopBehavior.Finite(0));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
        }

        [Fact]
        public void InterfaceFactories()
        {
            _ = Interface.Auto;
            _ = Interface.Name("eth0");
            Assert.Equal((ushort)40000, Interface.Loopback(40000).LoopbackPort);
            Assert.Equal(Params.Port, Interface.Loopback().LoopbackPort);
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
        public void ValueTypesCompareLikeRust()
        {
            Assert.True(Phase.Zero == new Phase(0));
            Assert.True(Phase.Pi != Phase.Zero);
            Assert.True(Intensity.Min < Intensity.Max);
            Assert.True(new Intensity(3) >= new Intensity(3));
            Assert.Equal(0, new Intensity(3).CompareTo(new Intensity(3)));

            Assert.True(1 * mm < 1 * m);
            Assert.True(1000 * mm == 1 * m);
            Assert.Equal(30f, (10 * mm + 20 * mm).Mm);
            Assert.Equal(-10f, (10 * mm - 20 * mm).Mm);
            Assert.Equal(-10f, (-(10 * mm)).Mm);
            Assert.Equal(20f, (2 * (10 * mm)).Mm);
            Assert.Equal(20f, ((10 * mm) * 2).Mm);
            Assert.Equal(5f, ((10 * mm) / 2).Mm);

            Assert.Equal(3f, (1 * rad + 2 * rad).Rad);
            Assert.Equal(-1f, (1 * rad - 2 * rad).Rad);
            Assert.Equal(-1f, (-(1 * rad)).Rad);
            Assert.Equal(2f, (2 * (1 * rad)).Rad);
            Assert.Equal(0.5f, ((1 * rad) / 2).Rad);
            Assert.True(1 * rad == Angle.FromRad(1f));
            Assert.Equal(57.29577951308232f, Angle.FromRad(1f).Deg);

            Assert.True(340 * m / s == Velocity.FromMS(340f));
            Assert.True(340 * m / s > 300 * m / s);

            Assert.True(200 * Hz == 200 * Hz);
            Assert.True(200 * Hz == 200f * Hz);
            Assert.True(200f * Hz == 200f * Hz);
            Assert.True(100 * Hz < 200 * Hz);
            Assert.True(100f * Hz < 200 * Hz);
            Assert.Equal(200 * Hz, 200 * Hz);

            Assert.True(2 * kPa == 2000 * Pa);
            Assert.True(1 * kPa < 2 * kPa);
            Assert.Equal(4000f, (2 * kPa * 2).Pascal);
            Assert.Equal(4000f, (2 * (2 * kPa)).Pascal);
            Assert.Equal(1000f, (2 * kPa / 2).Pascal);
            Assert.Equal(new AmplitudeTarget(Vector3.Zero, 1 * kPa), new AmplitudeTarget(Vector3.Zero, 1000 * Pa));

            Assert.True(Interface.Auto == default(Interface));
            Assert.True(Interface.Name("eth0") == Interface.Name("eth0"));
            Assert.True(Interface.Name("eth0") != Interface.Loopback(1));
            Assert.True(LoopBehavior.Finite(2) == LoopBehavior.Finite(2));
            Assert.True(LoopBehavior.Once != LoopBehavior.Infinite);
        }

        [Fact]
        public void SamplingConfigConstructors()
        {
            Assert.True(new SamplingConfig(512).Divide() == 512);
            Assert.InRange(new SamplingConfig(4000 * Hz).Freq().Hz, 3999f, 4001f);
            Assert.Equal(TimeSpan.FromMilliseconds(1), new SamplingConfig(TimeSpan.FromMilliseconds(1)).Period());
            Assert.Throws<TixelException>(() => new SamplingConfig(0));
        }

        [Fact]
        public void AnStmSamplingConfigIsTheLoopFrequencyTimesTheSampleCount()
        {
            Assert.Equal(40000, new SamplingConfig(1 * Hz * 1).Divide());
            Assert.Equal(100, new SamplingConfig(100.0f * Hz * 4).Divide());
            Assert.Equal(10, new SamplingConfig(TimeSpan.FromMilliseconds(1) / 4).Divide());
            Assert.Throws<TixelException>(() => new SamplingConfig(4001.0f * Hz));
        }

        [Fact]
        public void SamplingConfigFromFreqRoundTrips()
        {
            var config = new SamplingConfig(4000 * Hz);
            Assert.InRange(config.Freq().Hz, 3999f, 4001f);
        }

        [Fact]
        public void SamplingConfigResolvesDivider()
        {
            Assert.True(SamplingConfig.Freq4k.Divide() > 0);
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

        [Fact]
        public void AnInvalidSamplingPeriodCarriesTheRustMessage()
        {
            var e = Assert.Throws<TixelException>(() => new SamplingConfig(TimeSpan.FromTicks(2501)));
            Assert.Contains("must be a multiple of the ultrasound period", e.Message);
            Assert.Equal(TixelErrorCode.InvalidArgument, e.Code);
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
    }
}
