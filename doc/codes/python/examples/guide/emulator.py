from tixel import Duration
from tixel.commands import Pattern, SetSilencer
from tixel.geometry import Geometry, Tixel, offset
from tixel.units import m, mm, s
from tixel_emulator import Emulator, Grid, InstantRecordOption, Recorder, RmsRecordOption
from tixel_pattern import focus, wavelength

geometry = Geometry([Tixel()])
target = geometry.center() + offset(0.0 * mm, 0.0 * mm, 150.0 * mm)
phases = geometry.phase_buffer()
intensities = geometry.intensity_buffer()
focus(geometry, target, wavelength(340.0 * m / s), phases)

# ANCHOR: record
emulator = Emulator(geometry)


def record_fn(r: Recorder) -> None:
    r.send(SetSilencer.disable())
    r.send(Pattern(phases, intensities))
    r.tick(Duration.from_millis(1))


record = emulator.record(record_fn)
# ANCHOR_END: record

# ANCHOR: transducer
table = emulator.transducer_table()
print(table)
# ANCHOR_END: transducer

# ANCHOR: emission
phase = record.phase()
print(phase)

pulse_width = record.pulse_width()
print(pulse_width)
# ANCHOR_END: emission

# ANCHOR: output
voltage = record.output_voltage()
print(voltage)

ultrasound = record.output_ultrasound()
print(ultrasound)
# ANCHOR_END: output

rng = Grid(
    x=(target[0] - 20.0, target[0] + 20.0),
    y=(target[1] - 20.0, target[1] + 20.0),
    z=float(target[2]),
    resolution=1.0,
    order="xyz",
)
# ANCHOR: points
rms = record.sound_field(rng, RmsRecordOption())
observe_points = rms.observe_points()
print(observe_points)
# ANCHOR_END: points

# ANCHOR: rms
rng = Grid(
    x=(target[0] - 20.0, target[0] + 20.0),
    y=(target[1] - 20.0, target[1] + 20.0),
    z=float(target[2]),
    resolution=1.0,
    order="xyz",
)
rms = record.sound_field(rng, RmsRecordOption())
rms.skip(Duration.from_micros(975))
field = rms.next(Duration.from_micros(25))
print(field)
# ANCHOR_END: rms

# ANCHOR: instant
instant = record.sound_field(
    rng,
    InstantRecordOption(time_step=Duration.from_micros(1)),
)
instant.skip(Duration.from_micros(900))
field = instant.next(Duration.from_micros(25))
print(field)
# ANCHOR_END: instant
