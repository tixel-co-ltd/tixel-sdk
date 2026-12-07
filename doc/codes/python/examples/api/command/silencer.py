from tixel import Duration
from tixel.commands import FixedCompletionTime, FixedUpdateRate, SetSilencer

intensity = Duration.from_micros(250)
phase = Duration.from_micros(1000)
strict_mode = True
# ANCHOR: api
SetSilencer()

SetSilencer.disable()

SetSilencer(
    FixedCompletionTime(
        intensity=intensity,
        phase=phase,
        strict_mode=strict_mode,
    )
)
# ANCHOR_END: api

intensity_steps = 256
phase_steps = 256

# ANCHOR: api
SetSilencer(FixedUpdateRate(intensity=intensity_steps, phase=phase_steps))
# ANCHOR_END: api
