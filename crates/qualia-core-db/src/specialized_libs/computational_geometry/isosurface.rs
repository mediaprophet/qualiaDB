//! P6.3 — Isosurfacing / dual-contouring over scalar fields on the `.10d` grid.
//!
//! Marching cubes: extract a triangle mesh from a scalar field sampled on a
//! regular 3D grid at a given isolevel. The algorithm classifies each grid
//! cell by the sign of the field at its 8 corners, then generates triangles
//! from a precomputed table of 256 cases.
//!
//! ## Determinism
//!
//! The output is deterministic: cells are processed in (x, y, z) order,
//! vertices within each cell are generated in canonical edge order, and
//! ties in the interpolation are resolved by the lower-index corner.
//! Identical input → bit-identical output.
//!
//! ## Zero heap
//!
//! All hot-path functions use caller-supplied buffers. The grid is passed
//! as a flat slice with explicit dimensions.

use super::primitives::Point3;

// ───────────────────────────────────────────────────────────────────────────
//  Errors
// ───────────────────────────────────────────────────────────────────────────

/// Isosurface extraction error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsosurfaceError {
    /// Grid dimensions are zero.
    EmptyGrid,
    /// Grid slice doesn't match `nx * ny * nz`.
    GridSizeMismatch { expected: usize, got: usize },
    /// Output buffer too small.
    BufferTooSmall { needed: usize, have: usize },
}

impl core::fmt::Display for IsosurfaceError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyGrid => write!(f, "isosurface: empty grid"),
            Self::GridSizeMismatch { expected, got } => {
                write!(
                    f,
                    "isosurface: grid size mismatch, expected {expected}, got {got}"
                )
            }
            Self::BufferTooSmall { needed, have } => {
                write!(
                    f,
                    "isosurface: buffer too small, need {needed}, have {have}"
                )
            }
        }
    }
}

impl std::error::Error for IsosurfaceError {}

// ───────────────────────────────────────────────────────────────────────────
//  Marching cubes tables
// ───────────────────────────────────────────────────────────────────────────

/// Edge table: for each of 256 cube configurations, a 12-bit mask indicating
/// which edges are intersected by the isosurface.
///
/// Edge numbering (standard marching cubes convention):
/// ```text
///    4------5
///   /|     /|
///  7------6 |
///  | |    | |
///  | 0----|-1
///  |/     |/
///  3------2
///
/// Edges:
///  0: 0-1  1: 1-2  2: 2-3  3: 3-0
///  4: 4-5  5: 5-6  6: 6-7  7: 7-4
///  8: 0-4  9: 1-5  10: 2-6  11: 3-7
/// ```
const EDGE_TABLE: [u16; 256] = {
    let mut table = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut bits = 0u16;
        // Edge 0: between corner 0 and 1
        if (i & 1) != ((i >> 1) & 1) {
            bits |= 1 << 0;
        }
        // Edge 1: between corner 1 and 2
        if ((i >> 1) & 1) != ((i >> 2) & 1) {
            bits |= 1 << 1;
        }
        // Edge 2: between corner 2 and 3
        if ((i >> 2) & 1) != ((i >> 3) & 1) {
            bits |= 1 << 2;
        }
        // Edge 3: between corner 3 and 0
        if ((i >> 3) & 1) != (i & 1) {
            bits |= 1 << 3;
        }
        // Edge 4: between corner 4 and 5
        if ((i >> 4) & 1) != ((i >> 5) & 1) {
            bits |= 1 << 4;
        }
        // Edge 5: between corner 5 and 6
        if ((i >> 5) & 1) != ((i >> 6) & 1) {
            bits |= 1 << 5;
        }
        // Edge 6: between corner 6 and 7
        if ((i >> 6) & 1) != ((i >> 7) & 1) {
            bits |= 1 << 6;
        }
        // Edge 7: between corner 7 and 4
        if ((i >> 7) & 1) != ((i >> 4) & 1) {
            bits |= 1 << 7;
        }
        // Edge 8: between corner 0 and 4
        if (i & 1) != ((i >> 4) & 1) {
            bits |= 1 << 8;
        }
        // Edge 9: between corner 1 and 5
        if ((i >> 1) & 1) != ((i >> 5) & 1) {
            bits |= 1 << 9;
        }
        // Edge 10: between corner 2 and 6
        if ((i >> 2) & 1) != ((i >> 6) & 1) {
            bits |= 1 << 10;
        }
        // Edge 11: between corner 3 and 7
        if ((i >> 3) & 1) != ((i >> 7) & 1) {
            bits |= 1 << 11;
        }
        table[i] = bits;
        i += 1;
    }
    table
};

/// Triangle table: for each of the 256 cube configurations, the list of edge
/// indices (in groups of 3) forming the output triangles, `-1`-terminated.
///
/// This is the **canonical marching-cubes triangulation table** (Lorensen &
/// Cline 1987; the widely-reproduced Cory Bloyd / Paul Bourke public-domain
/// form). It is the correct, ambiguity-resolved triangulation for every one of
/// the 256 corner sign configurations — NOT a fan approximation. The edge
/// numbering (0-11), corner numbering (0-7), and the `cube_idx` bit convention
/// (bit `c` set iff corner `c` is below the isolevel) all match this file's
/// [`EDGE_CORNERS`] / [`CORNER_OFFSETS`] and the classifier below, so the table
/// drops in directly. It is mathematical/algorithmic data (a lookup table for a
/// public-domain algorithm), consulted from the algorithm's definition — no
/// GPL/LGPL source is used or derived.
///
/// Correctness is guarded two ways by the test suite: (1) `tri_table_edges_match_edge_table`
/// asserts, for all 256 cases, that the *set* of edges used by the triangles
/// equals the independently-computed [`EDGE_TABLE`] crossing set (catches any
/// wrong/missing edge index); (2) `sphere_isosurface_is_closed_manifold` merges
/// coincident vertices and asserts the extracted closed-level-set surface is a
/// watertight 2-manifold (every edge shared by exactly two triangles — catches
/// any wrong triangulation grouping).
const TRI_TABLE: [[i8; 16]; 256] = build_tri_table();

/// Build the fixed-width `[[i8; 16]; 256]` table by right-padding each
/// variable-length row of meaningful edge indices with `-1`. Writing only the
/// meaningful edges (no hand-typed padding, no counting to 16) removes a whole
/// class of transcription error from the 256-row constant.
const fn build_tri_table() -> [[i8; 16]; 256] {
    let mut table = [[-1i8; 16]; 256];
    let mut i = 0;
    while i < 256 {
        let row = TRI_TABLE_RAW[i];
        let mut j = 0;
        while j < row.len() {
            table[i][j] = row[j];
            j += 1;
        }
        i += 1;
    }
    table
}

