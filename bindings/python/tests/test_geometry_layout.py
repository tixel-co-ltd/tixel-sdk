import numpy as np

from tixel.geometry import Tixel, Geometry

PITCH_MM = Tixel.PITCH_MM


def two_devices() -> Geometry:
    return Geometry(
        [
            Tixel([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
            Tixel([192.0, 0.0, 0.0], [0.7071068, 0.0, 0.7071068, 0.0]),
        ]
    )


def test_a_rotated_device_is_placed_as_declared() -> None:
    geometry = two_devices()
    assert len(geometry) == 2
    assert np.allclose(geometry[0].position(0), [0.0, 0.0, 0.0])
    assert np.allclose(geometry[1].position(0), [192.0, 0.0, 0.0])
    assert np.allclose(geometry[1].position(1), [192.0, 0.0, -PITCH_MM], atol=1e-3)
    assert np.allclose(geometry[1].axial_direction(), [1.0, 0.0, 0.0], atol=1e-3)


def test_geometry_has_no_json_layout() -> None:
    assert not hasattr(Geometry, "from_json")
    assert not hasattr(Geometry, "to_json")
