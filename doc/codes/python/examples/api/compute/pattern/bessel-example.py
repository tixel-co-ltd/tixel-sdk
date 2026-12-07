from tixel.geometry import Geometry, Tixel, offset
from tixel.units import deg, m, mm, s
from tixel_pattern import BesselOption, bessel, wavelength

geometry = Geometry([Tixel()])

emissions = geometry.pattern_buffer()

bessel(
    geometry,
    geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm),
    [0.0, 0.0, 1.0],
    18.0 * deg,
    wavelength(340.0 * m / s),
    BesselOption(),
    emissions,
)
