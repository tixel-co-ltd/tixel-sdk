from tixel.commands import Pattern, WritePatternFused
from tixel.geometry import Geometry, Tixel
from tixel.value import PatternBank, PatternEncoding, TransitionMode

geometry = Geometry([Tixel()])

bank = PatternBank.B0
transition_mode = TransitionMode.Immediate
encoding = PatternEncoding.Full

emissions = geometry.pattern_buffer()

# ANCHOR: api
Pattern(emissions)

Pattern(emissions, bank=bank)

Pattern(
    emissions,
    bank=bank,
    transition_mode=transition_mode,
    encoding=encoding,
)
# ANCHOR_END: api

# ANCHOR: equivalent
WritePatternFused(
    bank=bank,
    transition_mode=transition_mode,
    emissions=emissions,
)
# ANCHOR_END: equivalent
