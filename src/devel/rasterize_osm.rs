//! Rasterize vector land shapes (default `assets/osm.wkb.xz`) onto the global 86400x43200 grid used
//! by `RoaringMask`, and write the mask (default `osm_mask.tbmap.xz`, to replace the one in `assets/`).
//!
//! The mask is a pre-filter for the shapes in `RoaringLandmask::contains()` (mask AND shapes), so it
//! must be true in every cell that any land touches: a cell is set when a polygon's edge passes
//! through it, or when its centre is inside the polygon (holes excluded).
//!
//! Run again when the shapes are updated, or for another provider:
//!
//! ```sh
//! cargo run --release --bin rasterize_osm -- assets/osm.wkb.xz osm_mask.tbmap.xz
//! ```

use geo::{Geometry, Line, Polygon};
use roaring::RoaringTreemap;
use roaring_landmask::mask::{NX, NY};
use roaring_landmask::shapes::Shapes;
use std::fs::File;
use std::io::BufWriter;
use std::time::Instant;

const NXU: usize = NX as usize;
const NYU: usize = NY as usize;

/// One bit per cell.
struct Grid {
    bits: Vec<u64>,
}

impl Grid {
    fn new() -> Grid {
        Grid {
            bits: vec![0; (NXU * NYU + 63) / 64],
        }
    }

    /// Cells `c0..=c1` of row `r`.
    fn set_span(&mut self, r: usize, c0: usize, c1: usize) {
        for c in c0..=c1 {
            let i = r * NXU + c;
            self.bits[i / 64] |= 1 << (i % 64);
        }
    }

    fn to_treemap(&self) -> RoaringTreemap {
        let set = self.bits.iter().enumerate().flat_map(|(w, &word)| {
            (0..64)
                .filter(move |b| word & (1 << b) != 0)
                .map(move |b| (w * 64 + b) as u64)
        });
        RoaringTreemap::from_sorted_iter(set).unwrap()
    }
}

/// Lon/lat to continuous cell coordinates, as `mask::Affine::make()` (cell `(floor(x), floor(y))`).
/// Kept inside the grid: a few vertices lie on or just beyond +-180.
fn to_cell(c: geo::Coord<f64>) -> (f64, f64) {
    let x = (c.x * 240.0 + 43200.5).clamp(0.0, NX as f64 - 1e-9);
    let y = (c.y * 240.0 + 21600.5).clamp(0.0, NY as f64 - 1e-9);
    (x, y)
}

fn cell_lines(poly: &Polygon<f64>) -> Vec<((f64, f64), (f64, f64))> {
    std::iter::once(poly.exterior())
        .chain(poly.interiors())
        .flat_map(|ring| ring.lines())
        .map(|Line { start, end }| (to_cell(start), to_cell(end)))
        .collect()
}

/// Every cell the segment passes through: row by row, the columns between the segment's ends
/// within that row. With a margin of `EPS` cells: a coast through a cell's corner may otherwise
/// be rounded to the neighbours only.
fn mark_edge(grid: &mut Grid, (x0, y0): (f64, f64), (x1, y1): (f64, f64)) {
    const EPS: f64 = 1e-6;
    let cell = |v: f64, n: u64| (v.max(0.0) as usize).min(n as usize - 1);
    let (r0, r1) = (cell(y0.min(y1) - EPS, NY), cell(y0.max(y1) + EPS, NY));
    for r in r0..=r1 {
        let (xa, xb) = if y0 == y1 {
            (x0, x1)
        } else {
            let at = |y: f64| x0 + (y.clamp(y0.min(y1), y0.max(y1)) - y0) * (x1 - x0) / (y1 - y0);
            (at(r as f64), at(r as f64 + 1.0))
        };
        grid.set_span(r, cell(xa.min(xb) - EPS, NX), cell(xa.max(xb) + EPS, NX));
    }
}

/// The cells whose centre is inside the polygon: even-odd crossings of each row's centre line.
fn fill_interior(grid: &mut Grid, lines: &[((f64, f64), (f64, f64))]) {
    let mut crossings: Vec<(usize, f64)> = Vec::new();
    for &((x0, y0), (x1, y1)) in lines {
        // rows whose centre r + 0.5 is in [min(y0, y1), max(y0, y1))
        let lo = (y0.min(y1) - 0.5).ceil().max(0.0) as usize;
        let hi = (y0.max(y1) - 0.5).ceil().max(0.0) as usize;
        for r in lo..hi {
            let y = r as f64 + 0.5;
            crossings.push((r, x0 + (y - y0) * (x1 - x0) / (y1 - y0)));
        }
    }
    crossings.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap());
    for pair in crossings.chunks_exact(2) {
        let ((r, xa), (r_b, xb)) = (pair[0], pair[1]);
        debug_assert_eq!(r, r_b);
        // columns c with centre c + 0.5 in [xa, xb]
        let (c0, c1) = ((xa - 0.5).ceil().max(0.0), (xb - 0.5).floor());
        if c1 >= c0 {
            grid.set_span(r, c0 as usize, (c1 as usize).min(NXU - 1));
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let input = args.get(1).map_or("assets/osm.wkb.xz", |s| s.as_str());
    let output = args.get(2).map_or("osm_mask.tbmap.xz", |s| s.as_str());
    let t0 = Instant::now();

    println!("loading {}..", input);
    let mp = match Shapes::get_geometry_from_compressed(input).expect("cannot read the shapes") {
        Geometry::MultiPolygon(mp) => mp,
        _ => panic!("expected a MultiPolygon"),
    };
    println!("{} polygons in {:.1} s", mp.0.len(), t0.elapsed().as_secs_f64());

    println!("rasterizing onto {}x{}..", NX, NY);
    let mut grid = Grid::new();
    for (i, poly) in mp.0.iter().enumerate() {
        let lines = cell_lines(poly);
        for &(a, b) in &lines {
            mark_edge(&mut grid, a, b);
        }
        fill_interior(&mut grid, &lines);
        if (i + 1) % 100_000 == 0 {
            println!("  {} of {} polygons", i + 1, mp.0.len());
        }
    }

    let tmap = grid.to_treemap();
    println!(
        "{} of {} cells on land ({:.2} %), {:.1} s",
        tmap.len(),
        NX * NY,
        100.0 * tmap.len() as f64 / (NX * NY) as f64,
        t0.elapsed().as_secs_f64()
    );

    println!("writing {}..", output);
    let fd = BufWriter::new(File::create(output).expect("cannot create the output"));
    let mut xz = xz2::write::XzEncoder::new(fd, 9);
    tmap.serialize_into(&mut xz).expect("cannot write the mask");
    xz.finish().expect("cannot write the mask");
    println!("done in {:.1} s", t0.elapsed().as_secs_f64());
}
