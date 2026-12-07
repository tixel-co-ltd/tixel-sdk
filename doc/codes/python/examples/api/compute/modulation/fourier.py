from tixel.units import Hz
from tixel.value import SamplingConfig
from tixel_modulation import FourierOption, SineComponent, SineOption, fourier, modulation_buffer

scale_factor = None
clamp = False
offset = 0x00
option = (
    # ANCHOR: option
    FourierOption(
        scale_factor=scale_factor,
        clamp=clamp,
        offset=offset,
    )
    # ANCHOR_END: option
)
dst = modulation_buffer()

# ANCHOR: components
SineComponent(100 * Hz, SineOption())
# ANCHOR_END: components

components = [
    SineComponent(100 * Hz, SineOption()),
    SineComponent(150 * Hz, SineOption()),
]
config = SamplingConfig.FREQ_4K
# ANCHOR: api
fourier(components, option, config, dst)
# ANCHOR_END: api
