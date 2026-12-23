# WO-9.2 — Live Entity Rendering (Player + NPCs + World Chars)

| | |
|:--|:--|
| **Step** | **9.2** (Phase V, row 9.2 of `TASK_MATRIX.md:184`) |
| **Phase** | Phase V — Live World Rendering & Playable HUD (`CONTRIBUTING_PHASE5.md`) |
| **Title** | Live Entity Rendering — bind `DispatcherState` read-only into the render loop (P5-C3) so the local `CharClient`, nearby players and NPCs draw on their live world-map tiles with the 9.1 camera tracking them |
| **Lane** | Scribe authors → Owner sign-off → Implementer delivers → Verifier + Adversary verify |
| **Status at authorship** | Row `PENDING`; definition-before-implementation satisfied by this document |
| **Baseline** | `origin/main` @ `1494d98` (39/41 rows `PASSED`, 431/431 tests green — row 9.1 signed off at `e52f08c`) |
| **Revision** | 1.0 (2026-12-22, Scribe lane under the Owner's 9.2 kickoff PO) |

> **Citation discipline (ISO 9001 §7.2 / §7.5).** Every `file:line` below marked **✅ verified**
> was read directly from the file in this session (Scribe, definition pass). Citations marked
> **(inherited)** were read in the WO-9.1 session (same week, same repo, marked ✅ there) and are
> not independently re-read here — the Implementer must re-verify them before relying on them.
> Citations marked **UNVERIFIED** were deliberately not traced; nothing here is guessed. Where
> this document's prose and the cited source disagree, **the source wins** and the discrepancy is
> filed as a finding (`src/graphics/mod.rs:13-16` P3-1 rule).

---

## §1 Objective

Make the running render loop draw the **live world**: the local character (`CharClient`), the
nearby players, and the NPCs the server broadcasts — each marker on its own world-map tile, with
the 9.1 camera following the local player's tile and the click-to-move input decoding against the
same centre the renderer drew.

Two facts make this step possible and one makes it necessary:

- **Possible:** all entity truth already exists in `DispatcherState` (P5-C3,
  `CONTRIBUTING_PHASE5.md:128-151`) and the 9.1 camera takes a focus tile as an argument
  (`src/graphics/camera.rs:141`,`:177`).
- **Necessary:** the dispatcher **drops NPC records** (F-9.1-04) and the input view is **locked
  to `(32, 32)`** while the drawn centre moves (F-9.1-08). Both deferred findings are resolved
  in this work order — see §4 D1/D5 and §11.

**Explicit scope boundary (9.2 vs 9.3):** 9.2 draws *positions* — markers at correct tiles,
focus tracking, input sync. Sprite art, animation, name plates, HP bars, entity selection UI and
chat are **9.3** (roadmap note, `TASK_MATRIX.md:193`).

---

## §2 Legacy format of record (verified against `GoonZu_Source/`)

### §2.1 The world-char draw pass

| # | Legacy fact | Citation | Provenance |
|:--:|:--|:--|:--|
| E1 | Draw chain: `GameDraw` → `GameDrawMap` → map's `DrawObj` → char pass | `Draw.cpp:925` `cltClient::GameDraw()`; `Draw.cpp:122` `cltClient::GameDrawMap()`; `Draw.cpp:143` `pclmap->DrawObj();` | ✅ verified |
| E2 | `DrawObj` culls/draws chars against the **camera focus tile** | `mapdraw.cpp:399` `BOOL cltMapClient::DrawObj()`; `:406` `DrawCharInMap(VirtualMapX, VirtualMapY);` | ✅ verified |
| E3 | Char walk is over the draw-order list,0-terminated | `mapdraw.cpp:313` `void cltMapClient::DrawCharInMap(SI32 x, SI32 y)`; `:319-322` `while(id = pclClient->pclCM->GetCharOrder(index))`; decl `CharManager.h:76`, def `CharManager.cpp:488`; underlying `IDManager.h:66-68`, `IDManager.cpp:189-194` | ✅ verified (decl/def lines located; bodies of `GetCharOrder` **not read** — behaviour "0-terminated index walk" read from the call site's use) |
| E4 | Chebyshev distance from the view centre, **cull at > 25 tiles** | `mapdraw.cpp:326` `length = max(TABS(pclCM->CR[id]->GetX() - x), TABS(...GetY() - y));`; `:359` `if(length > 25)continue;` (normal branch; `:336` same test in the "alone draw" branch) | ✅ verified |
| E5 | Fog cull and dead/alive split | `:338`/`:360` `if(GetFogMap(...) >= FOG_HALF)continue;`; `:362-370` `ORDER_DEAD` → immediate `->Draw()`, else `pclDrawSequence->Push(GetX(), GetY(), 1, 1, &cldata)` (depth-sorted) | ✅ verified (the port has **no fog** and **no draw sequence** — see §11 F-9.2-04) |
| E6 | Per-char visibility attributes (`ATB_MONSTER`/`ATB_SYSTEMNPC`) gate only the "alone draw" branch | `mapdraw.cpp:331-333` | ✅ verified (the port models **no KindInfo attributes** — §11 F-9.2-05) |
| E7 | Name plates iterate the view window with `IsInMapArea` | `mapdraw.cpp:377-396` (`DrawCharName`, window loops `:384-385`, gate `:387`) | ✅ verified — **9.3 scope** |
| E8 | Entity screen position: tile → centre-coords → sprite rect | `Char-Draw.cpp:1142` `bool cltCharClient::Draw()` → `:1191` `CalculateDrawStartXY();` → `Char-Draw.cpp:544-590`: `:548-549` `SHORT x = GetX(); SHORT y = GetY();`, `:555` `pclmap->GetCenterXYByMapCenterXY(x, y, centerx, centery);`, `:587-588` `DrawStartX = centerx - ImageXsize/2 + siRX; DrawStartY = centery - ImageYsize + ... + siRY + VibrateY;` | ✅ verified (definition of `GetCenterXYByMapCenterXY` at `Map-Client.cpp:153` ✅; **body not read** — UNVERIFIED) |
| E9 | Local character is id 1 (`CR[1]`), whose `GetRX/GetRY` feed the camera | `Draw.cpp:192-195`, `Draw.cpp:201` | **(inherited)** WO-9.1 L6 ✅ |

### §2.2 The LOGINMANY walk — every record is retained (the F-9.1-04 ground truth)

| # | Legacy fact | Citation | Provenance |
|:--:|:--|:--|:--|
| E10 | Opcode-6 walk strides by `uiType` and pushes **both** record kinds | `Client-Login.cpp:53-85` `DoMsg_GAMEMSG_RESPONSE_LOGINMANY`: `:62` cast to `cltMakeCharInfoCommon*`; `:64-67` PC → `memcpy` + stride 592; `:70-75` NPC → `clinfo.Set(pclinfo)` + stride 68; **`:79` `PushChar(&clinfo);` reached from both branches**; `:82` end test | ✅ verified |
| E11 | `PushChar` buffers the record; nothing is dropped at this point | `Client-SetChar.cpp:43-57` `BOOL cltClient::PushChar(cltMakeCharInfo* pclinfo)` → `cltSetCharBuffer[...]`, bounded by `MAX_SETCHAR_RESERVE_NUMBER` | ✅ verified |
| E12 | The buffered records are popped into the world later, gated on the village structure | `Client-SetChar.cpp:59-81` `PopChar` — `:66` `if(bWaitVillageStructureInfoSwitch == true)return FALSE;` | ✅ verified; **the exact world-list insertion site after `PopChar` was not traced — UNVERIFIED** (§11 F-9.2-02) |
| E13 | Single-record login pushes the same way | `Client-Login.cpp:88-93` `RESPONSE_LOGIN` → `PushChar(pclinfo)` (`:93`) | ✅ verified |
| E14 | NPC record form: `cltMakeCharInfoCommon`, 68 bytes, `uiType` bit 0 = 0 | `char_info.rs:129`,`:156-159` (port constants, dual-sourced); wire evidence `evidence/live/decode2.log` — 34 × 68-byte NPC records led | **(inherited)** LIVE-01, `docs/rca/2026-10-28-live-opcode6-npc-stride.md` |

### §2.3 Camera / transform (inherited from WO-9.1 — the9.1 camera is reused unchanged)

| # | Legacy fact | Citation | Provenance |
|:--:|:--|:--|:--|
| E15 | Focus tile → dot offset: `rx = dstscreenx - centerx` etc. | `Client.cpp:4511-4515`, `SetScreenRXY` `:4527` | **(inherited)** WO-9.1 L5 ✅ |
| E16 | Tile-dot ↔ screen transforms | `Map-Client.cpp:175-179` (`TransFromRealDotToScreenDot`), `:183-188` (`TransFromScreenToRealXY`) | **(inherited)** WO-9.1 L9/L10 ✅ |
| E17 | Map-edge bound on the view centre | `Map-Client.cpp:233` | **(inherited)** WO-9.1 L11 ✅ |
| E18 | Screen → tile decode chain used by clicks | `MouseOperation.cpp:537,540` (via `src/input/screen.rs:63-75` docs) | **(inherited)** WO-8.1 ✅ |

---

## §3 Current port state (verified against `src/`)

### §3.1 What already exists

| Fact | Citation |
|:--|:--|
| `DispatcherState { my_char_unique, local_char, local_delta, nearby: BTreeMap<i32, WorldChar> }` | `src/game/dispatcher.rs:932-943` (`nearby` at `:942`) ✅ |
| `dispatch(&mut self, cmd, payload)` — the single write entry; LOGINMANY arm | `src/game/dispatcher.rs:992`, `:994-998` ✅ |
| `WorldChar` — `x` (`:828`, `uiX` opcode 6 / `siX` via 200), `y` (`:830`), `kind`, `level`, `life`, `map_index` | `src/game/dispatcher.rs:808-845` ✅ |
| `CharClient` — local avatar; `x`/`y` **map tile coords** | `src/game/world_entry.rs:597-625` (`x` `:610`, `y` `:612`, `char_unique` `:601`) ✅ |
| `MakeCharInfo` — `is_player` (`:490`), `x` (`:504`), `y` (`:507`); NPC decode = common head + zeroed PC tail | `src/game/char_info.rs:487-536`, `:666-669`, `:686-735` (strides `:723-724`) ✅ |
| `apply_login_many` **skips** NPC records, returns `(char_uniques, npcs)` | `src/game/dispatcher.rs:1049-1067`, rationale doc `:1034-1047` ✅ |
| `DispatchOutcome::Entered { char_uniques, npcs }` | `src/game/dispatcher.rs:766-771` ✅ |
| Local position updates: 200 `MoveTo` snap writes `local_char.x/y` | `src/game/dispatcher.rs:1080-1084` ✅ |
| `render_frame(state)` — headless frame: clear → clamp focus → camera offset → `draw_map` → overlay | `src/graphics/window.rs:459-510` (camera block `:465-478`, `draw_map` call `:485-495`) ✅ |
| `WindowState.focus: (i32, i32)`; set from `scripted_focus(frame)` | `src/graphics/window.rs:404`, `:538`, `:520-523` ✅ |
| 9.1 camera: `clamp_view_center` / `camera_offset` / `CameraError` | `src/graphics/camera.rs:141`, `:177`, `:55` ✅ |
| `enter_world_view(screen, map_size) -> MapView` — **center hard-coded `(32, 32)`** | `src/graphics/window.rs:853-859`; armed once in the `WM_ENTER_WORLD` arm `:612-628` (view built `:617-623`) ✅ |
| Click decode uses the stored view's centre | `src/input/keybinds.rs:178` `screen_to_tile(x, y, view.center, &view.screen)`; store: `src/input/feed.rs:64-67` `enter_world`; read back via `feed.ui()` `:72` → `UiState.view` `src/input/intent.rs:60` (`pub`) ✅ |
| `MapView { screen, center, map_size }`; `screen_to_tile` round-trip identity | `src/input/screen.rs:27-35` (`center` `:32`), `:72-75`, doc `:63-70` ✅ |
| Headless draw primitives: `Framebuffer::fill_box` / `set_pixel` | `src/graphics/framebuffer.rs:184`, `:219` ✅ |
| Tick/pump: `run_tick` runs the `game` hook on the pump thread; `window_proc` arms the feed on the same thread (single writer, D1) | `src/graphics/tick.rs:83-126`; `src/graphics/window.rs:896-897` (feed hand-off doc) ✅ |
| Composition root (read-only here): `hwnd_slot: Arc<OnceLock<isize>>`, window thread + `run_demo_with(Some(feed), ready)` | `src/main.rs:95`, `:129-132` ✅ |
| Dispatcher owner (read-only here): `DispatcherState::new` + `adopt_local` in `in_world_phase`, fed by the async event loop | `src/client/driver.rs:804-805`, `:828` ✅ |
| `src/graphics/**` currently has **zero** `crate::game` references | repo grep this session: no matches ✅ |
| P5-C3 binding rule + the disclosed 9.2 dependency | `CONTRIBUTING_PHASE5.md:128-151` ✅; V-G1/V-G2/V-G3 `:168-180` ✅; P5-C4 `:153-159` ✅ |

### §3.2 The gaps this step closes

| # | Gap | Evidence |
|:--:|:--|:--|
| **G1** | **NPC records are dropped.** `apply_login_many` counts them and `continue`s; `nearby` holds players only — so 34 of the live world-entry broadcast's records never exist client-side. This is F-9.1-04, deferred to this step by `CONTRIBUTING_PHASE5.md:145-151`. | `src/game/dispatcher.rs:1053-1056`, doc `:1040-1048`; pins: `src/game/dispatcher/tests.rs:771-802` (`a_login_many_npc_record_is_counted_and_skipped`), `src/main.rs:340`/`:436-452`, `tests/e2e_loopback/soak.rs:217` (`npcs: 34`) ✅ |
| **G2** | **No entity data reaches graphics.** The dispatcher lives as a local of `in_world_phase`; `src/graphics/**` never references `crate::game`; the render loop has no entity pass and its only focus source is `scripted_focus`. | `src/client/driver.rs:804`; grep no matches in `src/graphics/**`; `src/graphics/window.rs:459-510`, `:538` ✅ |
| **G3** | **Input view drift (F-9.1-08).** `enter_world_view` pins `center: (32, 32)`; the feed's view is armed once at `WM_ENTER_WORLD` and never refreshed, while the drawn centre follows the focus tile from9.1 — clicks decode against a centre the screen no longer shows. | `src/graphics/window.rs:853-859`, `:617-623`; `src/input/keybinds.rs:178`; disclosed on `enter_world_view`'s own doc `:844-852` ✅ |
| **G4** | **No char sprite assets exist** (two-repo-pass fact from F-9.1-01: only `Mask.Spr` + `monarch.pal`) — entity visuals must be geometry, not art. | F-9.1-01, `WO-9.1.md` §3.2 G3 **(inherited)** |

---

## §4 Required changes (design contract)

The Implementer may implement these differently **only** if the acceptance tests in §6 still hold
and the deviation is disclosed in the delivery note (`WO-9.1.md` §4 precedent).

- **D1 — NPC retention (resolves F-9.1-04; authorized `src/game/dispatcher.rs` write).**
  `apply_login_many` upserts **every** record — NPC records join `nearby` through the same
  `WorldChar::from_record` / `refresh_from_record` path as players, mirroring the legacy walk's
  unconditional `PushChar(&clinfo)` (E10: `Client-Login.cpp:79` is reached from both branches).
  `MakeCharInfo`'s NPC decode already carries the render fields (`x`, `y`, `kind`, `level`,
  `life`, `map_index` — `char_info.rs:487-536`, common head; PC-only tail zeroed exactly as
  `clinfo.Set` does, `:666-669`). **Outcome semantics are preserved verbatim:**
  `Entered.char_uniques` stays players-only (body order) and `npcs` stays the NPC-record count —
  so the read-only pins `src/main.rs:340`, `:436-452` and `tests/e2e_loopback/soak.rs:217` stay
  green untouched. The "entries no later frame can maintain" objection in the current doc
  (`dispatcher.rs:1040-1047`) is answered by opcode 11 (`apply_logout` removes) and opcode 200
  (`apply_char_update` moves, `:1070-1084`) — both already act on `nearby` by key. The doc at
  `:1034-1047` and `DispatchOutcome::Entered`'s field doc (`:762-771`) are rewritten to the new
  contract.
- **D2 — Read-only live binding (P5-C3), owned entirely by `src/game`.** New
  `src/game/entity_view.rs`:
  - plain-data `EntityView { char_unique, x, y, kind, level, life }` and
    `EntitySnapshot { local_unique, local: Option<EntityView>, nearby: Vec<EntityView> }`
    (the `nearby` vec in `BTreeMap` key order — deterministic, V-G1);
  - `impl DispatcherState { pub fn entity_snapshot(&self) -> EntitySnapshot }` — a **pure
    projection** (reads `my_char_unique`, `local_char`, `nearby`; mutates nothing);
  - a process-global `std::sync::RwLock<Option<EntitySnapshot>>` store with
    `publish(EntitySnapshot)` / `entity_view() -> Option<EntitySnapshot>` / clear-on-`new`,
    called from `DispatcherState::dispatch` (on `Ok`), `adopt_local` and `new` — **all call
    sites inside `src/game/**`**, which is what keeps this WO's guard to `src/game/**` +
    `src/graphics/**`.
  **Rejected alternative (disclosed):** threading an `Arc<RwLock<…>>` from the `main.rs`
  composition root (the `hwnd_slot` pattern, `main.rs:95`). It would need `src/main.rs` **and**
  `src/client/driver.rs` writes — both outside this WO's guard, and P5-C3 authorizes graphics to
  *read* accessors, not the composition root to grow a second channel.
  **Test isolation (disclosed):** in `cfg(test)` builds `publish` gates on a `CAPTURE`
  `AtomicBool`, so the parallel dispatcher tests never write the store and only T9.2-4 (which
  sets the flag for its body and clears the store before releasing it) ever observes it — no gate
  may otherwise read the store (V-G1). Non-test builds compile the gate out: live publish is
  unconditional.
- **D3 — Entity pass (new `src/graphics/entity.rs`).** `draw_entities(fb, clip, snapshot,
  view_center, screen) -> usize` (drawn count): for each `EntityView`, cull when the Chebyshev
  distance from `view_center` exceeds **25** (E4: `mapdraw.cpp:326,359` — a named constant
  `ENTITY_VIEW_CULL = 25`), else place a marker at
  `draw_center_xy(view_center.0, view_center.1, x, y, screen)` (`src/graphics/screen.rs:147`,
  the exact tile→pixel chain V-G2 already pins) drawn with `Framebuffer::fill_box`
  (`framebuffer.rs:184`). The local character's marker uses a distinct documented RGB565
  constant from the other characters'. **Markers, not sprites** (G4): no art assets exist;
  sprite/animation rendering is 9.3. Iteration order = snapshot order (deterministic); the
  legacy's depth-sorted `pclDrawSequence` (E5) is **not** modelled — disclosed (§11 F-9.2-04).
- **D4 — Live focus.** `render_and_present` (`window.rs:533`) reads `entity_view()` once per
  frame into a new `WindowState.entities: Option<EntitySnapshot>` field before calling
  `render_frame`; `render_frame` sets `state.focus` from the snapshot's local tile when
  `Some(local)`, else keeps `scripted_focus(frame)` (the 9.1 demo path and every existing test
  stay byte-identical — they build `WindowState` with `entities: None`). The 9.1 clamp +
  `camera_offset` then track the live player unchanged (`window.rs:465-478`). `render_frame`
  additionally **returns the `view_center` it drew with** (a `()` → `(i32, i32)` change; callers
  ignore it today).
- **D5 — Input sync (resolves F-9.1-08; authorized `enter_world_view` + T58 amendment).**
  1. `enter_world_view(screen, map_size, center: (i32, i32)) -> MapView` — the centre becomes an
     argument (no more `(32, 32)` literal); both call sites pass the **clamped view centre the
     render actually used**: the `WM_ENTER_WORLD` arm passes `clamp_view_center(state.focus, …)`
     (`window.rs:617-623`), and `render_frame` re-arms the feed **whenever the centre moved**:
     `if let Some(v) = feed.ui().view { if v.center != view_center { feed.enter_world(
     enter_world_view(screen, map_size, view_center)); } }`. The guard `v.view.is_some()`
     preserves 8.4's trigger discipline: a headless/pre-world feed (`view: None`) is still armed
     **only** by `WM_ENTER_WORLD` (D24), so clicks cannot leak before the stage entry; after
     arming, the stored view tracks the camera every frame. Single-writer (D1) holds: `render_frame`
     and `window_proc` run on the same pump thread. `InputFeed::enter_world` / `UiState.view`
     already exist (`feed.rs:64-67`, `intent.rs:60`) — **no `src/input/**` change**.
  2. **T58 amendment (Owner-authorized by this PO):** `enter_world_view_pins_the_render_center_and_map_size`
     (`window/tests.rs:327`) keeps its name but re-scopes its assertions from "center is the
     literal `(32,32)`" to "the supplied centre passes through verbatim" (a non-`(32,32)`
     centre is asserted, purity and degenerate-input pass-through retained). This is the
     F-9.1-08 contract change F-9.1-08 itself flagged as needing Owner sign-off — given here.
