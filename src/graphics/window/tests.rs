// Step 8.3 tests — `wm_to_input` and the composed decode+feed chain
// (WO-8.3 §9, T40–T42 + T51).
//
// F-07: every expectation is an §8 E-row (E30–E35, inherited E12) carrying
// its legacy `file:line` or the §2.4 hand arithmetic — never read back from
// the code under test; the wire-side goldens live as §8.3 literals (§2.4).
// P4-C4: every stimulus is a raw integer triple (`msg`, `wparam`, `lparam`)
// — no window, no DC, no message struct is ever constructed here.

use super::*;
use crate::client::commands::channel;
use crate::game::entity_view::{EntitySnapshot, EntityView};
use crate::graphics::entity::{ENTITY_COLOR_LOCAL, ENTITY_COLOR_OTHER};
use crate::graphics::screen::draw_center_xy;
use crate::input::screen::screen_to_tile;
use crate::input::MapView;
use std::time::{Duration, Instant};

/// Pack a client point `(x, y)` into the `lParam` a mouse message carries
/// (LOWORD = x, HIWORD = y — the layout `wm_to_input` decodes,
/// `mainfunction.cpp:213`).
fn pack(x: i32, y: i32) -> isize {
    (((y as u32) << 16) | (x as u32)) as isize
}

// T40 — E30/E31: the three ordinary mouse messages decode into backbuffer
// space with the +80/+40 border, and `WM_LBUTTONDBLCLK` is one more
// `LeftDown` (D18 — one intent per physical press under `CS_DBLCLKS`).
#[test]
fn wm_to_input_decodes_the_mouse_messages() {
    // E30/§2.4 G1 step 1: window client (480, 360) → backbuffer (560, 400)
    // (`map.h:33,35` + `Client.cpp:1005`, the `+80/+40` border).
    assert_eq!(
        wm_to_input(WM_MOUSEMOVE, 0, pack(480, 360)),
        Some(InputEvent::Move { x: 560, y: 400 }),
        "E30: WM_MOUSEMOVE decodes to Move in backbuffer space"
    );
    assert_eq!(
        wm_to_input(WM_LBUTTONDOWN, 0, pack(480, 360)),
        Some(InputEvent::LeftDown { x: 560, y: 400 }),
        "E30: WM_LBUTTONDOWN decodes to LeftDown"
    );
    assert_eq!(
        wm_to_input(WM_LBUTTONUP, 0, pack(480, 360)),
        Some(InputEvent::LeftUp { x: 560, y: 400 }),
        "E30: WM_LBUTTONUP decodes to LeftUp"
    );
    // A second point pins the offset itself, not the pair: (10, 20) → (90, 60).
    assert_eq!(
        wm_to_input(WM_MOUSEMOVE, 0, pack(10, 20)),
        Some(InputEvent::Move { x: 90, y: 60 }),
        "E30: the +80/+40 border applies to every coordinate"
    );
    // E31/D18: under CS_DBLCLKS Windows withholds the second DOWN and sends
    // DBLCLK instead (`window.rs` class style ← `main.cpp:852-862`); legacy
    // pushes a left-press key too (`mainfunction.cpp:218-230`) — one
    // intent per physical press, no double-click state.
    assert_eq!(
        wm_to_input(WM_LBUTTONDBLCLK, 0, pack(480, 360)),
        Some(InputEvent::LeftDown { x: 560, y: 400 }),
        "E31/D18: WM_LBUTTONDBLCLK is one more LeftDown, same coordinates"
    );
}

// T41 — E32/E33: keyboard messages carry the wparam untouched, and a
// `WM_CHAR` whose wparam is not a scalar is refused by name (P4-C4:
// never panics).
#[test]
fn wm_to_input_decodes_the_keyboard_messages() {
    // E32: the wparam IS the virtual-key code
    // (`mainfunction.cpp:1282` WM_KEYDOWN, `:1202` WM_KEYUP).
    assert_eq!(
        wm_to_input(WM_KEYDOWN, 0x0D, 0),
        Some(InputEvent::KeyDown { vk: 13 }),
        "E32: RETURN (0x0D) round-trips as KeyDown {{ vk: 13 }}"
    );
    assert_eq!(
        wm_to_input(WM_KEYDOWN, 0x2D, 0),
        Some(InputEvent::KeyDown { vk: 45 }),
        "E32: INSERT (0x2D) round-trips as KeyDown {{ vk: 45 }}"
    );
    assert_eq!(
        wm_to_input(WM_KEYUP, 0x70, 0),
        Some(InputEvent::KeyUp { vk: 112 }),
        "E32: F1 (0x70) release round-trips as KeyUp {{ vk: 112 }}"
    );
    // E33: WM_CHAR decodes a scalar; 0xD800 is a surrogate half and
    // `char::from_u32` refuses it — a typed `None`, never a panic
    // (`mainfunction.cpp:1261-1280`, WO-8.0's never-panics invariant).
    assert_eq!(
        wm_to_input(WM_CHAR, 0x68, 0),
        Some(InputEvent::CharInput { ch: 'h' }),
        "E33: 'h' (0x68) decodes to CharInput"
    );
    assert_eq!(
        wm_to_input(WM_CHAR, 0xD800, 0),
        None,
        "E33: an invalid scalar (surrogate half) is refused, not panicked"
    );
}

