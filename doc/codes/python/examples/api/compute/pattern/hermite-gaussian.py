from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel_pattern import (
    HermiteGaussianOption,
    hermite_gaussian_intensity,
    hermite_gaussian_phase,
    wavelength,
)

geometry = Geometry([Tixel()])

target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
axis = [0.0, 0.0, 1.0]
x_dir = [1.0, 0.0, 0.0]
wl = wavelength(340.0 * m / s)
phases = geometry.phase_buffer()
intensities = geometry.intensity_buffer()

# ANCHOR: api
option = HermiteGaussianOption(m=1, n=0, waist=10.0 * mm)
hermite_gaussian_phase(geometry, target, axis, x_dir, option, wl, phases)
hermite_gaussian_intensity(geometry, target, axis, x_dir, option, wl, intensities)
# ANCHOR_END: api