- **D6 — Headless by construction (V-G3).** Every function a gate touches is pure or
  `std::sync`-only: `entity_snapshot`, `publish`/`entity_view`, `draw_entities`,
  `render_frame`. No gate constructs a window, HDC, DIB or `BitBlt`; the Win32 present path is
  reached only by the existing `#[ignore]`d operator test (`window.rs:1098`).
- **D7 — Zero new crates.** `Cargo.toml`/`Cargo.lock` stay read-only; markers use inline
  RGB565 constants; no palette, sprite or font files added.

---

## §5 Write guard (exact)

**Edit-allowed — nothing else:**

| # | Path | Constraint |
|:--:|:--|:--|
| W1 | `src/game/entity_view.rs` **(new)** | `EntityView`/`EntitySnapshot`, pure `DispatcherState::entity_snapshot`, the read-only store (`publish`/`entity_view`/clear), inline tests T9.2-3/T9.2-4 |
| W2 | `src/game/dispatcher.rs` | D1 only: `apply_login_many` retention + doc rewrite (`:1034-1047`), `DispatchOutcome::Entered` field docs (`:762-771`), store calls in `dispatch`/`adopt_local`/`new` |
| W3 | `src/game/mod.rs` | `pub mod entity_view;` registration only |
| W4 | `src/game/dispatcher/tests.rs` | T9.2-1 (the in-place re-scope of `a_login_many_npc_record_is_counted_and_skipped`) + T9.2-2 |
| W5 | `src/graphics/entity.rs` **(new)** | D3 `draw_entities` + inline tests T9.2-5/T9.2-6 |
| W6 | `src/graphics/mod.rs` | module registration (`pub mod entity;`) + module-map row only |
| W7 | `src/graphics/window.rs` | D4/D5: `WindowState.entities` field, entity pass + live focus + feed re-arm in `render_frame`, store read in `render_and_present`, `enter_world_view` 3-arg + its call sites, module-doc touch-ups |
| W8 | `src/graphics/window/tests.rs` | T9.2-7/T9.2-8/T9.2-9 + the T58 re-scope (D5.2) |
| W9 | `evidence/9.2/**` | gate logs, mutation-probe record, manifests |
| W10 | `docs/agents/WO-9.2.md` | delivery-note amendments to this file |

