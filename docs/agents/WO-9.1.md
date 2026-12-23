# WO-9.1 — World Map Loading & Camera

| | |
|:--|:--|
| **Step** | **9.1** (Phase V, row 9.1 of `TASK_MATRIX.md`) |
| **Phase** | Phase V — Live World Rendering & Playable HUD (`CONTRIBUTING_PHASE5.md`) |
| **Title** | World Map Loading & Camera — bind real map/tile/palette loading (`src/graphics/`) to the 2D render loop; camera tracks the player tile, lifting the Phase IV Q4 `0,0` anchor |
| **Lane** | Scribe authors → Owner sign-off → Implementer delivers → Verifier + Adversary verify |
| **Status at authorship** | Row `PENDING`; definition-before-implementation satisfied by this document |
| **Baseline** | `origin/main` @ `53bdfd7` (37/37 `PASSED`, 422/422 tests green) |
| **Revision** | 1.0 (2026-12-22, Scribe lane under the Owner's Phase V kickoff PO) |

> **Citation discipline (ISO 9001 §7.2 / §7.5).** Every `file:line` below marked **✅ verified**
> was read directly from the file in this session. Citations marked **(inherited)** were read
> from this repo's own module documentation (`src/graphics/mod.rs` module map) and are **not**
> independently re-read — the Implementer must re-verify them against `GoonZu_Source/` before
> relying on them, and must file a finding if any disagrees. Nothing here is assumed.

---

## §1 Objective

Deliver a render loop that draws a **real decoded map** through the shipped 2D path, and a
**camera that moves** — the view follows a focus tile (the player's world-map tile) instead of
the fixed Phase IV `0,0` anchor.

Two things exist today and are *not* to be rebuilt: the decode layer (`parse_map`, `draw_map`,
sprite/palette) and the window/present path. This step **binds** them and **unlocks** the
camera.

**Explicit scope boundary (9.1 vs 9.2):** 9.1 makes the camera follow a *focus tile argument*
as a pure, testable function wired into the render loop. Sourcing that argument from the live
`CharClient` inside a running session is **Step 9.2** — the demo scene owns no session and
`src/graphics/**` owns no network. See F-9.1-03.

---

## §2 Legacy format of record (verified against `GoonZu_Source/`)

### §2.1 The camera — `GetScreenRX/RY`

| # | Legacy fact | Citation | Provenance |
|:--:|:--|:--|:--|
| L1 | Setter | `GoonZu_Source/GoonZuWorld/Client/Client.h:1071` — `void SetScreenRXY(SI32 rx, SI32 ry)` | ✅ verified |
| L2 | Getter returns `siRX` | `GoonZu_Source/GoonZuWorld/Client/Client.h:1077` — `SI32 GetScreenRX()const {return siRX;}` | ✅ verified |
| L3 | Base-class default is **0** — why Q4 was safe | `GoonZu_Source/GoonZuWorld/CommonLogic/CommonLogic.h:837` — `virtual SI32 GetScreenRX()const {return 0;}` | ✅ verified |
| L4 | Initialised to 0 | `GoonZu_Source/GoonZuWorld/Client/Client.cpp:1005` — `siRX = siRY = 0;` | ✅ verified |
| L5 | Camera recomputed from a **focus tile** | `Client.cpp:4511` `pclmap->VirtualMapX = tilex;` → `Client.cpp:4513` `GetXYDotFromXYCord(VirtualMapX, VirtualMapY, centerx, centery);` → `Client.cpp:4514-4515` `rx = dstscreenx - centerx; ry = dstscreeny - centery;` → `Client.cpp:4527` `SetScreenRXY(rx, ry);` | ✅ verified |
| L6 | Per-frame source is the local char record `CR[1]` | `GoonZu_Source/GoonZuWorld/Client/Draw/Draw.cpp:192-195` — `rx = pclCM->CR[1]->GetRX(); ry = pclCM->CR[1]->GetRY();` → `Draw.cpp:201` `SetScreenRXY(rx, ry);` | ✅ verified |
| L7 | Change detection (what must become observable) | `Draw.cpp:1066` — `if(oldrx != GetScreenRX() \|\| oldry != GetScreenRY())`, captured at `Draw.cpp:1078-1079` | ✅ verified |
| L8 | View-centre tile state | `GoonZu_Source/GoonZuWorld/common/Map/MapClient/Map-Client.cpp:82` — `VirtualMapX = VirtualMapY = 0;` | ✅ verified |
| L9 | tile-dot → screen | `Map-Client.cpp:175` — `void cltMapClient::TransFromRealDotToScreenDot(SHORT realx, SHORT realy, SHORT& screenx, SHORT& screeny)`, body `:178-179` | ✅ verified |
| L10 | screen → tile-dot (the inverse) | `Map-Client.cpp:183` — `void cltMapClient::TransFromScreenToRealXY(SHORT screenx, SHORT screeny, SHORT& realx, SHORT& realy)`, body `:185-187` | ✅ verified |
| L11 | Map-edge bound on the view centre | `Map-Client.cpp:233` — `if(VirtualMapX - pclclient->siClientScreenHalfSize <= x && x < VirtualMapX + …)` | ✅ verified |

**Load-bearing reading of L5/L6:** `rx`/`ry` are **dot offsets derived from a focus tile**, not
tile coordinates. `dstscreenx/dstscreeny` is where the focus tile is *wanted* on screen (the
screen centre); `centerx/centery` is where that tile *is*. The port's camera is therefore
"focus tile → offset", with `(0,0)` falling out exactly when the focus tile is the view centre
(L4 + L3).

### §2.2 The map / tile render path

| # | Legacy fact | Citation | Provenance |
|:--:|:--|:--|:--|
| L12 | Map file load: header, id-map, coll-map, both layers, field-object maps | `GoonZu_Source/GoonZuWorld/common/Map/MapManager/MapManager.cpp:687-696` — `fread(&pclMap->MH, sizeof(cltMapHeader), 1, fp);` then `ReadIDMap` / `ReadCollMap` / `pclLayer[0]->Read` / `pclLayer[1]->Read` / `ReadFieldObjectMap` / `ReadFieldObjectMapPara` | ✅ verified (range `687-703` **(inherited)** `src/graphics/mod.rs:36`) |
| L13 | Top-level draw entry | `GoonZu_Source/GoonZuWorld/common/Map/mapdraw.cpp:167` — `BOOL cltMapClient::DrawMap()` | ✅ verified (range `167-271` **(inherited)** `src/graphics/mod.rs:41`) |
| L14 | Draw-centre derivation used by every draw site | `mapdraw.cpp:36` — `void cltMapClient::GetDrawCenterXY(SI32 x, SI32 y, SI32* pcenterx, SI32* pcentery)`; decl `GoonZu_Source/GoonZuWorld/common/Map/map.h:710`; call sites `mapdraw.cpp:76,146,247,295,674,730,972,1025,1082,1137,1195,1254` | ✅ verified |
| L15 | Format-of-record for `map` | `map.h:33-38,176-194,258-259`, `MapManager.cpp:687-703`, `map-save.cpp:44-118` | **(inherited)** `src/graphics/mod.rs:36` |
| L16 | Format-of-record for `draw_map` | `mapdraw.cpp:167-271,881-936`, `Map-Layor.cpp:79-151` | **(inherited)** `src/graphics/mod.rs:41` |
| L17 | Format-of-record for `screen` | `Client.cpp:3197-3251,5713-5718`, `mapdraw.cpp:36-52`, `map.h:33-36` | **(inherited)** `src/graphics/mod.rs:40` |
| L18 | Format-of-record for `present` | `Draw.cpp:1089-1154`, `Graphic.cpp:266-310` | **(inherited)** `src/graphics/mod.rs:42` |

---

## §3 Current port state (verified against `src/`)

### §3.1 What already exists

| Fact | Citation |
|:--|:--|
| `parse_map` / `parse_header` decode a `.Map` byte slice into `MapFile` | `src/graphics/map.rs:338`, `src/graphics/map.rs:432` |
| `MAP_HEADER_LEN = 176`, `MAP_TILE_XSIZE = 80`, `MAP_TILE_YSIZE = 40`, `MAX_MAP_LAYER = 2` | `src/graphics/map.rs:65`, `:68`, `:70`, `:72` |
| `MapFile`, `CltMapHeader`, `MapLayer`, `GeoInfo` types | `src/graphics/map.rs:180`, `:106`, `:143`, `:152` |
| `draw_map(...)` is the tile-map draw entry | `src/graphics/draw_map.rs:87` |
| `pick_layer` / `draw_layer` / `draw_info` internals | `src/graphics/draw_map.rs:138`, `:151`, `:242` |
| `synthetic_map(map_x, map_y, layer0, layer1)` — the in-tree gate fixture builder | `src/graphics/draw_map.rs:206` |
| `UNIQUE_LAYER0 = 90`, `MAX_TILESET_NUMBER = 255` | `src/graphics/draw_map.rs:62`, `:67` |
| `draw_center_xy(center_x, center_y, tile_x, tile_y, screen) -> (i32, i32)` | `src/graphics/screen.rs:147` |
| `ScreenGeometry` / `ScreenRect` and the tile constants | `src/graphics/screen.rs:57`, `:68`, `:30-36` |
| **`SCREEN_RX = 0` / `SCREEN_RY = 0` — the Q4 anchor** | `src/graphics/present.rs:43`, `src/graphics/present.rs:45` (docs cite `Client.cpp:1005` ✅ at `:41-42`) |
| `present_crop(geometry) -> PresentCrop` is a **`const fn`** consuming those consts | `src/graphics/present.rs:64-71` |
| `MapView { screen, center, map_size }` — `center` ≡ `VirtualMapX/Y` | `src/input/screen.rs:27-35` (`center` at `:32`) |
| `screen_to_real` / `real_to_tile` / `screen_to_tile` / `is_pt_in_map` / `is_in_map_area` | `src/input/screen.rs:41`, `:56`, `:72`, `:81`, `:88` |
| `run_tick` / `TickConfig` / `TickOutcome` — the tick loop | `src/graphics/tick.rs:83`, `:61`, `:69` |
| `wm_to_input` — Win32 message → `InputEvent` | `src/graphics/window.rs:306` |
| `build_scene()` — **builds the demo scene today** | `src/graphics/window.rs:641` |
| `run_demo` / `run_demo_with` / `post_enter_world` / `close_demo` | `src/graphics/window.rs:782`, `:795`, `:731`, `:743` |

### §3.2 The three gaps this step closes

| # | Gap | Evidence |
|:--:|:--|:--|
| **G1** | **The demo does not use the real map pipeline.** `build_scene` hand-constructs a 64×64 synthetic `MapFile` inline. | `src/graphics/window.rs:641` (`fn build_scene`), `src/graphics/window.rs:669` (`let map = MapFile {`), `:642` (`ScreenMode::Mode800x600.backbuffer`), `:643` (`let crop = present_crop(&geometry);`) |
| **G2** | **The camera cannot move.** `SCREEN_RX`/`SCREEN_RY` are `const 0`, baked into `present_crop`. | `src/graphics/present.rs:43`, `:45`, `:64-71`; consumed at `src/graphics/window.rs:643` |
| **G3** | **No real `.Map` fixture exists anywhere in the tree.** Two independent recursive passes (excluding `target/`) found exactly: `GoonZu_Source/MapTileDiv/MapTileDiv/Mask.Spr` (4,896 B), `GoonZu_Source/CharactorCombination/Data/monarch.pal` (768 B), `GoonZu_Source/CharactorCombination/Pal/monarch.pal` (768 B). **Zero `.Map`, zero `.Mpr`.** | repo-wide scan, this session; consistent with `WO-7.1.md` R2 and `src/graphics/mod.rs` ("synthetic by necessity") |

---

## §4 Required changes (design contract)

The Implementer may implement these differently **only** if the acceptance tests in §6 still
hold and the deviation is disclosed in the delivery note.

- **D1 — Additive camera-aware present crop.** Add `present_crop_at(geometry, rx, ry) -> PresentCrop`
  and redefine `present_crop(geometry)` as `present_crop_at(geometry, SCREEN_RX, SCREEN_RY)`.
  **Rationale:** `present_crop` is a `const fn` pinned by two named gate tests
  (`crop_is_the_one_tile_border_for_every_mode`, `src/graphics/present.rs:167`;
  `crop_never_reaches_past_the_backbuffer`, `src/graphics/present.rs:213`). Additive keeps them
  green unchanged — shortest working diff. A signature-breaking rewrite of `present_crop` is
  **not** authorized by this WO (would require a finding + Verifier sign-off).
- **D2 — Pure camera function.** A new, dependency-free camera function whose contract is
  exactly the §6 tests: given a focus tile, the view-centre tile, the map size and the screen
  geometry, return the `(rx, ry)` dot offset. It must satisfy: identity at the view centre
  (L4/L3), the legacy derivation term-for-term (L5, L9), round-trip stability against
  `draw_center_xy` (§2.2 L14 / `src/graphics/screen.rs:147` ↔ `src/input/screen.rs:72`), and the
  map-edge bound (L11).
- **D3 — Scene construction from a real `MapFile`.** Split `build_scene`
  (`src/graphics/window.rs:641`) so the *map* is supplied rather than hand-built: a
  `Scene`-building path that takes a `MapFile` produced by `parse_map`
  (`src/graphics/map.rs:338`). The existing inline synthetic construction
  (`src/graphics/window.rs:669`) is **retained as the gate fixture** — it is the only map the
  committed test suite can use (F-9.1-01).
- **D4 — Real-file load seam.** A function that takes `.Map` **bytes or a caller-supplied
  path** and returns `MapFile` via `parse_map`, surfacing `MapError` by name (P3-2). It is a
  runtime/operator seam: **no gate test may read a file that is not committed to the repo**
  (P5-C1). Any on-screen run with a real map is `#[ignore]`-gated and recorded as evidence.
- **D5 — Focus tile is an argument.** The render loop receives the focus tile explicitly; the
  demo supplies it from a scripted path. Live `CharClient` sourcing is **9.2** (F-9.1-03).
- **D6 — Headless by construction.** Every new function used by a gate test is pure. The
  `#[cfg(windows)]` surface (`window.rs`, `present.rs` extern glue) is reached only by the
  existing `#[ignore]`-d operator test (V-G3).

---

## §5 Write guard (exact)

**Edit-allowed — nothing else:**

| # | Path | Constraint |
|:--:|:--|:--|
| W1 | `src/graphics/camera.rs` **(new)** | camera function + its unit tests |
| W2 | `src/graphics/camera/tests.rs` **(new, only if the repo's split-tests convention applies)** | otherwise inline `#[cfg(test)]` in W1 |
| W3 | `src/graphics/mod.rs` | **module registration only** — one `pub mod camera;` line + the module-map row |
| W4 | `src/graphics/present.rs` | D1 only (additive `present_crop_at` + tests) |
| W5 | `src/graphics/window.rs` | D3/D5 (scene construction, focus-tile plumbing) + its `tests.rs` |
| W6 | `evidence/9.1/**` | gate logs, mutation-probe record, manifests |
| W7 | `docs/agents/WO-9.1.md` | delivery-note amendments to this file |

**Read-only (any write = write-guard violation = finding):**
`src/graphics/{screen,map,draw_map,blit,spr,palette,archive,framebuffer,tick}.rs` ·
`src/game/**` · `src/input/**` · `src/protocol/**` · `src/net/**` · `src/client/**` ·
`src/auth/**` · `tests/**` · `Cargo.toml` · `Cargo.lock` · `GoonZu_Source/**` ·
`TASK_MATRIX.md` (Verifier-only) · `CONTRIBUTING*.md`.

**Stop rule:** if a required change lands in a read-only file, **STOP** — do not edit it. File
a finding with the exact `file:line` and the reason, and return to the Verifier. A finding is
the correct output; a guarded edit is not.

---

## §6 Acceptance criteria (named gate tests)

All must be **headless** (V-G3), **deterministic across two consecutive runs** (V-G1), and
carry a `file:line` anchor (P3-1).

| ID | Test name (exact) | Asserts | Anchor |
|:--:|:--|:--|:--|
| **T9.1-1** | `camera_offset_is_zero_at_the_view_center` | focus tile == view-centre tile ⇒ `(rx, ry) == (0, 0)` — Q4 is *generalised*, not discarded | L3, L4 (`CommonLogic.h:837`, `Client.cpp:1005`) |
| **T9.1-2** | `camera_offset_follows_the_focus_tile` | moving the focus tile by one tile changes `(rx, ry)` by exactly the legacy dot delta; the offset is a function of the focus tile, never a constant | L5 (`Client.cpp:4511-4515`) |
| **T9.1-3** | `camera_offset_matches_the_legacy_screen_transform` | term-for-term equality with `TransFromRealDotToScreenDot`'s `+(-VirtualMapX*MAP_TILE_XSIZE_HALF + VirtualMapY*MAP_TILE_XSIZE_HALF)` and `+(-VirtualMapY*MAP_TILE_YSIZE_HALF - VirtualMapX*MAP_TILE_YSIZE_HALF)` | L9 (`Map-Client.cpp:178-179`) |
| **T9.1-4** | `camera_and_tile_round_trip_is_an_exact_fixed_point` | for every tile in a representative window: `draw_center_xy` → `screen_to_tile` → `draw_center_xy` returns the identical pixel; no drift, no off-by-one | `src/graphics/screen.rs:147` ↔ `src/input/screen.rs:72`; L10 (`Map-Client.cpp:183-188`) |
| **T9.1-5** | `camera_offset_clamps_at_the_map_edge` | the view centre never leaves `[half_size, map_size - half_size]`; clamp is by name, not silent | L11 (`Map-Client.cpp:233`) |
| **T9.1-6** | `real_map_bytes_parse_and_reach_the_framebuffer` | `parse_map` on committed fixture bytes → `draw_map` into a headless `Framebuffer`; output frame is byte-identical across two runs | L12 (`MapManager.cpp:687-696`), L13 (`mapdraw.cpp:167`); `src/graphics/map.rs:338`, `src/graphics/draw_map.rs:87` |
| **T9.1-7** | `malformed_map_bytes_are_refused_by_name` | truncated header, bad magic/version, short layer body each return a **named** `MapError` — never a panic, never a partial frame | P3-2; `src/graphics/map.rs:338` |
| **T9.1-8** | `the_present_crop_at_the_zero_camera_equals_the_legacy_crop` | `present_crop_at(g, 0, 0) == present_crop(g)` for every `ScreenMode` — proves D1 added nothing | `src/graphics/present.rs:64-71`; existing `present.rs:167`, `:213` |
| **T9.1-9** | `scene_from_map_file_draws_the_same_frame_as_the_synthetic_builder` | scene built from a parsed `MapFile` produces a stable, reproducible frame (V-G1 determinism pin) | D3; `src/graphics/window.rs:641`, `:669` |

**Regression (must stay green, unchanged):**
`the_tile_at_the_view_center_lands_on_the_screen_center` (`src/graphics/screen.rs:265`) ·
`one_tile_steps_move_the_expected_diamond_offsets` (`src/graphics/screen.rs:281`) ·
`screen_rect_is_the_off_by_one_backbuffer_rect` (`src/graphics/screen.rs:243`) ·
`unique_90_swaps_layer_1_for_layer_0` (`src/graphics/draw_map.rs:307`) ·
`the_tile_loops_are_half_open` (`:356`) · `out_of_map_cells_are_skipped` (`:380`) ·
`near_edge_views_clear_the_screen_first` (`:416`) · `interior_views_do_not_clear` (`:443`) ·
`ref_255_is_never_drawn` (`:473`) ·
`crop_is_the_one_tile_border_for_every_mode` (`src/graphics/present.rs:167`) ·
`crop_never_reaches_past_the_backbuffer` (`:213`) ·
`at_most_ten_messages_drain_per_tick` (`src/graphics/tick.rs:200`), `:243`, `:270`, `:322`.

---

## §7 Mutation probes (Adversary lane)

≥ 3 required (default 4). Each must fail its **named** test at **exit 101**, restore pristine,
and leave the suite green afterwards. Record in `evidence/9.1/mutation-probes.md` following
`evidence/7.x/mutation-probes.md`.

| ID | Mutation | Must fail |
|:--:|:--|:--|
| **M1** | Hard-code the camera to zero (`rx = 0, ry = 0` in the camera function) — i.e. silently restore Q4 | **T9.1-2** `camera_offset_follows_the_focus_tile` |
| **M2** | Swap `MAP_TILE_XSIZE_HALF` / `MAP_TILE_YSIZE_HALF` in the camera math (40 ↔ 20) | **T9.1-3** `camera_offset_matches_the_legacy_screen_transform` (or T9.1-4) |
| **M3** | Delete the map-edge clamp | **T9.1-5** `camera_offset_clamps_at_the_map_edge` |
| **M4** | Feed `tile_x/tile_y` where `center_x/center_y` belongs in `draw_center_xy` (classic off-by-one centre) | regression `the_tile_at_the_view_center_lands_on_the_screen_center` (`src/graphics/screen.rs:265`) |
| **M5** | Point `parse_map` at a wrong header length (not `MAP_HEADER_LEN = 176`) | **T9.1-6** `real_map_bytes_parse_and_reach_the_framebuffer` or **T9.1-7** |

---

## §8 Gates & evidence

All five mandatory gates must exit 0 on a **clean clone at the delivery SHA**, twice (pre- and
post-probe), per `CONTRIBUTING_PHASE4.md` §Verification gates:

1. `RUSTFLAGS=-D warnings cargo check --all-targets`
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo fmt --check` (0 diff lines)
4. `cargo test` (all §6 + all regression tests green; counts recorded)
5. `cargo doc --no-deps` (0 warnings)

Evidence bundle `evidence/9.1/`: `check.log`, `clippy.log`, `fmt.log`, `test.log`,
`doc.log`, `mutation-probes.md`, `SHA256SUMS` over committed bytes, and — if an operator ran a
real map on screen — a `live/` sub-folder **clearly marked evidence-only, never a gate**.

---

## §9 Definition of Done

1. §6 tests T9.1-1 … T9.1-9 exist, are named exactly, and pass.
2. All listed regression tests pass **unchanged** (no assertion edits to make room for the new code).
3. §7 probes ≥ 3 (default 4–5) each exit 101 on their named test, pristine restore, green after.
4. Five gates exit 0 twice from a clean clone at the delivery SHA; `fmt.log` 0 bytes, `doc.log` 0 warnings.
5. Write guard honoured: the delivered diff touches **only** W1–W7; a `git diff --name-only`
   evidence block is included.
6. Every new legacy citation is **✅ verified** against `GoonZu_Source/`; every inherited §2
   citation marked **(inherited)** is either re-verified or filed as a finding.
7. No gate reads a file that is not committed to the repository (P5-C1).
8. No Win32 object, window, display or network is constructed by any gate test (V-G3).
9. Row 9.1 evidence is copyable from `evidence/9.1/`; the `Tests Baseline` number in
   `TASK_MATRIX.md` is copied from `test.log`, never handwritten.
10. Delivery note appended to this WO by the Implementer; verdict recorded by the Verifier in a
    `docs(qc)` commit (the Implementer never writes status).

---

## §10 Non-goals (this step only)

- No live `CharClient` / `DispatcherState` wiring (→ **9.2**).
- No entity, HP/MP, or chat rendering (→ **9.2 / 9.3**).
- No camera scrolling beyond following the focus tile — no edge-pan, free-scroll, or zoom
  (`CONTRIBUTING_PHASE5.md` non-goals).
- No new crate, no `winit`, no font/UI library (`Cargo.toml` read-only).
- No change to the Win32 BitBlt present path itself (`WO-7.2.md` §7) — only *which*
  sub-rectangle is presented (D1).
- No new opcodes, no wire changes (`WO-7.3.md` §8.3 frozen).
- No live-server run as a gate (P5-C4).

---

## §11 Disclosed findings & risks (raised at definition time)

| ID | Item | Class | Disposition |
|:--:|:--|:--|:--|
| **F-9.1-01** | **No real `.Map`/`.Mpr` exists anywhere in the tree** (two recursive passes; only `Mask.Spr` 4,896 B and `monarch.pal` 768 B). | Constraint | Accepted under P5-C1: gates use in-tree synthetic builders; a real map is operator-supplied runtime input and its on-screen run is **evidence only**. No gate may depend on an uncommitted file. |
| **F-9.1-02** | `build_scene` (`src/graphics/window.rs:641`) hand-builds the map inline (`:669`), so the demo today does **not** exercise `parse_map`. | Gap closed by this WO | D3. The synthetic builder is **retained** as the gate fixture — it is not deleted. |
| **F-9.1-03** | The focus tile has no live source inside `src/graphics/**` (no session, no network by module rule). | Scope boundary | D5: focus tile is an argument in 9.1; live sourcing from `CharClient` (`src/game/world_entry.rs:597`, `x`/`y` at `:610`/`:612`) is **9.2**. Disclosed so the Verifier holds 9.1 to exactly this. |
| **F-9.1-04** | **`apply_login_many` (`src/game/dispatcher.rs:1049`) skips NPC records** and returns only a count — its doc at `:1034-1047` says NPC records are skipped because nothing models them (LIVE-01, `docs/rca/2026-10-28-live-opcode6-npc-stride.md`). `nearby` (`:942`) therefore holds **players only**. | **Dependency for 9.2** | Out of scope here (read-only `src/game/**`). Must be scoped as an explicit decision in `WO-9.2.md`: rendering NPCs needs a `src/game/**` change outside any `src/graphics/**` write guard. Raised now so it is not discovered mid-step. |
| **F-9.1-05** | `present_crop` is a `const fn` (`src/graphics/present.rs:64`) pinned by two named tests; a camera-aware version cannot be a drop-in replacement. | Design constraint | D1 mandates the additive `present_crop_at` + zero-value wrapper. A signature-breaking rewrite is **not** authorized. |

---

## §12 Approval

This work order is the Step 9.1 definition. Per definition-before-implementation, **no line of
Step 9.1 code may be written before the Owner signs off on this document.**

- Authored: Scribe lane, 2026-12-22, under the Owner's Phase V kickoff PO (baseline `53bdfd7`).
- Requires: **Owner sign-off** before the Implementer lane starts.

---

## §13 Return blocks (append; do not rewrite the sections above)

### Delivery note - Implementer

**Branch:** `step/9.1-world-map-camera` · **Sync point / baseline:** `abe991243bd807e1ba9cadf301a9d4b09381e7a8`
(= `origin/main` after sync; `HEAD == abe9912` confirmed before any edit) · **Code delivery SHA:**
**`e52f08c1b7e27e5b078ffc6d7a9731971f5d472a`** (parent `abe9912`) · **Delivered:** 2026-12-22 ·
**Baseline from `test.log`: 422 → 431/431 (+9 = T9.1-1…T9.1-9)** — 382 lib (373 + 9) + 2
`goonzu_client` bin + 11 `asset_fixtures` + 25 `e2e_loopback` + 11 `input_loopback`; ignored
**6 → 6 unchanged** (the same six `#[ignore]`d tests as at `abe9912` — the `#[ignore]` attribute
set is byte-identical across `abe9912..e52f08c`, verified with `git grep '#\[ignore'`; no test was
added to, removed from, or ignored to make room for the nine new ones).
This §13 note lands in the follow-up commit on the same branch (a note commit cannot cite its own
SHA).

**Five gates** (`RUSTFLAGS=-D warnings` on gate 1; all exit 0), run **three** times — pre-probe,
post-probe, and a fresh `git clone` of this repo checked out at the delivery SHA (porcelain `[]`
before gating, P5-C1):

| Gate | pre-probe | post-probe | clean clone @ `e52f08c` |
|---|---|---|---|
| `cargo check --all-targets` | 0 | 0 | 0 |
| `cargo clippy --all-targets -- -D warnings` | 0 | 0 | 0 |
| `cargo fmt --check` (0-byte log) | 0 | 0 | 0 |
| `cargo test` — **431 passed / 0 failed / 6 ignored** (identical all three runs, V-G1) | 0 | 0 | 0 |
| `cargo doc --no-deps` (0 warnings) | 0 | 0 | 0 |

Evidence: `evidence/9.1/` — `check.log`, `clippy.log`, `fmt.log`, `test.log`, `doc.log`,
`gate-exits.txt`, `postprobe/*`, `clonecheck/*`, `mutation-probes.md`, `write-guard.txt`,
`env.txt`, `head.txt`, `status-pre.txt`, `summary.md`, `SHA256SUMS`. No `live/` folder: no
operator ran a real map on screen in this step (evidence-only option not exercised).

**Named acceptance tests (§6, all 9, exact names):** T9.1-1 `camera_offset_is_zero_at_the_view_center`,
T9.1-2 `camera_offset_follows_the_focus_tile`, T9.1-3 `camera_offset_matches_the_legacy_screen_transform`,
T9.1-4 `camera_and_tile_round_trip_is_an_exact_fixed_point`, T9.1-5 `camera_offset_clamps_at_the_map_edge`
(inline in `src/graphics/camera.rs`); T9.1-8 `the_present_crop_at_the_zero_camera_equals_the_legacy_crop`
(`src/graphics/present.rs`); T9.1-6 `real_map_bytes_parse_and_reach_the_framebuffer`,
T9.1-7 `malformed_map_bytes_are_refused_by_name`,
T9.1-9 `scene_from_map_file_draws_the_same_frame_as_the_synthetic_builder`
(`src/graphics/window/tests.rs`). All 13 §6 regression pins (screen 3 + draw_map 6 + present 2 +
tick 4 = 15 named tests, listed at §6) pass **unchanged** — no assertion edit, no re-anchoring.

**Mutation probes (§7): 5/5 reproduced at exit 101** on the tabled named test, each with
`git checkout --` restore + `git status --porcelain` = `?? evidence/9.1/` only, full gate set
green after every restore — diffs and failing assertions in `evidence/9.1/mutation-probes.md`:
M1 → T9.1-2 (camera hard-coded to `(0,0)`), M2 → T9.1-3 (40↔20 swap), M3 → T9.1-5 (clamp
deleted), M4 → regression `the_tile_at_the_view_center_lands_on_the_screen_center` (off-by-one
centre), M5 → T9.1-6 **and** T9.1-7 (header length 175 ≠ 176). Probes M4/M5 transiently mutated
read-only `src/graphics/screen.rs` / `src/graphics/map.rs` — exactly the §7 table's target files
— restored byte-identical; neither appears in `git diff --name-only abe9912..e52f08c`.

**Write guard (§5) — `git diff --name-only abe9912..e52f08c`:**

```
src/graphics/camera.rs        (W1, new — camera fn + inline T9.1-1..5)
src/graphics/mod.rs           (W3 — `pub mod camera;` + module-map row only)
src/graphics/present.rs       (W4 — D1 `present_crop_at` + T9.1-8 only)
src/graphics/window.rs        (W5 — D3/D4/D5)
src/graphics/window/tests.rs  (W5 — T9.1-6/7/9)
```

W2 not used (repo convention is inline `#[cfg(test)]` — `window/tests.rs` is the split-test
exception that already existed). Every read-only path empty, including `src/graphics/{screen,map,
draw_map}.rs`, `tests/**`, `Cargo.*`, `GoonZu_Source/**`, `TASK_MATRIX.md`, `CONTRIBUTING*.md`
(full audit: `evidence/9.1/write-guard.txt`). Zero new crates; no gate constructs a Win32 object,
window, display or network (V-G3 — `render_frame` is pure framebuffer writes).

**Deviations (§4 permits if §6 holds — all §6 tests green):**

1. **D2 signature:** the camera is a two-function composition, not one function —
   `clamp_view_center(focus, map_size, geom) -> Result<(i32,i32), CameraError>` +
   `camera_offset(focus, view_center, map_size, geom) -> Result<(i32,i32), CameraError>` (four
   args; the map size enters so the clamp and the SHORT-range check can be **by name**, T9.1-5 /
   `Map-Client.cpp:233`), returning `Result` so `MapDimensionOutOfRange`/`MapSmallerThanView`
   are named refusals rather than silent clamps. The §6 contract (identity, term-for-term,
   round-trip, edge bound) is satisfied term-for-term; formula validated against
   `Map-Client.cpp:178-179` and `MapCommon.cpp:751-755`.
2. **D4 is bytes-only:** `load_map_bytes(&[u8]) -> Result<MapFile, MapError>` wraps `parse_map`;
   no path-taking variant. Rationale: P5-C1 forbids a gate reading an uncommitted file and no
   `.Map` exists in the tree (F-9.1-01), so a path variant could only ever be exercised outside
   the gate set. The operator composes it with `std::fs::read`. Disclosed as the §4
   "bytes **or** path" half not taken.
3. **D3 shape:** `build_scene()` delegates to `build_scene_with_map(map: MapFile)`; the inline
   synthetic construction moved verbatim into `synthetic_demo_map()` and is **retained as the
   gate fixture** (§4 D3 requirement) — T9.1-9 proves a parsed `MapFile` draws the identical
   frame to it.
4. **D5 demo script:** the scripted focus sweeps the interior `20..=44` on the 64×64 gate map
   (half 14 ⇒ legal window `[14, 50]`), so `view_center == focus`, `camera_offset == (0, 0)`
   and `state.crop == present_crop(geometry)` on every frame the demo can reach — asserted over
   500 frames inside T9.1-9. The camera moves the **drawn centre** (`draw_map`'s view-centre
   arguments), never the present crop origin, so the crop can never leave the backbuffer on
   screen. A focus path that reaches the map edge would exercise the non-zero offset through the
   same pure functions; the demo deliberately does not, because no on-screen real-map run is a
   gate here (§8).

**Findings raised during implementation (for the Verifier):**

- **F-9.1-06 — `.Map` has no magic number and no version check in the format of record.** The
  §6 T9.1-7 wording says "truncated header, bad **magic/version**, short layer body"; the source
  (`map.h:176-194`, `MapManager.cpp:687-703`, `src/graphics/map.rs`) shows the header starts at
  `Version` with no magic field, and `Version` is only *read*, never validated (except
  `Version >= 2` opening the GeoInfo gate). Source wins; no `map.rs` edit (read-only anyway).
  The test uses source-faithful **named** refusals instead: truncated header →
  `Truncated{Header, 176, 100}`; a 176-byte non-map image → `Truncated{IdMap}` (declared sizes
  cannot fit — no magic to check, disclosed in the test's doc); `Version = u32::MAX` without a
  GeoInfo tail → `Truncated{GeoInfoDims, 8, 0}`; short layer body →
  `Truncated{Layer0DrawInfo, 16384, 100}`. All named, no panic, no partial `MapFile`, hence no
  partial frame.
- **F-9.1-07 — §7 M4's literal wording is unobservable on its tabled test.** "Feed
  `tile_x/tile_y` where `center_x/center_y` belongs" cannot fail
  `the_tile_at_the_view_center_lands_on_the_screen_center`, whose only call is
  `draw_center_xy(100, 100, 100, 100, …)` — centre == tile, so every permutation is identical.
  M4 was executed in the wording's own parenthetical form (the **classic off-by-one centre**,
  `(n+1)/2 → n/2`) and failed the regression at exit 101; the literal swap was additionally run
  as an **ad-hoc disclosed reverse check** and passed (exit 0), proving the defect is in the
  work-order wording, not the test. Both recorded in `mutation-probes.md`. No test was edited to
  force a failure.
- **F-9.1-08 — input view vs drawn centre drift (pre-existing, now visible).** D5 makes the
  drawn centre follow `clamp_view_center(focus, …)`, but `enter_world_view` (T58-pinned, WO-8.4
  D27) still composes `screen_to_tile` around the fixed literal `(32, 32)`. While the scripted
  focus is away from `(32, 32)` the input view lags the drawn centre by the focus step. Fixing
  it would either edit T58's pinned assertions (forbidden here) or needs live focus wiring —
  **9.2**. Disclosed on `enter_world_view`'s doc comment; no behaviour changed for the gates
  (T58 green unchanged).
- **Inherited §2 citations** were re-verified against `GoonZu_Source/` while writing the camera:
  `Client.cpp:4511-4515` (rx/ry delta), `Map-Client.cpp:178-179` (`TransFromRealDotToScreenDot`),
  `Map-Client.cpp:233` (map-edge bound), `MapCommon.cpp:751-755` (`GetXYDotFromXYCord`),
  `mapdraw.cpp:39-49` (screen centre), `MapManager.cpp:687-703` / `map-save.cpp:44-118`
  (read/write order), `map.h:176-194` (header layout) — all ✅ as cited; `CommonLogic.h:837`,
  `Client.cpp:1005`, `Draw.cpp:1149` inherited from 8.4 and unchanged in meaning.

**Stopped for Verifier review.** No merge, no push, no `TASK_MATRIX.md` edit (row 9.1 copy
target: **431/431**, taken from `evidence/9.1/test.log`).

### Verdict - Verifier

**Status: PASSED** - formally verified 2026-12-22 on a fresh S4 clean clone of
`git@github.com:psi-ginger/rust_iwczn_client_II.git`, branch
`step/9.1-world-map-camera`, checked out at the code delivery SHA **`e52f08c`**
(the docs tip `189ba34` adds only this WO's return blocks + `evidence/9.1/`;
`src/**` and `Cargo.*` are byte-identical between the two, so gating `e52f08c`
fully characterizes the delivery), porcelain clean before and after every run.
Verifier run records: `evidence/9.1/verifier/`.

**Write guard (§5): PASS** - `git diff --name-only abe9912..e52f08c` = exactly the
five W-files (`camera.rs` new, `mod.rs`, `present.rs`, `window.rs`,
`window/tests.rs`); the docs commit `189ba34` = `docs/agents/WO-9.1.md` +
`evidence/9.1/` only; `screen.rs`/`map.rs`/`draw_map.rs`, `tests/**`, `Cargo.*`,
`GoonZu_Source/**`, `TASK_MATRIX.md`, `CONTRIBUTING*.md` untouched (Verifier
hunk-level review of all five files + `evidence/9.1/write-guard.txt` agree;
red-flag scan: 0 added `#[ignore]`/`allow`/`todo!`, 0 deleted assertions).

**Both gate runs green** (`RUSTFLAGS=-D warnings` on check; run 1 pre-probe, run 2
post-probe on the restored pristine tree - both run by the Verifier, not copied
from the delivery):

| Gate | Command | Run 1 | Run 2 |
|---|---|---:|---:|
| 1 | `RUSTFLAGS=-D warnings cargo check --all-targets` | 0 | 0 |
| 2 | `cargo clippy --all-targets -- -D warnings` | 0 | 0 |
| 3 | `cargo fmt --check` | 0 - 0 diffs | 0 - 0 diffs |
| 4 | `cargo test` | 0 - **431 passed / 0 failed, 6 ignored** | 0 - **431 passed / 0 failed, 6 ignored** |
| 5 | `cargo doc --no-deps` | 0 - 0 warnings | 0 - 0 warnings |

**Baseline:** 422 -> **431** (+9 = T9.1-1..9; matrix copy target **431/431** from
`evidence/9.1/test.log`): 382 lib + 2 `goonzu_client` + 11 `asset_fixtures` +
25 `e2e_loopback` + 11 `input_loopback` = 431; 6 ignored, byte-identical
`#[ignore]` set (+0). Five full-suite runs in total (implementer pre-probe /
post-probe / clonecheck + these two Verifier runs) reported identical counts
(V-G1).

**Probes (§7): 5/5 independently reproduced at exit 101** - one semantic break at
a time in the Verifier's own clean clone, plain `cargo test <name>`, then
`git checkout --` restore + porcelain clean after **each**:

| # | Mutation | Named test | Exit |
|---|---|---|---:|
| M1 | `camera_offset` returns `(0,0)` (Q4 silently restored) | `camera_offset_follows_the_focus_tile` (T9.1-2) | 101 |
| M2 | 40 <-> 20 half-size swap in all four terms | `camera_offset_matches_the_legacy_screen_transform` (T9.1-3) | 101 |
| M3 | map-edge clamp deleted (`Ok(focus)`) | `camera_offset_clamps_at_the_map_edge` (T9.1-5) | 101 |
| M4 | classic off-by-one x centre in `draw_center_xy` | `the_tile_at_the_view_center_lands_on_the_screen_center` | 101 |
| M5 | header length 176 -> 175 in `parse_map` | `real_map_bytes_parse_and_reach_the_framebuffer` (T9.1-6) **and** `malformed_map_bytes_are_refused_by_name` (T9.1-7) | 101 + 101 |

M4/M5 transiently touched read-only `screen.rs`/`map.rs` - the §7 table's own
target files - and were restored byte-identical; neither is in the delivery diff.

**Evidence integrity:** `evidence/9.1/SHA256SUMS` verifies **24/24** - 17 files
byte-identical as committed; the 7 `.txt` files match their CRLF checkout form
(manifest hashed over working bytes vs LF blobs; content identical - the Phase
III L-2 EOL class). The implementer's `clonecheck/` (same SHA, same counts)
matches Verifier run 1 exactly.

**Findings adjudication (all non-blocking):**

- **D2** two-function composition (`clamp_view_center` + `camera_offset`,
  `Result`-typed): §6's contract (identity, term-for-term legacy transform,
  round-trip, edge bound) is satisfied and pinned by T9.1-1..5; named refusals
  are strictly stronger than a silent clamp. Non-blocking.
- **D4** bytes-only seam: P5-C1 forbids a gate reading an uncommitted file and no
  `.Map` is in the tree (F-9.1-01), so the path half could never be gated; §4's
  "bytes **or** path" is met. Non-blocking.
- **F-9.1-06** (`.Map` has no magic/version field): source-faithful named
  refusals instead (`Truncated{Header,IdMap,GeoInfoDims,Layer0DrawInfo}`) -
  source wins over §6 prose per the P3-1 rule, no `map.rs` edit. Non-blocking.
- **F-9.1-07** (§7 M4 literal wording unobservable on the tabled test): confirmed
  - that test's only call has centre == tile, so the literal permutation cannot
  fail. The wording's parenthetical (classic off-by-one) was executed by the
  Verifier at exit 101 (M4 above); the literal swap is recorded as an ad-hoc
  reverse check at exit 0. No test edited to force a failure - work-order
  wording defect, not a delivery defect. Non-blocking.
- **F-9.1-08** (input view vs drawn centre drift): pre-existing and T58-pinned
  (`WO-8.4` D27); fixing it would need T58 edits forbidden here -> **9.2**;
  disclosed on `enter_world_view`'s doc comment, T58 green unchanged.
  Non-blocking.

**V-G1-V-G3 spot checks:** determinism pinned by T9.1-9 (byte-identical frames
x2) + five identical suite counts; round-trip parity = T9.1-4 + T9.1-3
(probe-verified), zero-offset-at-centre = T9.1-1 (Q4 generalised, not discarded);
no Win32 object in any gate (`render_frame` is pure framebuffer writes; the
`#[ignore]` set is byte-identical).

**Live smoke (V-G4 / P5-C4 - evidence only, never a gate):** both ngrok endpoints
(`0.tcp.ap.ngrok.io:27184` front / `:27308` game) accept TCP from this host
(360 ms / 35 ms); **zero payload bytes and no credentials sent or recorded**. A
full on-screen run requires the operator GUI screen and was **not performed** -
no `live/` bundle exists and §9 requires none; `PASSED` is unaffected.

**Matrix:** row 9.1 -> `PASSED`, delivery SHA `e52f08c`, **431/431**.

**STOP - no merge, no push.** `RELEASE-READY` / `QC_REVIEW` for the Owner.