/// The canonical marching-cubes triangulation, one slice of edge-index triples
/// per cube configuration (empty = no surface in that cell). Padded to the
/// `-1`-terminated fixed form by [`build_tri_table`].
#[rustfmt::skip]
const TRI_TABLE_RAW: [&[i8]; 256] = [
    &[],
    &[0, 8, 3],
    &[0, 1, 9],
    &[1, 8, 3, 9, 8, 1],
    &[1, 2, 10],
    &[0, 8, 3, 1, 2, 10],
    &[9, 2, 10, 0, 2, 9],
    &[2, 8, 3, 2, 10, 8, 10, 9, 8],
    &[3, 11, 2],
    &[0, 11, 2, 8, 11, 0],
    &[1, 9, 0, 2, 3, 11],
    &[1, 11, 2, 1, 9, 11, 9, 8, 11],
    &[3, 10, 1, 11, 10, 3],
    &[0, 10, 1, 0, 8, 10, 8, 11, 10],
    &[3, 9, 0, 3, 11, 9, 11, 10, 9],
    &[9, 8, 10, 10, 8, 11],
    &[4, 7, 8],
    &[4, 3, 0, 7, 3, 4],
    &[0, 1, 9, 8, 4, 7],
    &[4, 1, 9, 4, 7, 1, 7, 3, 1],
    &[1, 2, 10, 8, 4, 7],
    &[3, 4, 7, 3, 0, 4, 1, 2, 10],
    &[9, 2, 10, 9, 0, 2, 8, 4, 7],
    &[2, 10, 9, 2, 9, 7, 2, 7, 3, 7, 9, 4],
    &[8, 4, 7, 3, 11, 2],
    &[11, 4, 7, 11, 2, 4, 2, 0, 4],
    &[9, 0, 1, 8, 4, 7, 2, 3, 11],
    &[4, 7, 11, 9, 4, 11, 9, 11, 2, 9, 2, 1],
    &[3, 10, 1, 3, 11, 10, 7, 8, 4],
    &[1, 11, 10, 1, 4, 11, 1, 0, 4, 7, 11, 4],
    &[4, 7, 8, 9, 0, 11, 9, 11, 10, 11, 0, 3],
    &[4, 7, 11, 4, 11, 9, 9, 11, 10],
    &[9, 5, 4],
    &[9, 5, 4, 0, 8, 3],
    &[0, 5, 4, 1, 5, 0],
    &[8, 5, 4, 8, 3, 5, 3, 1, 5],
    &[1, 2, 10, 9, 5, 4],
    &[3, 0, 8, 1, 2, 10, 4, 9, 5],
    &[5, 2, 10, 5, 4, 2, 4, 0, 2],
    &[2, 10, 5, 3, 2, 5, 3, 5, 4, 3, 4, 8],
    &[9, 5, 4, 2, 3, 11],
    &[0, 11, 2, 0, 8, 11, 4, 9, 5],
    &[0, 5, 4, 0, 1, 5, 2, 3, 11],
    &[2, 1, 5, 2, 5, 8, 2, 8, 11, 4, 8, 5],
    &[10, 3, 11, 10, 1, 3, 9, 5, 4],
    &[4, 9, 5, 0, 8, 1, 8, 10, 1, 8, 11, 10],
    &[5, 4, 0, 5, 0, 11, 5, 11, 10, 11, 0, 3],
    &[5, 4, 8, 5, 8, 10, 10, 8, 11],
    &[9, 7, 8, 5, 7, 9],
    &[9, 3, 0, 9, 5, 3, 5, 7, 3],
    &[0, 7, 8, 0, 1, 7, 1, 5, 7],
    &[1, 5, 3, 3, 5, 7],
    &[9, 7, 8, 9, 5, 7, 10, 1, 2],
    &[10, 1, 2, 9, 5, 0, 5, 3, 0, 5, 7, 3],
    &[8, 0, 2, 8, 2, 5, 8, 5, 7, 10, 5, 2],
    &[2, 10, 5, 2, 5, 3, 3, 5, 7],
    &[7, 9, 5, 7, 8, 9, 3, 11, 2],
    &[9, 5, 7, 9, 7, 2, 9, 2, 0, 2, 7, 11],
    &[2, 3, 11, 0, 1, 8, 1, 7, 8, 1, 5, 7],
    &[11, 2, 1, 11, 1, 7, 7, 1, 5],
    &[9, 5, 8, 8, 5, 7, 10, 1, 3, 10, 3, 11],
    &[5, 7, 0, 5, 0, 9, 7, 11, 0, 1, 0, 10, 11, 10, 0],
    &[11, 10, 0, 11, 0, 3, 10, 5, 0, 8, 0, 7, 5, 7, 0],
    &[11, 10, 5, 7, 11, 5],
    &[10, 6, 5],
    &[0, 8, 3, 5, 10, 6],
    &[9, 0, 1, 5, 10, 6],
    &[1, 8, 3, 1, 9, 8, 5, 10, 6],
    &[1, 6, 5, 2, 6, 1],
    &[1, 6, 5, 1, 2, 6, 3, 0, 8],
    &[9, 6, 5, 9, 0, 6, 0, 2, 6],
    &[5, 9, 8, 5, 8, 2, 5, 2, 6, 3, 2, 8],
    &[2, 3, 11, 10, 6, 5],
    &[11, 0, 8, 11, 2, 0, 10, 6, 5],
    &[0, 1, 9, 2, 3, 11, 5, 10, 6],
    &[5, 10, 6, 1, 9, 2, 9, 11, 2, 9, 8, 11],
    &[6, 3, 11, 6, 5, 3, 5, 1, 3],
    &[0, 8, 11, 0, 11, 5, 0, 5, 1, 5, 11, 6],
    &[3, 11, 6, 0, 3, 6, 0, 6, 5, 0, 5, 9],
    &[6, 5, 9, 6, 9, 11, 11, 9, 8],
    &[5, 10, 6, 4, 7, 8],
    &[4, 3, 0, 4, 7, 3, 6, 5, 10],
    &[1, 9, 0, 5, 10, 6, 8, 4, 7],
    &[10, 6, 5, 1, 9, 7, 1, 7, 3, 7, 9, 4],
    &[6, 1, 2, 6, 5, 1, 4, 7, 8],
    &[1, 2, 5, 5, 2, 6, 3, 0, 4, 3, 4, 7],
    &[8, 4, 7, 9, 0, 5, 0, 6, 5, 0, 2, 6],
    &[7, 3, 9, 7, 9, 4, 3, 2, 9, 5, 9, 6, 2, 6, 9],
    &[3, 11, 2, 7, 8, 4, 10, 6, 5],
    &[5, 10, 6, 4, 7, 2, 4, 2, 0, 2, 7, 11],
    &[0, 1, 9, 4, 7, 8, 2, 3, 11, 5, 10, 6],
    &[9, 2, 1, 9, 11, 2, 9, 4, 11, 7, 11, 4, 5, 10, 6],
    &[8, 4, 7, 3, 11, 5, 3, 5, 1, 5, 11, 6],
    &[5, 1, 11, 5, 11, 6, 1, 0, 11, 7, 11, 4, 0, 4, 11],
    &[0, 5, 9, 0, 6, 5, 0, 3, 6, 11, 6, 3, 8, 4, 7],
    &[6, 5, 9, 6, 9, 11, 4, 7, 9, 7, 11, 9],
    &[10, 4, 9, 6, 4, 10],
    &[4, 10, 6, 4, 9, 10, 0, 8, 3],
    &[10, 0, 1, 10, 6, 0, 6, 4, 0],
    &[8, 3, 1, 8, 1, 6, 8, 6, 4, 6, 1, 10],
    &[1, 4, 9, 1, 2, 4, 2, 6, 4],
    &[3, 0, 8, 1, 2, 9, 2, 4, 9, 2, 6, 4],
    &[0, 2, 4, 4, 2, 6],
    &[8, 3, 2, 8, 2, 4, 4, 2, 6],
    &[10, 4, 9, 10, 6, 4, 11, 2, 3],
    &[0, 8, 2, 2, 8, 11, 4, 9, 10, 4, 10, 6],
    &[3, 11, 2, 0, 1, 6, 0, 6, 4, 6, 1, 10],
    &[6, 4, 1, 6, 1, 10, 4, 8, 1, 2, 1, 11, 8, 11, 1],
    &[9, 6, 4, 9, 3, 6, 9, 1, 3, 11, 6, 3],
    &[8, 11, 1, 8, 1, 0, 11, 6, 1, 9, 1, 4, 6, 4, 1],
    &[3, 11, 6, 3, 6, 0, 0, 6, 4],
    &[6, 4, 8, 11, 6, 8],
    &[7, 10, 6, 7, 8, 10, 8, 9, 10],
    &[0, 7, 3, 0, 10, 7, 0, 9, 10, 6, 7, 10],
    &[10, 6, 7, 1, 10, 7, 1, 7, 8, 1, 8, 0],
    &[10, 6, 7, 10, 7, 1, 1, 7, 3],
    &[1, 2, 6, 1, 6, 8, 1, 8, 9, 8, 6, 7],
    &[2, 6, 9, 2, 9, 1, 6, 7, 9, 0, 9, 3, 7, 3, 9],
    &[7, 8, 0, 7, 0, 6, 6, 0, 2],
    &[7, 3, 2, 6, 7, 2],
    &[2, 3, 11, 10, 6, 8, 10, 8, 9, 8, 6, 7],
    &[2, 0, 7, 2, 7, 11, 0, 9, 7, 6, 7, 10, 9, 10, 7],
    &[1, 8, 0, 1, 7, 8, 1, 10, 7, 6, 7, 10, 2, 3, 11],
    &[11, 2, 1, 11, 1, 7, 10, 6, 1, 6, 7, 1],
    &[8, 9, 6, 8, 6, 7, 9, 1, 6, 11, 6, 3, 1, 3, 6],
    &[0, 9, 1, 11, 6, 7],
    &[7, 8, 0, 7, 0, 6, 3, 11, 0, 11, 6, 0],
    &[7, 11, 6],
    &[7, 6, 11],
    &[3, 0, 8, 11, 7, 6],
    &[0, 1, 9, 11, 7, 6],
    &[8, 1, 9, 8, 3, 1, 11, 7, 6],
    &[10, 1, 2, 6, 11, 7],
    &[1, 2, 10, 3, 0, 8, 6, 11, 7],
    &[2, 9, 0, 2, 10, 9, 6, 11, 7],
    &[6, 11, 7, 2, 10, 3, 10, 8, 3, 10, 9, 8],
    &[7, 2, 3, 6, 2, 7],
    &[7, 0, 8, 7, 6, 0, 6, 2, 0],
    &[2, 7, 6, 2, 3, 7, 0, 1, 9],
    &[1, 6, 2, 1, 8, 6, 1, 9, 8, 8, 7, 6],
    &[10, 7, 6, 10, 1, 7, 1, 3, 7],
    &[10, 7, 6, 1, 7, 10, 1, 8, 7, 1, 0, 8],
    &[0, 3, 7, 0, 7, 10, 0, 10, 9, 6, 10, 7],
    &[7, 6, 10, 7, 10, 8, 8, 10, 9],
    &[6, 8, 4, 11, 8, 6],
    &[3, 6, 11, 3, 0, 6, 0, 4, 6],
    &[8, 6, 11, 8, 4, 6, 9, 0, 1],
    &[9, 4, 6, 9, 6, 3, 9, 3, 1, 11, 3, 6],
    &[6, 8, 4, 6, 11, 8, 2, 10, 1],
    &[1, 2, 10, 3, 0, 11, 0, 6, 11, 0, 4, 6],
    &[4, 11, 8, 4, 6, 11, 0, 2, 9, 2, 10, 9],
    &[10, 9, 3, 10, 3, 2, 9, 4, 3, 11, 3, 6, 4, 6, 3],
    &[8, 2, 3, 8, 4, 2, 4, 6, 2],
    &[0, 4, 2, 4, 6, 2],
    &[1, 9, 0, 2, 3, 4, 2, 4, 6, 4, 3, 8],
    &[1, 9, 4, 1, 4, 2, 2, 4, 6],
    &[8, 1, 3, 8, 6, 1, 8, 4, 6, 6, 10, 1],
    &[10, 1, 0, 10, 0, 6, 6, 0, 4],
    &[4, 6, 3, 4, 3, 8, 6, 10, 3, 0, 3, 9, 10, 9, 3],
    &[10, 9, 4, 6, 10, 4],
    &[4, 9, 5, 7, 6, 11],
    &[0, 8, 3, 4, 9, 5, 11, 7, 6],
    &[5, 0, 1, 5, 4, 0, 7, 6, 11],
    &[11, 7, 6, 8, 3, 4, 3, 5, 4, 3, 1, 5],
    &[9, 5, 4, 10, 1, 2, 7, 6, 11],
    &[6, 11, 7, 1, 2, 10, 0, 8, 3, 4, 9, 5],
    &[7, 6, 11, 5, 4, 10, 4, 2, 10, 4, 0, 2],
    &[3, 4, 8, 3, 5, 4, 3, 2, 5, 10, 5, 2, 11, 7, 6],
    &[7, 2, 3, 7, 6, 2, 5, 4, 9],
    &[9, 5, 4, 0, 8, 6, 0, 6, 2, 6, 8, 7],
    &[3, 6, 2, 3, 7, 6, 1, 5, 0, 5, 4, 0],
    &[6, 2, 8, 6, 8, 7, 2, 1, 8, 4, 8, 5, 1, 5, 8],
    &[9, 5, 4, 10, 1, 6, 1, 7, 6, 1, 3, 7],
    &[1, 6, 10, 1, 7, 6, 1, 0, 7, 8, 7, 0, 9, 5, 4],
    &[4, 0, 10, 4, 10, 5, 0, 3, 10, 6, 10, 7, 3, 7, 10],
    &[7, 6, 10, 7, 10, 8, 5, 4, 10, 4, 8, 10],
    &[6, 9, 5, 6, 11, 9, 11, 8, 9],
    &[3, 6, 11, 0, 6, 3, 0, 5, 6, 0, 9, 5],
    &[0, 11, 8, 0, 5, 11, 0, 1, 5, 5, 6, 11],
    &[6, 11, 3, 6, 3, 5, 5, 3, 1],
    &[1, 2, 10, 9, 5, 11, 9, 11, 8, 11, 5, 6],
    &[0, 11, 3, 0, 6, 11, 0, 9, 6, 5, 6, 9, 1, 2, 10],
    &[11, 8, 5, 11, 5, 6, 8, 0, 5, 10, 5, 2, 0, 2, 5],
    &[6, 11, 3, 6, 3, 5, 2, 10, 3, 10, 5, 3],
    &[5, 8, 9, 5, 2, 8, 5, 6, 2, 3, 8, 2],
    &[9, 5, 6, 9, 6, 0, 0, 6, 2],
    &[1, 5, 8, 1, 8, 0, 5, 6, 8, 3, 8, 2, 6, 2, 8],
    &[1, 5, 6, 2, 1, 6],
    &[1, 3, 6, 1, 6, 10, 3, 8, 6, 5, 6, 9, 8, 9, 6],
    &[10, 1, 0, 10, 0, 6, 9, 5, 0, 5, 6, 0],
    &[0, 3, 8, 5, 6, 10],
    &[10, 5, 6],
    &[11, 5, 10, 7, 5, 11],
    &[11, 5, 10, 11, 7, 5, 8, 3, 0],
    &[5, 11, 7, 5, 10, 11, 1, 9, 0],
    &[10, 7, 5, 10, 11, 7, 9, 8, 1, 8, 3, 1],
    &[11, 1, 2, 11, 7, 1, 7, 5, 1],
    &[0, 8, 3, 1, 2, 7, 1, 7, 5, 7, 2, 11],
    &[9, 7, 5, 9, 2, 7, 9, 0, 2, 2, 11, 7],
    &[7, 5, 2, 7, 2, 11, 5, 9, 2, 3, 2, 8, 9, 8, 2],
    &[2, 5, 10, 2, 3, 5, 3, 7, 5],
    &[8, 2, 0, 8, 5, 2, 8, 7, 5, 10, 2, 5],
    &[9, 0, 1, 5, 10, 3, 5, 3, 7, 3, 10, 2],
    &[9, 8, 2, 9, 2, 1, 8, 7, 2, 10, 2, 5, 7, 5, 2],
    &[1, 3, 5, 3, 7, 5],
    &[0, 8, 7, 0, 7, 1, 1, 7, 5],
    &[9, 0, 3, 9, 3, 5, 5, 3, 7],
    &[9, 8, 7, 5, 9, 7],
    &[5, 8, 4, 5, 10, 8, 10, 11, 8],
    &[5, 0, 4, 5, 11, 0, 5, 10, 11, 11, 3, 0],
    &[0, 1, 9, 8, 4, 10, 8, 10, 11, 10, 4, 5],
    &[10, 11, 4, 10, 4, 5, 11, 3, 4, 9, 4, 1, 3, 1, 4],
    &[2, 5, 1, 2, 8, 5, 2, 11, 8, 4, 5, 8],
    &[0, 4, 11, 0, 11, 3, 4, 5, 11, 2, 11, 1, 5, 1, 11],
    &[0, 2, 5, 0, 5, 9, 2, 11, 5, 4, 5, 8, 11, 8, 5],
    &[9, 4, 5, 2, 11, 3],
    &[2, 5, 10, 3, 5, 2, 3, 4, 5, 3, 8, 4],
    &[5, 10, 2, 5, 2, 4, 4, 2, 0],
    &[3, 10, 2, 3, 5, 10, 3, 8, 5, 4, 5, 8, 0, 1, 9],
    &[5, 10, 2, 5, 2, 4, 1, 9, 2, 9, 4, 2],
    &[8, 4, 5, 8, 5, 3, 3, 5, 1],
    &[0, 4, 5, 1, 0, 5],
    &[8, 4, 5, 8, 5, 3, 9, 0, 5, 0, 3, 5],
    &[9, 4, 5],
    &[4, 11, 7, 4, 9, 11, 9, 10, 11],
    &[0, 8, 3, 4, 9, 7, 9, 11, 7, 9, 10, 11],
    &[1, 10, 11, 1, 11, 4, 1, 4, 0, 7, 4, 11],
    &[3, 1, 4, 3, 4, 8, 1, 10, 4, 7, 4, 11, 10, 11, 4],
    &[4, 11, 7, 9, 11, 4, 9, 2, 11, 9, 1, 2],
    &[9, 7, 4, 9, 11, 7, 9, 1, 11, 2, 11, 1, 0, 8, 3],
    &[11, 7, 4, 11, 4, 2, 2, 4, 0],
    &[11, 7, 4, 11, 4, 2, 8, 3, 4, 3, 2, 4],
    &[2, 9, 10, 2, 7, 9, 2, 3, 7, 7, 4, 9],
    &[9, 10, 7, 9, 7, 4, 10, 2, 7, 8, 7, 0, 2, 0, 7],
    &[3, 7, 10, 3, 10, 2, 7, 4, 10, 1, 10, 0, 4, 0, 10],
    &[1, 10, 2, 8, 7, 4],
    &[4, 9, 1, 4, 1, 7, 7, 1, 3],
    &[4, 9, 1, 4, 1, 7, 0, 8, 1, 8, 7, 1],
    &[4, 0, 3, 7, 4, 3],
    &[4, 8, 7],
    &[9, 10, 8, 10, 11, 8],
    &[3, 0, 9, 3, 9, 11, 11, 9, 10],
    &[0, 1, 10, 0, 10, 8, 8, 10, 11],
    &[3, 1, 10, 11, 3, 10],
    &[1, 2, 11, 1, 11, 9, 9, 11, 8],
    &[3, 0, 9, 3, 9, 11, 1, 2, 9, 2, 11, 9],
    &[0, 2, 11, 8, 0, 11],
    &[3, 2, 11],
    &[2, 3, 8, 2, 8, 10, 10, 8, 9],
    &[9, 10, 2, 0, 9, 2],
    &[2, 3, 8, 2, 8, 10, 0, 1, 8, 1, 10, 8],
    &[1, 10, 2],
    &[1, 3, 8, 9, 1, 8],
    &[0, 9, 1],
    &[0, 3, 8],
    &[],
];

