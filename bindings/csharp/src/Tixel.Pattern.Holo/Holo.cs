using System;

namespace Tixel.Holo
{
    public static class Holo
    {
        public static void Naive(Geometry geometry, AmplitudeTarget[] foci, Length wavelength, NaiveOption option, PhaseBuffer phases, IntensityBuffer intensities)
        {
            var c = option.Constraint.ToNative();
            NativeAbi.Check((err, len) => NativeHolo.tixel_holo_naive(geometry.Handle, ToNative(foci), (UIntPtr)foci.Length, wavelength.Mm, in c, (byte)option.Directivity, option.Mask.ToNative(geometry.NumDevices), phases.Handle, intensities.Handle, err, len));
        }

        public static void Gs(Geometry geometry, AmplitudeTarget[] foci, Length wavelength, GsOption option, PhaseBuffer phases, IntensityBuffer intensities)
        {
            var c = option.Constraint.ToNative();
            NativeAbi.Check((err, len) => NativeHolo.tixel_holo_gs(geometry.Handle, ToNative(foci), (UIntPtr)foci.Length, wavelength.Mm, (UIntPtr)option.Repeat, in c, (byte)option.Directivity, option.Mask.ToNative(geometry.NumDevices), phases.Handle, intensities.Handle, err, len));
        }

        public static void Gspat(Geometry geometry, AmplitudeTarget[] foci, Length wavelength, GspatOption option, PhaseBuffer phases, IntensityBuffer intensities)
        {
            var c = option.Constraint.ToNative();
            NativeAbi.Check((err, len) => NativeHolo.tixel_holo_gspat(geometry.Handle, ToNative(foci), (UIntPtr)foci.Length, wavelength.Mm, (UIntPtr)option.Repeat, in c, (byte)option.Directivity, option.Mask.ToNative(geometry.NumDevices), phases.Handle, intensities.Handle, err, len));
        }

        public static void Greedy(Geometry geometry, AmplitudeTarget[] foci, Length wavelength, IntensityBuffer intensities, uint[] order, GreedyOption option, PhaseBuffer dst)
        {
            NativeAbi.Check((err, len) => NativeHolo.tixel_holo_greedy(geometry.Handle, ToNative(foci), (UIntPtr)foci.Length, wavelength.Mm, intensities.Handle, order, (UIntPtr)order.Length, option.PhaseQuantizationLevels, (byte)option.Directivity, dst.Handle, err, len));
        }

        private static HoloAmplitudeTargetNative[] ToNative(AmplitudeTarget[] foci)
        {
            var native = new HoloAmplitudeTargetNative[foci.Length];
            for (var i = 0; i < foci.Length; i++)
            {
                var p = Coords.Point(foci[i].Point);
                native[i] = new HoloAmplitudeTargetNative
                {
                    X = p.X,
                    Y = p.Y,
                    Z = p.Z,
                    AmplitudePa = foci[i].Amplitude.Pascal,
                };
            }
            return native;
        }
    }

    public readonly struct AmplitudeTarget : IEquatable<AmplitudeTarget>
    {
        public Vector3 Point { get; }
        public Amplitude Amplitude { get; }

        public AmplitudeTarget(Vector3 point, Amplitude amplitude)
        {
            Point = point;
            Amplitude = amplitude;
        }

        public bool Equals(AmplitudeTarget other) => Point.Equals(other.Point) && Amplitude.Equals(other.Amplitude);

        public override bool Equals(object? obj) => obj is AmplitudeTarget other && Equals(other);

        public override int GetHashCode() => HashCode.Combine(Point, Amplitude);

        public static bool operator ==(AmplitudeTarget left, AmplitudeTarget right) => left.Equals(right);

        public static bool operator !=(AmplitudeTarget left, AmplitudeTarget right) => !left.Equals(right);
    }
}
