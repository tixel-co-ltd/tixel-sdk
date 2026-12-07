from tixel.commands import (
    ActivatePatternBank,
    ConfigPattern,
    WritePatternFused,
    WritePatternIntensity,
    WritePatternPacked,
    WritePatternPhase,
)
from tixel.geometry import Geometry, Tixel
from tixel.value import LoopBehavior, PatternBank, SamplingConfig, TransitionMode

geometry = Geometry([Tixel()])

bank = PatternBank.B0
index = 0
phases = geometry.phase_buffer()
intensities = geometry.intensity_buffer()
# ANCHOR: write
WritePatternPhase(
    bank=bank,
    index=index,
    phases=phases,
)
WritePatternIntensity(
    bank=bank,
    index=index,
    intensities=intensities,
)
# ANCHOR_END: write

# ANCHOR: packed
WritePatternPacked(
    bank=bank,
    index=index,
    phases=phases,
    intensities=intensities,
)
# ANCHOR_END: packed

transition_mode = TransitionMode.Immediate
# ANCHOR: fused
WritePatternFused(
    bank=bank,
    transition_mode=transition_mode,
    phases=phases,
    intensities=intensities,
)
# ANCHOR_END: fused

config = SamplingConfig.FREQ_4K
size = 1
loop_behavior = LoopBehavior.Infinite
# ANCHOR: config
ConfigPattern(
    bank=bank,
    config=config,
    size=size,
    loop_behavior=loop_behavior,
)
# ANCHOR_END: config

# ANCHOR: change
ActivatePatternBank(
    bank=bank,
    transition_mode=transition_mode,
)
# ANCHOR_END: change
