import math

from tixel.commands import (
    ActivatePatternBank,
    ConfigFociPattern,
    ConfigPattern,
    FociStm,
    FociStmOption,
    WriteFociBuffer,
)
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import Hz, m, mm, s
from tixel.value import ControlPoints, LoopBehavior, PatternBank, SamplingConfig, TransitionMode

geometry = Geometry([Tixel()])
center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
radius = 30.0
num_points = 200
# ANCHOR: circle
points = [
    ControlPoints(
        center
        + offset(
            radius * math.cos(2.0 * math.pi * i / num_points) * mm,
            radius * math.sin(2.0 * math.pi * i / num_points) * mm,
            0.0 * mm,
        )
    )
    for i in range(num_points)
]
# ANCHOR_END: circle
config = SamplingConfig(1.0 * Hz * num_points)
bank = PatternBank.B0
sound_speed = 340.0 * m / s
loop_behavior = LoopBehavior.Infinite
transition_mode = TransitionMode.Immediate
option = (
    # ANCHOR: option
    FociStmOption(
        bank=bank,
        sound_speed=sound_speed,
        loop_behavior=loop_behavior,
        transition_mode=transition_mode,
    )
    # ANCHOR_END: option
)
# ANCHOR: api
FociStm(config, points, option)
# ANCHOR_END: api

num_foci = 1
coord_shift = 0
# ANCHOR: equivalent
[
    ConfigFociPattern(
        num_foci=num_foci,
        coord_shift=coord_shift,
        sound_speed=option.sound_speed,
    ),
    WriteFociBuffer(
        bank=option.bank,
        start_index=0,
        points=points,
    ),
    ConfigPattern(
        bank=option.bank,
        config=config,
        size=len(points),
        loop_behavior=option.loop_behavior,
    ),
    ActivatePatternBank(
        bank=option.bank,
        transition_mode=option.transition_mode,
    ),
]
# ANCHOR_END: equivalent
