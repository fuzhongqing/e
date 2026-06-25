//! Hexagonal grid coordinates and world-space layout.
//!
//! Uses **axial coordinates** `(q, r)` — the most common scheme for hex maps:
//! two axes instead of three, but full cube-coordinate math is available via
//! [`HexCoord::s`].
//!
//! Reference: <https://www.redblobgames.com/grids/hexagons/>
//!
//! ```ignore
//! use e::prelude::*;
//!
//! let layout = HexLayout::pointy_top(0.55);
//! for coord in layout.hexagon_range(4) {
//!     let world = layout.hex_to_world(coord);
//!     // spawn a hex tile at `world`
//! }
//! ```

use std::ops::{Add, Sub};

use crate::math::Vec3;

/// Axial hex coordinate. The third cube coordinate `s` is always `-(q + r)`
/// and can be queried via [`HexCoord::s`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HexCoord {
    pub q: i32,
    pub r: i32,
}

impl HexCoord {
    pub const ZERO: Self = Self { q: 0, r: 0 };

    /// Standard axial-coordinate offsets to the six neighbors, in the order:
    /// E, NE, NW, W, SW, SE (for pointy-top; flat-top rotates 30° but uses
    /// the same offsets).
    pub const NEIGHBORS: [Self; 6] = [
        Self { q:  1, r:  0 },
        Self { q:  1, r: -1 },
        Self { q:  0, r: -1 },
        Self { q: -1, r:  0 },
        Self { q: -1, r:  1 },
        Self { q:  0, r:  1 },
    ];

    pub const fn new(q: i32, r: i32) -> Self {
        Self { q, r }
    }

    /// The third cube coordinate, always `-(q + r)`.
    pub const fn s(self) -> i32 {
        -self.q - self.r
    }

    /// The six neighbors of this coordinate.
    pub fn neighbors(self) -> [Self; 6] {
        Self::NEIGHBORS.map(|n| Self::new(self.q + n.q, self.r + n.r))
    }

    /// `dir` is taken modulo 6, matching the order of [`Self::NEIGHBORS`].
    pub fn neighbor(self, dir: usize) -> Self {
        let n = Self::NEIGHBORS[dir % 6];
        Self::new(self.q + n.q, self.r + n.r)
    }

    /// Hex-grid (Manhattan-on-hex) distance: number of single-step moves to reach `other`.
    pub fn distance(self, other: Self) -> i32 {
        let dq = (self.q - other.q).abs();
        let dr = (self.r - other.r).abs();
        let ds = (self.s() - other.s()).abs();
        (dq + dr + ds) / 2
    }
}

impl Add for HexCoord {
    type Output = Self;
    fn add(self, rhs: Self) -> Self { Self::new(self.q + rhs.q, self.r + rhs.r) }
}

impl Sub for HexCoord {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self { Self::new(self.q - rhs.q, self.r - rhs.r) }
}

/// Which way a hex's "top" faces in the XZ plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HexOrientation {
    /// A vertex points up (north, +Z). Classic tabletop / Civ layout.
    PointyTop,
    /// A flat edge faces up (+Z).
    FlatTop,
}

/// Maps between hex coordinates and 3D world positions in the XZ plane.
/// `origin` is the world position of `HexCoord::ZERO`; Y is preserved from `origin`.
#[derive(Debug, Clone, Copy)]
pub struct HexLayout {
    /// Hex radius — distance from center to vertex.
    pub size: f32,
    pub orientation: HexOrientation,
    pub origin: Vec3,
}

impl HexLayout {
    pub fn pointy_top(size: f32) -> Self {
        Self { size, orientation: HexOrientation::PointyTop, origin: Vec3::ZERO }
    }

    pub fn flat_top(size: f32) -> Self {
        Self { size, orientation: HexOrientation::FlatTop, origin: Vec3::ZERO }
    }

    pub fn with_origin(mut self, origin: Vec3) -> Self {
        self.origin = origin;
        self
    }

    /// Hex coord → world position in the XZ plane.
    pub fn hex_to_world(&self, coord: HexCoord) -> Vec3 {
        let q = coord.q as f32;
        let r = coord.r as f32;
        let sqrt3 = 3.0_f32.sqrt();
        let (x, z) = match self.orientation {
            HexOrientation::PointyTop => {
                let x = self.size * (sqrt3 * q + sqrt3 * 0.5 * r);
                let z = self.size * (1.5 * r);
                (x, z)
            }
            HexOrientation::FlatTop => {
                let x = self.size * (1.5 * q);
                let z = self.size * (sqrt3 * 0.5 * q + sqrt3 * r);
                (x, z)
            }
        };
        Vec3::new(self.origin.x + x, self.origin.y, self.origin.z + z)
    }

