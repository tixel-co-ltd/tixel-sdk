using System.Linq;
using System.Numerics;

namespace Tixel.Tests
{
    internal static class Fixture
    {
        internal static Geometry SingleDevice() => Devices(1);

        internal static Geometry Devices(int n) =>
            new Geometry(Enumerable.Range(0, n).Select(_ => new TixelDevice(Vector3.Zero)).ToArray());
    }
}
