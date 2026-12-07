import math

import numpy as np

from tixel.commands import Pattern
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, rad, s
from tixel.value import Emission, Intensity, Phase
from tixel_pattern import wavelength

geometry = Geometry([Tixel()])

target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
wl = wavelength(340.0 * m / s)

# ANCHOR: api
emissions = geometry.pattern_buffer()
for slot, device in zip(emissions, geometry):
    for i, pos in enumerate(device.positions()):
        dist = float(np.linalg.norm(target - pos))
        slot[i] = Emission(
            phase=Phase(-dist / wl.mm * 2.0 * math.pi * rad),
            intensity=Intensity.MAX,
        )

Pattern(emissions)
# ANCHOR_END: api
