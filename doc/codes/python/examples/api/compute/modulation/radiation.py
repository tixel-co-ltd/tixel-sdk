from tixel.units import Hz
from tixel.value import SamplingConfig
from tixel_modulation import SineOption, modulation_buffer, radiation_pressure, sine

buffer = modulation_buffer()
sine(
    150 * Hz,
    SineOption(),
    SamplingConfig.FREQ_4K,
    buffer,
)

# ANCHOR: api
radiation_pressure(buffer)
# ANCHOR_END: api