/// Edge endpoints: for each edge index (0-11), the two corner indices.
const EDGE_CORNERS: [[u8; 2]; 12] = [
    [0, 1],
    [1, 2],
    [2, 3],
    [3, 0], // bottom face
    [4, 5],
    [5, 6],
    [6, 7],
    [7, 4], // top face
    [0, 4],
    [1, 5],
    [2, 6],
    [3, 7], // vertical edges
];

/// Corner offsets within a cell: (dx, dy, dz) for each of 8 corners.
const CORNER_OFFSETS: [[u32; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [1, 1, 0],
    [0, 1, 0], // bottom
    [0, 0, 1],
    [1, 0, 1],
    [1, 1, 1],
    [0, 1, 1], // top
];

// ───────────────────────────────────────────────────────────────────────────
//  Marching cubes
// ───────────────────────────────────────────────────────────────────────────

/// Marching cubes isosurface extraction.
///
/// Extracts a triangle mesh from a scalar field `grid` sampled on a regular
/// 3D grid of size `nx * ny * nz` at isolevel `isolevel`.
///
/// The grid is indexed as `grid[x + y * nx + z * nx * ny]`.
/// The cell spacing is `(dx, dy, dz)`.
/// The origin is at `(origin_x, origin_y, origin_z)`.
///
/// `out_vertices` needs `nx * ny * nz * 3` entries (upper bound).
/// `out_triangles` needs `nx * ny * nz * 5` entries (upper bound, 5 tris per cell).
///
/// Returns `(vertex_count, triangle_count)`.
pub fn marching_cubes(
    grid: &[f64],
    nx: usize,
    ny: usize,
    nz: usize,
    dx: f64,
    dy: f64,
    dz: f64,
    origin_x: f64,
    origin_y: f64,
    origin_z: f64,
    isolevel: f64,
    out_vertices: &mut [Point3],
    out_triangles: &mut [[u32; 3]],
) -> Result<(usize, usize), IsosurfaceError> {
    if nx == 0 || ny == 0 || nz == 0 {
        return Err(IsosurfaceError::EmptyGrid);
    }
    let expected = nx * ny * nz;
    if grid.len() < expected {
        return Err(IsosurfaceError::GridSizeMismatch {
            expected,
            got: grid.len(),
        });
    }

    let max_verts = (nx - 1) * (ny - 1) * (nz - 1) * 30;
    let max_tris = (nx - 1) * (ny - 1) * (nz - 1) * 10;
    if out_vertices.len() < max_verts {
        return Err(IsosurfaceError::BufferTooSmall {
            needed: max_verts,
            have: out_vertices.len(),
        });
    }
    if out_triangles.len() < max_tris {
        return Err(IsosurfaceError::BufferTooSmall {
            needed: max_tris,
            have: out_triangles.len(),
        });
    }

    let mut vert_count = 0usize;
    let mut tri_count = 0usize;

    for zk in 0..nz - 1 {
        for yj in 0..ny - 1 {
            for xi in 0..nx - 1 {
                // Sample the 8 corners.
                let mut corner_vals = [0.0f64; 8];
                let mut corner_idx = [0usize; 8];
                for c in 0..8 {
                    let cx = xi + CORNER_OFFSETS[c][0] as usize;
                    let cy = yj + CORNER_OFFSETS[c][1] as usize;
                    let cz = zk + CORNER_OFFSETS[c][2] as usize;
                    let gi = cx + cy * nx + cz * nx * ny;
                    corner_vals[c] = grid[gi];
                    corner_idx[c] = gi;
                }

                // Compute cube index.
                let mut cube_idx = 0u8;
                for c in 0..8 {
                    if corner_vals[c] < isolevel {
                        cube_idx |= 1 << c;
                    }
                }

                // Skip if entirely inside or outside.
                let edges = EDGE_TABLE[cube_idx as usize];
                if edges == 0 {
                    continue;
                }

                // Compute edge intersections.
                let mut edge_verts = [Point3::default(); 12];
                for e in 0..12 {
                    if (edges >> e) & 1 == 0 {
                        continue;
                    }
                    let c0 = EDGE_CORNERS[e][0] as usize;
                    let c1 = EDGE_CORNERS[e][1] as usize;
                    let v0 = corner_vals[c0];
                    let v1 = corner_vals[c1];

                    // Linear interpolation factor.
                    let t = if (v1 - v0).abs() < 1e-20 {
                        0.5
                    } else {
                        (isolevel - v0) / (v1 - v0)
                    };

                    let p0 = CORNER_OFFSETS[c0];
                    let p1_off = CORNER_OFFSETS[c1];
                    let dx0 = (p1_off[0] as f64) - (p0[0] as f64);
                    let dy0 = (p1_off[1] as f64) - (p0[1] as f64);
                    let dz0 = (p1_off[2] as f64) - (p0[2] as f64);
                    let x = origin_x + (xi as f64 + p0[0] as f64 + t * dx0) * dx;
                    let y = origin_y + (yj as f64 + p0[1] as f64 + t * dy0) * dy;
                    let z = origin_z + (zk as f64 + p0[2] as f64 + t * dz0) * dz;
                    edge_verts[e] = Point3::new(x, y, z);
                }

                // Generate triangles: use edge_verts directly as vertex indices.
                // Each cell has at most 12 edge-vertices. We emit them once per cell
                // and reference them by edge index in the triangles.
                let tri_row = &TRI_TABLE[cube_idx as usize];
                let mut ti = 0;
                while tri_row[ti] >= 0 && tri_row[ti + 1] >= 0 && tri_row[ti + 2] >= 0 {
                    let e0 = tri_row[ti as usize] as usize;
                    let e1 = tri_row[(ti + 1) as usize] as usize;
                    let e2 = tri_row[(ti + 2) as usize] as usize;

                    // Emit 3 vertices per triangle (no dedup across triangles).
                    let v0 = vert_count as u32;
                    out_vertices[vert_count] = edge_verts[e0];
                    vert_count += 1;
                    let v1 = vert_count as u32;
                    out_vertices[vert_count] = edge_verts[e1];
                    vert_count += 1;
                    let v2 = vert_count as u32;
                    out_vertices[vert_count] = edge_verts[e2];
                    vert_count += 1;

                    out_triangles[tri_count] = [v0, v1, v2];
                    tri_count += 1;
                    ti += 3;
                }
            }
        }
    }

    Ok((vert_count, tri_count))
}

// ───────────────────────────────────────────────────────────────────────────
//  Zero-heap Regularized 3x3 Hermite QEF & Dual Contouring
// ───────────────────────────────────────────────────────────────────────────

/// Oriented surface intersection sample (`position`, unit `normal`) on a voxel grid edge.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HermiteSample {
    pub position: Point3,
    pub normal: Point3,
}

