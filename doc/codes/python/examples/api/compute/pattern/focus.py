from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel_pattern import focus, wavelength

geometry = Geometry([Tixel()])

target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
wl = wavelength(340.0 * m / s)
phases = geometry.phase_buffer()

# ANCHOR: api
focus(geometry, target, wl, phases)
# ANCHOR_END: api
