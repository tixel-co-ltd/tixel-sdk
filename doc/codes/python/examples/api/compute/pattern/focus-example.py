from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel_pattern import FocusOption, focus, wavelength

geometry = Geometry([Tixel()])

emissions = geometry.pattern_buffer()

focus(
    geometry,
    geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm),
    wavelength(340.0 * m / s),
    FocusOption(),
    emissions,
)