// T42 — E34/E35: coordinates are the 16-bit zero-extension of `lParam`
// plus the border (§2.4 G2), and the decode is total — every unarmed
// message returns `None`.
#[test]
fn wm_to_input_zero_extends_and_stays_total() {
    // E34/§2.4 G2: lParam = -1 (64-bit all-ones) → LOWORD = HIWORD =
    // 0xFFFF = 65535 zero-extended (legacy-faithful, WO-8.1 §8 (a) — no
    // sign extension) → +80/+40 → (65615, 65575).
    assert_eq!(
        wm_to_input(WM_LBUTTONDOWN, 0, -1),
        Some(InputEvent::LeftDown { x: 65615, y: 65575 }),
        "E34: coordinates are the 16-bit zero-extension + the +80/+40 border"
    );
    // E35: the decode is total — WM_RBUTTONDOWN (0x0204, right-click is a
    // charter non-goal), WM_PAINT (0x000F), WM_DESTROY (0x0002) and
    // WM_QUIT (0x0012) are outside the table (`mainfunction.cpp:1695`
    // keeps them on the DefWindowProc fallthrough).
    for msg in [0x0204u32, 0x000F, 0x0002, 0x0012] {
        assert_eq!(
            wm_to_input(msg, 0x41, -1),
            None,
            "E35: message {msg:#06x} is outside the decode table"
        );
    }
    // E32/E35: keyboard messages read `wParam` only — a garbage `lParam`
    // cannot change the decoded key.
    assert_eq!(
        wm_to_input(WM_KEYDOWN, 0x2D, -1),
        Some(InputEvent::KeyDown { vk: 45 }),
        "E32: the key comes from wParam; lParam is ignored"
    );
}

/// T51 — E12 (inherited) + E36/D23: the **composed** decode+feed chain
/// stays inside one 16 ms frame budget (P4-C3).
///
/// Margin rationale (restated from `src/input/tests.rs:306-316`, never
/// relaxed): the budget is ≤ 16 ms per event (one 60 FPS frame); this
/// drives 100 raw messages — far more than one frame ever carries — through
/// `wm_to_input → InputFeed::feed` and demands the whole batch inside that
/// single frame's budget, so each message gets ~1/100 of its budget.
/// Debug-build enum dispatch plus mpsc push is µs-scale and the decode adds
/// one `match` plus integer arithmetic (also µs-scale), so the expected
/// batch lands around a millisecond — ≥10× headroom under the assertion.
/// On any flake the finding is disclosed and adjudicated
/// (`CONTRIBUTING_PHASE4.md` P4-C3) — never silently relaxed.
#[tokio::test]
async fn the_composed_decode_and_feed_chain_stays_within_the_16ms_frame_budget() {
    // 16 full cycles + the four-event tail, one flush each (the T10 script).
    const EXPECTED_ENQUEUED: usize = 17;

    let (sender, mut receiver) = channel();
    let mut feed = InputFeed::new(sender);
    // E37's precondition: the D4 guard must pass or nothing enqueues.
    feed.enter_world(MapView {
        screen: ScreenMode::Mode800x600.backbuffer(false).screen_rect(),
        center: (100, 100),
        map_size: (400, 400),
    });

    // T10's exact script (`tests.rs:328-346`) re-encoded as raw messages:
    // 16 × [open, 'h', 'i', flush, unknown F1, hover] + [open, 'h', 'i',
    // flush] = exactly 100 messages, 17 flushes.
    let mut script: Vec<(u32, usize, isize)> = Vec::with_capacity(100);
    for _ in 0..16 {
        script.extend([
            (WM_KEYDOWN, 0x0D, 0),
            (WM_CHAR, 'h' as u32 as usize, 0),
            (WM_CHAR, 'i' as u32 as usize, 0),
            (WM_KEYDOWN, 0x0D, 0),
            (WM_KEYDOWN, 0x70, 0),            // F1: unknown, discarded
            (WM_MOUSEMOVE, 0, (7 << 16) | 5), // hover (5,7): never enqueues (D8)
        ]);
    }
    script.extend([
        (WM_KEYDOWN, 0x0D, 0),
        (WM_CHAR, 'h' as u32 as usize, 0),
        (WM_CHAR, 'i' as u32 as usize, 0),
        (WM_KEYDOWN, 0x0D, 0),
    ]);
    assert_eq!(
        script.len(),
        100,
        "the latency script is exactly 100 raw messages"
    );

    let started = Instant::now();
    let mut enqueued = 0usize;
    for (msg, w_param, l_param) in script {
        let event = wm_to_input(msg, w_param, l_param)
            .expect("every scripted message decodes — only unarmed types return None");
        if feed
            .feed(event)
            .expect("the receiver is alive for the batch")
            .is_some()
        {
            enqueued += 1;
        }
    }
    let elapsed = started.elapsed();

    assert_eq!(
        enqueued, EXPECTED_ENQUEUED,
        "every flush must enqueue exactly one command"
    );
    assert!(
        elapsed < Duration::from_millis(16),
        "E12/P4-C3: 100 raw messages through decode+feed must complete \
         in < 16 ms, took {elapsed:?}"
    );

    drop(feed);
    let mut drained = 0usize;
    while receiver.recv().await.is_some() {
        drained += 1;
    }
    assert_eq!(
        drained, EXPECTED_ENQUEUED,
        "every enqueued command must drain — none lost"
    );
}

