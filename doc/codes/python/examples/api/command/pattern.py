from tixel.commands import Pattern, WritePatternFused
from tixel.geometry import Geometry, Tixel
from tixel.value import PatternBank, PatternEncoding, TransitionMode

geometry = Geometry([Tixel()])

bank = PatternBank.B0
transition_mode = TransitionMode.Immediate
encoding = PatternEncoding.Full

phases = geometry.phase_buffer()
intensities = geometry.intensity_buffer()

# ANCHOR: api
Pattern(phases, intensities)

Pattern(phases, intensities, bank=bank)

Pattern(
    phases,
    intensities,
    bank=bank,
    transition_mode=transition_mode,
    encoding=encoding,
)
# ANCHOR_END: api

# ANCHOR: equivalent
WritePatternFused(
    bank=bank,
    transition_mode=transition_mode,
    phases=phases,
    intensities=intensities,
)
# ANCHOR_END: equivalent
