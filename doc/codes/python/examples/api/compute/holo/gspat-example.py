from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel.value import Intensity
from tixel_pattern import TransducerMask, wavelength
from tixel_pattern_holo import AmplitudeTarget, Directivity, IntensityConstraint, GspatOption, Pa, gspat

geometry = Geometry([Tixel()])

phases = geometry.phase_buffer()
intensities = geometry.intensity_buffer()

gspat(
    geometry,
    [
        AmplitudeTarget(geometry.center() + offset(-30.0 * mm, 0.0 * mm, 150.0 * mm), 2.5e3 * Pa),
        AmplitudeTarget(geometry.center() + offset(30.0 * mm, 0.0 * mm, 150.0 * mm), 2.5e3 * Pa),
    ],
    wavelength(340.0 * m / s),
    GspatOption(
        repeat=100,
        constraint=IntensityConstraint.Clamp(Intensity.MIN, Intensity.MAX),
        directivity=Directivity.Sphere,
        mask=TransducerMask.AllEnabled,
    ),
    phases,
    intensities,
)
