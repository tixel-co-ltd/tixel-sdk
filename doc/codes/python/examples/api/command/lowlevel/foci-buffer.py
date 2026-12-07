import math

from tixel.commands import ConfigFociPattern, WriteFociBuffer
from tixel.geometry import offset, point
from tixel.units import m, mm, s
from tixel.value import ControlPoints, PatternBank

bank = PatternBank.B0
buffer = [
    ControlPoints(
        point(0.0 * mm, 0.0 * mm, 0.0 * mm)
        + offset(
            30.0 * math.cos(2.0 * math.pi * i / 200) * mm,
            30.0 * math.sin(2.0 * math.pi * i / 200) * mm,
            0.0 * mm,
        )
    )
    for i in range(200)
]

start_index = 0
points = buffer
# ANCHOR: write
WriteFociBuffer(
    bank=bank,
    start_index=start_index,
    points=points,
)
# ANCHOR_END: write
num_foci = 1
coord_shift = 0
sound_speed = 340.0 * m / s
# ANCHOR: config
ConfigFociPattern(
    num_foci=num_foci,
    coord_shift=coord_shift,
    sound_speed=sound_speed,
)
# ANCHOR_END: config