**Read-only (any write = write-guard violation = finding):**
`src/main.rs` · `src/client/**` · `src/input/**` (incl. `feed.rs`, `keybinds.rs`, `screen.rs`,
`intent.rs`) · `src/graphics/{screen,map,draw_map,present,camera,window(aside W7/W8),blit,spr,
palette,archive,framebuffer,tick}.rs` — i.e. every graphics file except W5–W8 · `src/game/**`
aside W1–W4 · `src/auth/**`, `src/protocol/**`, `src/net/**` · `tests/**` (incl.
`tests/e2e_loopback/soak.rs:217`) · `Cargo.toml` · `Cargo.lock` · `GoonZu_Source/**` ·
`TASK_MATRIX.md` (Verifier-only) · `CONTRIBUTING*.md`.

**Stop rule:** if a required change lands in a read-only file, **STOP** — file a finding with the
exact `file:line` and return to the Verifier. A finding is the correct output; a guarded edit is
not.

---

## §6 Acceptance criteria (named gate tests)

All must be **headless** (V-G3), **deterministic across two consecutive runs** (V-G1), and carry
a `file:line` anchor (P3-1). Expected arithmetic: **431 → 439 (+8 net)** — T9.2-1 amends an
existing pin in place (rename, no count change), T9.2-2…T9.2-9 are new.

