import math

from tixel.commands import (
    ActivatePatternBank,
    ConfigPattern,
    PatternStm,
    PatternStmOption,
    WritePatternComponent,
)
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, m, mm, s
from tixel.value import (
    EmissionComponent,
    LoopBehavior,
    PatternBank,
    PatternEncoding,
    SamplingConfig,
    TransitionMode,
)
from tixel_pattern import FocusOption, focus, wavelength

NUM_POINTS = 200
RADIUS_MM = 30.0

geometry = Geometry([Tixel()])

center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
wl = wavelength(340.0 * m / s)
samples = []
for i in range(NUM_POINTS):
    theta = 2.0 * math.pi * i / NUM_POINTS
    target = center + offset(RADIUS_MM * math.cos(theta) * mm, RADIUS_MM * math.sin(theta) * mm, 0.0 * mm)
    buffer = geometry.pattern_buffer()
    focus(geometry, target, wl, FocusOption(), buffer)
    samples.append(buffer)
config = SamplingConfig(1.0 * Hz * NUM_POINTS)
bank = PatternBank.B0
loop_behavior = LoopBehavior.Infinite
transition_mode = TransitionMode.Immediate
encoding = PatternEncoding.Full
option = (
    # ANCHOR: option
    PatternStmOption(
        bank=bank,
        loop_behavior=loop_behavior,
        transition_mode=transition_mode,
        encoding=encoding,
    )
    # ANCHOR_END: option
)
# ANCHOR: api
PatternStm(config, samples, option)
# ANCHOR_END: api

# ANCHOR: equivalent
commands = [
    WritePatternComponent(
        component=component,
        bank=option.bank,
        index=index,
        emissions=emissions,
    )
    for index, emissions in enumerate(samples)
    for component in [EmissionComponent.Phase, EmissionComponent.Intensity]
]
[
    commands,
    ConfigPattern(
        bank=option.bank,
        config=config,
        size=len(samples),
        loop_behavior=option.loop_behavior,
    ),
    ActivatePatternBank(
        bank=option.bank,
        transition_mode=option.transition_mode,
    ),
]
# ANCHOR_END: equivalent
