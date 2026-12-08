import pytest
from pathlib import Path
import numpy as np
from roaring_landmask import RoaringMask, Shapes, RoaringLandmask, LandmaskProvider

# Helgeland coast, Norway: many small islands
LON, LAT = (12.0, 13.5), (65.5, 66.5)


def grid(step):
  x = np.arange(*LON, step)
  y = np.arange(*LAT, step)
  return np.meshgrid(x, y)


@pytest.mark.parametrize("provider", [LandmaskProvider.Gshhg, LandmaskProvider.Osm])
def test_mask_covers_shapes(provider):
  """The mask must be true wherever the shapes are: RoaringLandmask.contains is mask AND shapes."""
  xx, yy = grid(.005)
  mask = RoaringMask.new(provider).contains_many(xx.ravel(), yy.ravel())
  shapes = Shapes.new(provider).contains_many(xx.ravel(), yy.ravel())
  missing = shapes & ~mask
  print("points:", len(xx.ravel()), "on land in the shapes:", shapes.sum(), "not in the mask:", missing.sum())
  assert not missing.any()

  land = RoaringLandmask.new_with_provider(provider).contains_many(xx.ravel(), yy.ravel())
  np.testing.assert_array_equal(land, shapes)


@pytest.mark.parametrize("provider", [LandmaskProvider.Gshhg, LandmaskProvider.Osm])
def test_plot_mask_and_shapes(provider, tmp_path):
  """Skerries in Helgeland, zoomed in to the mask's cells (src/devel/plot_mask_and_shapes.py)"""
  pytest.importorskip("matplotlib")
  import importlib.util
  spec = importlib.util.spec_from_file_location(
      "plot_mask_and_shapes", Path(__file__).parent.parent / "src" / "devel" / "plot_mask_and_shapes.py")
  script = importlib.util.module_from_spec(spec)
  spec.loader.exec_module(script)

  out = tmp_path / f"mask_and_shapes_{str(provider).replace('LandmaskProvider.', '')}.png"
  kind = script.plot(provider, RoaringMask.new(provider), out)
  print("plot:", out)
  assert not (kind == 3).any()
