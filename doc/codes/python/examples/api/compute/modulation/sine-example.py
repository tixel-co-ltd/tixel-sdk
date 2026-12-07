from tixel.units import Hz, rad
from tixel.value import SamplingConfig
from tixel_modulation import SineOption, modulation_buffer, sine

dst = modulation_buffer()

sine(
    150 * Hz,
    SineOption(
        amplitude=0xFF,
        offset=0x80,
        phase=0.0 * rad,
        clamp=False,
    ),
    SamplingConfig.FREQ_4K,
    dst,
)