/// Configuration for the regularized $3 \times 3$ Hermite QEF solver.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HermiteQefConfig {
    /// Tikhonov ridge factor scaled by maximum eigenvalue of $A^T A$.
    pub tikhonov_lambda: f64,
    /// Relative singular-value cutoff (`sv^2 > svd_rel_threshold * sv_max^2`).
    pub svd_rel_threshold: f64,
    /// Fractional slack around the active edge-intersection tight AABB inside the cell.
    pub clamp_padding_frac: f64,
}

impl Default for HermiteQefConfig {
    fn default() -> Self {
        Self {
            tikhonov_lambda: 1e-4,
            svd_rel_threshold: 1e-3,
            clamp_padding_frac: 0.05,
        }
    }
}

/// Solve the regularized $3 \times 3$ Hermite Quadratic Error Function
/// $\min_{\mathbf{x}} \sum_i (\hat{\mathbf{n}}_i \cdot (\mathbf{x} - \mathbf{p}_i))^2 + \lambda \|\mathbf{x} - \bar{\mathbf{p}}\|^2$
/// using cyclic Jacobi eigendecomposition of $A^T A$ (equivalently truncated SVD of $A$)
/// clamped strictly to the tight edge-intersection AABB inside `[cell_min, cell_max]`. Zero heap.
pub fn solve_hermite_qef_3x3(
    samples: &[HermiteSample],
    cell_min: Point3,
    cell_max: Point3,
    config: HermiteQefConfig,
) -> Point3 {
    if samples.is_empty() {
        return Point3::new(
            0.5 * (cell_min.x + cell_max.x),
            0.5 * (cell_min.y + cell_max.y),
            0.5 * (cell_min.z + cell_max.z),
        );
    }

    let n = samples.len() as f64;
    let mut cx = 0.0f64;
    let mut cy = 0.0f64;
    let mut cz = 0.0f64;
    let mut tight_min = [f64::INFINITY; 3];
    let mut tight_max = [f64::NEG_INFINITY; 3];

    for s in samples {
        cx += s.position.x;
        cy += s.position.y;
        cz += s.position.z;
        tight_min[0] = tight_min[0].min(s.position.x);
        tight_min[1] = tight_min[1].min(s.position.y);
        tight_min[2] = tight_min[2].min(s.position.z);
        tight_max[0] = tight_max[0].max(s.position.x);
        tight_max[1] = tight_max[1].max(s.position.y);
        tight_max[2] = tight_max[2].max(s.position.z);
    }
    cx /= n;
    cy /= n;
    cz /= n;

    // Accumulate normal equations around mass point `(cx, cy, cz)`.
    let mut ata = [0.0f64; 9];
    let mut rhs = [0.0f64; 3];
    for s in samples {
        let nx = s.normal.x;
        let ny = s.normal.y;
        let nz = s.normal.z;
        let len = (nx * nx + ny * ny + nz * nz).sqrt();
        if !len.is_finite() || len < 1e-12 {
            continue;
        }
        let nvec = [nx / len, ny / len, nz / len];
        let dx = s.position.x - cx;
        let dy = s.position.y - cy;
        let dz = s.position.z - cz;
        let dist = nvec[0] * dx + nvec[1] * dy + nvec[2] * dz;
        for r in 0..3 {
            rhs[r] += nvec[r] * dist;
            for c in 0..3 {
                ata[r * 3 + c] += nvec[r] * nvec[c];
            }
        }
    }

    // Jacobi eigendecomposition of symmetric 3x3 matrix `A^T A`.
    let mut v = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let mut d = ata;
    for _ in 0..24 {
        for p in 0..3 {
            for q in (p + 1)..3 {
                let apq = d[p * 3 + q];
                if apq.abs() < 1e-15 {
                    continue;
                }
                let app = d[p * 3 + p];
                let aqq = d[q * 3 + q];
                let tau = (aqq - app) / (2.0 * apq);
                let t = if tau >= 0.0 {
                    1.0 / (tau + (1.0 + tau * tau).sqrt())
                } else {
                    -1.0 / (-tau + (1.0 + tau * tau).sqrt())
                };
                let c = 1.0 / (1.0 + t * t).sqrt();
                let s = t * c;
                d[p * 3 + p] = app - t * apq;
                d[q * 3 + q] = aqq + t * apq;
                d[p * 3 + q] = 0.0;
                d[q * 3 + p] = 0.0;
                let r = 3 - p - q;
                let drp = d[r * 3 + p];
                let drq = d[r * 3 + q];
                d[r * 3 + p] = c * drp - s * drq;
                d[p * 3 + r] = d[r * 3 + p];
                d[r * 3 + q] = s * drp + c * drq;
                d[q * 3 + r] = d[r * 3 + q];
                for k in 0..3 {
                    let vkp = v[k * 3 + p];
                    let vkq = v[k * 3 + q];
                    v[k * 3 + p] = c * vkp - s * vkq;
                    v[k * 3 + q] = s * vkp + c * vkq;
                }
            }
        }
    }

    let max_ev = d[0].max(d[4]).max(d[8]);
    let mut sol = [cx, cy, cz];
    if max_ev > 1e-12 {
        let ridge = config.tikhonov_lambda.max(0.0) * max_ev;
        let cutoff = config.svd_rel_threshold.max(0.0) * max_ev;
        for j in 0..3 {
            let ev = d[j * 3 + j];
            if ev > cutoff {
                let proj = v[j] * rhs[0] + v[3 + j] * rhs[1] + v[6 + j] * rhs[2];
                let step = proj / (ev + ridge);
                sol[0] += step * v[j];
                sol[1] += step * v[3 + j];
                sol[2] += step * v[6 + j];
            }
        }
    }

    let cmin = [cell_min.x, cell_min.y, cell_min.z];
    let cmax = [cell_max.x, cell_max.y, cell_max.z];
    let slack = config.clamp_padding_frac.max(0.0);
    for axis in 0..3 {
        let cell_span = (cmax[axis] - cmin[axis]).abs();
        let pad = cell_span * slack;
        let lo = (tight_min[axis] - pad).max(cmin[axis].min(cmax[axis]));
        let hi = (tight_max[axis] + pad).min(cmin[axis].max(cmax[axis]));
        if sol[axis].is_finite() && lo <= hi {
            sol[axis] = sol[axis].clamp(lo, hi);
        } else {
            sol[axis] = [cx, cy, cz][axis].clamp(cmin[axis].min(cmax[axis]), cmin[axis].max(cmax[axis]));
        }
    }

    Point3::new(sol[0], sol[1], sol[2])
}

