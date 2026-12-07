from tixel.commands import SetPhaseCorrection
from tixel.geometry import Geometry, Tixel

geometry = Geometry([Tixel()])

phases = geometry.phase_buffer()

# ANCHOR: api
SetPhaseCorrection(phases)
# ANCHOR_END: api
