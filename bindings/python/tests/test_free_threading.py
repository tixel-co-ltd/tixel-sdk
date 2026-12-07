import importlib
import sys
import sysconfig
import warnings

import pytest

MODULES = [
    "tixel_core",
    "tixel",
    "tixel_pattern",
    "tixel_pattern_holo",
    "tixel_modulation",
    "tixel_emulator",
]

pytestmark = pytest.mark.skipif(
    not sysconfig.get_config_var("Py_GIL_DISABLED"),
    reason="only meaningful on a free-threaded build",
)


def gil_enabled() -> bool:
    if sys.version_info >= (3, 13):
        return sys._is_gil_enabled()
    return True


@pytest.mark.parametrize("name", MODULES)
def test_importing_a_module_keeps_the_gil_disabled(name: str) -> None:
    with warnings.catch_warnings():
        warnings.simplefilter("error", RuntimeWarning)
        importlib.import_module(name)
    assert not gil_enabled()