| ID | Test name (exact) | Asserts | Anchor |
|:--:|:--|:--|:--|
| **T9.2-1** | `a_login_many_npc_record_is_counted_and_retained` **(re-scopes `a_login_many_npc_record_is_counted_and_skipped`, `dispatcher/tests.rs:772`)** | an NPC-led mixed batch: NPC uniques **enter `nearby`** with their 68-byte-head `x`/`y`/`kind`/`level`; `Entered { char_uniques: [pc…], npcs: n }` keeps players-only order and the NPC count — the read-only pins `main.rs:340`/`soak.rs:217` are untouched | D1; `Client-Login.cpp:79` (E10); `dispatcher.rs:1049-1067`; `char_info.rs:487-536` |
| **T9.2-2** | `npc_entries_are_maintained_by_logout_and_move_frames` | after retention: opcode 200 moves the NPC's `x`/`y` (`ApplyTarget::Nearby`), opcode 11 removes it — the "no later frame can maintain" objection is falsified with evidence | D1; `dispatcher.rs:1070-1084`, `apply_logout`; `Client-Login.cpp:79` |
| **T9.2-3** | `the_entity_snapshot_projects_dispatcher_state_without_mutating_it` | `entity_snapshot()` equals hand-built expected data (local from `CharClient.x/y` `world_entry.rs:610-612`, nearby sorted by `char_unique`); calling it twice is identical and mutates nothing (state `PartialEq` before/after) | D2; `dispatcher.rs:932-943`, `:808-845` |
| **T9.2-4** | `published_snapshots_round_trip_through_the_read_only_store` | with `CAPTURE` set: a `dispatch` → `entity_view()` returns exactly `state.entity_snapshot()`; with the flag clear: `dispatch` leaves the store untouched; store cleared on read of an empty store (`None`) | D2; `entity_view.rs` (new), call site `dispatcher.rs:992-998` |
| **T9.2-5** | `entity_markers_land_on_their_tiles_screen_position` | for a swept set of in-view tiles: marker pixel == `draw_center_xy(view_center, tile, screen)` with hand-computed goldens (P3-1), and `screen_to_tile(marker, view_center, screen) == tile` (V-G2 fixed point); local marker colour ≠ other marker colour | D3; `screen.rs:147`, `screen_to_tile` `src/input/screen.rs:72`; E8 |
| **T9.2-6** | `entities_beyond_the_25_tile_window_are_culled` | Chebyshev distance 25 draws, 26 does not (both axes, all four quadrants); the returned count equals the drawn markers; an entity at the exact centre always draws | D3; `mapdraw.cpp:326,359` (E4) |
| **T9.2-7** | `the_local_character_tile_becomes_the_camera_focus` | `render_frame` with `entities = Some(snapshot)` at local tile `(41, 17)` (interior of the 64×64 gate map): `state.focus == (41, 17)`, the local marker lands on the screen centre, the frame is byte-identical across two runs (V-G1), and a snapshot with `local: None` leaves `focus` on the scripted value | D4; `window.rs:459-478`, `:538`; camera `camera.rs:141,177` |
| **T9.2-8** | `an_absent_snapshot_falls_back_to_the_scripted_focus` | `entities: None` (every existing scene builder): `render_frame` behaves exactly as 9.1 — scripted focus, no entity pass, backbuffer byte-identical to the 9.1 output for the same frame inputs (the demo and all T9.1 tests stay green unchanged) | D4; `window.rs:520-523`; T9.1-9 `window/tests.rs` |
| **T9.2-9** | `the_click_view_stays_in_sync_with_the_drawn_center` | armed feed + `render_frame` after the focus moves: `feed.ui().view.center == view_center` **the frame drew with** (re-armed), and `screen_to_tile(draw_center_xy(center, tile), center, screen) == tile` for a sweep of live centres — a click on a drawn tile decodes back to that tile; a pre-world feed (`view: None`) is **not** armed by `render_frame` (8.4 D24 preserved) | D5; `window.rs:459-510`, `feed.rs:64-67`, `keybinds.rs:178`, `intent.rs:60` |

**Regression (must stay green, unchanged unless named):**

- All nine WO-9.1 tests `T9.1-1 … T9.1-9` (`camera.rs`, `present.rs`, `window/tests.rs`).
- WO-8.4/7.x window pins: `the_tile_at_the_view_center_lands_on_the_screen_center`,
  `one_tile_steps_move_the_expected_diamond_offsets`, `screen_rect_is_the_off_by_one_backbuffer_rect`
  (screen), the six `draw_map` pins, the two `present` pins, the four `tick` pins (WO-9.1 §6
  list, verbatim), `T40`–`T42`, `T51`, `T56`.