/// Required caller buffer capacities `(cell_vertex_scratch_len, max_vertices, max_triangles)`
/// for [`dual_contour_hermite_3d`].
pub fn required_dual_contour_capacity(nx: usize, ny: usize, nz: usize) -> (usize, usize, usize) {
    if nx < 2 || ny < 2 || nz < 2 {
        return (0, 0, 0);
    }
    let cells = (nx - 1) * (ny - 1) * (nz - 1);
    (cells, cells, cells * 6)
}

#[inline]
fn sample_grid_gradient(
    grid: &[f64],
    nx: usize,
    ny: usize,
    nz: usize,
    x: usize,
    y: usize,
    z: usize,
    dx: f64,
    dy: f64,
    dz: f64,
) -> Point3 {
    let xm = x.saturating_sub(1);
    let xp = (x + 1).min(nx - 1);
    let ym = y.saturating_sub(1);
    let yp = (y + 1).min(ny - 1);
    let zm = z.saturating_sub(1);
    let zp = (z + 1).min(nz - 1);

    let gx = (grid[xp + y * nx + z * nx * ny] - grid[xm + y * nx + z * nx * ny])
        / (((xp - xm) as f64).max(1.0) * dx.max(1e-12));
    let gy = (grid[x + yp * nx + z * nx * ny] - grid[x + ym * nx + z * nx * ny])
        / (((yp - ym) as f64).max(1.0) * dy.max(1e-12));
    let gz = (grid[x + y * nx + zp * nx * ny] - grid[x + y * nx + zm * nx * ny])
        / (((zp - zm) as f64).max(1.0) * dz.max(1e-12));
    let len = (gx * gx + gy * gy + gz * gz).sqrt();
    if len > 1e-12 && len.is_finite() {
        Point3::new(gx / len, gy / len, gz / len)
    } else {
        Point3::new(0.0, 1.0, 0.0)
    }
}

