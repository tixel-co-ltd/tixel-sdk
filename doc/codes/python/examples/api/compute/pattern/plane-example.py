from tixel.geometry import Geometry, Tixel
from tixel.units import m, s
from tixel_pattern import plane, wavelength

geometry = Geometry([Tixel()])

phases = geometry.phase_buffer()

plane(
    geometry,
    [0.0, 0.0, 1.0],
    wavelength(340.0 * m / s),
    phases,
)
