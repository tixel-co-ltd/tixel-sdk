from tixel.units import Hz
from tixel.value import SamplingConfig
from tixel_modulation import SquareOption, modulation_buffer, square

dst = modulation_buffer()

square(
    150 * Hz,
    SquareOption(
        low=0x00,
        high=0xFF,
        duty=0.5,
    ),
    SamplingConfig.FREQ_4K,
    dst,
)
