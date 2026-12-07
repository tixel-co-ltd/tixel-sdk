from tixel import Duration
from tixel.units import kHz
from tixel.value import SamplingConfig

# ANCHOR: api
SamplingConfig(10)
SamplingConfig(4.0 * kHz)
SamplingConfig(Duration.from_micros(250))
SamplingConfig.FREQ_4K
# ANCHOR_END: api

# ANCHOR: query
config = SamplingConfig.FREQ_4K
divide = config.divide()
freq = config.freq()
period = config.period()
# ANCHOR_END: query