// ---------------------------------------------------------------------------
// Step 8.4 tests — the composition seam's pure halves (WO-8.4 §9, T56 + T58),
// appended after T51 with zero deletions (T40–T42/T51 byte-identical).
//
// F-07 as above: expectations come from E46/E47 and §2.4's hand arithmetic
// only; P4-C4: raw integers and pure functions, no window, no DC, no
// message struct, no Win32 object.
// ---------------------------------------------------------------------------

/// T56 — E46 (WO-8.4 §9): the composed chain `wm_to_input → feed`
/// completes in **&lt; 16 ms per event** — P4-C3's literal unit — for every
/// one of T10's 100 raw messages, with T10/T51's counts (exactly 17
/// enqueued, all drained).
///
/// Margin rationale (restated from `src/input/tests.rs:306-316` and T51's,
/// never relaxed): each event is one `match` plus integer arithmetic, one
/// enum dispatch, and one unbounded-mpsc push — µs-scale even in a debug
/// build, so the per-event 16 ms assertion carries roughly 1000× headroom
/// and the whole 100-event batch still lands far inside one frame. On any
/// flake the finding is disclosed and adjudicated
/// (`CONTRIBUTING_PHASE4.md` P4-C3) — never silently relaxed.
#[tokio::test]
async fn every_composed_event_enqueues_within_the_16ms_frame_budget() {
    // T10/T51's counts: 16 full cycles + the four-event tail, one flush
    // each — 100 raw messages, exactly 17 enqueues.
    const EXPECTED_ENQUEUED: usize = 17;

    let (sender, mut receiver) = channel();
    let mut feed = InputFeed::new(sender);
    // E37's precondition: the D4 guard must pass or nothing enqueues.
    feed.enter_world(MapView {
        screen: ScreenMode::Mode800x600.backbuffer(false).screen_rect(),
        center: (100, 100),
        map_size: (400, 400),
    });

    // T10's exact script re-encoded as raw messages (WO-8.3 T51's
    // encoding): 16 × [open, 'h', 'i', flush, unknown F1, hover] +
    // [open, 'h', 'i', flush] = exactly 100 messages, 17 flushes.
    let mut script: Vec<(u32, usize, isize)> = Vec::with_capacity(100);
    for _ in 0..16 {
        script.extend([
            (WM_KEYDOWN, 0x0D, 0),
            (WM_CHAR, 'h' as u32 as usize, 0),
            (WM_CHAR, 'i' as u32 as usize, 0),
            (WM_KEYDOWN, 0x0D, 0),
            (WM_KEYDOWN, 0x70, 0),            // F1: unknown, discarded
            (WM_MOUSEMOVE, 0, (7 << 16) | 5), // hover (5,7): never enqueues (D8)
        ]);
    }
    script.extend([
        (WM_KEYDOWN, 0x0D, 0),
        (WM_CHAR, 'h' as u32 as usize, 0),
        (WM_CHAR, 'i' as u32 as usize, 0),
        (WM_KEYDOWN, 0x0D, 0),
    ]);
    assert_eq!(
        script.len(),
        100,
        "the latency script is exactly 100 raw messages"
    );

    // E46: time the whole composed chain per event — decode + translate +
    // validate + send — and hold every one under the 16 ms frame budget.
    let mut enqueued = 0usize;
    for (msg, w_param, l_param) in script {
        let started = Instant::now();
        let event = wm_to_input(msg, w_param, l_param)
            .expect("every scripted message decodes — only unarmed types return None");
        let fed = feed
            .feed(event)
            .expect("the receiver is alive for the batch");
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_millis(16),
            "E46/P4-C3: message {msg:#06x} through decode+feed must take \
             < 16 ms, took {elapsed:?}"
        );
        if fed.is_some() {
            enqueued += 1;
        }
    }

    assert_eq!(
        enqueued, EXPECTED_ENQUEUED,
        "every flush must enqueue exactly one command"
    );

    drop(feed);
    let mut drained = 0usize;
    while receiver.recv().await.is_some() {
        drained += 1;
    }
    assert_eq!(
        drained, EXPECTED_ENQUEUED,
        "every enqueued command must drain — none lost"
    );
}

