import sys

from tixel import Interface, TransportOption

iface = Interface.Auto
realign_attempts = 3
max_inflight = 4
init_arrays_on_open = True
# ANCHOR: api
TransportOption(
    iface=iface,
    realign_attempts=realign_attempts,
    max_inflight=max_inflight,
    init_arrays_on_open=init_arrays_on_open,
)
# ANCHOR_END: api

# ANCHOR: iface
Interface.Auto
Interface.Name("eth0")
Interface.Loopback(34997)
# ANCHOR_END: iface

# ANCHOR: iface_from
TransportOption(iface="eth0")
TransportOption(iface="loopback")
TransportOption(iface="loopback:40000")
TransportOption(iface=sys.argv[1] if len(sys.argv) > 1 else Interface.Auto)
# ANCHOR_END: iface_from
