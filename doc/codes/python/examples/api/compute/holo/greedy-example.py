import random

from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel_pattern import wavelength
from tixel_pattern_holo import AmplitudeTarget, Directivity, GreedyOption, Pa, greedy

geometry = Geometry([Tixel()])

order = list(range(geometry.num_transducers()))
random.shuffle(order)

emissions = geometry.pattern_buffer()
values = emissions.to_numpy()
values[..., 1] = 0xFF
emissions.copy_from(values)

greedy(
    geometry,
    [
        AmplitudeTarget(geometry.center() + offset(-30.0 * mm, 0.0 * mm, 150.0 * mm), 2.5e3 * Pa),
        AmplitudeTarget(geometry.center() + offset(30.0 * mm, 0.0 * mm, 150.0 * mm), 2.5e3 * Pa),
    ],
    wavelength(340.0 * m / s),
    order,
    GreedyOption(
        phase_quantization_levels=16,
        directivity=Directivity.Sphere,
    ),
    emissions,
)