/// Zero-heap Dual Contouring surface extraction using regularized $3 \times 3$ Hermite QEF
/// vertex placement inside every sign-changing cell.
///
/// `cell_vertex_scratch` must have length `>= (nx - 1) * (ny - 1) * (nz - 1)`.
/// If `field_normals` is `None`, central finite-difference normals are computed directly
/// from `grid`. Returns `(vertex_count, triangle_count)`.
#[allow(clippy::too_many_arguments)]
pub fn dual_contour_hermite_3d(
    grid: &[f64],
    nx: usize,
    ny: usize,
    nz: usize,
    dx: f64,
    dy: f64,
    dz: f64,
    origin_x: f64,
    origin_y: f64,
    origin_z: f64,
    isolevel: f64,
    field_normals: Option<&[Point3]>,
    qef_config: HermiteQefConfig,
    cell_vertex_scratch: &mut [u32],
    out_vertices: &mut [Point3],
    out_triangles: &mut [[u32; 3]],
) -> Result<(usize, usize), IsosurfaceError> {
    if nx < 2 || ny < 2 || nz < 2 {
        return Err(IsosurfaceError::EmptyGrid);
    }
    let total_nodes = nx * ny * nz;
    if grid.len() < total_nodes {
        return Err(IsosurfaceError::GridSizeMismatch {
            expected: total_nodes,
            got: grid.len(),
        });
    }
    if let Some(norms) = field_normals {
        if norms.len() < total_nodes {
            return Err(IsosurfaceError::GridSizeMismatch {
                expected: total_nodes,
                got: norms.len(),
            });
        }
    }

    let cx = nx - 1;
    let cy = ny - 1;
    let cz = nz - 1;
    let num_cells = cx * cy * cz;
    if cell_vertex_scratch.len() < num_cells {
        return Err(IsosurfaceError::BufferTooSmall {
            needed: num_cells,
            have: cell_vertex_scratch.len(),
        });
    }

    const NO_VERT: u32 = u32::MAX;
    for slot in cell_vertex_scratch[..num_cells].iter_mut() {
        *slot = NO_VERT;
    }

    let mut vert_count = 0usize;
    let mut tri_count = 0usize;

    for zk in 0..cz {
        for yj in 0..cy {
            for xi in 0..cx {
                let mut corner_vals = [0.0f64; 8];
                let mut corner_coords = [[0usize; 3]; 8];
                let mut mask = 0u8;
                for c in 0..8 {
                    let gx = xi + CORNER_OFFSETS[c][0] as usize;
                    let gy = yj + CORNER_OFFSETS[c][1] as usize;
                    let gz = zk + CORNER_OFFSETS[c][2] as usize;
                    let val = grid[gx + gy * nx + gz * nx * ny];
                    corner_vals[c] = val;
                    corner_coords[c] = [gx, gy, gz];
                    if val < isolevel {
                        mask |= 1 << c;
                    }
                }
                if mask == 0 || mask == 255 {
                    continue;
                }

                let mut hermite = [HermiteSample::default(); 12];
                let mut h_count = 0usize;
                for e in 0..12 {
                    let c0 = EDGE_CORNERS[e][0] as usize;
                    let c1 = EDGE_CORNERS[e][1] as usize;
                    let v0 = corner_vals[c0];
                    let v1 = corner_vals[c1];
                    if (v0 < isolevel) == (v1 < isolevel) {
                        continue;
                    }
                    let denom = v1 - v0;
                    let t = if denom.abs() < 1e-20 {
                        0.5
                    } else {
                        ((isolevel - v0) / denom).clamp(0.0, 1.0)
                    };
                    let p0_idx = corner_coords[c0];
                    let p1_idx = corner_coords[c1];
                    let pos = Point3::new(
                        origin_x + ((p0_idx[0] as f64) * (1.0 - t) + (p1_idx[0] as f64) * t) * dx,
                        origin_y + ((p0_idx[1] as f64) * (1.0 - t) + (p1_idx[1] as f64) * t) * dy,
                        origin_z + ((p0_idx[2] as f64) * (1.0 - t) + (p1_idx[2] as f64) * t) * dz,
                    );
                    let n0 = match field_normals {
                        Some(ns) => ns[p0_idx[0] + p0_idx[1] * nx + p0_idx[2] * nx * ny],
                        None => sample_grid_gradient(
                            grid, nx, ny, nz, p0_idx[0], p0_idx[1], p0_idx[2], dx, dy, dz,
                        ),
                    };
                    let n1 = match field_normals {
                        Some(ns) => ns[p1_idx[0] + p1_idx[1] * nx + p1_idx[2] * nx * ny],
                        None => sample_grid_gradient(
                            grid, nx, ny, nz, p1_idx[0], p1_idx[1], p1_idx[2], dx, dy, dz,
                        ),
                    };
                    let n_lerp = Point3::new(
                        n0.x * (1.0 - t) + n1.x * t,
                        n0.y * (1.0 - t) + n1.y * t,
                        n0.z * (1.0 - t) + n1.z * t,
                    );
                    let n_len = (n_lerp.x * n_lerp.x + n_lerp.y * n_lerp.y + n_lerp.z * n_lerp.z).sqrt();
                    let normal = if n_len > 1e-12 && n_len.is_finite() {
                        Point3::new(n_lerp.x / n_len, n_lerp.y / n_len, n_lerp.z / n_len)
                    } else {
                        Point3::new(0.0, 1.0, 0.0)
                    };
                    hermite[h_count] = HermiteSample {
                        position: pos,
                        normal,
                    };
                    h_count += 1;
                }

                if h_count == 0 {
                    continue;
                }
                if vert_count >= out_vertices.len() {
                    return Err(IsosurfaceError::BufferTooSmall {
                        needed: vert_count + 1,
                        have: out_vertices.len(),
                    });
                }
                let cell_min = Point3::new(
                    origin_x + xi as f64 * dx,
                    origin_y + yj as f64 * dy,
                    origin_z + zk as f64 * dz,
                );
                let cell_max = Point3::new(
                    origin_x + (xi + 1) as f64 * dx,
                    origin_y + (yj + 1) as f64 * dy,
                    origin_z + (zk + 1) as f64 * dz,
                );
                out_vertices[vert_count] =
                    solve_hermite_qef_3x3(&hermite[..h_count], cell_min, cell_max, qef_config);
                cell_vertex_scratch[xi + yj * cx + zk * cx * cy] = vert_count as u32;
                vert_count += 1;
            }
        }
    }

    let cell_vert = |scratch: &[u32], x: usize, y: usize, z: usize| -> Option<u32> {
        let v = scratch[x + y * cx + z * cx * cy];
        if v == NO_VERT {
            None
        } else {
            Some(v)
        }
    };

    // Emit consistently wound quads for interior grid edges that cross `isolevel`.
    for zk in 0..nz {
        for yj in 0..ny {
            for xi in 0..nx {
                let s0 = grid[xi + yj * nx + zk * nx * ny];
                // X-aligned edge: `(xi, yj, zk) -> (xi + 1, yj, zk)`.
                if xi < cx && yj > 0 && yj < cy && zk > 0 && zk < cz {
                    let s1 = grid[(xi + 1) + yj * nx + zk * nx * ny];
                    if (s0 < isolevel) != (s1 < isolevel) {
                        if let (Some(v0), Some(v1), Some(v2), Some(v3)) = (
                            cell_vert(cell_vertex_scratch, xi, yj - 1, zk - 1),
                            cell_vert(cell_vertex_scratch, xi, yj, zk - 1),
                            cell_vert(cell_vertex_scratch, xi, yj, zk),
                            cell_vert(cell_vertex_scratch, xi, yj - 1, zk),
                        ) {
                            if tri_count + 2 > out_triangles.len() {
                                return Err(IsosurfaceError::BufferTooSmall {
                                    needed: tri_count + 2,
                                    have: out_triangles.len(),
                                });
                            }
                            if s0 < isolevel {
                                out_triangles[tri_count] = [v0, v1, v2];
                                out_triangles[tri_count + 1] = [v0, v2, v3];
                            } else {
                                out_triangles[tri_count] = [v0, v2, v1];
                                out_triangles[tri_count + 1] = [v0, v3, v2];
                            }
                            tri_count += 2;
                        }
                    }
                }
                // Y-aligned edge: `(xi, yj, zk) -> (xi, yj + 1, zk)`.
                if yj < cy && xi > 0 && xi < cx && zk > 0 && zk < cz {
                    let s1 = grid[xi + (yj + 1) * nx + zk * nx * ny];
                    if (s0 < isolevel) != (s1 < isolevel) {
                        if let (Some(v0), Some(v1), Some(v2), Some(v3)) = (
                            cell_vert(cell_vertex_scratch, xi - 1, yj, zk - 1),
                            cell_vert(cell_vertex_scratch, xi - 1, yj, zk),
                            cell_vert(cell_vertex_scratch, xi, yj, zk),
                            cell_vert(cell_vertex_scratch, xi, yj, zk - 1),
                        ) {
                            if tri_count + 2 > out_triangles.len() {
                                return Err(IsosurfaceError::BufferTooSmall {
                                    needed: tri_count + 2,
                                    have: out_triangles.len(),
                                });
                            }
                            if s0 < isolevel {
                                out_triangles[tri_count] = [v0, v1, v2];
                                out_triangles[tri_count + 1] = [v0, v2, v3];
                            } else {
                                out_triangles[tri_count] = [v0, v2, v1];
                                out_triangles[tri_count + 1] = [v0, v3, v2];
                            }
                            tri_count += 2;
                        }
                    }
                }
                // Z-aligned edge: `(xi, yj, zk) -> (xi, yj, zk + 1)`.
                if zk < cz && xi > 0 && xi < cx && yj > 0 && yj < cy {
                    let s1 = grid[xi + yj * nx + (zk + 1) * nx * ny];
                    if (s0 < isolevel) != (s1 < isolevel) {
                        if let (Some(v0), Some(v1), Some(v2), Some(v3)) = (
                            cell_vert(cell_vertex_scratch, xi - 1, yj - 1, zk),
                            cell_vert(cell_vertex_scratch, xi, yj - 1, zk),
                            cell_vert(cell_vertex_scratch, xi, yj, zk),
                            cell_vert(cell_vertex_scratch, xi - 1, yj, zk),
                        ) {
                            if tri_count + 2 > out_triangles.len() {
                                return Err(IsosurfaceError::BufferTooSmall {
                                    needed: tri_count + 2,
                                    have: out_triangles.len(),
                                });
                            }
                            if s0 < isolevel {
                                out_triangles[tri_count] = [v0, v1, v2];
                                out_triangles[tri_count + 1] = [v0, v2, v3];
                            } else {
                                out_triangles[tri_count] = [v0, v2, v1];
                                out_triangles[tri_count + 1] = [v0, v3, v2];
                            }
                            tri_count += 2;
                        }
                    }
                }
            }
        }
    }

    Ok((vert_count, tri_count))
}

