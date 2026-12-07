from tixel.commands import SetOutputMask
from tixel.geometry import Geometry, Tixel

geometry = Geometry([Tixel()])

masks = geometry.output_mask_buffer()

# ANCHOR: api
SetOutputMask(masks)
# ANCHOR_END: api
