using System;
using System.Linq;
using System.Numerics;
using Tixel.Holo;
using Xunit;
using static Tixel.Units;
using static Tixel.Holo.HoloUnits;

namespace Tixel.Tests
{
    public class ParityAuditTests
    {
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
            Assert.Equal(Emission.Null, default(Emission));
            Assert.Equal(PatternEncoding.Full, default(PatternEncoding));
        }

        [Fact]
        public void AZeroLoopCountIsAnInvalidArgument()
        {
            var error = Assert.Throws<TixelException>(() => LoopBehavior.Finite(0));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
        }

        [Fact]
        public void AnUnsetIntensityConstraintIsAnInvalidArgument()
        {
            using var geometry = Fixture.SingleDevice();
            using var emissions = geometry.EmissionBuffer();
            var foci = new[] { new AmplitudeTarget(geometry.Center + new Vector3(0, 0, 150), 5 * kPa) };
            var option = new NaiveOption { Constraint = default };
            var error = Assert.Throws<TixelException>(() =>
                Holo.Holo.Naive(geometry, foci, Pattern.Wavelength(340 * m / s), option, emissions));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
            Assert.NotEqual(IntensityConstraint.Multiply(0f), default(IntensityConstraint));
        }

        [Fact]
        public void AHoloErrorKeepsItsCode()
        {
            using var geometry = Fixture.SingleDevice();
            using var other = Fixture.Devices(2);
            using var emissions = other.EmissionBuffer();
            var foci = new[] { new AmplitudeTarget(geometry.Center + new Vector3(0, 0, 150), 5 * kPa) };
            var error = Assert.Throws<TixelException>(() =>
                Holo.Holo.Gspat(geometry, foci, Pattern.Wavelength(340 * m / s), new GspatOption(), emissions));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
            Assert.Contains("2 device slots", error.Message);
        }

        [Fact]
        public void ADefaultTixelIsAtTheOriginWithTheIdentityRotation()
        {
            var device = new TixelDevice();
            Assert.Equal(Vector3.Zero, device.Origin);
            Assert.Equal(Quaternion.Identity, device.Rotation);
            Assert.Equal(new TixelDevice(Vector3.Zero), device);
            Assert.NotEqual(new TixelDevice(new Vector3(1, 0, 0)), device);
            using var geometry = new Geometry(new[] { new TixelDevice() });
            Assert.Equal(1, geometry.NumDevices);
            Assert.Throws<TixelException>(() => new Geometry(new[] { new TixelDevice(Vector3.Zero, default) }));
        }

        [Fact]
        public void AnOutOfRangeDeviceIndexThrows()
        {
            using var geometry = Fixture.SingleDevice();
            Assert.Equal("dev", Assert.Throws<ArgumentOutOfRangeException>(() => geometry[1]).ParamName);
            Assert.Equal("dev", Assert.Throws<ArgumentOutOfRangeException>(() => geometry[-1]).ParamName);
            Assert.Equal(0, geometry[0].Idx);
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

        [Fact]
        public void APulseWidthIsValidatedWhenItIsConstructed()
        {
            var error = Assert.Throws<TixelException>(() => new PulseWidth(129));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
            Assert.Contains("129", error.Message);

            using var geometry = Fixture.SingleDevice();
            var table = SetPulseWidthTable.EmptyTable();
            table[1] = new PulseWidth(128);
            using var frames = Frames.Encode(geometry, new SetPulseWidthTable(table));
            Assert.False(frames.IsEmpty);

            Assert.Equal((byte)64, PulseWidth.FromDuty(0.25f).Value);
            Assert.Equal(PulseWidth.FromDuty(0.25f), new PulseWidth(64));
            Assert.Equal(new PulseWidth(64), new PulseWidth(64));
            Assert.NotEqual(new PulseWidth(63), new PulseWidth(64));
            Assert.Equal(new PulseWidth(64).GetHashCode(), PulseWidth.FromDuty(0.25f).GetHashCode());
            Assert.Equal(new PulseWidth(0), default(PulseWidth));
        }

        [Fact]
        public void ANegativeCompletionTimeIsRejected()
        {
            using var geometry = Fixture.SingleDevice();
            var error = Assert.Throws<TixelException>(() =>
                Frames.Encode(geometry, new SetSilencer(new FixedCompletionTime { Intensity = TimeSpan.FromTicks(-1) })));
            Assert.Equal(TixelErrorCode.InvalidArgument, error.Code);
            Assert.Contains("intensity", error.Message);
        }

        [Fact]
        public void ArgumentErrorsAreInvalidArguments()
        {
            Assert.Equal(TixelErrorCode.InvalidArgument, Assert.Throws<TixelException>(() => new SetPulseWidthTable(new PulseWidth[1])).Code);

            using var geometry = Fixture.SingleDevice();
            var tooMany = Enumerable.Range(0, Params.NumFociMax + 1).Select(_ => (ControlPoint)Vector3.Zero).ToArray();
            var foci = Assert.Throws<TixelException>(() =>
                Frames.Encode(geometry, new FociStm(new SamplingConfig(1 * Hz), new[] { new ControlPoints(tooMany, Intensity.Max) }, new FociStmOption())));
            Assert.Equal(TixelErrorCode.InvalidArgument, foci.Code);
            Assert.Contains($"1..={Params.NumFociMax}", foci.Message);
        }

        [Fact]
        public void ConstantsAreReadFromTheNativeLibrary()
        {
            Assert.Equal((ushort)34997, Params.Port);
            Assert.Equal(1e-3f, TixelDevice.RotationNormTolerance);
        }

        [Fact]
        public void TheFociStmSoundSpeedDefaultIsReadFromTheNativeLibrary()
        {
            Assert.Equal(FociStmDefaults.SoundSpeed, new FociStmOption().SoundSpeed);
            Assert.Equal(Velocity.FromMS(NativeClient.tixel_foci_stm_option_default_sound_speed()), default(FociStmOption).SoundSpeed);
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
            Assert.True(new Emission(Phase.Pi, Intensity.Max) == Emission.Null.WithPhase(Phase.Pi).WithIntensity(Intensity.Max));
        }

        [Fact]
        public void ControlPointsConvertFromPointsLikeRustFrom()
        {
            var point = new Vector3(1, 2, 3);
            var cp = (ControlPoint)point;
            Assert.Equal(point, cp.Point);
            Assert.Equal(Phase.Zero, cp.PhaseOffset);
            var cps = (ControlPoints)point;
            Assert.Equal(Intensity.Max, cps.Intensity);
            Assert.Single(cps.Points);
            Assert.Equal(2, ((ControlPoints)new[] { point, point }).Points.Length);
        }
    }
}
