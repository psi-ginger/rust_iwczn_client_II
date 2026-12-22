//! Step 9.1: the camera — focus tile → view centre + `(rx, ry)` dot offset
//! (`WO-9.1.md` §4 D2/D5, §6 T9.1-1 … T9.1-5).
//!
//! Phase IV charter **Q4** pinned the anchor at zero (`SCREEN_RX`/`SCREEN_RY`,
//! `present.rs:43-45`). This module lifts that anchor: the camera is a pure
//! function of the focus tile, and `(0, 0)` is what it returns *whenever the
//! view is centred on its focus* — Q4 generalised, not discarded
//! (`CommonLogic.h:837`, `Client.cpp:1005`).
//!
//! ## Format of record (every citation re-read against `GoonZu_Source/`)
//!
//! | Legacy fact | Citation |
//! |---|---|
//! | Setter / getter | `Client.h:1071` `SetScreenRXY` / `Client.h:1077` `GetScreenRX` |
//! | Base-class default is **0** | `CommonLogic.h:837-838` |
//! | `siRX = siRY = 0` (the Q4 anchor) | `Client.cpp:1005` |
//! | View-centre tile state | `Map-Client.cpp:82` — `VirtualMapX = VirtualMapY = 0` |
//! | Camera recomputed from a focus tile | `Client.cpp:4510-4515` → `:4527` |
//! | World dot of a tile | `MapCommon.cpp:751-755` (`GetXYDotFromXYCord`) |
//! | tile → screen | `Map-Client.cpp:175-180` (`TransFromRealDotToScreenDot`) |
//! | screen → tile | `Map-Client.cpp:183-188` (`TransFromScreenToRealXY`) |
//! | Map-edge bound on the view centre | `Map-Client.cpp:233` (`IsInScreenTile`) |
//! | In-map gate | `map.cpp:224-228` (`IsInMapArea`) |
//! | Tile half-sizes | `map.h:33-36` (`MAP_TILE_XSIZE_HALF = 40`, `MAP_TILE_YSIZE_HALF = 20`) |
//!
//! **Load-bearing derivation.** `Client.cpp:4513-4515` reads
//! `GetXYDotFromXYCord(VirtualMapX, VirtualMapY, centerx, centery)` and then
//! `rx = dstscreenx - centerx` — both sides are **world dots**
//! (`MapCommon.cpp:751-755`: `centerx = x*40 - y*40`, `centery = y*20 + x*20`).
//! Substituting the focus tile for the desired camera dot and adding back the
//! screen mid-term of `TransFromRealDotToScreenDot` (`Map-Client.cpp:178-179`)
//! gives exactly `screen_dot(focus) - screen_centre`, which is what
//! [`camera_offset`] computes term for term:
//!
//! ```text
//! rx = realx + mid_x + (-VirtualMapX*40 + VirtualMapY*40) - mid_x
//!    = (fx*40 - fy*40) + (-cx*40 + cy*40)          (Map-Client.cpp:178)
//! ry = realy + mid_y + (-VirtualMapY*20 - VirtualMapX*20) - mid_y
//!    = (fy*20 + fx*20) + (-cy*20 - cx*20)          (Map-Client.cpp:179)
//! ```
//!
//! The offset therefore carries the legacy view-centre terms **verbatim and
//! signed as written** (T9.1-3), moves by exactly the legacy one-tile world
//! dot delta when the focus moves one tile (T9.1-2), and is `(0, 0)` when
//! focus == view centre (T9.1-1).

use thiserror::Error;

use super::screen::{ScreenGeometry, MAP_TILE_XSIZE_HALF, MAP_TILE_YSIZE_HALF};
use crate::input::screen::is_in_map_area;

