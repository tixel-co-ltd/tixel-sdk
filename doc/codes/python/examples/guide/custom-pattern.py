import math

import numpy as np

from tixel.commands import Pattern
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, rad, s
from tixel.value import Phase
from tixel_pattern import wavelength

geometry = Geometry([Tixel()])

target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
wl = wavelength(340.0 * m / s)

# ANCHOR: api
phases = geometry.phase_buffer()
for slot, device in zip(phases, geometry):
    for i, pos in enumerate(device.positions()):
        dist = float(np.linalg.norm(target - pos))
        slot[i] = Phase(-dist / wl.mm * 2.0 * math.pi * rad)
intensities = geometry.intensity_buffer()

Pattern(phases, intensities)
# ANCHOR_END: api