    /// World position → nearest hex coord. Y is ignored.
    pub fn world_to_hex(&self, world: Vec3) -> HexCoord {
        let dx = world.x - self.origin.x;
        let dz = world.z - self.origin.z;
        let sqrt3 = 3.0_f32.sqrt();
        let (q_frac, r_frac) = match self.orientation {
            HexOrientation::PointyTop => {
                let q = (sqrt3 / 3.0 * dx - 1.0 / 3.0 * dz) / self.size;
                let r = (2.0 / 3.0 * dz) / self.size;
                (q, r)
            }
            HexOrientation::FlatTop => {
                let q = (2.0 / 3.0 * dx) / self.size;
                let r = (-1.0 / 3.0 * dx + sqrt3 / 3.0 * dz) / self.size;
                (q, r)
            }
        };
        hex_round(q_frac, r_frac)
    }

    /// Every hex coord within `radius` of the origin (radius 0 = just the center).
    /// Count = `3 * radius * (radius + 1) + 1`.
    pub fn hexagon_range(&self, radius: i32) -> impl Iterator<Item = HexCoord> {
        let radius = radius.max(0);
        (-radius..=radius).flat_map(move |q| {
            let r_min = (-radius).max(-q - radius);
            let r_max = radius.min(-q + radius);
            (r_min..=r_max).map(move |r| HexCoord::new(q, r))
        })
    }

    /// Every hex coord in a `cols × rows` rectangular region. For pointy-top
    /// orientation, odd rows are visually offset by half a hex width (the
    /// standard "odd-r" offset); for flat-top, odd columns are offset.
    /// Total count = `cols * rows`.
    pub fn rectangle(&self, cols: i32, rows: i32) -> impl Iterator<Item = HexCoord> {
        let cols = cols.max(0);
        let rows = rows.max(0);
        let orientation = self.orientation;
        (0..rows).flat_map(move |row| {
            (0..cols).map(move |col| match orientation {
                HexOrientation::PointyTop => HexCoord::new(col - row / 2, row),
                HexOrientation::FlatTop => HexCoord::new(col, row - col / 2),
            })
        })
    }

    /// `true` iff `coord` is one of the hexes yielded by [`Self::rectangle`]
    /// with the same dimensions. Useful for clamping movement to the map.
    pub fn rectangle_contains(&self, coord: HexCoord, cols: i32, rows: i32) -> bool {
        let cols = cols.max(0);
        let rows = rows.max(0);
        match self.orientation {
            HexOrientation::PointyTop => {
                let row = coord.r;
                if !(0..rows).contains(&row) {
                    return false;
                }
                let col = coord.q + row / 2;
                (0..cols).contains(&col)
            }
            HexOrientation::FlatTop => {
                let col = coord.q;
                if !(0..cols).contains(&col) {
                    return false;
                }
                let row = coord.r + col / 2;
                (0..rows).contains(&row)
            }
        }
    }
}

