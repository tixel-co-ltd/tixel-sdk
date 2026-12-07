import runpy
import sys

import tixel
import tixel_emulator

_open = tixel.Client.open
_emulators = []


def _open_on_emulator(geometry, option):
    emulator = tixel_emulator.UdpEmulator(geometry.num_devices())
    _emulators.append(emulator)
    return _open(geometry, tixel.TransportOption(iface=emulator.interface))


tixel.Client.open = staticmethod(_open_on_emulator)

runpy.run_path(sys.argv[1], run_name="__main__")