/// T58 — E47 (WO-8.4 §9, **re-scoped by WO-9.2.md D5.2**, Owner-authorized
/// with this PO): `enter_world_view` pins the view to what the render
/// draws — the 800x600 backbuffer rect `(0,0,959,679)` (hand from
/// `Client.cpp:3206-3208`, `screen.rs:129-138`) and the demo map's header
/// `(64, 64)` (`build_scene`) — plus purity: a constructor with no state
/// and no Win32. The centre is an **argument** now (F-9.1-08 resolved): the
/// contract changed from "center is the literal `(32, 32)`" to "the
/// supplied centre passes through verbatim", asserted here with a
/// non-`(32, 32)` centre.
#[test]
fn enter_world_view_pins_the_render_center_and_map_size() {
    let screen = ScreenMode::Mode800x600.backbuffer(false).screen_rect();
    assert_eq!(
        screen,
        ScreenRect {
            left: 0,
            top: 0,
            right: 959,
            bottom: 679,
        },
        "E47/§2.4-3: the hand rect for the 960x680 backbuffer (right = xsize-1)"
    );

    assert_eq!(
        enter_world_view(screen, (64, 64), (41, 17)),
        MapView {
            screen: ScreenRect {
                left: 0,
                top: 0,
                right: 959,
                bottom: 679,
            },
            center: (41, 17),
            map_size: (64, 64),
        },
        "D5.2: the supplied centre — a non-(32, 32) one — passes through \
         verbatim: clicks decode against exactly the centre the render drew"
    );

    // Purity: same inputs, same view — no state, no side effect.
    assert_eq!(
        enter_world_view(screen, (64, 64), (41, 17)),
        enter_world_view(screen, (64, 64), (41, 17)),
        "E47: enter_world_view is pure — repeated calls are identical"
    );

    // Degenerate inputs pass through verbatim, centre included.
    assert_eq!(
        enter_world_view(
            ScreenRect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            (0, 0),
            (0, 0),
        ),
        MapView {
            screen: ScreenRect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            center: (0, 0),
            map_size: (0, 0),
        },
        "E47/D5.2: screen, map_size and centre all pass through verbatim \
         — nothing is derived or rewritten"
    );
}

// ---------------------------------------------------------------------------
// Step 9.1 tests — world map loading & camera (WO-9.1 §6: T9.1-6, T9.1-7,
// T9.1-9). P5-C1: every byte image is produced by committed code inline —
// no gate reads a file that is not in the repository (F-9.1-01: no real
// `.Map` exists in the tree). P3-3: headless only — framebuffer writes,
// no window, no DC, no Win32 object. F-07: expectations are the
// `MapManager.cpp:687-703` / `map-save.cpp:44-118` read-write order and
// the literal `map.h` offsets, never read back from the code under test.
// ---------------------------------------------------------------------------

use crate::graphics::map::{MapError, MapSection, MAP_HEADER_LEN};

/// Serializes the gate fixture to a complete `.Map` byte image in
/// `MapManager.cpp:687-703` read order (the independent write order is
/// `map-save.cpp:44-118`): 176-byte `cltMapHeader` at the literal MBCS
/// offsets (`map.h:176-194`), ID map, collision map, both layers
/// (draw info then unique), field-object map, field-object para — and no
/// GeoInfo tail, because the fixture's `Version` is 1 (`map.rs:386`).
fn fixture_map_bytes() -> Vec<u8> {
    let map = synthetic_demo_map();
    let mut out = Vec::new();
    // -- cltMapHeader, one field per cited offset (map.h:176-194, R3) --
    out.extend_from_slice(&map.header.version.to_le_bytes()); // 0
    out.extend_from_slice(&map.header.unique.to_le_bytes()); // 4
    out.extend_from_slice(&map.header.text); // 8..136
    out.extend_from_slice(&map.header.reserved0.to_le_bytes()); // 136
    out.extend_from_slice(&map.header.map_xsize.to_le_bytes()); // 140
    out.extend_from_slice(&map.header.map_ysize.to_le_bytes()); // 142
    out.extend_from_slice(&map.header.map_type.to_le_bytes()); // 144
    out.extend_from_slice(&map.header.tile_set1.to_le_bytes()); // 148
    out.push(u8::from(map.header.b_weather_switch)); // 152 (1 byte, R3)
    out.push(0); // 153 pad — SI16 needs 2-alignment (map.h:188)
    out.extend_from_slice(&map.header.tile_set2.to_le_bytes()); // 154
    out.extend_from_slice(&map.header.reserved); // 156..175
    out.push(0); // 175 pad — the struct rounds to 4-byte alignment (R3)
    assert_eq!(
        out.len(),
        MAP_HEADER_LEN,
        "the serialized header is exactly cltMapHeader's 176 bytes"
    );
    // -- body, in MapManager.cpp:687-703 read order --
    for cell in &map.id_map {
        out.extend_from_slice(&cell.to_le_bytes()); // SHORT x X x Y (:689)
    }
    for cell in &map.coll_map {
        out.extend_from_slice(&cell.to_le_bytes()); // SHORT x X x Y (:690)
    }
    for layer in &map.layers {
        for cell in &layer.draw_info {
            out.extend_from_slice(&cell.to_le_bytes()); // DWORD x X x Y
        }
        out.extend_from_slice(&layer.unique); // UI08 x X x Y
    }
    for cell in &map.field_object_map {
        out.extend_from_slice(&cell.to_le_bytes()); // DWORD x X x Y (:694)
    }
    for cell in &map.field_object_para {
        out.extend_from_slice(&cell.to_le_bytes()); // DWORD x X x Y (:695)
    }
    out
}

