import random

from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel_pattern import wavelength
from tixel_pattern_holo import AmplitudeTarget, Directivity, GreedyOption, Pa, greedy

geometry = Geometry([Tixel()])

center = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
foci = [
    AmplitudeTarget(center + offset(-30.0 * mm, 0.0 * mm, 0.0 * mm), 2.5e3 * Pa),
    AmplitudeTarget(center + offset(30.0 * mm, 0.0 * mm, 0.0 * mm), 2.5e3 * Pa),
]

wl = wavelength(340.0 * m / s)
phase_quantization_levels = 16
directivity = Directivity.Sphere
option = (
    # ANCHOR: option
    GreedyOption(
        phase_quantization_levels=phase_quantization_levels,
        directivity=directivity,
    )
    # ANCHOR_END: option
)
order = list(range(geometry.num_transducers()))
random.shuffle(order)
dst = geometry.pattern_buffer()
values = dst.to_numpy()
values[..., 1] = 0xFF
dst.copy_from(values)
# ANCHOR: api
greedy(geometry, foci, wl, order, option, dst)
# ANCHOR_END: api