- **T58 `enter_world_view_pins_the_render_center_and_map_size` — re-scoped per D5.2 (name
  retained, assertions amended: supplied centre passes through). This is the one authorized
  contract edit; no other existing assertion may change.**
- Dispatcher suite minus T9.2-1's subject: `a_login_many_body_upserts_one_entry_per_record`
  (`:718`, all-PC batch → `npcs: 0`, `nearby().len() == 2` `:731-735`), the refusal pins
  (`:805`, `:853`), 200/215/241 pins — all unaffected by D1 by construction.
- Read-only pins outside the guard: `src/main.rs:340` (`"Entered { char_uniques: [3], npcs: 0 }"`),
  `src/main.rs:428` `the_stage_record_arms_the_feed_and_a_click_reaches_the_channel`,
  `tests/e2e_loopback/soak.rs:217` (`npcs: 34`), `src/client/driver/tests.rs:594`
  (source-shape pin on `DispatcherState::new(`), `src/game/char_info/tests.rs:835,872`
  (parse-level `is_player` counts), the input suite (`T12`–`T14`, `T45`, `T46`).

---

## §7 Mutation probes (Adversary lane)

≥ 3 required (default 4–5). Each must fail its **named** test at **exit 101**, restore pristine,
and leave the suite green afterwards. Record in `evidence/9.2/mutation-probes.md`. Probes M2 and
M5 transiently touch files inside this WO's own guard (W1/W7) — no read-only file is ever
mutated, so `git checkout -- <file>` after each.

| ID | Mutation | Must fail |
|:--:|:--|:--|
| **M1** | Revert D1 — restore the NPC `continue` skip in `apply_login_many` (`dispatcher.rs:1053-1056`) | **T9.2-1** `a_login_many_npc_record_is_counted_and_retained` |
| **M2** | Swap `x`/`y` in `entity_snapshot`'s `WorldChar` projection (`entity_view.rs`) | **T9.2-3** `the_entity_snapshot_projects_dispatcher_state_without_mutating_it` |
| **M3** | Delete the 25-tile cull in `draw_entities` (draw every entity regardless of distance) | **T9.2-6** `entities_beyond_the_25_tile_window_are_culled` |
| **M4** | Hard-code the focus: `render_frame` keeps `scripted_focus`-era `(32, 32)` and ignores the snapshot's local tile | **T9.2-7** `the_local_character_tile_becomes_the_camera_focus` |
| **M5** | `enter_world_view` ignores its `center` argument (restore the `(32, 32)` literal) | **T9.2-9** `the_click_view_stays_in_sync_with_the_drawn_center` (and the amended T58 passthrough assertion) |
| **M6** | Remove the `publish` call from `DispatcherState::dispatch` | **T9.2-4** `published_snapshots_round_trip_through_the_read_only_store` |

---

## §8 Gates & evidence

All five mandatory gates must exit 0 on a **clean clone at the delivery SHA**, twice (pre- and
post-probe), per `CONTRIBUTING_PHASE5.md` §Verification gates:

