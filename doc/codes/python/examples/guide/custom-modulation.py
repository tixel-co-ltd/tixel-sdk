from tixel.commands import Modulation
from tixel.value import SamplingConfig
from tixel_modulation import ModulationBuffer

# ANCHOR: api
length = 10
data = ModulationBuffer(length)
data[0] = 0xFF

Modulation(SamplingConfig.FREQ_4K, data)
# ANCHOR_END: api
