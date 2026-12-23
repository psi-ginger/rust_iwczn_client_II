//! Step 9.2 (`WO-9.2.md` D3) — the entity pass: geometry markers for every
//! live [`EntitySnapshot`] entry, drawn over the map + overlay frame.
//!
//! **Markers, not sprites** (inherited G4 / F-9.1-01): no char sprite
//! assets exist in the two-repo pass (only `Mask.Spr` + `monarch.pal`), so
//! each entity is a small solid RGB565 box — sprite/animation rendering is
//! 9.3. Marker colours are inline constants (D7: zero new crates, no
//! palette files).
//!
//! Format of record:
//!
//! - **The 25-tile window** (E4: `mapdraw.cpp:326,359` — `length > 25`
//!   `continue`, the Chebyshev `max(TABS(dx), TABS(dy))` measured at
//!   `:326`): an entity whose tile is more than [`ENTITY_VIEW_CULL`] tiles
//!   from the view centre on **either** axis is not drawn.
//! - **Tile → pixel** is the exact chain V-G2 already pins:
//!   [`draw_center_xy`] (`mapdraw.cpp:36-52`), the same transform
//!   `draw_map` places tiles with — so a marker sits on the tile's own
//!   screen position (T9.2-5's fixed-point round trip through
//!   [`screen_to_tile`](crate::input::screen::screen_to_tile)).
//! - **Draw order** = the snapshot's own order (deterministic, V-G1): the
//!   local avatar first (its distinct colour), then `nearby` in key order,
//!   skipping any entry that duplicates the local unique (drawn once). The
//!   legacy's depth-sorted `pclDrawSequence` (E5) is **not** modelled —
//!   disclosed as F-9.2-04 (`WO-9.2.md` §11).
//!
//! Headless by construction (D6): [`Framebuffer`] writes only — no window,
//! no DC, no Win32 object, no `crate::game` mutation (P5-C3: graphics
//! reads the snapshot, never writes the store).

use crate::game::entity_view::{EntitySnapshot, EntityView};
use crate::graphics::framebuffer::{ClipArea, Framebuffer};
use crate::graphics::screen::{draw_center_xy, ScreenRect};

/// The 25-tile entity-view window (E4: `mapdraw.cpp:326` `length > 25`,
/// `:359` applies the same bound to the object draw) — an entity farther
/// than this from the view centre on either axis is culled.
pub const ENTITY_VIEW_CULL: i32 = 25;

/// The local avatar's marker colour: pure red RGB565 (`0xF800` = red 31,
/// green 0, blue 0). Distinct from every colour the demo frame can hold —
/// the checkerboard tiles (`0x2324`/`0x5CFB` from `checker_tile`'s
/// (34,100,34)/(88,160,88) via `rgb_to_565`), the sprite ochre
/// (`0xE4C9`, index 163 of `monarch.pal`) and the cleared background
/// (`0x0000`) — which is what lets T9.2-6/T9.2-7 count marker pixels
/// against a marker-free base frame.
pub const ENTITY_COLOR_LOCAL: u16 = 0xF800;

/// Every other entity's marker colour: pure cyan RGB565 (`0x07FF` = red 0,
/// green 63, blue 31) — same absence argument as [`ENTITY_COLOR_LOCAL`],
/// and deliberately unlike it (T9.2-5 pins local ≠ other).
pub const ENTITY_COLOR_OTHER: u16 = 0x07FF;

/// The marker's half-extent: each marker is a `(2 * 2 + 1)² = 5 x 5` box
/// centred on the tile's screen pixel, so the centre pixel *is*
/// `draw_center_xy`'s position (T9.2-5 reads it back).
const MARKER_HALF: i32 = 2;

/// Draws every entity of `snapshot` that is inside the
/// [`ENTITY_VIEW_CULL`] window, returning the number of markers drawn
/// (cull-passed; the framebuffer clips writes at the screen edge, exactly
/// as `fill_box`'s legacy clip does — an off-screen marker still counts as
/// drawn because the legacy measures the cull in tiles, not pixels).
///
/// `view_center` is the clamped centre the frame is drawing from
/// (`render_frame`'s output, D4); `screen` is the backbuffer rect the
/// tile→pixel chain anchors to (`screen.rs:129-138`).
#[must_use]
pub fn draw_entities(
    fb: &mut Framebuffer,
    clip: &ClipArea,
    snapshot: &EntitySnapshot,
    view_center: (i32, i32),
    screen: &ScreenRect,
) -> usize {
    let mut drawn = 0;
    // Local first (distinct colour), then nearby in snapshot (= BTreeMap
    // key) order — deterministic iteration, V-G1.
    if let Some(local) = snapshot.local.as_ref() {
        if marker(fb, clip, local, view_center, screen, ENTITY_COLOR_LOCAL) {
            drawn += 1;
        }
    }
    for entity in &snapshot.nearby {
        if Some(entity.char_unique) == snapshot.local.as_ref().map(|l| l.char_unique) {
            continue; // drawn once, as the local marker above
        }
        if marker(fb, clip, entity, view_center, screen, ENTITY_COLOR_OTHER) {
            drawn += 1;
        }
    }
    drawn
}

