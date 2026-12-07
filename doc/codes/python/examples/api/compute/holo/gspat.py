from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel.value import Intensity
from tixel_pattern import TransducerMask, wavelength
from tixel_pattern_holo import AmplitudeTarget, Directivity, IntensityConstraint, GspatOption, Pa, gspat

geometry = Geometry([Tixel()])

center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
foci = [
    AmplitudeTarget(center + offset(-30.0 * mm, 0.0 * mm, 0.0 * mm), 2.5e3 * Pa),
    AmplitudeTarget(center + offset(30.0 * mm, 0.0 * mm, 0.0 * mm), 2.5e3 * Pa),
]

wl = wavelength(340.0 * m / s)
repeat = 100
constraint = IntensityConstraint.Clamp(Intensity.MIN, Intensity.MAX)
directivity = Directivity.Sphere
mask = TransducerMask.AllEnabled
option = (
    # ANCHOR: option
    GspatOption(
        repeat=repeat,
        constraint=constraint,
        directivity=directivity,
        mask=mask,
    )
    # ANCHOR_END: option
)
phases = geometry.phase_buffer()
intensities = geometry.intensity_buffer()
# ANCHOR: api
gspat(geometry, foci, wl, option, phases, intensities)
# ANCHOR_END: api