/// Why the camera refused an input (P3-2 typed refusal — never a panic,
/// never a silent partial offset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CameraError {
    /// The focus tile fails `IsInMapArea` (`map.cpp:224-228`).
    #[error(
        "focus tile ({x}, {y}) is outside the map {map_x} x {map_y} (IsInMapArea, map.cpp:224-228)"
    )]
    FocusOutsideMap {
        /// The offending focus x.
        x: i32,
        /// The offending focus y.
        y: i32,
        /// Map width the gate was evaluated against.
        map_x: i32,
        /// Map height the gate was evaluated against.
        map_y: i32,
    },

    /// The view centre fails `IsInMapArea` (`map.cpp:224-228`).
    #[error(
        "view centre ({x}, {y}) is outside the map {map_x} x {map_y} (IsInMapArea, map.cpp:224-228)"
    )]
    ViewCenterOutsideMap {
        /// The offending centre x.
        x: i32,
        /// The offending centre y.
        y: i32,
        /// Map width the gate was evaluated against.
        map_x: i32,
        /// Map height the gate was evaluated against.
        map_y: i32,
    },

    /// A map dimension is outside `cltMapHeader`'s `SHORT` range
    /// (`map.h:182`): no tile coordinate inside it can be addressed, so
    /// every later multiply is bounded only after this gate.
    #[error("map {axis} {value} is outside the cltMapHeader SHORT range (map.h:182)")]
    MapDimensionOutOfRange {
        /// The offending header field name.
        axis: &'static str,
        /// The offending value.
        value: i32,
    },

    /// `[half_size, map_size - half_size]` is empty — the map cannot hold
    /// the view (`siClientScreenHalfSize`, `Client.cpp:3206-3208`).
    #[error(
        "map {map_x} x {map_y} cannot hold a view of half {half} tiles (no centre in [half, map - half])"
    )]
    MapSmallerThanView {
        /// Map width.
        map_x: i32,
        /// Map height.
        map_y: i32,
        /// The view half-size in tiles.
        half: i32,
    },
}

/// Validates both map dimensions against `cltMapHeader`'s `SHORT` range
/// (`map.h:182`), so the multiplications below are bounded for **every**
/// caller-supplied input — the camera is total, never a panic (P3-2).
fn checked_map_size(map_size: (i32, i32)) -> Result<(), CameraError> {
    for (axis, value) in [("MapXsize", map_size.0), ("MapYsize", map_size.1)] {
        if !(0..=i32::from(i16::MAX)).contains(&value) {
            return Err(CameraError::MapDimensionOutOfRange { axis, value });
        }
    }
    Ok(())
}

/// The view centre of a focus tile, bound to `[half_size, map_size -
/// half_size]` **by name** (T9.1-5).
///
/// `Map-Client.cpp:233` is legacy's map-edge bound on the view centre
/// (`IsInScreenTile` accepts `x` in `[VirtualMapX - siClientScreenHalfSize,
/// VirtualMapX + siClientScreenHalfSize)`); read as a bound on the centre
/// itself it is the interval `[half, map - half]`, applied here as an
/// explicit clamp so a focus tile at or past the border keeps the drawn
/// window inside the map. The clamp is a named call, never a silent side
/// effect: the composed camera calls it first and the offset is derived
/// from its result.
///
/// # Errors
///
/// [`CameraError::MapDimensionOutOfRange`] for a `SHORT`-impossible map, and
/// [`CameraError::MapSmallerThanView`] when the interval is empty (a map
/// narrower than `2 * half_size` has no such centre).
pub fn clamp_view_center(
    focus: (i32, i32),
    map_size: (i32, i32),
    geometry: &ScreenGeometry,
) -> Result<(i32, i32), CameraError> {
    checked_map_size(map_size)?;
    let half = geometry.half_size;
    let (low_x, high_x) = (half, map_size.0.saturating_sub(half));
    let (low_y, high_y) = (half, map_size.1.saturating_sub(half));
    if low_x > high_x || low_y > high_y {
        return Err(CameraError::MapSmallerThanView {
            map_x: map_size.0,
            map_y: map_size.1,
            half,
        });
    }
    // `clamp` panics only when low > high — excluded immediately above.
    Ok((focus.0.clamp(low_x, high_x), focus.1.clamp(low_y, high_y)))
}

