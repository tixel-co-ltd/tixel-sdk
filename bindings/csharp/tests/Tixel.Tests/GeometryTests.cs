using System;
using System.Linq;
using System.Numerics;
using Xunit;

namespace Tixel.Tests
{
    public class GeometryTests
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
        public void GeometryIterationAndDeviceCenter()
        {
            using var geometry = new Geometry(new[]
            {
                new TixelDevice(Vector3.Zero),
                new TixelDevice(new Vector3(TixelDevice.DeviceWidth, 0f, 0f)),
            });
            Assert.False(geometry.IsEmpty);
            Assert.Equal(2, geometry.Count());
            var center = geometry[0].Center;
            Assert.True(center.X > 0f && center.Y > 0f);
        }

        [Fact]
        public void DeviceIsEmpty()
        {
            using var geometry = Fixture.SingleDevice();
            Assert.False(geometry[0].IsEmpty);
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

        [Fact]
        public void AnOutOfRangeDeviceIndexThrows()
        {
            using var geometry = Fixture.SingleDevice();
            Assert.Equal("dev", Assert.Throws<ArgumentOutOfRangeException>(() => geometry[1]).ParamName);
            Assert.Equal("dev", Assert.Throws<ArgumentOutOfRangeException>(() => geometry[-1]).ParamName);
            Assert.Equal(0, geometry[0].Idx);
        }

        [Fact]
        public void PositionsMatchTheSingleTransducerGetter()
        {
            using var geometry = new Geometry(new[] { new TixelDevice(new Vector3(10f, 20f, 30f)) });
            var device = geometry[0];
            var positions = device.Positions;
            Assert.Equal(device.NumTransducers, positions.Length);
            for (var tr = 0; tr < positions.Length; tr++)
            {
                Assert.Equal(device.Position(tr), positions[tr]);
            }
        }

        [Fact]
        public void ADeviceConvertsAPointToItsLocalFrame()
        {
            using var geometry = new Geometry(new[] { new TixelDevice(new Vector3(10f, 20f, 30f)) });
            var local = geometry[0].ToLocal(new Vector3(11f, 22f, 33f));
            Assert.Equal(1f, local.X, 4);
            Assert.Equal(2f, local.Y, 4);
            Assert.Equal(3f, local.Z, 4);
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
        public void ANonUnitRotationIsRejected()
        {
            foreach (var rotation in new[]
            {
                new Quaternion(0f, 0f, 0f, 0f),
                new Quaternion(0f, 0f, 0f, 2f),
                new Quaternion(0f, 0f, 0f, 1.002f),
            })
            {
                var e = Assert.Throws<TixelException>(() => new Geometry(new[] { new TixelDevice(Vector3.Zero, rotation) }));
                Assert.Contains("unit quaternion", e.Message);
                Assert.Equal(TixelErrorCode.InvalidArgument, e.Code);
            }
            using var geometry = new Geometry(new[] { new TixelDevice(Vector3.Zero, new Quaternion(0f, 0f, 0f, 1.0005f)) });
            Assert.Equal(1, geometry.NumDevices);
        }

        [Fact]
        public void ParamsAreReadFromTheNativeLibrary()
        {
            Assert.Equal(TimeSpan.FromTicks(250), Params.UltrasoundPeriod);
            Assert.Equal(40000u, Params.UltrasoundFreqHz);
            Assert.Equal(TixelDevice.GridX * TixelDevice.GridY, TixelDevice.NumTransducers);
            Assert.Equal(Params.PweTableSize, SetPulseWidthTable.TableSize);
            Assert.True(Params.ModBufferSamples > 0);
            Assert.True(Params.NumFociMax > 0);
        }

        [Fact]
        public void ConstantsAreReadFromTheNativeLibrary()
        {
            Assert.Equal((ushort)34997, Params.Port);
            Assert.Equal(1e-3f, TixelDevice.RotationNormTolerance);
        }
    }
}
