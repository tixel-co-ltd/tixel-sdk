from tixel.commands import (
    ActivatePatternBank,
    ConfigPattern,
    WritePatternComponent,
    WritePatternFused,
    WritePatternPacked,
)
from tixel.geometry import Geometry, Tixel
from tixel.value import EmissionComponent, LoopBehavior, PatternBank, SamplingConfig, TransitionMode

geometry = Geometry([Tixel()])

bank = PatternBank.B0
index = 0
emissions = geometry.pattern_buffer()
component = EmissionComponent.Phase
# ANCHOR: write
WritePatternComponent(
    component=component,
    bank=bank,
    index=index,
    emissions=emissions,
)
# ANCHOR_END: write

# ANCHOR: packed
WritePatternPacked(
    bank=bank,
    index=index,
    emissions=emissions,
)
# ANCHOR_END: packed

transition_mode = TransitionMode.Immediate
# ANCHOR: fused
WritePatternFused(
    bank=bank,
    transition_mode=transition_mode,
    emissions=emissions,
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
