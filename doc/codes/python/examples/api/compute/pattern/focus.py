from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel.value import Intensity, Phase
from tixel_pattern import FocusOption, focus, wavelength

geometry = Geometry([Tixel()])

target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
wl = wavelength(340.0 * m / s)
intensity = Intensity.MAX
phase_offset = Phase.ZERO
option = (
    # ANCHOR: option
    FocusOption(
        intensity=intensity,
        phase_offset=phase_offset,
    )
    # ANCHOR_END: option
)
dst = geometry.pattern_buffer()

# ANCHOR: api
focus(geometry, target, wl, option, dst)
# ANCHOR_END: api
