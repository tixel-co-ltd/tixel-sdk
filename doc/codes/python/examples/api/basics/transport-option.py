import sys

from tixel import Duration, Interface, TransportOption

iface = Interface.Auto
timeout = Duration.from_millis(500)
open_timeout = Duration.from_secs(30)
realign_timeout = Duration.from_secs(2)
realign_attempts = 3
max_inflight = 4
init_arrays_on_open = True
# ANCHOR: api
TransportOption(
    iface=iface,
    timeout=timeout,
    open_timeout=open_timeout,
    realign_timeout=realign_timeout,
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
