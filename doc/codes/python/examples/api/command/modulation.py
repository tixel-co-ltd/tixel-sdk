from tixel.commands import ActivateModulationBank, ConfigModulation, Modulation, WriteModulationBuffer
from tixel.value import LoopBehavior, ModulationBank, SamplingConfig, TransitionMode
from tixel_modulation import ModulationBuffer

bank = ModulationBank.B0
config = SamplingConfig.FREQ_4K
loop_behavior = LoopBehavior.Infinite
transition_mode = TransitionMode.Immediate

data = ModulationBuffer.from_array([0xFF] * 10)

# ANCHOR: api
Modulation(config, data)

Modulation(config, data, bank=bank)

Modulation(
    config,
    data,
    bank=bank,
    loop_behavior=loop_behavior,
    transition_mode=transition_mode,
)
# ANCHOR_END: api

# ANCHOR: equivalent
[
    WriteModulationBuffer(
        bank=bank,
        offset=0,
        data=data,
    ),
    ConfigModulation(
        bank=bank,
        config=config,
        size=len(data),
        loop_behavior=loop_behavior,
    ),
    ActivateModulationBank(
        bank=bank,
        transition_mode=transition_mode,
    ),
]
# ANCHOR_END: equivalent