/// Renders one headless frame of `map` through the scene builder and the
/// camera render loop, returning the backbuffer pixels.
fn rendered_frame(map: MapFile) -> Vec<u16> {
    let mut state = build_scene_with_map(map).expect("the fixture scene builds headlessly");
    render_frame(&mut state);
    state.fb.pixels.clone()
}

/// T9.1-6 (`WO-9.1.md` §6): committed fixture bytes → `parse_map` (via
/// the D4 seam) → `draw_map` into a headless `Framebuffer`, and the output
/// frame is byte-identical across two independent runs (V-G1). The parse
/// result must equal the retained synthetic gate fixture (D3), proving the
/// byte image exercises the real decode path rather than a shortcut.
#[test]
fn real_map_bytes_parse_and_reach_the_framebuffer() {
    let bytes = fixture_map_bytes();
    let map = load_map_bytes(&bytes)
        .expect("committed fixture bytes parse (L12, MapManager.cpp:687-696)");
    assert_eq!(
        map,
        synthetic_demo_map(),
        "the byte image round-trips to the gate fixture — header, both SHORT \
         maps, both layers, both field-object maps (map-save.cpp:44-118 order)"
    );

    let frame_a = rendered_frame(map.clone());
    let frame_b = rendered_frame(map);
    assert_eq!(
        frame_a, frame_b,
        "V-G1: two runs of parse_map → draw_map produce byte-identical frames"
    );
    assert!(
        frame_a.iter().any(|&pixel| pixel != 0),
        "the parsed map reaches the framebuffer — the frame is not blank \
         (checkerboard diamonds blit real colors)"
    );
}

