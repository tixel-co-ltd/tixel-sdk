from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel_pattern import (
    HermiteGaussianOption,
    hermite_gaussian_intensity,
    hermite_gaussian_phase,
    wavelength,
)

geometry = Geometry([Tixel()])

phases = geometry.phase_buffer()
intensities = geometry.intensity_buffer()

target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
option = HermiteGaussianOption(m=1, n=1, waist=10.0 * mm)
wl = wavelength(340.0 * m / s)
hermite_gaussian_phase(
    geometry,
    target,
    [0.0, 0.0, 1.0],
    [1.0, 0.0, 0.0],
    option,
    wl,
    phases,
)
hermite_gaussian_intensity(
    geometry,
    target,
    [0.0, 0.0, 1.0],
    [1.0, 0.0, 0.0],
    option,
    wl,
    intensities,
)
