from tixel.geometry import Geometry, Tixel, offset
from tixel.units import deg, m, mm, s
from tixel.value import Intensity, Phase
from tixel_pattern import BesselOption, bessel, wavelength

geometry = Geometry([Tixel()])

apex = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
direction = [0.0, 0.0, 1.0]
theta = 18.0 * deg
wl = wavelength(340.0 * m / s)
intensity = Intensity.MAX
phase_offset = Phase.ZERO
option = (
    # ANCHOR: option
    BesselOption(
        intensity=intensity,
        phase_offset=phase_offset,
    )
    # ANCHOR_END: option
)
dst = geometry.pattern_buffer()

# ANCHOR: api
bessel(geometry, apex, direction, theta, wl, option, dst)
# ANCHOR_END: api
