from tixel.geometry import Geometry, Tixel, offset
from tixel.units import deg, m, mm, s
from tixel_pattern import bessel, wavelength

geometry = Geometry([Tixel()])

apex = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
direction = [0.0, 0.0, 1.0]
theta = 18.0 * deg
wl = wavelength(340.0 * m / s)
phases = geometry.phase_buffer()

# ANCHOR: api
bessel(geometry, apex, direction, theta, wl, phases)
# ANCHOR_END: api
