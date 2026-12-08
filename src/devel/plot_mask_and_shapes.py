"""Plot a mask against the shapes, zoomed in on skerries in Helgeland, Norway, with the mask's cells drawn.
Red is land in the shapes that the mask is missing (RoaringLandmask.contains, mask AND shapes, says sea).

The mask is read from a commit of this repository (default: the working tree), the shapes from the installed
package; the figure is saved in the current folder, named after the commit, e.g. mask_and_shapes_Osm_0a9bd50.png:

  python src/devel/plot_mask_and_shapes.py              # assets/ as checked out
  python src/devel/plot_mask_and_shapes.py 0a9bd50      # the mask in commit 0a9bd50
  python src/devel/plot_mask_and_shapes.py HEAD~1 --provider Gshhg
"""
import argparse
import os
import subprocess
import tempfile
import numpy as np
from roaring_landmask import RoaringMask, Shapes, LandmaskProvider

LON, LAT, STEP = (12.50, 12.60), (66.34, 66.39), .0002
MASK_FILE = {'Gshhg': 'assets/gshhg_mask.tbmap.xz', 'Osm': 'assets/osm_mask.tbmap.xz'}


def plot(provider, mask, out):
  """mask and shapes on the skerries to `out`; returns the grid of kinds (3: land not in the mask)"""
  import matplotlib
  matplotlib.use('Agg')
  import matplotlib.pyplot as plt
  import matplotlib.colors
  import matplotlib.patches

  xx, yy = np.meshgrid(np.arange(*LON, STEP), np.arange(*LAT, STEP))
  in_mask = mask.contains_many(xx.ravel(), yy.ravel()).reshape(xx.shape)
  in_shapes = Shapes.new(provider).contains_many(xx.ravel(), yy.ravel()).reshape(xx.shape)

  # 0: sea, 1: sea in a mask cell that land touches, 2: land, 3: land in the shapes but not in the mask
  kind = np.where(in_shapes, np.where(in_mask, 2, 3), np.where(in_mask, 1, 0))
  colors = ['#08306b', '#6baed6', '#41ab5d', '#e31a1c']
  labels = ['sea', 'sea, in a mask cell land touches', 'land', 'land in the shapes, NOT in the mask']

  fig, ax = plt.subplots(figsize=(10, 8))
  ax.pcolormesh(xx, yy, kind, cmap=matplotlib.colors.ListedColormap(colors), vmin=-.5, vmax=3.5)
  d = mask.dx  # the mask's cells
  for x in np.arange(np.floor(LON[0] / d) * d + d / 2, LON[1], d):
    ax.axvline(x, color='w', lw=.3, alpha=.5)
  for y in np.arange(np.floor(LAT[0] / d) * d + d / 2, LAT[1], d):
    ax.axhline(y, color='w', lw=.3, alpha=.5)
  ax.set_xlim(*LON)
  ax.set_ylim(*LAT)
  ax.set_aspect(1 / np.cos(np.deg2rad(np.mean(LAT))))
  ax.legend(handles=[matplotlib.patches.Patch(color=c, label=l) for c, l in zip(colors, labels)],
            loc='upper left', fontsize=9)
  ax.set_title(f'{os.path.basename(out)}: {(kind == 3).sum()} points of land not in the mask')
  ax.set_xlabel('longitude')
  ax.set_ylabel('latitude')
  fig.savefig(out, dpi=110, bbox_inches='tight')
  plt.close(fig)
  return kind


def git(*args):
  """in this script's repository"""
  return subprocess.run(['git', *args], check=True, capture_output=True,
                        cwd=os.path.dirname(os.path.abspath(__file__))).stdout


def main():
  p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
  p.add_argument('commit', nargs='?', help='the commit to take the mask from (default: the working tree)')
  p.add_argument('--provider', choices=['Gshhg', 'Osm'], nargs='+', default=['Gshhg', 'Osm'])
  args = p.parse_args()

  root = git('rev-parse', '--show-toplevel').decode().strip()
  for name in args.provider:
    path = MASK_FILE[name]
    if args.commit is None:
      label = git('rev-parse', '--short', 'HEAD').decode().strip()
      if git('status', '--porcelain', '--', os.path.join(root, path)):
        label += '-dirty'
      mask = RoaringMask.from_compressed(os.path.join(root, path))
    else:
      label = git('rev-parse', '--short', args.commit).decode().strip()
      with tempfile.NamedTemporaryFile(suffix='.tbmap.xz') as f:
        f.write(git('show', f'{args.commit}:{path}'))
        f.flush()
        mask = RoaringMask.from_compressed(f.name)
    out = f'mask_and_shapes_{name}_{label}.png'
    kind = plot(getattr(LandmaskProvider, name), mask, out)
    print(f'{out}: {(kind == 3).sum()} of {(kind >= 2).sum()} points of land not in the mask')


if __name__ == '__main__':
  main()