/// T9.1-7 (`WO-9.1.md` §6): malformed `.Map` bytes are refused **by
/// name** (P3-2) — never a panic, never a partial `MapFile`, hence never a
/// partial frame: the render loop only ever sees an `Ok`.
///
/// Disclosed at definition time: `.Map` carries **no magic number**
/// (`map.h:176-194` — the header starts at `Version`; `parse_map` and
/// legacy `MapManager.cpp:687-703` both validate nothing magic-shaped),
/// so "bad magic" cannot be a magic check. The source-faithful refusals
/// below are what the format actually enforces: a non-map image is
/// refused at the first section its declared sizes cannot satisfy, and a
/// bad `Version` at the GeoInfo gate `Version >= 2` opens.
#[test]
fn malformed_map_bytes_are_refused_by_name() {
    let good = fixture_map_bytes();

    // 1) Truncated header: fewer than the 176 bytes cltMapHeader needs.
    assert!(
        matches!(
            load_map_bytes(&good[..100]),
            Err(MapError::Truncated {
                section: MapSection::Header,
                needed: 176,
                got: 100
            })
        ),
        "truncated header → Truncated{{Header, needed: 176, got: 100}} \
         (map.rs:342, MapSection::Header names cltMapHeader)"
    );

    // 2a) "bad magic": a 176-byte non-map image of 'A' bytes declares
    // MapXsize = MapYsize = 0x4141 (there is no magic field to check —
    // disclosed); the ID map's 0x4141² SHORT cells cannot fit the stream,
    // so the refusal names that section instead of panicking.
    let garbage = vec![b'A'; MAP_HEADER_LEN];
    assert!(
        matches!(
            load_map_bytes(&garbage),
            Err(MapError::Truncated {
                section: MapSection::IdMap,
                ..
            })
        ),
        "a non-map image → Truncated{{IdMap}} — refused by name at the first \
         section its declared sizes cannot satisfy, no panic, no partial MapFile"
    );

    // 2b) Bad version: Version >= 2 opens the GeoInfo gate (map.rs:386);
    // with no tail in the stream the refusal names that exact section.
    let mut bad_version = good.clone();
    bad_version[..4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(
        matches!(
            load_map_bytes(&bad_version),
            Err(MapError::Truncated {
                section: MapSection::GeoInfoDims,
                needed: 8,
                got: 0
            })
        ),
        "Version >= 2 without a GeoInfo tail → Truncated{{GeoInfoDims, 8, 0}}"
    );

    // 3) Short layer body: header + both SHORT maps present, layer 0's
    // draw info cut 100 bytes short of its 64x64 DWORD cells.
    let layer0_start = MAP_HEADER_LEN + 64 * 64 * 2 /* id */ + 64 * 64 * 2 /* coll */;
    assert!(
        matches!(
            load_map_bytes(&good[..layer0_start + 100]),
            Err(MapError::Truncated {
                section: MapSection::Layer0DrawInfo,
                needed: 16384, // 64 x 64 DWORD cells
                got: 100
            })
        ),
        "short layer body → Truncated{{Layer0DrawInfo, 16384, 100}}"
    );

    // The same malformed images never yield a frame: a refused parse
    // produces no MapFile, so no draw call can ever see it.
    assert!(
        load_map_bytes(&good[..layer0_start + 100]).is_err(),
        "a refused map never reaches draw_map — no partial frame is possible"
    );
}

/// T9.1-9 (`WO-9.1.md` §6): a scene built from a parsed `MapFile` draws
/// the same frame as the retained synthetic builder (D3), reproducibly —
/// both scenes render byte-identical frames twice in a row (V-G1
/// determinism pin).
///
/// Also pins the D5 disclosure: the demo's scripted focus stays interior,
/// so the clamp is the identity, the camera offset is `(0, 0)`, and the
/// present crop can never leave the backbuffer on screen.
#[test]
fn scene_from_map_file_draws_the_same_frame_as_the_synthetic_builder() {
    let parsed = load_map_bytes(&fixture_map_bytes()).expect("fixture bytes parse");
    let mut from_bytes = build_scene_with_map(parsed).expect("scene from a parsed MapFile");
    let mut from_fixture = build_scene().expect("scene from the retained synthetic builder");

    render_frame(&mut from_bytes);
    render_frame(&mut from_fixture);
    assert_eq!(
        from_bytes.fb.pixels, from_fixture.fb.pixels,
        "a scene built from a parsed MapFile draws the same frame as the \
         synthetic builder (D3 — the fixture was moved, not changed)"
    );

    // Determinism: a second frame from each scene is byte-identical to
    // its first (render_frame is pure framebuffer writes, no frame counter).
    let first_from_bytes = from_bytes.fb.pixels.clone();
    let first_from_fixture = from_fixture.fb.pixels.clone();
    render_frame(&mut from_bytes);
    render_frame(&mut from_fixture);
    assert_eq!(
        from_bytes.fb.pixels, first_from_bytes,
        "run 2 of the parsed-MapFile scene is byte-identical (V-G1)"
    );
    assert_eq!(
        from_fixture.fb.pixels, first_from_fixture,
        "run 2 of the synthetic-builder scene is byte-identical (V-G1)"
    );

    // D5 disclosure, asserted: the scripted path stays inside
    // [half, map - half] = [14, 50] (Client.cpp:3206-3208 half 14 on a
    // 64-tile axis), so clamp is the identity, the offset is (0, 0), and
    // state.crop equals the legacy zero-camera crop for every frame the
    // demo can reach.
    let geometry = ScreenMode::Mode800x600.backbuffer(false);
    let mut state = build_scene().expect("scene");
    for frame in 0..500 {
        let focus = scripted_focus(frame);
        state.focus = focus;
        render_frame(&mut state);
        let center = clamp_view_center(focus, (64, 64), &geometry)
            .expect("the 64x64 gate map holds a half-14 view");
        assert_eq!(
            center, focus,
            "frame {frame}: the scripted focus {focus:?} is interior — the \
             clamp (Map-Client.cpp:233) is the identity"
        );
        assert_eq!(
            camera_offset(focus, center, (64, 64), &geometry),
            Ok((0, 0)),
            "frame {frame}: interior focus ⇒ zero camera offset (T9.1-1), so \
             the present crop stays the legacy in-bounds crop"
        );
        assert_eq!(
            state.crop,
            present_crop(&state.geometry),
            "frame {frame}: crop_never_reaches_past_the_backbuffer holds on \
             screen — the camera moves the drawn centre, not the crop origin"
        );
    }
}

// ---------------------------------------------------------------------------
// Step 9.2 tests — live entity rendering (WO-9.2.md §6: T9.2-7, T9.2-8,
// T9.2-9). P3-3: headless only — `render_frame` is framebuffer writes, no
// window, no DC, no Win32 object (D6). F-07: every golden below is hand
// computed from the cited layout (the 960x680 mid = (480, 340); the tile
// step = (±40, ±20) px, `mapdraw.cpp:39-49`), never read back from the
// code under test.
// ---------------------------------------------------------------------------

/// The local-avatar snapshot T9.2-7/T9.2-9 drive `render_frame` with: the
/// local character at tile `(41, 17)` — interior of the 64x64 gate map's
/// clamp bounds `[14, 50]`, so the clamp is the identity and the marker
/// goldens hold (`Client.cpp:3206-3208`, half 14).
fn local_snapshot(x: i32, y: i32) -> EntitySnapshot {
    EntitySnapshot {
        local_unique: 7,
        local: Some(EntityView {
            char_unique: 7,
            x,
            y,
            kind: 1,
            level: 10,
            life: 500,
        }),
        nearby: vec![],
    }
}

/// T9.2-7 (`WO-9.2.md` §6): with `entities = Some(snapshot)` at local tile
/// `(41, 17)`, `render_frame` makes that tile the camera focus, the local
/// marker lands on the screen centre (hand golden (480, 340)), the frame is
/// byte-identical across two independent runs (V-G1), and a snapshot with
/// `local: None` leaves `focus` on the scripted value (D4).
#[test]
fn the_local_character_tile_becomes_the_camera_focus() {
    // Base frame first: with no snapshot there is no entity pass, hence no
    // marker-colour pixel anywhere — the marker assertion below is a real
    // delta, not a coincidence with the checkerboard/sprite palette.
    let mut base = build_scene().expect("scene");
    let base_view = render_frame(&mut base);
    assert_eq!(
        base_view,
        (32, 32),
        "the builder's historical centre draws untouched (focus: (32, 32), \
         clamp identity on the gate map)"
    );
    assert!(
        base.fb
            .pixels
            .iter()
            .all(|&p| p != ENTITY_COLOR_LOCAL && p != ENTITY_COLOR_OTHER),
        "a marker-free base frame: neither marker colour occurs before the \
         entity pass (checkerboard 0x2324/0x5CFB, sprite 0xE4C9, clear 0)"
    );

    let snapshot = local_snapshot(41, 17);
    let mut state = build_scene().expect("scene");
    state.entities = Some(snapshot.clone());
    let view_center = render_frame(&mut state);

    assert_eq!(
        state.focus,
        (41, 17),
        "the snapshot's local tile became the camera focus (D4) — the \
         clamp is the identity on this interior tile (Map-Client.cpp:233)"
    );
    assert_eq!(
        view_center,
        (41, 17),
        "render_frame returns the view centre it drew with (D4)"
    );
    assert_eq!(
        state.fb.get_pixel(480, 340),
        Some(ENTITY_COLOR_LOCAL),
        "the local marker lands on the screen centre — hand golden: mid \
         (960/2, 680/2) = (480, 340), tile step (40, 20) per axis \
         (mapdraw.cpp:39-49), the local tile IS the centre tile"
    );
    let with_marker = state.fb.pixels.clone();
    let marker_pixels = with_marker
        .iter()
        .filter(|&&p| p == ENTITY_COLOR_LOCAL)
        .count();
    assert_eq!(
        marker_pixels, 25,
        "exactly one 5x5 marker over the marker-free base frame"
    );

    // V-G1: a second, independently built scene with the same snapshot
    // draws the identical frame.
    let mut twin = build_scene().expect("scene");
    twin.entities = Some(snapshot);
    render_frame(&mut twin);
    assert_eq!(
        twin.fb.pixels, with_marker,
        "two runs of the same snapshot are byte-identical (V-G1)"
    );

    // local: None → focus is whatever the scripted path supplied.
    let mut no_local = build_scene().expect("scene");
    no_local.focus = scripted_focus(7);
    no_local.entities = Some(EntitySnapshot {
        local_unique: 7,
        local: None,
        nearby: vec![],
    });
    render_frame(&mut no_local);
    assert_eq!(
        no_local.focus,
        scripted_focus(7),
        "a snapshot with local: None leaves focus on the scripted value"
    );
}

/// T9.2-8 (`WO-9.2.md` §6): `entities: None` — every existing scene
/// builder's state — renders exactly as 9.1: the scripted focus stands,
/// no entity pass runs (zero marker-colour pixels), and the backbuffer is
/// byte-identical to the 9.1 output for the same frame inputs (the
/// unchanged T9.1 suite pins that output; this pins the equivalence on
/// this side of the change). Anchor: `window.rs` `scripted_focus`, T9.1-9.
#[test]
fn an_absent_snapshot_falls_back_to_the_scripted_focus() {
    let mut state = build_scene().expect("scene");
    assert!(
        state.entities.is_none(),
        "every scene builder constructs the state with entities: None (D4)"
    );

    // The scripted focus the 9.1 demo path would have set stands: render
    // does not touch it, and the camera follows it.
    state.focus = scripted_focus(42);
    let view_center = render_frame(&mut state);
    assert_eq!(
        state.focus,
        scripted_focus(42),
        "no snapshot → the caller-supplied (scripted) focus is untouched"
    );
    assert_eq!(
        view_center,
        clamp_view_center(scripted_focus(42), (64, 64), &state.geometry)
            .expect("the scripted focus is interior on the gate map"),
        "the drawn centre is the scripted focus clamped — the 9.1 camera \
         path (Map-Client.cpp:233)"
    );
    assert!(
        state
            .fb
            .pixels
            .iter()
            .all(|&p| p != ENTITY_COLOR_LOCAL && p != ENTITY_COLOR_OTHER),
        "entities: None means no entity pass — not one marker-colour pixel"
    );

    // Byte-identical to the 9.1 output for the same frame inputs: a
    // freshly built scene with the same focus draws the same frame (the
    // T9.1 suite, unchanged, pins the 9.1 side of this equality).
    let mut twin = build_scene().expect("scene");
    twin.focus = scripted_focus(42);
    render_frame(&mut twin);
    assert_eq!(
        twin.fb.pixels, state.fb.pixels,
        "absent snapshot ⇒ byte-identical frames across runs (V-G1) — the \
         9.1 output for the same frame inputs is preserved"
    );
}

/// T9.2-9 (`WO-9.2.md` §6): an armed feed's view tracks the centre the
/// frame actually drew (re-armed by `render_frame` when it moves), a click
/// on a drawn tile decodes back to that tile for a sweep of live centres
/// (V-G2 fixed point through `screen_to_tile`), and a pre-world feed
/// (`view: None`) is **not** armed by `render_frame` — 8.4's D24 trigger
/// discipline preserved. Anchor: `window.rs` `render_frame` (D5),
/// `feed.rs:64-67`, `intent.rs:60`.
#[test]
fn the_click_view_stays_in_sync_with_the_drawn_center() {
    let screen = ScreenMode::Mode800x600.backbuffer(false).screen_rect();
    let map_size = (64, 64);

    // Armed feed (the WM_ENTER_WORLD stand-in arms at the historical
    // centre), then the focus moves to the local tile (41, 17).
    let mut state = build_scene().expect("scene");
    let (sender, _receiver) = channel();
    let mut feed = InputFeed::new(sender);
    feed.enter_world(enter_world_view(screen, map_size, (32, 32)));
    state.input = Some(feed);
    state.entities = Some(local_snapshot(41, 17));

    let view_center = render_frame(&mut state);
    assert_eq!(
        view_center,
        (41, 17),
        "the live focus drew from the local tile (T9.2-7's premise)"
    );
    let stored = state
        .input
        .as_ref()
        .expect("the feed is still there")
        .ui()
        .view
        .expect("an armed feed keeps its view");
    assert_eq!(
        stored.center, view_center,
        "the stored click view was re-armed to the centre the frame drew \
         with — F-9.1-08 drift closed (D5)"
    );
    assert_eq!(
        stored.screen, screen,
        "the re-armed view keeps the render's rect and map (D27 inputs)"
    );
    assert_eq!(stored.map_size, map_size);

    // A click on a drawn tile decodes back to that tile, for a sweep of
    // live centres (hand goldens: round trip through the pinned identity,
    // T12) — the centre the feed stores is the one the decode uses.
    for center in [(41, 17), (33, 20), (50, 44), (20, 20), (32, 32)] {
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1), (2, -3)] {
            let tile = (center.0 + dx, center.1 + dy);
            assert!(tile.0 >= 0 && tile.1 >= 0, "sweep tiles stay >= 0");
            let (px, py) = draw_center_xy(center.0, center.1, tile.0, tile.1, &screen);
            assert_eq!(
                screen_to_tile(px, py, center, &screen),
                tile,
                "center {center:?}: the drawn pixel of tile {tile:?} decodes \
                 back to it (V-G2 fixed point)"
            );
        }
    }

    // Pre-world (8.4 D24): a feed that was never through WM_ENTER_WORLD
    // has view: None, and render_frame must leave it that way even though
    // the focus moved.
    let mut pre_world = build_scene().expect("scene");
    let (sender, _receiver) = channel();
    pre_world.input = Some(InputFeed::new(sender));
    pre_world.entities = Some(local_snapshot(41, 17));
    let moved = render_frame(&mut pre_world);
    assert_eq!(moved, (41, 17), "the frame still drew from the live focus");
    assert!(
        pre_world
            .input
            .as_ref()
            .expect("the feed is there")
            .ui()
            .view
            .is_none(),
        "a pre-world feed (view: None) is NOT armed by render_frame — the \
         8.4 D24 one-shot trigger discipline is preserved"
    );
}
