from tixel.units import Hz
from tixel.value import SamplingConfig
from tixel_modulation import SquareOption, modulation_buffer, square

freq = 150 * Hz
low = 0x00
high = 0xFF
duty = 0.5
option = (
    # ANCHOR: option
    SquareOption(
        low=low,
        high=high,
        duty=duty,
    )
    # ANCHOR_END: option
)
config = SamplingConfig.FREQ_4K
dst = modulation_buffer()
# ANCHOR: api
square(freq, option, config, dst)
# ANCHOR_END: api
