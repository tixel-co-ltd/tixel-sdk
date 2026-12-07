from tixel.units import Hz
from tixel.value import SamplingConfig
from tixel_modulation import FourierOption, SineComponent, SineOption, fourier, modulation_buffer

dst = modulation_buffer()

fourier(
    [
        SineComponent(100 * Hz, SineOption()),
        SineComponent(150 * Hz, SineOption()),
    ],
    FourierOption(
        scale_factor=None,
        clamp=False,
        offset=0x00,
    ),
    SamplingConfig.FREQ_4K,
    dst,
)
