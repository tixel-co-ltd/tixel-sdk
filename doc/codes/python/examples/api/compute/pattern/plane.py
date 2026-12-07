from tixel.geometry import Geometry, Tixel
from tixel.units import m, s
from tixel_pattern import plane, wavelength

geometry = Geometry([Tixel()])

direction = [0.0, 0.0, 1.0]
wl = wavelength(340.0 * m / s)
phases = geometry.phase_buffer()

# ANCHOR: api
plane(geometry, direction, wl, phases)
# ANCHOR_END: api
