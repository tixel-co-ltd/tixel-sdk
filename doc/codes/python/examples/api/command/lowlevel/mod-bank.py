from tixel.commands import ActivateModulationBank, ConfigModulation, WriteModulationBuffer
from tixel.units import Hz
from tixel.value import LoopBehavior, ModulationBank, SamplingConfig, TransitionMode
from tixel_modulation import SineOption, modulation_buffer, sine

bank = ModulationBank.B0
offset = 0
data = modulation_buffer()
sine(150 * Hz, SineOption(), SamplingConfig.FREQ_4K, data)
# ANCHOR: write
WriteModulationBuffer(bank=bank, offset=offset, data=data)
# ANCHOR_END: write
config = SamplingConfig.FREQ_4K
size = len(data)
loop_behavior = LoopBehavior.Infinite
# ANCHOR: config
ConfigModulation(
    bank=bank,
    config=config,
    size=size,
    loop_behavior=loop_behavior,
)
# ANCHOR_END: config
transition_mode = TransitionMode.Immediate
# ANCHOR: change
ActivateModulationBank(
    bank=bank,
    transition_mode=transition_mode,
)
# ANCHOR_END: change
