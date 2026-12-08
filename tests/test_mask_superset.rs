//! The mask must be true wherever the shapes are (`RoaringLandmask::contains()` is mask AND
//! shapes): land in the shapes but not in the mask is reported as sea.

use roaring_landmask::{RoaringMask, Shapes};

/// Points on land in the shapes, where a mask is false
fn missing(mask: &RoaringMask, shapes: &Shapes, lon: (f64, f64), lat: (f64, f64), step: f64) -> Vec<(f64, f64)> {
    let nx = ((lon.1 - lon.0) / step) as usize;
    let ny = ((lat.1 - lat.0) / step) as usize;
    (0..ny)
        .flat_map(|j| (0..nx).map(move |i| (lon.0 + i as f64 * step, lat.0 + j as f64 * step)))
        .filter(|&(x, y)| shapes.contains(x, y) && !mask.contains(x, y))
        .collect()
}

#[test]
fn osm_known_points() {
    let mask = RoaringMask::from_compressed("assets/osm_mask.tbmap.xz").unwrap();
    let shapes = Shapes::from_compressed("assets/osm.wkb.xz").unwrap();

    let not_land: Vec<_> = KNOWN_LAND.iter().filter(|&&(x, y)| !shapes.contains(x, y)).collect();
    assert!(not_land.is_empty(), "{} points not on land in the shapes: {:?}", not_land.len(), not_land);
    let missing: Vec<_> = KNOWN_LAND.iter().filter(|&&(x, y)| !mask.contains(x, y)).collect();
    assert!(missing.is_empty(), "{} of {} points on land in the shapes, not in the mask: {:?}",
            missing.len(), KNOWN_LAND.len(), missing);
}

#[test]
fn osm_mask_covers_shapes() {
    let mask = RoaringMask::from_compressed("assets/osm_mask.tbmap.xz").unwrap();
    let shapes = Shapes::from_compressed("assets/osm.wkb.xz").unwrap();

    for (name, lon, lat) in REGIONS {
        let missing = missing(&mask, &shapes, lon, lat, 0.005);
        assert!(missing.is_empty(), "{}: {} points on land in the shapes, not in the mask, e.g. {:?}",
                name, missing.len(), &missing[..missing.len().min(5)]);
    }
}

#[test]
fn gshhg_mask_covers_shapes() {
    let mask = RoaringMask::from_compressed("assets/gshhg_mask.tbmap.xz").unwrap();
    let shapes = Shapes::from_compressed("assets/gshhg.wkb.xz").unwrap();

    for (name, lon, lat) in REGIONS {
        let missing = missing(&mask, &shapes, lon, lat, 0.005);
        assert!(missing.is_empty(), "{}: {} points on land in the shapes, not in the mask, e.g. {:?}",
                name, missing.len(), &missing[..missing.len().min(5)]);
    }
}

const REGIONS: [(&str, (f64, f64), (f64, f64)); 1] = [("Helgeland", (12.0, 13.5), (65.5, 66.5))];

// on land in the shapes, sea in the mask before it was made from the shapes
const KNOWN_LAND: [(f64, f64); 20] = [
    // Norway
    (8.1947, 58.1545),   // Kristiansand
    (5.2955, 59.1412),   // Rogaland
    (5.1262, 61.426),    // Sunnfjord
    (7.8069, 63.3871),   // Nordmøre
    (12.2487, 64.9469),  // Vikna
    (11.9047, 67.4188),  // Træna
    (17.3195, 68.1904),  // Ofoten
    (20.4434, 70.1866),  // Skjervøy
    (25.7184, 71.1521),  // Magerøya
    (31.0546, 70.3521),  // Vardø
    // the rest of the world
    (9.5055, 55.0148),    // Denmark
    (-3.717, 47.8063),    // Brittany
    (36.2889, 26.5382),   // Red Sea
    (127.4767, 34.6526),  // Korea
    (166.4516, -45.9532), // New Zealand
    (77.8891, -68.8703),  // Antarctica
    (-72.235, -54.3574),  // Patagonia
    (-153.4074, 59.638),  // Alaska
    (-97.2641, 68.5388),  // Canadian Arctic
    (-47.9093, 60.982),   // Greenland
];
