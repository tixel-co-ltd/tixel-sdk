using System;
using Tixel.Holo;
using Xunit;

namespace Tixel.Tests
{
    public class OptionDefaultsTests
    {
        [Fact]
        public void TransportOptionMatchesTheRustDefault()
        {
            var option = new TransportOption();
            Assert.Equal(Interface.Auto, option.Iface);
            Assert.Null(option.SendBufferBytes);
            Assert.Equal(0ul, TransportOptionDefaults.Native.SendBufferBytes);
            Assert.True(option.InitOnOpen);
        }

        [Fact]
        public void GatewayConfigRoundTripsThroughTheNativeLayer()
        {
            var config = FirmwareConfig.Default;
            Assert.Equal(config, FirmwareConfig.FromNative(config.ToNative()));
            var changed = config with { WatchdogTimeout = null, FailsafeHostTimeout = TimeSpan.FromSeconds(3) };
            Assert.Equal(changed, FirmwareConfig.FromNative(changed.ToNative()));
            Assert.Throws<TixelException>(() => (config with { PtpSyncInterval = TimeSpan.FromTicks(-1) }).ToNative());
        }

        [Fact]
        public void InitializerKeepsTheOtherDefaults()
        {
            var option = new TransportOption { SendBufferBytes = 7 };
            Assert.Equal(7, option.SendBufferBytes);
            Assert.True(option.InitOnOpen);

            var gs = new GsOption { Repeat = 5 };
            Assert.Equal(5u, gs.Repeat);
            Assert.Equal(new GsOption().Constraint, gs.Constraint);
        }

        [Fact]
        public void StmOptionsMatchTheRustDefault()
        {
            var foci = new FociStmOption();
            Assert.Equal(PatternBank.B0, foci.Bank);
            Assert.Equal(340f, foci.SoundSpeed.MS);
            Assert.Equal(LoopBehavior.Infinite, foci.LoopBehavior);
            Assert.Equal(TransitionMode.Immediate, foci.TransitionMode);

            var pattern = new PatternStmOption();
            Assert.Equal(PatternBank.B0, pattern.Bank);
            Assert.Equal(PatternEncoding.Full, pattern.Encoding);
            Assert.Equal(LoopBehavior.Infinite, pattern.LoopBehavior);
            Assert.Equal(TransitionMode.Immediate, pattern.TransitionMode);
        }

        [Fact]
        public void ModulationOptionsMatchTheRustDefault()
        {
            var sine = new SineOption();
            Assert.Equal(0xFF, sine.Amplitude);
            Assert.Equal(0x80, sine.Offset);
            Assert.Equal(0f, sine.Phase.Rad);
            Assert.False(sine.Clamp);

            var square = new SquareOption();
            Assert.Equal(0x00, square.Low);
            Assert.Equal(0xFF, square.High);
            Assert.Equal(0.5f, square.Duty);

            var fourier = new FourierOption();
            Assert.Null(fourier.ScaleFactor);
            Assert.False(fourier.Clamp);
            Assert.Equal(0x00, fourier.Offset);
        }

        [Fact]
        public void HoloOptionsMatchTheRustDefault()
        {
            var clamp = IntensityConstraint.Clamp(Intensity.Min, Intensity.Max);

            var naive = new NaiveOption();
            Assert.Equal(clamp, naive.Constraint);
            Assert.Equal(Directivity.Sphere, naive.Directivity);
            Assert.Equal(TransducerMask.AllEnabled, naive.Mask);

            var gs = new GsOption();
            Assert.Equal(100u, gs.Repeat);
            Assert.Equal(clamp, gs.Constraint);
            Assert.Equal(Directivity.Sphere, gs.Directivity);
            Assert.Equal(TransducerMask.AllEnabled, gs.Mask);

            var gspat = new GspatOption();
            Assert.Equal(100u, gspat.Repeat);
            Assert.Equal(clamp, gspat.Constraint);
            Assert.Equal(Directivity.Sphere, gspat.Directivity);
            Assert.Equal(TransducerMask.AllEnabled, gspat.Mask);

            var greedy = new GreedyOption();
            Assert.Equal(16, greedy.PhaseQuantizationLevels);
            Assert.Equal(Directivity.Sphere, greedy.Directivity);
        }

        [Theory]
        [InlineData(typeof(TransportOption))]
        [InlineData(typeof(FociStmOption))]
        [InlineData(typeof(PatternStmOption))]
        [InlineData(typeof(SineOption))]
        [InlineData(typeof(SquareOption))]
        [InlineData(typeof(FourierOption))]
        [InlineData(typeof(NaiveOption))]
        [InlineData(typeof(GsOption))]
        [InlineData(typeof(GspatOption))]
        [InlineData(typeof(GreedyOption))]
        [InlineData(typeof(FixedCompletionTime))]
        [InlineData(typeof(TracingOption))]
        public void TheDefaultValueEqualsTheConstructedOne(Type type)
        {
            var constructed = Activator.CreateInstance(type);
            var zeroed = System.Runtime.CompilerServices.RuntimeHelpers.GetUninitializedObject(type);
            foreach (var property in type.GetProperties())
            {
                Assert.Equal(property.GetValue(constructed), property.GetValue(zeroed));
            }
        }

        [Fact]
        public void AGatewayConfigStartsFromTheNativeDefaults()
        {
            var partial = new FirmwareConfig { WatchdogTimeout = TimeSpan.FromSeconds(1) };
            Assert.NotEqual(TimeSpan.Zero, partial.PtpSyncInterval);
            Assert.Equal(FirmwareConfig.Default with { WatchdogTimeout = TimeSpan.FromSeconds(1) }, partial);
            Assert.Equal(FirmwareConfig.FromNative(FirmwareConfigDefaults.Native), new FirmwareConfig());
        }

        [Fact]
        public void TheDefaultValueCarriesTheRustDefaults()
        {
            Assert.True(default(TransportOption).InitOnOpen);
            Assert.Equal((byte)0xFF, default(SineOption).Amplitude);
            Assert.Equal(100u, default(GsOption).Repeat);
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
        public void TheFociStmSoundSpeedDefaultIsReadFromTheNativeLibrary()
        {
            Assert.Equal(FociStmDefaults.SoundSpeed, new FociStmOption().SoundSpeed);
            Assert.Equal(Velocity.FromMS(NativeClient.tixel_foci_stm_option_default_sound_speed()), default(FociStmOption).SoundSpeed);
        }
    }
}
