# SPDX-License-Identifier: GPL-3.0-or-later
"""The remodelled structures alone, vegetation as committed (scratch/struct):
assets only. With base and remodel it splits the remodel's frame-time cost
between the structures and the vegetation."""
import importlib.util
from pathlib import Path

_spec = importlib.util.spec_from_file_location("assets_swap", Path(__file__).with_name("assets_swap.py"))
_mod = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_mod)
SWAPS = _mod.swaps("struct")
