from tixel.units import Hz, rad
from tixel.value import SamplingConfig
from tixel_modulation import SineOption, modulation_buffer, sine

freq = 150 * Hz
amplitude = 0xFF
offset = 0x80
phase = 0.0 * rad
clamp = False
option = (
    # ANCHOR: option
    SineOption(
        amplitude=amplitude,
        offset=offset,
        phase=phase,
        clamp=clamp,
    )
    # ANCHOR_END: option
)
config = SamplingConfig.FREQ_4K
dst = modulation_buffer()
# ANCHOR: api
sine(freq, option, config, dst)
# ANCHOR_END: api
