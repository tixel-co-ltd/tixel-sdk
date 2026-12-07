from tixel.geometry import Geometry, Tixel
from tixel.units import m, s
from tixel.value import Intensity, Phase
from tixel_pattern import PlaneOption, plane, wavelength

geometry = Geometry([Tixel()])

direction = [0.0, 0.0, 1.0]
wl = wavelength(340.0 * m / s)
intensity = Intensity.MAX
phase_offset = Phase.ZERO
option = (
    # ANCHOR: option
    PlaneOption(
        intensity=intensity,
        phase_offset=phase_offset,
    )
    # ANCHOR_END: option
)
dst = geometry.pattern_buffer()

# ANCHOR: api
plane(geometry, direction, wl, option, dst)
# ANCHOR_END: api