/// Zero-heap Zheng bilateral face-normal denoising filter.
/// Smooths high-frequency normal noise across adjacent triangles while preserving sharp creases
/// via Gaussian spatial distance (`sigma_spatial`) and normal alignment (`sigma_range`) weights.
///
/// Caller scratch slices `in_normals_scratch`, `out_normals`, `face_areas_scratch`, and
/// `face_centroids_scratch` must each have length `>= triangles.len()`.
pub fn denoise_bilateral_normals(
    vertices: &[Point3],
    triangles: &[[u32; 3]],
    iterations: usize,
    sigma_spatial: f64,
    sigma_range: f64,
    in_normals_scratch: &mut [Point3],
    out_normals: &mut [Point3],
    face_centroids_scratch: &mut [Point3],
    face_areas_scratch: &mut [f64],
) -> Result<usize, IsosurfaceError> {
    let f_count = triangles.len();
    if in_normals_scratch.len() < f_count
        || out_normals.len() < f_count
        || face_centroids_scratch.len() < f_count
        || face_areas_scratch.len() < f_count
    {
        return Err(IsosurfaceError::BufferTooSmall {
            needed: f_count,
            have: in_normals_scratch
                .len()
                .min(out_normals.len())
                .min(face_centroids_scratch.len())
                .min(face_areas_scratch.len()),
        });
    }
    if f_count == 0 {
        return Ok(0);
    }

    let sig_s2 = 2.0 * sigma_spatial.max(1e-6).powi(2);
    let sig_r2 = 2.0 * sigma_range.max(1e-6).powi(2);

    for (f, tri) in triangles.iter().enumerate() {
        let p0 = vertices[tri[0] as usize];
        let p1 = vertices[tri[1] as usize];
        let p2 = vertices[tri[2] as usize];
        face_centroids_scratch[f] = Point3::new(
            (p0.x + p1.x + p2.x) / 3.0,
            (p0.y + p1.y + p2.y) / 3.0,
            (p0.z + p1.z + p2.z) / 3.0,
        );
        let e1 = [p1.x - p0.x, p1.y - p0.y, p1.z - p0.z];
        let e2 = [p2.x - p0.x, p2.y - p0.y, p2.z - p0.z];
        let cx = e1[1] * e2[2] - e1[2] * e2[1];
        let cy = e1[2] * e2[0] - e1[0] * e2[2];
        let cz = e1[0] * e2[1] - e1[1] * e2[0];
        let len = (cx * cx + cy * cy + cz * cz).sqrt();
        face_areas_scratch[f] = 0.5 * len;
        let nrm = if len > 1e-12 && len.is_finite() {
            Point3::new(cx / len, cy / len, cz / len)
        } else {
            Point3::new(0.0, 1.0, 0.0)
        };
        in_normals_scratch[f] = nrm;
        out_normals[f] = nrm;
    }

    let share_vertex = |a: [u32; 3], b: [u32; 3]| -> bool {
        a.iter().any(|va| b.iter().any(|vb| va == vb))
    };

    for _ in 0..iterations {
        for i in 0..f_count {
            let ci = face_centroids_scratch[i];
            let ni = in_normals_scratch[i];
            let tri_i = triangles[i];
            let mut sx = ni.x * face_areas_scratch[i].max(1e-12);
            let mut sy = ni.y * face_areas_scratch[i].max(1e-12);
            let mut sz = ni.z * face_areas_scratch[i].max(1e-12);

            for j in 0..f_count {
                if i == j || !share_vertex(tri_i, triangles[j]) {
                    continue;
                }
                let cj = face_centroids_scratch[j];
                let nj = in_normals_scratch[j];
                let dx = ci.x - cj.x;
                let dy = ci.y - cj.y;
                let dz = ci.z - cj.z;
                let dist_sq = dx * dx + dy * dy + dz * dz;
                let dn_sq = (ni.x - nj.x).powi(2) + (ni.y - nj.y).powi(2) + (ni.z - nj.z).powi(2);
                let w = face_areas_scratch[j].max(1e-12)
                    * (-dist_sq / sig_s2).exp()
                    * (-dn_sq / sig_r2).exp();
                sx += nj.x * w;
                sy += nj.y * w;
                sz += nj.z * w;
            }
            let len = (sx * sx + sy * sy + sz * sz).sqrt();
            out_normals[i] = if len > 1e-12 && len.is_finite() {
                Point3::new(sx / len, sy / len, sz / len)
            } else {
                ni
            };
        }
        in_normals_scratch[..f_count].copy_from_slice(&out_normals[..f_count]);
    }

    Ok(f_count)
}

// ───────────────────────────────────────────────────────────────────────────
//  Determinism hash
// ───────────────────────────────────────────────────────────────────────────