/// Round a fractional axial coordinate to the nearest integer hex.
fn hex_round(q: f32, r: f32) -> HexCoord {
    let s = -q - r;
    let mut rq = q.round();
    let mut rr = r.round();
    let rs = s.round();

    let dq = (rq - q).abs();
    let dr = (rr - r).abs();
    let ds = (rs - s).abs();

    // Whichever axis was rounded most aggressively gets recomputed from the others —
    // this is the standard cube-coord rounding to keep q + r + s == 0.
    if dq > dr && dq > ds {
        rq = -rr - rs;
    } else if dr > ds {
        rr = -rq - rs;
    }
    HexCoord::new(rq as i32, rr as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_invariant_holds() {
        let c = HexCoord::new(3, -7);
        assert_eq!(c.q + c.r + c.s(), 0);
    }

    #[test]
    fn neighbors_are_distance_one() {
        let a = HexCoord::new(2, -1);
        for n in a.neighbors() {
            assert_eq!(a.distance(n), 1);
        }
    }

    #[test]
    fn distance_zero_to_self() {
        let a = HexCoord::new(3, -2);
        assert_eq!(a.distance(a), 0);
    }

    #[test]
    fn distance_examples() {
        // Two steps apart along the same axis.
        assert_eq!(HexCoord::new(0, 0).distance(HexCoord::new(2, 0)), 2);
        // Three steps along a diagonal axis.
        assert_eq!(HexCoord::new(0, 0).distance(HexCoord::new(3, -3)), 3);
        // Mixed.
        assert_eq!(HexCoord::new(1, 2).distance(HexCoord::new(-2, 4)), 3);
    }

    #[test]
    fn hex_arithmetic() {
        let a = HexCoord::new(1, 2);
        let b = HexCoord::new(3, -1);
        assert_eq!(a + b, HexCoord::new(4, 1));
        assert_eq!(b - a, HexCoord::new(2, -3));
    }

    #[test]
    fn pointy_top_layout_origin_at_world_origin() {
        let layout = HexLayout::pointy_top(1.0);
        let w = layout.hex_to_world(HexCoord::ZERO);
        assert!(w.x.abs() < 1e-5);
        assert!(w.z.abs() < 1e-5);
    }

    #[test]
    fn flat_top_layout_origin_at_world_origin() {
        let layout = HexLayout::flat_top(2.0);
        let w = layout.hex_to_world(HexCoord::ZERO);
        assert!(w.x.abs() < 1e-5);
        assert!(w.z.abs() < 1e-5);
    }

    #[test]
    fn world_round_trip_pointy() {
        let layout = HexLayout::pointy_top(0.5);
        for q in -3..=3 {
            for r in -3..=3 {
                let coord = HexCoord::new(q, r);
                let world = layout.hex_to_world(coord);
                let back = layout.world_to_hex(world);
                assert_eq!(back, coord, "pointy round-trip failed for {:?}", coord);
            }
        }
    }

    #[test]
    fn world_round_trip_flat() {
        let layout = HexLayout::flat_top(0.75);
        for q in -3..=3 {
            for r in -3..=3 {
                let coord = HexCoord::new(q, r);
                let world = layout.hex_to_world(coord);
                let back = layout.world_to_hex(world);
                assert_eq!(back, coord, "flat round-trip failed for {:?}", coord);
            }
        }
    }

    #[test]
    fn hexagon_range_counts_match_formula() {
        let layout = HexLayout::pointy_top(1.0);
        // 3 * R * (R + 1) + 1
        assert_eq!(layout.hexagon_range(0).count(), 1);
        assert_eq!(layout.hexagon_range(1).count(), 7);
        assert_eq!(layout.hexagon_range(2).count(), 19);
        assert_eq!(layout.hexagon_range(3).count(), 37);
        assert_eq!(layout.hexagon_range(4).count(), 61);
    }

    #[test]
    fn world_to_hex_snaps_to_closest() {
        let layout = HexLayout::pointy_top(1.0);
        // Tiny offset from origin must round to (0, 0).
        let p = Vec3::new(0.1, 0.0, 0.1);
        assert_eq!(layout.world_to_hex(p), HexCoord::ZERO);
    }

    #[test]
    fn with_origin_shifts_world_positions() {
        let layout = HexLayout::pointy_top(1.0).with_origin(Vec3::new(10.0, 0.0, 20.0));
        let w = layout.hex_to_world(HexCoord::ZERO);
        assert!((w.x - 10.0).abs() < 1e-5);
        assert!((w.z - 20.0).abs() < 1e-5);
    }

    #[test]
    fn rectangle_count_is_cols_times_rows() {
        let layout = HexLayout::pointy_top(1.0);
        assert_eq!(layout.rectangle(8, 7).count(), 56);
        assert_eq!(layout.rectangle(1, 1).count(), 1);
        assert_eq!(layout.rectangle(0, 5).count(), 0);
        let flat = HexLayout::flat_top(1.0);
        assert_eq!(flat.rectangle(8, 7).count(), 56);
    }

    #[test]
    fn rectangle_yielded_coords_are_contained() {
        let layout = HexLayout::pointy_top(1.0);
        for coord in layout.rectangle(8, 7) {
            assert!(
                layout.rectangle_contains(coord, 8, 7),
                "rectangle yielded {:?} but contains() rejected it",
                coord
            );
        }
    }

    #[test]
    fn rectangle_contains_rejects_outside() {
        let layout = HexLayout::pointy_top(1.0);
        // (-4, 0) is past the left edge of row 0 (where q in 0..8 is valid).
        assert!(!layout.rectangle_contains(HexCoord::new(-4, 0), 8, 7));
        // (0, 7) is one past the bottom row.
        assert!(!layout.rectangle_contains(HexCoord::new(0, 7), 8, 7));
        // (8, 0) is one past the right edge.
        assert!(!layout.rectangle_contains(HexCoord::new(8, 0), 8, 7));
    }
}