/// The camera offset `(rx, ry)` for a focus tile — the port's
/// `GetScreenRX()` / `GetScreenRY()` (`Client.h:1071-1078`), computed term
/// for term from the legacy derivation (D2).
///
/// Inputs are exactly the work order's four: the focus tile, the view-centre
/// tile, the map size and the screen geometry. The view centre is taken **as
/// given** — callers compose [`clamp_view_center`] first (the render loop in
/// `super::window` does), which keeps the identity of T9.1-1 unconditional:
/// focus == view centre ⇒ `(0, 0)`, at the map edge exactly as at its middle.
///
/// # Errors
///
/// [`CameraError::FocusOutsideMap`] / [`CameraError::ViewCenterOutsideMap`]
/// when either tile fails `IsInMapArea` (`map.cpp:224-228`), and
/// [`CameraError::MapDimensionOutOfRange`] for a `SHORT`-impossible map —
/// each by name, never a panic (P3-2).
pub fn camera_offset(
    focus_tile: (i32, i32),
    view_center: (i32, i32),
    map_size: (i32, i32),
    geometry: &ScreenGeometry,
) -> Result<(i32, i32), CameraError> {
    checked_map_size(map_size)?;
    if !is_in_map_area(focus_tile.0, focus_tile.1, map_size.0, map_size.1) {
        return Err(CameraError::FocusOutsideMap {
            x: focus_tile.0,
            y: focus_tile.1,
            map_x: map_size.0,
            map_y: map_size.1,
        });
    }
    if !is_in_map_area(view_center.0, view_center.1, map_size.0, map_size.1) {
        return Err(CameraError::ViewCenterOutsideMap {
            x: view_center.0,
            y: view_center.1,
            map_x: map_size.0,
            map_y: map_size.1,
        });
    }

    let screen = geometry.screen_rect();
    let mid_x = screen.left + (screen.right - screen.left + 1) / 2;
    let mid_y = screen.top + (screen.bottom - screen.top + 1) / 2;

    // The focus tile's world dot (`GetXYDotFromXYCord`, MapCommon.cpp:751-755).
    let real_x = focus_tile.0 * MAP_TILE_XSIZE_HALF - focus_tile.1 * MAP_TILE_XSIZE_HALF;
    let real_y = focus_tile.1 * MAP_TILE_YSIZE_HALF + focus_tile.0 * MAP_TILE_YSIZE_HALF;

    // `TransFromRealDotToScreenDot`, term for term (Map-Client.cpp:178-179):
    // the two view-centre terms keep legacy's sign and order.
    let screen_x = real_x
        + mid_x
        + (-view_center.0 * MAP_TILE_XSIZE_HALF + view_center.1 * MAP_TILE_XSIZE_HALF);
    let screen_y = real_y
        + mid_y
        + (-view_center.1 * MAP_TILE_YSIZE_HALF - view_center.0 * MAP_TILE_YSIZE_HALF);

    // `rx = dstscreenx - centerx` (Client.cpp:4514-4515): where the focus
    // tile lands, measured from where the view centre tile lands — the
    // screen centre (`mapdraw.cpp:39-49`).
    Ok((screen_x - mid_x, screen_y - mid_y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::screen::{draw_center_xy, ScreenMode, ScreenRect};
    use crate::input::screen::screen_to_tile;
    use std::collections::BTreeSet;

    /// The gate geometry: mode 800x600 windowed, half 14
    /// (`Client.cpp:3206-3208`).
    fn geom() -> ScreenGeometry {
        ScreenMode::Mode800x600.backbuffer(false)
    }

    /// The gate map size — the same 64x64 the demo scene builds
    /// (`window.rs` `synthetic_demo_map`).
    const MAP: (i32, i32) = (64, 64);

    /// T9.1-1 — focus tile == view-centre tile ⇒ `(rx, ry) == (0, 0)`.
    ///
    /// The Phase IV Q4 anchor (`Client.cpp:1005` `siRX = siRY = 0`,
    /// `CommonLogic.h:837` base-class default) is *generalised*: it is no
    /// longer a constant, it is what the camera returns whenever the view
    /// is centred on its focus — at the map edge (0, 0)/(63, 63) exactly as
    /// at the middle (32, 32).
    #[test]
    fn camera_offset_is_zero_at_the_view_center() {
        let g = geom();
        // Representative centres: middle, clamp bounds, corners, off-diagonal.
        for center in [(32, 32), (14, 14), (50, 50), (0, 0), (63, 63), (7, 41)] {
            assert_eq!(
                camera_offset(center, center, MAP, &g),
                Ok((0, 0)),
                "focus tile == view-centre tile ⇒ (rx, ry) == (0, 0) \
                 (Client.cpp:1005, CommonLogic.h:837) at {center:?}"
            );
        }
        // And the identity holds for every interior centre of the gate map.
        for cy in 14..50 {
            for cx in 14..50 {
                assert_eq!(
                    camera_offset((cx, cy), (cx, cy), MAP, &g),
                    Ok((0, 0)),
                    "identity at the view centre ({cx}, {cy})"
                );
            }
        }
    }

    /// T9.1-2 — one tile of focus movement changes `(rx, ry)` by exactly the
    /// legacy one-tile world dot delta, and the offset is a function of the
    /// focus tile, never a constant.
    ///
    /// Deltas are `GetXYDotFromXYCord`'s (`MapCommon.cpp:751-755`): `+x`
    /// step → `(+40, +20)`, `+y` step → `(-40, +20)` (`map.h:34,36`).
    #[test]
    fn camera_offset_follows_the_focus_tile() {
        let g = geom();
        let center = (32, 32);
        let base = camera_offset(center, center, MAP, &g).expect("the centre tile is in-map");
        assert_eq!(
            base,
            (0, 0),
            "the anchored view is the Q4 (0, 0) — the reference every step is measured from"
        );

        let step_x = camera_offset((33, 32), center, MAP, &g).expect("in-map focus");
        assert_eq!(
            step_x,
            (MAP_TILE_XSIZE_HALF, MAP_TILE_YSIZE_HALF),
            "one +x tile step moves the offset by the legacy dot delta \
             (MapCommon.cpp:751-752: +40, +20)"
        );
        let step_y = camera_offset((32, 33), center, MAP, &g).expect("in-map focus");
        assert_eq!(
            step_y,
            (-MAP_TILE_XSIZE_HALF, MAP_TILE_YSIZE_HALF),
            "one +y tile step moves the offset by the legacy dot delta \
             (MapCommon.cpp:754-755: -40, +20)"
        );

        // Never a constant: every focus tile of the gate map yields its own
        // offset (sum/difference of the two deltas is injective in (x, y)),
        // so no hard-coded (rx, ry) — Q4 smuggled back — can pass.
        let mut seen = BTreeSet::new();
        for ty in 0..MAP.1 {
            for tx in 0..MAP.0 {
                seen.insert(
                    camera_offset((tx, ty), center, MAP, &g)
                        .expect("every gate-map tile is in-map"),
                );
            }
        }
        assert_eq!(
            seen.len() as i32,
            MAP.0 * MAP.1,
            "one distinct offset per focus tile — the offset is a function of the focus tile"
        );
    }

    /// T9.1-3 — term-for-term equality with
    /// `TransFromRealDotToScreenDot` (`Map-Client.cpp:178-179`):
    /// `+(-VirtualMapX*MAP_TILE_XSIZE_HALF + VirtualMapY*MAP_TILE_XSIZE_HALF)`
    /// and
    /// `+(-VirtualMapY*MAP_TILE_YSIZE_HALF - VirtualMapX*MAP_TILE_YSIZE_HALF)`,
    /// over the focus tile's world dot (`MapCommon.cpp:751-755`), measured
    /// from the screen centre (`Client.cpp:4514-4515`).
    ///
    /// The expectation is transcribed from the cited source lines, never
    /// read back from the code under test (F-07), so swapping the half-size
    /// constants in the camera math (probe M2) fails here.
    #[test]
    fn camera_offset_matches_the_legacy_screen_transform() {
        let g = geom();
        let screen: ScreenRect = g.screen_rect();
        let mid_x = screen.left + (screen.right - screen.left + 1) / 2;
        let mid_y = screen.top + (screen.bottom - screen.top + 1) / 2;
        assert_eq!((mid_x, mid_y), (480, 340), "the 960x680 screen mid");

        for (focus, center) in [
            ((32, 32), (32, 32)),
            ((10, 20), (40, 12)),
            ((0, 0), (63, 63)),
            ((63, 0), (14, 50)),
            ((5, 63), (50, 14)),
            ((1, 1), (1, 1)),
        ] {
            let (fx, fy) = focus;
            let (cx, cy) = center;
            // MapCommon.cpp:751-755 — the focus tile's world dot.
            let real_x = fx * MAP_TILE_XSIZE_HALF - fy * MAP_TILE_XSIZE_HALF;
            let real_y = fy * MAP_TILE_YSIZE_HALF + fx * MAP_TILE_YSIZE_HALF;
            // Map-Client.cpp:178-179 — TransFromRealDotToScreenDot verbatim.
            let screen_x = real_x + mid_x + (-cx * MAP_TILE_XSIZE_HALF + cy * MAP_TILE_XSIZE_HALF);
            let screen_y = real_y + mid_y + (-cy * MAP_TILE_YSIZE_HALF - cx * MAP_TILE_YSIZE_HALF);
            assert_eq!(
                camera_offset(focus, center, MAP, &g).expect("both tiles are in-map"),
                (screen_x - mid_x, screen_y - mid_y),
                "Map-Client.cpp:178-179 term for term at focus {focus:?}, centre {center:?} \
                 (rx = dstscreenx - centerx, Client.cpp:4514-4515)"
            );
        }
    }

    /// T9.1-4 — `draw_center_xy` → `screen_to_tile` → `draw_center_xy` is an
    /// exact fixed point for every tile of a representative window, and the
    /// camera offset is that same pixel measured from the screen centre, so
    /// the two transforms can never disagree about where a tile is.
    ///
    /// Range: non-negative tiles only — `GetRealTileByRealDot` divides with
    /// C-style truncation toward zero (`MapCommon.cpp:963-965`), which the
    /// `+ MAP_TILE_YSIZE_HALF` term (`Map-Client.cpp:187`, kept verbatim as
    /// E15) turns into an exact inverse for `tile >= 0`
    /// (WO-8.1 §2.2-1 pins the same domain).
    #[test]
    fn camera_and_tile_round_trip_is_an_exact_fixed_point() {
        let g = geom();
        let screen = g.screen_rect();
        let mid = (
            screen.left + (screen.right - screen.left + 1) / 2,
            screen.top + (screen.bottom - screen.top + 1) / 2,
        );
        assert_eq!(mid, (480, 340), "the 960x680 screen mid");

        let mut checked = 0usize;
        for (cx, cy) in [(32, 32), (14, 14), (50, 50), (1, 40)] {
            for ty in (cy - 10)..=(cy + 10) {
                for tx in (cx - 10)..=(cx + 10) {
                    if tx < 0 || ty < 0 {
                        continue;
                    }
                    let first = draw_center_xy(cx, cy, tx, ty, &screen);
                    let (back_x, back_y) = screen_to_tile(first.0, first.1, (cx, cy), &screen);
                    assert_eq!(
                        (back_x, back_y),
                        (tx, ty),
                        "screen_to_tile inverts draw_center_xy at ({tx}, {ty}) centred ({cx}, {cy}) \
                         (Map-Client.cpp:183-188 → MapCommon.cpp:963-965)"
                    );
                    let second = draw_center_xy(cx, cy, back_x, back_y, &screen);
                    assert_eq!(
                        second, first,
                        "draw_center_xy → screen_to_tile → draw_center_xy is an exact fixed point \
                         at ({tx}, {ty}) — no drift, no off-by-one"
                    );
                    // The camera measures the identical pixel from the
                    // screen centre: one transform, two names.
                    let (rx, ry) = camera_offset((tx, ty), (cx, cy), MAP, &g)
                        .expect("the window stays inside the gate map");
                    assert_eq!(
                        (first.0 - mid.0, first.1 - mid.1),
                        (rx, ry),
                        "camera offset ≡ draw_center_xy - screen centre at ({tx}, {ty})"
                    );
                    checked += 1;
                }
            }
        }
        assert!(
            checked > 1000,
            "the representative window is swept exhaustively (got {checked} tiles)"
        );
    }

    /// T9.1-5 — the view centre never leaves `[half_size, map_size -
    /// half_size]`, the clamp is **by name** (`clamp_view_center`), and
    /// every input the bound cannot express is refused by name (P3-2).
    ///
    /// Bound citation: `Map-Client.cpp:233` (`IsInScreenTile`'s
    /// `VirtualMapX ± siClientScreenHalfSize`); half 14 from
    /// `Client.cpp:3206-3208`.
    #[test]
    fn camera_offset_clamps_at_the_map_edge() {
        let g = geom();
        assert_eq!(g.half_size, 14, "mode 800x600 half (Client.cpp:3206-3208)");
        let half = g.half_size;
        let (low, high) = (half, MAP.0 - half);
        assert_eq!((low, high), (14, 50), "the bound for a 64-tile axis");

        for ty in 0..MAP.1 {
            for tx in 0..MAP.0 {
                let center = clamp_view_center((tx, ty), MAP, &g)
                    .expect("the 64x64 gate map holds a half-14 view");
                assert!(
                    (low..=high).contains(&center.0) && (low..=high).contains(&center.1),
                    "the view centre never leaves [{low}, {high}] (Map-Client.cpp:233); \
                     focus ({tx}, {ty}) clamped to {center:?}"
                );
                assert_eq!(
                    center,
                    (tx.clamp(low, high), ty.clamp(low, high)),
                    "clamp_view_center is the named [half, map - half] clamp, term for term"
                );
                // The composed camera (clamp → offset) is always derivable
                // and stays a pure function of the focus tile.
                let offset = camera_offset((tx, ty), center, MAP, &g)
                    .expect("a clamped centre is inside the map");
                assert_eq!(
                    offset,
                    camera_offset((tx, ty), center, MAP, &g).expect("pure"),
                    "same inputs, same offset — no state, no side effect"
                );
            }
        }

        // Named refusals (P3-2): out-of-map focus, a map too small for the
        // view, and a map dimension no `cltMapHeader` can carry.
        assert!(
            matches!(
                camera_offset((-1, 0), (32, 32), MAP, &g),
                Err(CameraError::FocusOutsideMap {
                    x: -1,
                    y: 0,
                    map_x: 64,
                    map_y: 64
                })
            ),
            "a negative focus is refused by name (map.cpp:224-228)"
        );
        assert!(
            matches!(
                camera_offset((64, 0), (32, 32), MAP, &g),
                Err(CameraError::FocusOutsideMap { x: 64, .. })
            ),
            "a focus past the east edge is refused by name (map.cpp:224-228)"
        );
        assert!(
            matches!(
                camera_offset((32, 32), (-5, 32), MAP, &g),
                Err(CameraError::ViewCenterOutsideMap { x: -5, .. })
            ),
            "an out-of-map view centre is refused by name"
        );
        assert!(
            matches!(
                clamp_view_center((0, 0), (8, 8), &g),
                Err(CameraError::MapSmallerThanView {
                    map_x: 8,
                    map_y: 8,
                    half: 14
                })
            ),
            "a map narrower than 2 * half has no centre in [half, map - half] — refused by name"
        );
        assert!(
            matches!(
                camera_offset((0, 0), (0, 0), (i32::MAX, 64), &g),
                Err(CameraError::MapDimensionOutOfRange {
                    axis: "MapXsize",
                    value: i32::MAX
                })
            ),
            "a map dimension outside cltMapHeader's SHORT range is refused by name (map.h:182)"
        );
    }
}