/// The Chebyshev cull + one marker box (shared by both colours). Returns
/// whether the marker was drawn (`false` = culled, nothing written).
fn marker(
    fb: &mut Framebuffer,
    clip: &ClipArea,
    entity: &EntityView,
    view_center: (i32, i32),
    screen: &ScreenRect,
    color: u16,
) -> bool {
    // mapdraw.cpp:326 — max(TABS(x - cx), TABS(y - cy)); :359 bounds the
    // object draw by the same 25.
    // mapdraw.cpp:326 — max(TABS(x - cx), TABS(y - cy)); :359 bounds the
    // object draw by the same 25.
    let distance = (entity.x - view_center.0)
        .abs()
        .max((entity.y - view_center.1).abs());
    if distance > ENTITY_VIEW_CULL {
        return false;
    }
    let (px, py) = draw_center_xy(view_center.0, view_center.1, entity.x, entity.y, screen);
    fb.fill_box(
        clip,
        px - MARKER_HALF,
        py - MARKER_HALF,
        px + MARKER_HALF,
        py + MARKER_HALF,
        color,
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::screen::ScreenMode;
    use crate::input::screen::screen_to_tile;

    /// The 800x600 windowed backbuffer (`Client.cpp:3206-3208`): 960x680,
    /// screen rect `(0, 0, 959, 679)` — the geometry every golden below is
    /// hand-computed against (F-07: expectations from the cited layout,
    /// never read back from the code under test).
    fn geometry() -> (Framebuffer, ClipArea, ScreenRect) {
        let geometry = ScreenMode::Mode800x600.backbuffer(false);
        let fb = Framebuffer::new(geometry.xsize as usize, geometry.ysize as usize)
            .expect("the gate backbuffer allocates");
        let clip = ClipArea::new(0, 0, geometry.xsize - 1, geometry.ysize - 1);
        (fb, clip, geometry.screen_rect())
    }

    /// A snapshot with exactly `entities` as nearby, no local avatar.
    fn nearby_only(entities: Vec<EntityView>) -> EntitySnapshot {
        EntitySnapshot {
            local_unique: 0,
            local: None,
            nearby: entities,
        }
    }

    /// One non-local entity at `(x, y)`.
    fn other(x: i32, y: i32) -> EntityView {
        EntityView {
            char_unique: 8500,
            x,
            y,
            kind: 0x2A,
            level: 1,
            life: 0,
        }
    }

    /// T9.2-5 (`WO-9.2.md` §6): every in-view tile's marker pixel lands on
    /// `draw_center_xy`'s position — asserted against **hand-computed**
    /// goldens for view centre `(41, 17)` on the 960x680 rect (mid =
    /// `(0 + 960/2, 0 + 680/2) = (480, 340)`; x steps ±40 per tile in
    /// either axis with opposite signs, y ±20 with the same sign —
    /// `mapdraw.cpp:39-49`), the marker round-trips through
    /// `screen_to_tile` back to its tile (V-G2 fixed point), and the local
    /// marker's colour differs from every other marker's.
    #[test]
    fn entity_markers_land_on_their_tiles_screen_position() {
        let (mut fb, clip, screen) = geometry();
        let view_center = (41, 17);

        // Hand goldens (see fn doc): centre (480, 340); (42,17) = +40/+20;
        // (41,18) = -40/+20; (40,16) = 0/-40; (39,17) = -80/-40.
        let swept = [
            ((41, 17), (480, 340)),
            ((42, 17), (520, 360)),
            ((41, 18), (440, 360)),
            ((40, 16), (480, 300)),
            ((39, 17), (400, 300)),
        ];
        let mut nearby = Vec::new();
        for &(tile, _) in &swept {
            if tile != view_center {
                nearby.push(other(tile.0, tile.1));
            }
        }
        let snapshot = EntitySnapshot {
            local_unique: 7,
            local: Some(EntityView {
                char_unique: 7,
                x: 41,
                y: 17,
                kind: 1,
                level: 10,
                life: 500,
            }),
            nearby,
        };

        let drawn = draw_entities(&mut fb, &clip, &snapshot, view_center, &screen);
        assert_eq!(
            drawn,
            swept.len(),
            "the local marker + four nearby markers all pass the 25-tile cull"
        );

        for &(tile, golden) in &swept {
            // The colour tells local from other: the centre tile is the
            // local avatar, the rest are nearby entries.
            let expected = if tile == view_center {
                ENTITY_COLOR_LOCAL
            } else {
                ENTITY_COLOR_OTHER
            };
            assert_eq!(
                fb.get_pixel(golden.0, golden.1),
                Some(expected),
                "tile {tile:?} marker centre sits on its hand golden \
                 {golden:?} (mapdraw.cpp:39-49)"
            );
            // V-G2 fixed point: the drawn pixel decodes back to the tile.
            assert_eq!(
                screen_to_tile(golden.0, golden.1, view_center, &screen),
                tile,
                "screen_to_tile(marker of {tile:?}) round-trips (T12 identity)"
            );
        }

        assert_ne!(
            ENTITY_COLOR_LOCAL, ENTITY_COLOR_OTHER,
            "the local marker colour is distinct from the others' (D3)"
        );
        assert_eq!(
            fb.get_pixel(480, 340),
            Some(ENTITY_COLOR_LOCAL),
            "the local avatar's marker owns the centre golden"
        );
    }

    /// T9.2-6 (`WO-9.2.md` §6): the 25-tile window is exact — Chebyshev
    /// distance 25 draws on both axes and all four quadrants, 26 does not;
    /// the returned count equals the markers actually drawn (on-screen
    /// subset counted as pixels); an entity at the exact centre always
    /// draws. Anchor: E4 `mapdraw.cpp:326,359`.
    #[test]
    fn entities_beyond_the_25_tile_window_are_culled() {
        let view_center = (41, 17);

        // Distance 25: both axes (+x, -x, +y, -y) and all four quadrants.
        let at_25 = [
            (25, 0),
            (-25, 0),
            (0, 25),
            (0, -25),
            (25, 25),
            (25, -25),
            (-25, 25),
            (-25, -25),
        ];
        // Distance 26: the same nine positions one tile farther.
        let at_26 = [
            (26, 0),
            (-26, 0),
            (0, 26),
            (0, -26),
            (26, 26),
            (26, -26),
            (-26, 26),
            (-26, -26),
        ];

        let (mut fb, clip, screen) = geometry();

        // 26 draws nothing: count 0 and no marker-colour pixel anywhere.
        let far: Vec<EntityView> = at_26
            .iter()
            .map(|&(dx, dy)| other(view_center.0 + dx, view_center.1 + dy))
            .collect();
        let drawn = draw_entities(&mut fb, &clip, &nearby_only(far), view_center, &screen);
        assert_eq!(
            drawn, 0,
            "distance 26 on either axis/quadrant is beyond ENTITY_VIEW_CULL \
             (mapdraw.cpp:359)"
        );
        assert!(
            fb.pixels
                .iter()
                .all(|&p| p != ENTITY_COLOR_LOCAL && p != ENTITY_COLOR_OTHER),
            "a fully culled batch leaves no marker-colour pixel in the frame"
        );

        // 25 draws: every one of the nine passes, count == markers.
        let near: Vec<EntityView> = at_25
            .iter()
            .map(|&(dx, dy)| other(view_center.0 + dx, view_center.1 + dy))
            .collect();
        let drawn = draw_entities(&mut fb, &clip, &nearby_only(near), view_center, &screen);
        assert_eq!(
            drawn,
            at_25.len(),
            "distance 25 draws on both axes and all four quadrants — the \
             bound is inclusive (mapdraw.cpp:326 `length > 25`)"
        );

        // An entity at the exact centre always draws: its marker pixel is
        // the screen centre (hand golden: (480, 340)).
        let centre = draw_entities(
            &mut fb,
            &clip,
            &nearby_only(vec![other(view_center.0, view_center.1)]),
            view_center,
            &screen,
        );
        assert_eq!(centre, 1, "an entity at the exact centre always draws");
        assert_eq!(
            fb.get_pixel(480, 340),
            Some(ENTITY_COLOR_OTHER),
            "the centre entity's marker pixel is on screen at (480, 340)"
        );

        // The returned count equals the drawn markers, pixel for pixel,
        // for an on-screen batch: five markers, 25 px each, boxes 40 px
        // apart so they never overlap.
        let (mut fb, clip, screen) = geometry();
        let on_screen: Vec<EntityView> = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .map(|&(dx, dy)| other(view_center.0 + dx, view_center.1 + dy))
            .collect();
        let drawn = draw_entities(
            &mut fb,
            &clip,
            &nearby_only(on_screen),
            view_center,
            &screen,
        );
        let pixels = fb
            .pixels
            .iter()
            .filter(|&&p| p == ENTITY_COLOR_OTHER)
            .count();
        assert_eq!(drawn, 5, "five in-view markers pass the cull");
        assert_eq!(
            pixels,
            drawn * (2 * MARKER_HALF as usize + 1) * (2 * MARKER_HALF as usize + 1),
            "the returned count equals the drawn markers — 25 pixels each, \
             no overlap (40 px tile step vs 5 px box)"
        );
    }
}
