from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel.value import Intensity
from tixel_pattern import TransducerMask, wavelength
from tixel_pattern_holo import AmplitudeTarget, Directivity, IntensityConstraint, NaiveOption, Pa, naive

geometry = Geometry([Tixel()])

phases = geometry.phase_buffer()
intensities = geometry.intensity_buffer()

naive(
    geometry,
    [
        AmplitudeTarget(geometry.center() + offset(-30.0 * mm, 0.0 * mm, 150.0 * mm), 2.5e3 * Pa),
        AmplitudeTarget(geometry.center() + offset(30.0 * mm, 0.0 * mm, 150.0 * mm), 2.5e3 * Pa),
    ],
    wavelength(340.0 * m / s),
    NaiveOption(
        constraint=IntensityConstraint.Clamp(Intensity.MIN, Intensity.MAX),
        directivity=Directivity.Sphere,
        mask=TransducerMask.AllEnabled,
    ),
    phases,
    intensities,
)