1. `RUSTFLAGS=-D warnings cargo check --all-targets`
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo fmt --check` (0 diff lines)
4. `cargo test` (all §6 + all regression tests green; expected **439/439**, counts recorded
   from `test.log`, never handwritten)
5. `cargo doc --no-deps` (0 warnings)

Evidence bundle `evidence/9.2/`: `check.log`, `clippy.log`, `fmt.log`, `test.log`, `doc.log`,
`gate-exits.txt` (+ `postprobe/`, `clonecheck/`), `mutation-probes.md`, `write-guard.txt`,
`env.txt`, `head.txt`, `SHA256SUMS`, `summary.md`, and — if an operator runs the live client
with a real session — a `live/` sub-folder **clearly marked evidence-only, never a gate**
(P5-C4, `CONTRIBUTING_PHASE5.md:153-159`).

---

## §9 Definition of Done

1. §6 tests T9.2-1 … T9.2-9 exist, are named exactly, and pass (431 → 439).
2. All listed regression tests pass **unchanged**, except the single authorized T58 re-scope
   (D5.2) and the T9.2-1 subject rename — no other assertion edit to make room for new code.
3. §7 probes M1–M6 each exit 101 on their named test, pristine restore, green after.
4. Five gates exit 0 twice from a clean clone at the delivery SHA; `fmt.log` 0 bytes,
   `doc.log` 0 warnings.
5. Write guard honoured: the delivered diff touches **only** W1–W10; a `git diff --name-only`
   evidence block is included.
6. Every new legacy citation (E1–E14) is **✅ verified** against `GoonZu_Source/`; inherited
   (E9, E15–E18) re-verified or filed as a finding; **UNVERIFIED** items (E8 body, E12
   insertion site) are not relied upon by any assertion.
7. No gate reads a file that is not committed to the repository (P5-C1); no gate reads the
   global store except T9.2-4 under `CAPTURE` (D2).
8. No Win32 object, window, display or network is constructed by any gate test (V-G3);
   `src/graphics/**` still opens no socket (module rule, `src/graphics/mod.rs:9`).
9. Row 9.2 evidence is copyable from `evidence/9.2/`; the matrix `Tests Baseline` number comes
   from `test.log`.
10. Delivery note appended to this WO by the Implementer; verdict recorded by the Verifier in a
    `docs(qc)` commit (the Implementer never writes status).

---

## §10 Non-goals (this step only)

- No sprite/animation rendering, name plates, HP bars, entity selection or chat UI (→ 9.3).
- No `pclDrawSequence` depth sort, no fog cull, no KindInfo/ATB attribute model (§11 F-9.2-04/05).
- No new opcodes, no wire changes, no server-side work (`dispatcher` keeps its six opcodes).
- No live-server run as a gate (P5-C4); live runs are evidence only.
- No camera behaviour beyond focus-follow (no edge-pan, free-scroll, zoom — Phase V non-goals).
- No new crate, no `winit`, no asset files (`Cargo.*` read-only).
- No edits to `src/main.rs`, `src/client/**`, `src/input/**`, `tests/**` — the binding must fit
  inside `src/game/**` + `src/graphics/**` (D2), which is this WO's guard by Owner instruction.
- No `TASK_MATRIX.md` update by the Implementer (Verifier copies row 9.2 at sign-off).

---

## §11 Disclosed findings & risks (raised at definition time)

| ID | Item | Class | Disposition |
|:--:|:--|:--|:--|
| **F-9.1-04** | `apply_login_many` (`src/game/dispatcher.rs:1049`) skips NPC records and returns only a count → `nearby` holds players only; the live world-entry broadcast is NPC-led (34 × 68-byte records). Deferred to 9.2 by `CONTRIBUTING_PHASE5.md:145-151`. | **RESOLVED by D1** | Owner PO for 9.2 explicitly authorizes the minimal `src/game/dispatcher.rs` write (W2). Outcome semantics preserved so every read-only pin stays green; the skip doc `:1040-1047` is rewritten, not deleted silently. T9.2-1/T9.2-2 pin the new contract. |
| **F-9.1-08** | Input view locked to `(32, 32)` while the drawn centre follows the focus → click-to-move decodes against a stale centre (disclosed on `enter_world_view`'s doc, `window.rs:844-852`). | **RESOLVED by D5** | Owner PO explicitly authorizes the `enter_world_view` signature change **and** the T58 pinned-test amendment (D5.2). Per-frame re-arm keeps the stored view exact; 8.4's one-shot arming discipline (D24) is preserved by the `view: None` guard and pinned by T9.2-9. |
| **F-9.2-01** | **No char sprite/animation assets exist in either tree** (F-9.1-01 scan) — "render the NPCs" cannot mean sprite art. | Constraint | Accepted: D3 draws position-faithful **markers** (documented RGB565 constants). Sprite art, KindInfo sizing (`ImageXsize`, E8) and animation are 9.3. Disclosed so the Verifier holds 9.2 to positions only. |
| **F-9.2-02** | **UNVERIFIED legacy chain:** `PushChar` buffers (`Client-SetChar.cpp:43-57` ✅) and `PopChar` gates on the village structure (`:66` ✅), but the exact world-list insertion site after `PopChar` was not traced. | Provenance | Not relied upon: D1's assertion set cites only E10 (`Client-Login.cpp:79` — both record kinds survive the walk) and the port's own parse/apply path. If the Implementer needs the insertion site, trace it then; file a finding if it disagrees. |
| **F-9.2-03** | **The store is process-global.** Two risks: (a) a gate accidentally reading it would inherit parallel-test junk; (b) the `#[ignore]`d operator run shares the lib test binary with dispatcher tests, so its first frames could transiently observe a test-published snapshot. | Design cost of D2 | Mitigated by construction: `CAPTURE` gating makes dispatcher tests non-publishing (a); the operator path self-heals — `render_frame` re-derives focus every frame and `None`/junk falls back or snaps back on the next publish, and the operator run is evidence-only (P5-C4). Rule written into D2: **no gate reads the store except T9.2-4.** |
| **F-9.2-04** | Legacy draws fog (`mapdraw.cpp:338,360`), dead-order immediate draws (`:345,362`) and a depth-sorted `pclDrawSequence` (`:351-352,368-369`); the port models none of these. | Stated divergence | Out of scope (§10). Markers are drawn in deterministic snapshot order; no fog exists in the port's map model. Disclosed as a visual divergence for the Verifier; not an assertion. |
| **F-9.2-05** | Legacy gates some char draws on KindInfo attributes (`ATB_MONSTER`/`ATB_SYSTEMNPC`, `mapdraw.cpp:331-333`) and per-char `siRX/siRY` sprite offsets (`Char-Draw.cpp:587-588`); the port models neither. | Stated divergence | Out of scope: `WorldChar` carries `kind` (rendered as data, not interpreted), markers are centred on the tile with zero per-char offset. Disclosed; no assertion depends on attributes. |
| **F-9.2-06** | NPC **movement** after entry: the dispatcher sees position truth only via opcode 6 (birth/re-broadcast) and 200 (`MoveTo`). Whether the live server moves NPCs through other opcodes is **UNVERIFIED**. | Open question for live evidence | The port renders what the wire carries (P3-1). If a live run shows static NPCs, file a finding against the opcode set — a `src/protocol`/`src/game` discovery, not a rendering defect. Noted for the 9.2 live-evidence pass. |

---

## §12 Approval

This work order is the Step 9.2 definition. Per definition-before-implementation, **no line of
Step 9.2 code may be written before the Owner signs off on this document.**

- Authored: Scribe lane, 2026-12-22, under the Owner's 9.2 kickoff PO (baseline `1494d98`).
- Requires: **Owner sign-off** before the Implementer lane starts.

---

## §13 Return blocks (append; do not rewrite the sections above)

### Delivery note - Implementer

**Branch:** `step/9.2-live-entity-rendering` · **Sync point / baseline:**
`1db822a218c8a5802bd51240b6c6920c5a1189c8` (= `origin/main` after `git pull --ff-only`;
`HEAD == origin/main == 1db822a` confirmed before any edit; baseline **431/431**) ·
**Code delivery SHA:** **`8177359846f0c76ee8353e19a25783cc98475f60`** (parent `1db822a`) ·
**Delivered:** 2026-12-23 · **Baseline from `test.log`: 431 → 439/439 (+8 = T9.2-1 in-place
rename + T9.2-2…T9.2-9)** — 390 lib (382 + 8) + 2 `goonzu_client` bin + 11 `asset_fixtures` +
25 `e2e_loopback` + 11 `input_loopback`; ignored **6 → 6 unchanged** (the `#[ignore]` set is
byte-identical across `1db822a..8177359` — no test was ignored, deleted, or added to make room).
This §13 note lands in the follow-up commit on the same branch (a note commit cannot cite its
own SHA).

**Five gates** (`RUSTFLAGS=-D warnings` on gate 1; all exit 0), run **three** times — pre-probe,
post-probe, and a fresh `git clone` of this repo checked out at the delivery SHA (porcelain `[]`
before gating, P5-C1):

| Gate | pre-probe | post-probe | clean clone @ `8177359` |
|---|---|---|---|
| `cargo check --all-targets` | 0 | 0 | 0 |
| `cargo clippy --all-targets -- -D warnings` | 0 | 0 | 0 |
| `cargo fmt --check` (0-byte log) | 0 | 0 | 0 |
| `cargo test` — **439 passed / 0 failed / 6 ignored** (identical all three runs, V-G1) | 0 | 0 | 0 |
| `cargo doc --no-deps` (0 warnings) | 0 | 0 | 0 |

Evidence: `evidence/9.2/` — `check.log`, `clippy.log`, `fmt.log`, `test.log`, `doc.log`,
`gate-exits.txt`, `postprobe/*`, `clonecheck/*`, `mutation-probes.md`, `probe-logs/*`,
`write-guard.txt`, `env.txt`, `head.txt`, `status-pre.txt`, `summary.md`, `SHA256SUMS`. No
`live/` folder: no operator ran a real session in this step (evidence-only option not exercised).

**Named acceptance tests (§6, all 9, exact names):** T9.2-1
`a_login_many_npc_record_is_counted_and_retained` (in-place re-scope of
`a_login_many_npc_record_is_counted_and_skipped`), T9.2-2
`npc_entries_are_maintained_by_logout_and_move_frames` (`src/game/dispatcher/tests.rs`);
T9.2-3 `the_entity_snapshot_projects_dispatcher_state_without_mutating_it`, T9.2-4
`published_snapshots_round_trip_through_the_read_only_store` (`src/game/entity_view.rs`);
T9.2-5 `entity_markers_land_on_their_tiles_screen_position`, T9.2-6
`entities_beyond_the_25_tile_window_are_culled` (`src/graphics/entity.rs`); T9.2-7
`the_local_character_tile_becomes_the_camera_focus`, T9.2-8
`an_absent_snapshot_falls_back_to_the_scripted_focus`, T9.2-9
`the_click_view_stays_in_sync_with_the_drawn_center` (`src/graphics/window/tests.rs`). All
§6 regression pins pass **unchanged** except the two authorized edits (T9.2-1 subject rename,
T58 re-scope per D5.2) — no other assertion touched; read-only pins `main.rs:340`, `main.rs:428`,
`soak.rs:217`, `driver/tests.rs:594`, `char_info/tests.rs:835,872` green untouched.

**Mutation probes (§7): 6/6 reproduced at exit 101** on the tabled named test (M5 additionally
failed the amended T58 in a second run), each with `git checkout HEAD -- <file>` restore +
`git status --porcelain` = `?? evidence/9.2/` only, full gate set green after all restores —
diffs and failing assertions in `evidence/9.2/mutation-probes.md`: M1 → T9.2-1 (NPC skip
restored), M2 → T9.2-3 (x/y swap), M3 → T9.2-6 (cull deleted), M4 → T9.2-7 (focus hard-coded
`(32, 32)`), M5 → T9.2-9 + T58 (`center` ignored), M6 → T9.2-4 (`publish` deleted). Probes ran
against the committed delivery SHA (committed **before** probing specifically so restores are
commit-exact). A first attempt against the then-uncommitted tree mis-restored and was fully
recovered before delivery — disclosed as F-9.2-08 below; every recorded number comes from the
valid run.

**Write guard (§5) — `git diff --name-only 1db822a..8177359`:**

```
src/game/entity_view.rs        (W1, new — EntityView/EntitySnapshot, entity_snapshot, store, T9.2-3/4)
src/game/dispatcher.rs         (W2 — D1 retention, store calls, my_char_unique accessor)
src/game/mod.rs                (W3 — `pub mod entity_view;` + doc bullet)
src/game/dispatcher/tests.rs   (W4 — T9.2-1 re-scope, T9.2-2)
src/graphics/entity.rs         (W5, new — draw_entities + T9.2-5/6)
src/graphics/mod.rs            (W6 — `pub mod entity;` + module-map row)
src/graphics/window.rs         (W7 — D4/D5)
src/graphics/window/tests.rs   (W8 — T9.2-7/8/9 + T58 re-scope)
```

W9 (`evidence/9.2/**`) and W10 (this note) land in the follow-up docs commit. Every read-only
path empty (full audit: `evidence/9.2/write-guard.txt`). Zero new crates; no gate constructs a
Win32 object, window, display or network (V-G3); no gate reads the global store except T9.2-4
under `CAPTURE` (DoD 7 / D2).

**Deviations (§4 permits if §6 holds — all §6 tests green):**

1. **D3 layer order:** the entity pass runs **after** the overlay blit in `render_frame`, not
   between map and overlay. The WO fixes the primitives, not the layer order; the demo sprite
   covers the screen centre, so markers drawn before it would be buried under it, and the legacy
   draws characters after the map layer anyway (`Draw.cpp:925-940`, `Char-Draw.cpp:1142`).
   Disclosed on `render_frame`'s doc; T9.2-7's pixel goldens depend on it.
2. **D2 capture flag is thread-local, not a global `AtomicBool`:** in `cfg(test)` both `publish`
   and `clear` gate on a `thread_local! { CAPTURE: Cell<bool> }`. A *global* flag would let a
   **parallel** dispatcher test's `dispatch` publish into the store during T9.2-4's capture
   window — defeating the very isolation D2 states ("the parallel dispatcher tests never write
   the store"). Live (non-test) builds publish unconditionally, exactly the WO's contract.
   See F-9.2-07.
3. **W2's constraint line, one accessor beyond its enumeration:** the W1 projection
   (`entity_snapshot`, an inherent impl on `DispatcherState` living in `entity_view.rs`) must
   read the private `my_char_unique` field, so W2 gained the read-only accessor
   `pub fn my_char_unique(&self) -> i32` (precedent: `world_entry.rs:807`). File-granular guard
   honoured (W2 is the file); no behaviour change; disclosed so the Verifier holds W2 to D1 +
   store calls + this accessor.
4. **`render_frame` returns `(i32, i32)`:** the `view_center` it drew with — D5's re-arm and
   T9.2-7/T9.2-9's assertions need the exact centre; existing callers ignore the value (not
   `#[must_use]`), so no call-site changed beyond the signature.
5. **`draw_entities` count semantics:** the returned `usize` counts **cull-passed marker
   draws** (fill-box invocations), i.e. distance ≤ 25 regardless of framebuffer clipping —
   documented on the fn; T9.2-6 asserts `count == drawn markers` on a fixture where every
   cull-passed marker is on-screen, and off-screen marker pixels are never asserted.
6. **T58 re-scope (D5.2, authorized):** `enter_world_view` is now 3-arg; T58's name is retained
   and its centre assertion amended to the pass-through contract with a non-`(32, 32)` centre;
   purity and degenerate pass-through assertions retained.

**Findings raised during implementation (for the Verifier):**

- **F-9.2-07 — `CAPTURE` thread-local vs the WO's literal "global `AtomicBool`".** Class:
  deviation-by-strengthening (D2's *intent* — parallel-test isolation — is what a global flag
  would break; see Deviation 2). The flag is `cfg(test)`-only, both store gates (`publish`,
  `clear`) honour it, `DispatcherState::new` clears (D2 clear-on-new), and T9.2-4 arms it with a
  `Drop` guard that clears the store before releasing. No gate other than T9.2-4 reads the store.
- **F-9.2-08 — probe-restore incident (process, recovered).** The first probe attempt ran
  against the uncommitted tree: `git checkout --` on tracked-uncommitted `dispatcher.rs` wiped
  the W2 edits, which compile-broke the first M2/M3 runs (proving nothing), and the untracked
  new files could not be restored by pathspec (mutations reverted by hand). Recovery: W2
  re-applied, residues reverted, five gates re-run green, tree committed, probes re-run from the
  commit with `git checkout HEAD --`. Full disclosure + evidence in
  `evidence/9.2/mutation-probes.md`; no gate result in the bundle came from a mutated tree.
- **E-citation re-verification (DoD 6):** every §2 citation relied upon was re-checked against
  `GoonZu_Source/` while implementing — E1 `Draw.cpp:925/122/143` (GameDraw → GameDrawMap →
  `DrawObj`), E2/E4 `mapdraw.cpp:399,406,326,359` (focus-tile cull, `length > 25 continue`),
  E3 decl/def located (`CharManager.h:76`, `CharManager.cpp:488`), E5–E7 `mapdraw.cpp:331-369`
  (kind gates, dead-order draw, depth-sorted push — none relied on, F-9.2-04/05), E8
  `Char-Draw.cpp:1142,544-590`, E10 `Client-Login.cpp:53-85` (**both** PC and NPC branches reach
  `PushChar(&clinfo)` at `:79`). The UNVERIFIED items (F-9.2-02: `PopChar` world-list insertion
  site) are **not** relied upon by any assertion. Inherited E9/E15–E18 unchanged in meaning.
- **Regression arithmetic cross-check:** 431 → 439 is +8 with zero net changes elsewhere —
  `test.log` totals (390+2+11+25+11) and the byte-identical `#[ignore]` set are recorded from
  the logs, never handwritten (§8).

**Stopped for Verifier review.** No merge, no push, no `TASK_MATRIX.md` edit (row 9.2 copy
target: **439/439**, taken from `evidence/9.2/test.log`).

---

### Verdict - Verifier

**Step 9.2 — Live Entity Rendering · independent Verifier (S4) review · 2026-12-23.**
Delivery: code **`8177359846f0c76ee8353e19a25783cc98475f60`** / docs+evidence
**`83144f710c5841f5ba9c6649818cbc586ed83852`** (baseline `1db822a`). Verifier lane
independent from the Implementer; every gate, probe and record below was produced by
the Verifier from fresh artifacts, not copied from the delivery bundle.

**Write guard (§5) — COMPLIANT.** `git diff --name-only 1db822a..8177359` is exactly
W1–W8 (8 files: `src/game/{entity_view.rs,dispatcher.rs,mod.rs,dispatcher/tests.rs}`,
`src/graphics/{entity.rs,mod.rs,window.rs,window/tests.rs}`); zero paths outside the
guard — `src/main.rs`, `src/client/**`, `src/input/**`, `tests/**`, `Cargo.*` untouched.
Red-flag scan: 0 added `#[ignore]`, 0 added `#[allow]`, 0 `todo!`/`unimplemented!`,
`#[ignore]` set ±0 across the diff (6 → 6); the single deleted line matching `assert`
is a doc comment from the authorized T58 re-scope (D5.2).

**Gates (§8) — 2/2 runs green on an independent clean clone.** Fresh
`git clone git@github.com:psi-ginger/rust_iwczn_client_II.git` checked out at `8177359`,
porcelain `[]` before run 1:

| Gate | run 1 (pre-probe) | run 2 (post-probe) |
|---|---|---|
| `RUSTFLAGS=-D warnings cargo check --all-targets` | 0 | 0 |
| `cargo clippy --all-targets -- -D warnings` | 0 | 0 |
| `cargo fmt --check` (0-byte log) | 0 | 0 |
| `cargo test` — **439 passed / 0 failed / 6 ignored** (parsed from `test.log`) | 0 | 0 |
| `cargo doc --no-deps` (0 warnings) | 0 | 0 |

**Mutation probes (§7) — 6/6 (+ T58) independently reproduced at exit 101**, each
applied by the Verifier to the committed delivery SHA, run as the named test, then
restored with `git checkout HEAD -- <file>` and confirmed `git status --porcelain` = `[]`:

| ID | Named test failed (exit 101) | Panic anchor |
|---|---|---|
| M1 | `a_login_many_npc_record_is_counted_and_retained` | `dispatcher/tests.rs:807` |
| M2 | `the_entity_snapshot_projects_dispatcher_state_without_mutating_it` | `entity_view.rs:272` |
| M3 | `entities_beyond_the_25_tile_window_are_culled` | `entity.rs:286` |
| M4 | `the_local_character_tile_becomes_the_camera_focus` | `window/tests.rs:711` |
| M5 | `the_click_view_stays_in_sync_with_the_drawn_center` (+ T58 `enter_world_view_pins_the_render_center_and_map_size` in a second run) | `window/tests.rs:851` / `:346` |
| M6 | `published_snapshots_round_trip_through_the_read_only_store` | `entity_view.rs:346` |

**Findings & deviations — all adjudicated NON-BLOCKING:**

- **F-9.2-07** (`CAPTURE` thread-local vs the literal "global `AtomicBool`") —
  non-blocking, deviation-by-strengthening. Verified in code: thread-local `Cell<bool>`
  (`entity_view.rs:84`); both `publish` and `clear` gate on it under `cfg(test)`
  (`:136`, `:164`); the `Capture` guard clears the store and disarms panic-safely on
  drop (`:236-239`); non-test builds publish unconditionally (the WO's live contract).
  A *global* flag would let a parallel dispatcher test publish during T9.2-4's capture
  window — defeating D2's isolation intent, which the thread-local upholds. Only
  T9.2-4 reads the store (DoD 7 verified).
- **F-9.2-08** (probe-restore incident, process) — non-blocking, fully recovered and
  disclosed. The decisive evidence is this review's own probe run: 6/6 from the
  committed SHA with porcelain `[]` after every restore and both gate runs green, plus
  bundle integrity 31/31 — no recorded number in the bundle derives from a mutated tree.
- **Deviations 1–6** — non-blocking: (1) D3 layer order (entity pass after the overlay
  blit; legacy draws characters after the map layer — `Draw.cpp:925-940`,
  `Char-Draw.cpp:1142` — disclosed on `render_frame`; T9.2-7's goldens pin it);
  (2) = F-9.2-07; (3) W2's `my_char_unique` accessor is read-only
  (`dispatcher.rs:995`, precedent `world_entry.rs:807`), file-granular guard honoured
  (W2 is the file), zero behaviour change; (4) `render_frame -> (i32, i32)` return —
  existing callers ignore it, no other call-site changed; (5) `draw_entities` count =
  cull-passed marker draws, documented on the fn, T9.2-6's fixture is on-screen;
  (6) T58 re-scope — pre-authorized by D5.2, name retained.
- **F-9.2-01…06** stand as dispositioned at definition time. **F-9.2-06 live
  observation:** during the ~20 s in-world window the server sent no frame for any
  `char_unique != 22` and no non-local opcode-200 — NPCs were static in-window. If
  pursued this is a `src/protocol`/`src/game` opcode-discovery item, not a rendering
  defect (the port renders what the wire carries, P3-1).

**Spot checks:** V-G1 — identical test counts across both clean-clone runs (439/439/6);
V-G3 — no Win32 object, window, socket or network call in either new file; P3-1 —
E4 confirmed at `GoonZu_Source/.../mapdraw.cpp:326` (Chebyshev `length`) and E10 at
`Client-Login.cpp:79` (`PushChar(&clinfo)` in the record walk); evidence bundle
`SHA256SUMS` **31/31 verified** by the Verifier.

**Mandatory live real-test (V-G4 / P5-C4, evidence only) — 6/6 PASS.** Step 9.2
binary built by the Verifier from `8177359` in the clean clone; temp harness
(`Temp\opencode\gui_verify_91.ps1`, reconstructed-equivalent flow — no repository file
created or modified); tunnels front `0.tcp.ap.ngrok.io:27184` / game `:27308`;
credentials process-env only (Owner-supplied, never printed, logged or recorded);
harness exit **0**, stderr **0 bytes**, 0 residual processes:

| # | Stage | Result | Evidence (client DEBUG, redacted) |
|---|---|---|---|
| 1 | Login (front + game handshake) | PASS | `entered=True exited=False`; front handshake `stage=SecretKey` -> `world list worlds=1` -> `game handshake complete char_unique=22` |
| 2 | Enter World (opcode 6 / NPCs) | PASS | `character selected stage=CharSelected slot=0` -> `opcode=6 outcome=Entered { char_uniques: [], npcs: 34 }` |
| 3 | Move (click -> order echo + opcode 200) | PASS | baseline `echo=0 200=0` -> click `400,300` -> `order echo reported char_unique=22 target=Local` + `opcode=200 outcome=Applied` |
| 4 | SitDown (Insert -> order echo) | PASS | `VK_INSERT` -> `order echo reported char_unique=22 target=Local` |
| 5 | Chat `"hi"` (117 -> 118 echo) | PASS | `opcode=118 outcome=Chat(ChatMessage { ... player_name: "Tester2", text: "hi" })`; no disconnect |
| 6 | Heartbeat / Teardown | PASS | `heartbeat_after_chat=True`; `disconnect\|error\|warn\|refus = 0`; stderr 0 bytes; process alive through scan |

Window `hwnd=263068 rect=0,0 - 784,561`; raw log 65 lines
(`Temp\opencode\live91\`, retained in operator temp, evidence-only, not committed).
Redaction: no credential values, no raw front opcode 1 / game opcode 2 payload bytes
in any record above or in the retained logs.

**VERDICT: PASSED.** Row 9.2 set to `PASSED` / `8177359` / `439/439` in
`TASK_MATRIX.md` and `CONTRIBUTING_PHASE5.md`; redacted live matrix archived at
`evidence/9.2/live/README.md`.

**STOP — no merge to `main`, no push to `origin` — awaiting explicit Owner approval.**