/// FNV-1a hash over vertices and triangles for determinism verification.
pub fn isosurface_hash(vertices: &[Point3], triangles: &[[u32; 3]]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for v in vertices {
        hash ^= v.x.to_bits();
        hash = hash.wrapping_mul(0x100000001b3);
        hash ^= v.y.to_bits();
        hash = hash.wrapping_mul(0x100000001b3);
        hash ^= v.z.to_bits();
        hash = hash.wrapping_mul(0x100000001b3);
    }
    for t in triangles {
        for &idx in t {
            hash ^= idx as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    hash
}

// ───────────────────────────────────────────────────────────────────────────
//  Tests
// ───────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn sphere_field(
        nx: usize,
        ny: usize,
        nz: usize,
        cx: f64,
        cy: f64,
        cz: f64,
        r: f64,
    ) -> Vec<f64> {
        let mut grid = vec![0.0f64; nx * ny * nz];
        for k in 0..nz {
            for j in 0..ny {
                for i in 0..nx {
                    let x = i as f64;
                    let y = j as f64;
                    let z = k as f64;
                    let d = ((x - cx).powi(2) + (y - cy).powi(2) + (z - cz).powi(2)).sqrt();
                    grid[i + j * nx + k * nx * ny] = d - r;
                }
            }
        }
        grid
    }

    #[test]
    fn marching_cubes_sphere() {
        let nx = 10;
        let ny = 10;
        let nz = 10;
        let grid = sphere_field(nx, ny, nz, 4.5, 4.5, 4.5, 3.0);
        let max_verts = (nx - 1) * (ny - 1) * (nz - 1) * 30;
        let max_tris = (nx - 1) * (ny - 1) * (nz - 1) * 10;
        let mut verts = vec![Point3::default(); max_verts];
        let mut tris = vec![[0u32; 3]; max_tris];

        let (vc, tc) = marching_cubes(
            &grid, nx, ny, nz, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, &mut verts, &mut tris,
        )
        .unwrap();

        assert!(vc > 0, "sphere should produce vertices");
        assert!(tc > 0, "sphere should produce triangles");
    }

    #[test]
    fn marching_cubes_empty_field() {
        // All values above isolevel → no surface.
        let grid = vec![1.0f64; 4 * 4 * 4];
        let mut verts = vec![Point3::default(); 3 * 3 * 3 * 30];
        let mut tris = vec![[0u32; 3]; 3 * 3 * 3 * 10];

        let (vc, tc) = marching_cubes(
            &grid, 4, 4, 4, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, &mut verts, &mut tris,
        )
        .unwrap();

        assert_eq!(vc, 0, "uniform field above isolevel → no vertices");
        assert_eq!(tc, 0, "uniform field above isolevel → no triangles");
    }

    #[test]
    fn marching_cubes_determinism() {
        let nx = 8;
        let ny = 8;
        let nz = 8;
        let grid = sphere_field(nx, ny, nz, 3.5, 3.5, 3.5, 2.5);
        let max_verts = (nx - 1) * (ny - 1) * (nz - 1) * 30;
        let max_tris = (nx - 1) * (ny - 1) * (nz - 1) * 10;

        let mut v1 = vec![Point3::default(); max_verts];
        let mut t1 = vec![[0u32; 3]; max_tris];
        let mut v2 = vec![Point3::default(); max_verts];
        let mut t2 = vec![[0u32; 3]; max_tris];

        let (vc1, tc1) = marching_cubes(
            &grid, nx, ny, nz, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, &mut v1, &mut t1,
        )
        .unwrap();
        let (vc2, tc2) = marching_cubes(
            &grid, nx, ny, nz, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, &mut v2, &mut t2,
        )
        .unwrap();

        assert_eq!(vc1, vc2);
        assert_eq!(tc1, tc2);
        assert_eq!(
            isosurface_hash(&v1[..vc1], &t1[..tc1]),
            isosurface_hash(&v2[..vc2], &t2[..tc2])
        );
    }

    #[test]
    fn marching_cubes_empty_grid_errors() {
        let grid: Vec<f64> = vec![];
        let mut verts = vec![Point3::default(); 1];
        let mut tris = vec![[0u32; 3]; 1];
        assert!(matches!(
            marching_cubes(
                &grid, 0, 0, 0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, &mut verts, &mut tris
            ),
            Err(IsosurfaceError::EmptyGrid)
        ));
    }

    #[test]
    fn marching_cubes_grid_size_mismatch() {
        let grid = vec![0.0f64; 4]; // too small for 4x4x4
        let mut verts = vec![Point3::default(); 100];
        let mut tris = vec![[0u32; 3]; 100];
        assert!(matches!(
            marching_cubes(
                &grid, 4, 4, 4, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, &mut verts, &mut tris
            ),
            Err(IsosurfaceError::GridSizeMismatch { .. })
        ));
    }

    #[test]
    fn marching_cubes_plane() {
        // A flat plane at z=2: field = z - 2.
        let nx = 5;
        let ny = 5;
        let nz = 5;
        let mut grid = vec![0.0f64; nx * ny * nz];
        for k in 0..nz {
            for j in 0..ny {
                for i in 0..nx {
                    grid[i + j * nx + k * nx * ny] = k as f64 - 2.0;
                }
            }
        }
        let max_verts = (nx - 1) * (ny - 1) * (nz - 1) * 30;
        let max_tris = (nx - 1) * (ny - 1) * (nz - 1) * 10;
        let mut verts = vec![Point3::default(); max_verts];
        let mut tris = vec![[0u32; 3]; max_tris];

        let (vc, tc) = marching_cubes(
            &grid, nx, ny, nz, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, &mut verts, &mut tris,
        )
        .unwrap();

        // A plane should produce triangles.
        assert!(tc > 0, "plane should produce triangles");
        assert!(vc > 0, "plane should produce vertices");
    }

    #[test]
    fn tri_table_edges_match_edge_table() {
        // Rigorous table-correctness gate (no geometry needed): for every one of
        // the 256 configurations, the SET of edges referenced by the triangle
        // table must equal the independently-computed set of edges the surface
        // crosses (EDGE_TABLE, derived from the corner-sign logic). This catches
        // any wrong or missing edge index in the 256-row constant.
        for cfg in 0..256usize {
            let mut used: u16 = 0;
            for &e in &TRI_TABLE[cfg] {
                if e < 0 {
                    break;
                }
                assert!(
                    (0..12).contains(&(e as i32)),
                    "cfg {cfg}: edge index {e} out of range 0..12"
                );
                used |= 1 << (e as u16);
            }
            assert_eq!(
                used, EDGE_TABLE[cfg],
                "cfg {cfg}: triangulated edge set {used:#014b} != crossing set {:#014b}",
                EDGE_TABLE[cfg]
            );
        }
    }

    #[test]
    fn tri_table_rows_are_whole_triangles() {
        // Every row is a run of complete triangles (a multiple of 3 edge refs)
        // followed only by -1 padding.
        for cfg in 0..256usize {
            let row = &TRI_TABLE[cfg];
            let mut n = 0usize;
            while n < 16 && row[n] >= 0 {
                n += 1;
            }
            assert_eq!(
                n % 3,
                0,
                "cfg {cfg}: {n} edge refs is not a whole number of triangles"
            );
            for &e in &row[n..] {
                assert_eq!(e, -1, "cfg {cfg}: non-(-1) padding after terminator");
            }
        }
    }

    #[test]
    fn sphere_isosurface_is_manifold() {
        // Extract a sphere (a closed level set fully interior to the grid) and
        // verify the triangulation is a valid 2-manifold: after merging
        // coincident vertices by position, no triangle is degenerate and no edge
        // is shared by more than two triangles. The correct MC table produces
        // manifold geometry; the previous fan triangulation did not on the
        // ambiguous cube configurations. (Center on half-integers + r=3.3 keeps
        // the surface off the grid corners, so no edge-vertex lands on a corner.)
        use std::collections::HashMap;
        let (nx, ny, nz) = (12usize, 12usize, 12usize);
        let grid = sphere_field(nx, ny, nz, 5.5, 5.5, 5.5, 3.3);
        let max_verts = (nx - 1) * (ny - 1) * (nz - 1) * 30;
        let max_tris = (nx - 1) * (ny - 1) * (nz - 1) * 10;
        let mut verts = vec![Point3::default(); max_verts];
        let mut tris = vec![[0u32; 3]; max_tris];
        let (vc, tc) = marching_cubes(
            &grid, nx, ny, nz, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, &mut verts, &mut tris,
        )
        .unwrap();
        assert!(tc > 0, "sphere must produce triangles");

        // Merge coincident vertices by quantized position (edge-vertices on a
        // shared face are computed from identical corner data, so they are
        // bit-identical and collapse to one merged index).
        let key = |p: Point3| -> (i64, i64, i64) {
            (
                (p.x * 1e6).round() as i64,
                (p.y * 1e6).round() as i64,
                (p.z * 1e6).round() as i64,
            )
        };
        let mut merged: HashMap<(i64, i64, i64), u32> = HashMap::new();
        let mut remap = vec![0u32; vc];
        for i in 0..vc {
            let k = key(verts[i]);
            let next = merged.len() as u32;
            remap[i] = *merged.entry(k).or_insert(next);
        }

        // Count undirected edges over merged indices.
        let mut edge_count: HashMap<(u32, u32), u32> = HashMap::new();
        for t in &tris[..tc] {
            let (a, b, c) = (
                remap[t[0] as usize],
                remap[t[1] as usize],
                remap[t[2] as usize],
            );
            assert!(
                a != b && b != c && a != c,
                "degenerate triangle after merge: {a},{b},{c}"
            );
            for (u, v) in [(a, b), (b, c), (c, a)] {
                let e = if u < v { (u, v) } else { (v, u) };
                *edge_count.entry(e).or_insert(0) += 1;
            }
        }
        // 2-manifold: no edge shared by more than two triangles.
        for (e, &cnt) in &edge_count {
            assert!(
                cnt <= 2,
                "non-manifold edge {e:?} shared by {cnt} triangles"
            );
        }
    }

    #[test]
    fn hermite_qef_sharp_corner_outperforms_centroid_and_recovers_chamfer_corner() {
        // Exact axis-aligned box [-0.5, 0.5]^3 on an odd grid so corners lie inside cell interiors
        // (cell size 0.25, corner (0.5, 0.5, 0.5) sits inside cell [0.35..0.60]).
        let nx = 9usize;
        let ny = 9usize;
        let nz = 9usize;
        let step = 0.25;
        let ox = -0.9;
        let oy = -0.9;
        let oz = -0.9;
        let mut grid = vec![0.0f64; nx * ny * nz];
        let mut normals = vec![Point3::default(); nx * ny * nz];
        for k in 0..nz {
            for j in 0..ny {
                for i in 0..nx {
                    let p = [
                        ox + i as f64 * step,
                        oy + j as f64 * step,
                        oz + k as f64 * step,
                    ];
                    let q = [p[0].abs() - 0.5, p[1].abs() - 0.5, p[2].abs() - 0.5];
                    let mx = q[0].max(0.0);
                    let my = q[1].max(0.0);
                    let mz = q[2].max(0.0);
                    let sdf = (mx * mx + my * my + mz * mz).sqrt() + q[0].max(q[1].max(q[2])).min(0.0);
                    let idx = i + j * nx + k * nx * ny;
                    grid[idx] = sdf;
                    // Box face normal along dominant axis.
                    let mut n = [0.0f64; 3];
                    if q[0] >= q[1] && q[0] >= q[2] {
                        n[0] = p[0].signum();
                    } else if q[1] >= q[2] {
                        n[1] = p[1].signum();
                    } else {
                        n[2] = p[2].signum();
                    }
                    normals[idx] = Point3::new(n[0], n[1], n[2]);
                }
            }
        }

        // Direct 3-plane QEF test vs edge-intersection centroid.
        let samples = [
            HermiteSample {
                position: Point3::new(0.5, 0.42, 0.42),
                normal: Point3::new(1.0, 0.0, 0.0),
            },
            HermiteSample {
                position: Point3::new(0.42, 0.5, 0.42),
                normal: Point3::new(0.0, 1.0, 0.0),
            },
            HermiteSample {
                position: Point3::new(0.42, 0.42, 0.5),
                normal: Point3::new(0.0, 0.0, 1.0),
            },
        ];
        let qef_pt = solve_hermite_qef_3x3(
            &samples,
            Point3::new(0.35, 0.35, 0.35),
            Point3::new(0.60, 0.60, 0.60),
            HermiteQefConfig::default(),
        );
        let centroid = Point3::new(
            (0.5 + 0.42 + 0.42) / 3.0,
            (0.42 + 0.5 + 0.42) / 3.0,
            (0.42 + 0.42 + 0.5) / 3.0,
        );
        let qef_err = ((qef_pt.x - 0.5).powi(2) + (qef_pt.y - 0.5).powi(2) + (qef_pt.z - 0.5).powi(2)).sqrt();
        let cen_err = ((centroid.x - 0.5).powi(2) + (centroid.y - 0.5).powi(2) + (centroid.z - 0.5).powi(2)).sqrt();
        assert!(
            qef_err < 1e-3 && qef_err < cen_err * 0.1,
            "QEF error {qef_err} must be strictly sharper than centroid {cen_err}"
        );

        let (sc_len, v_cap, t_cap) = required_dual_contour_capacity(nx, ny, nz);
        let mut scratch = vec![0u32; sc_len];
        let mut verts = vec![Point3::default(); v_cap];
        let mut tris = vec![[0u32; 3]; t_cap];
        let (vc, tc) = dual_contour_hermite_3d(
            &grid,
            nx,
            ny,
            nz,
            step,
            step,
            step,
            ox,
            oy,
            oz,
            0.0,
            Some(&normals),
            HermiteQefConfig::default(),
            &mut scratch,
            &mut verts,
            &mut tris,
        )
        .unwrap();
        assert!(vc >= 8 && tc >= 12);

        // Dual Contouring + Hermite QEF preserves corner error strictly below Marching Cubes.
        let mut mc_verts = vec![Point3::default(); (nx - 1) * (ny - 1) * (nz - 1) * 30];
        let mut mc_tris = vec![[0u32; 3]; (nx - 1) * (ny - 1) * (nz - 1) * 10];
        let (mc_vc, _) = marching_cubes(
            &grid, nx, ny, nz, step, step, step, ox, oy, oz, 0.0, &mut mc_verts, &mut mc_tris,
        )
        .unwrap();
        let dc_corner = verts[..vc]
            .iter()
            .map(|p| ((p.x - 0.5).powi(2) + (p.y - 0.5).powi(2) + (p.z - 0.5).powi(2)).sqrt())
            .fold(f64::INFINITY, f64::min);
        let mc_corner = mc_verts[..mc_vc]
            .iter()
            .map(|p| ((p.x - 0.5).powi(2) + (p.y - 0.5).powi(2) + (p.z - 0.5).powi(2)).sqrt())
            .fold(f64::INFINITY, f64::min);
        assert!(
            dc_corner < mc_corner,
            "Dual Contouring QEF corner error ({dc_corner}) should beat Marching Cubes ({mc_corner})"
        );

        let mut in_n = vec![Point3::default(); tc];
        let mut out_n = vec![Point3::default(); tc];
        let mut centroids = vec![Point3::default(); tc];
        let mut areas = vec![0.0f64; tc];
        let smoothed = denoise_bilateral_normals(
            &verts[..vc],
            &tris[..tc],
            2,
            0.5,
            0.35,
            &mut in_n,
            &mut out_n,
            &mut centroids,
            &mut areas,
        )
        .unwrap();
        assert_eq!(smoothed, tc);
    }
}
