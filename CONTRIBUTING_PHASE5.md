# GoonZu Client Rust — Phase 5 Governance (Step 9 onward)

> **Scope of this document.** `CONTRIBUTING.md` governs Steps 1.1–5.4 (Phase II — a closed,
> audited record of delivered work). `CONTRIBUTING_PHASE2.md` governs Step 6 (closed and
> audited). `CONTRIBUTING_PHASE3.md` governs Step 7 (closed and audited).
> `CONTRIBUTING_PHASE4.md` governs Step 8 (closed and audited 2026-12-22).
> **This document governs Step 9.0 onward — Phase V: Live World Rendering & Playable HUD**,
> which turns the already-shipped decode + window + input layers into an on-screen world:
> real map/tile/palette data reaching the 2D render loop, a camera that tracks the player
> instead of the Phase IV `0,0` anchor, entities drawn at their live world-map tile, and a
> minimal status/chat HUD. It was established **2026-12-22** by the Owner's Phase V kickoff PO
> (Scribe lane), on the signed-off Phase IV baseline `origin/main` @ **`53bdfd7`**
> (**37/37** rows `PASSED`, five gates green at **422/422**).
>
> **Status:** `CONTRIBUTING_PHASE5.md` + the `TASK_MATRIX.md` Phase V tracker + `WO-9.1.md`
> are the Step 9.0 deliverable (definition-before-implementation). **No Step 9.x row may be
> implemented before its work order exists.**

---

## Inherited verbatim from `CONTRIBUTING.md` / `PHASE2` / `PHASE3` / `PHASE4`

The following apply **unchanged** to every Phase V step. The earlier documents are canonical;
this list is the pointer, not a fork:

1. **Core philosophy** — zero-evasion, precision micro-steps; zero tolerance for stubbing,
   fake mocks, or unverified loops (`CONTRIBUTING.md`, philosophy section).
2. **The five mandatory gates** — `RUSTFLAGS=-D warnings cargo check --all-targets`,
   `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` (stock rustfmt defaults,
   no `rustfmt.toml` in this repo), `cargo test`, `cargo doc --no-deps` (0 warnings). A gate
   that is not exit-0 blocks the row (`CONTRIBUTING.md`; gate commands recorded at
   `CONTRIBUTING_PHASE2.md:238-239`).
3. **The three execution invariants** — never jump steps; never hide failures; never stub
   (`CONTRIBUTING.md`, "Execution Invariants for AI Agents").
4. **Lane separation & the status writer** — an Implementer never writes `TASK_MATRIX.md` or
   its own `PASSED`; status stays `PENDING` until the Verifier records a verdict in a
   `docs(qc)` commit; the Scribe authors work orders and governance docs only; the Custodian
   merges and owns repo hygiene (`CONTRIBUTING_PHASE2.md` "Multi-agent execution model",
   reaffirmed `CONTRIBUTING_PHASE3.md` and `CONTRIBUTING_PHASE4.md`).
5. **Byte/offset parity (P3-1) and typed refusal (P3-2)** — every layout is coded to the
   canonical legacy source under `GoonZu_Source/` and cited `file:line`; where a work order's
   prose and the cited source disagree, **the source wins** and the discrepancy is filed as a
   finding; malformed input returns a named, typed error, never a panic or a silent partial
   (`src/graphics/mod.rs` module docs, inherited from `CONTRIBUTING_PHASE3.md`).
6. **Headless test discipline (P3-3 / P4-C4)** — gate tests construct **no Win32 object, no
   window, no display, no network**; the windowed path compiles under `check`/`clippy` but is
   exercised only by the `#[ignore]`-d operator test (`src/graphics/mod.rs`,
   `CONTRIBUTING_PHASE4.md` P4-C4).
7. **Definition-before-implementation** — the WO is authored and signed off before the first
   code byte of its step.
8. **Zero new crates** — no new dependency unless a WO names it and justifies it explicitly
   (zero-new-crates precedent, `WO-7.2.md` R1; `CONTRIBUTING_PHASE4.md` non-goals).
9. **Merge policy** — fast-forward only, or `--no-ff` under explicit Custodian directive with
   disclosure (7.2/7.3/7.4 precedent), per `CONTRIBUTING_PHASE2.md:256`.
10. **Evidence discipline** — every `Tests Baseline` number is copyable from a log in that
    row's `evidence/` directory; S4 verification runs on a clean clone at the delivery SHA;
    manifests are re-hashed against committed bytes; findings follow the Haru/CAPA discipline.

---

## Phase V charter decisions (binding, as authorized 2026-12-22)

### P5-C1 — Real asset binding, headless gates, synthetic gate fixtures

Step 9.1 binds the **real decode pipeline** (`parse_map` → `draw_map` → framebuffer → present)
into the render loop, replacing the demo's hand-built map.

**Verified constraint — no real `.Map` exists in this tree.** Two independent recursive passes
over the repo (excluding `target/`) found exactly three asset files:

| File | Size |
|:--|:--|
| `GoonZu_Source/MapTileDiv/MapTileDiv/Mask.Spr` | 4,896 B |
| `GoonZu_Source/CharactorCombination/Data/monarch.pal` | 768 B |
| `GoonZu_Source/CharactorCombination/Pal/monarch.pal` | 768 B |

No `.Map` and no `.Mpr` anywhere. This is the already-adjudicated P3-4 posture
(`WO-7.1.md` R2; `src/graphics/mod.rs` module docs: map and archive fixtures are
**synthetic by necessity**).

Consequences, binding:

- **Gate tests** build the map with the in-tree synthetic builders
  (`src/graphics/draw_map.rs:206 synthetic_map`, `src/graphics/window.rs:641 build_scene`)
  and decode the **real** `Mask.Spr` / `monarch.pal` fixtures.
- **A real `.Map` file, if any, is an operator-supplied runtime input** (path passed in at
  run time). Loading it successfully on screen is **live evidence, never a gate**
  (`CONTRIBUTING.md:45` — "A live pass is **evidence**, not a gate").
- **No gate may depend on a file that is not committed to the repository.**

### P5-C2 — The camera: Phase IV Q4 lifted, `SCREEN_RX/RY` becomes runtime

Phase IV charter **Q4** fixed the camera anchor at zero:
`GetScreenRX/RY = 0` (`Client.cpp:1005` — verified: `siRX = siRY = 0;`). The port pinned that
as two constants, `src/graphics/present.rs:43` (`pub const SCREEN_RX: i32 = 0;`) and
`src/graphics/present.rs:45` (`pub const SCREEN_RY: i32 = 0;`), consumed by
`present_crop` at `src/graphics/present.rs:64-71`.

Phase V lifts Q4. The legacy semantics being ported (all verified against source):

| Legacy fact | Citation (verified) |
|:--|:--|
| Setter | `GoonZu_Source/GoonZuWorld/Client/Client.h:1071` — `void SetScreenRXY(SI32 rx, SI32 ry)` |
| Getter | `GoonZu_Source/GoonZuWorld/Client/Client.h:1077` — `SI32 GetScreenRX()const {return siRX;}` |
| Base-class default is **0** (why Q4 was ever safe) | `GoonZu_Source/GoonZuWorld/CommonLogic/CommonLogic.h:837` — `virtual SI32 GetScreenRX()const {return 0;}` |
| `siRX` initialised to 0 | `GoonZu_Source/GoonZuWorld/Client/Client.cpp:1005` — `siRX = siRY = 0;` |
| Camera recomputed from a **focus tile** | `Client.cpp:4511-4515` — `VirtualMapX = tilex;` → `GetXYDotFromXYCord(VirtualMapX, VirtualMapY, centerx, centery);` → `rx = dstscreenx - centerx; ry = dstscreeny - centery;` then `Client.cpp:4527` — `SetScreenRXY(rx, ry);` |
| Per-frame source is the **local char record `CR[1]`** | `GoonZu_Source/GoonZuWorld/Client/Draw/Draw.cpp:192-195` — `rx = pclCM->CR[1]->GetRX(); ry = pclCM->CR[1]->GetRY();` then `Draw.cpp:201` — `SetScreenRXY(rx, ry);` |
| Change detection (what must become observable) | `Draw.cpp:1066` — `if(oldrx != GetScreenRX() \|\| oldry != GetScreenRY())`, captured at `Draw.cpp:1078-1079` |
| View-centre tile source of truth | `GoonZu_Source/GoonZuWorld/common/Map/MapClient/Map-Client.cpp:82` — `VirtualMapX = VirtualMapY = 0;` |
| tile → screen | `Map-Client.cpp:175` — `cltMapClient::TransFromRealDotToScreenDot`, body `:178-179` |
| screen → tile (the inverse) | `Map-Client.cpp:183` — `cltMapClient::TransFromScreenToRealXY`, body `:185-187` |
| Map-edge bound | `Map-Client.cpp:233` — `if(VirtualMapX - pclclient->siClientScreenHalfSize <= x && x < VirtualMapX + …)` |

**Binding rule:** `rx`/`ry` are **dot offsets derived from a focus tile**, not tile
coordinates themselves. Phase V therefore makes the camera a *runtime value computed from the
focus tile* — the port's `MapView.center` (`src/input/screen.rs:32`, already documented as
≡ legacy `VirtualMapX/Y`, `Map-Client.cpp:185`) stays the view centre, and the RX/RY offset
becomes a runtime term alongside it.

**Minimal-diff rule:** `present_crop` (`src/graphics/present.rs:64`) is a `const fn` used by
named gate tests `crop_is_the_one_tile_border_for_every_mode` (`present.rs:167`) and
`crop_never_reaches_past_the_backbuffer` (`present.rs:213`). **Add** a runtime variant
(`present_crop_at(geometry, rx, ry)`) and keep `present_crop` as the `rx = ry = 0` wrapper, so
those tests stay green unchanged. A signature-breaking rewrite of `present_crop` requires an
explicit finding and Verifier sign-off.

### P5-C3 — Entity truth stays in `DispatcherState`; graphics reads, never writes

All live entity data already exists and is **read-only** to Phase V:

| Fact | Citation (verified) |
|:--|:--|
| `DispatcherState` — `my_char_unique`, `local_char`, `local_delta`, `nearby: BTreeMap<i32, WorldChar>` | `src/game/dispatcher.rs:932-943` |
| `nearby` is "born from opcode 6" | `src/game/dispatcher.rs:941` |
| Dispatch entry point | `src/game/dispatcher.rs:992` (`dispatch(&mut self, cmd: u16, …)`), `match cmd` at `:993` |
| Local avatar `CharClient` — `x`/`y` are **map tile coords** | `src/game/world_entry.rs:597-625`; `x` at `:610` (`uiX`, `Client-Login.cpp:193`), `y` at `:612`, `life` at `:607`, `map_index` at `:615` |
| `WorldChar` — `x`/`y` tile coords, `life`, `mana`, `pip` | `src/game/dispatcher.rs:808-845`; `x` at `:828` (`uiX` opcode 6 / `siX` via `MoveTo` opcode 200), `y` at `:830` |
| Opcodes of record | `RESPONSE_LOGINMANY = 6` (`src/game/char_info.rs:88`); `RESPONSE_LOGOUT = 11` (`src/game/dispatcher.rs:177`); `RESPONSE_CHAT = 118` (`:179`); `RESPONSE_CHARUPDATE = 200` (`:181`); `RESPONSE_PERSON_IP = 215` (`:183`, carries the parameta box `pip`); `RESPONSE_ORDER = 241` (`:187`); `REQUEST_CHAT = 117` (`src/game/action.rs:43`) |

**Binding rule:** `src/graphics/**` may **read** this state through public accessors only.
It never mutates `DispatcherState`, never parses a frame, and never opens a socket — the
module-tree rule "No network anywhere in this module tree" (`src/graphics/mod.rs`) stands.

> **⚠ Disclosed dependency for Step 9.2 (not 9.1):** `apply_login_many`
> (`src/game/dispatcher.rs:1049`) **skips NPC records** and returns only a count — its own doc
> at `:1034-1047` states NPC records are skipped because nothing in the dispatcher models
> them (LIVE-01, `docs/rca/2026-10-28-live-opcode6-npc-stride.md`). `nearby` therefore holds
> **players only**. Rendering live NPCs (9.2) requires retaining NPC records, which is a
> `src/game/**` change **outside any `src/graphics/**` write guard** and must be scoped in
> `WO-9.2.md` as its own decision. 9.1 does not touch it.

### P5-C4 — Live visual verification is evidence, never a gate

Inherited unchanged (`CONTRIBUTING.md:45`; `CONTRIBUTING_PHASE2.md` "live pass is evidence";
`CONTRIBUTING_PHASE4.md` non-goals: "No live-server run as a gate"). Phase V is the first
phase whose *product* is visual, so this rule is load-bearing: an on-screen result is
**evidence** recorded under `evidence/9.x/`; it never substitutes for a green headless gate,
and a green gate never claims a visual result it did not measure.

---

## Verification gates for a Phase V step

A Phase V row may be marked `PASSED` only when, in addition to the five mandatory gates
(all exit-0, evidence in `evidence/9.x/` on a clean clone at the delivery SHA):

1. **Headless determinism (V-G1).** Every load-bearing assertion is pure: same input bytes →
   same framebuffer/offset output, run twice with identical results. No wall-clock, no sleep,
   no thread-race dependence, no display. Two consecutive full-suite runs must report the
   same test counts.
2. **Camera / tile round-trip parity (V-G2).** For every tile in a representative window,
   `draw_center_xy` → `screen_to_tile` → `draw_center_xy` is an exact fixed point, and the
   camera offset derived from a focus tile reproduces the legacy `rx = dstscreenx - centerx`
   derivation (`Client.cpp:4514-4515`) term for term. At the spawn/centre tile the offset is
   exactly `(0, 0)`, reproducing the Q4 baseline (`Client.cpp:1005`) — Q4 is *generalised*,
   not discarded.
3. **No Win32 objects in unit gates (V-G3, P3-3/P4-C4 inherited).** No gate test constructs a
   window, HDC, DIB, `BitBlt`, or any `#[cfg(windows)]` item. The windowed path is reached
   only through the `#[ignore]`-d operator test.
4. **Byte/offset parity pins (P3-1).** Every legacy constant or formula the step relies on has
   a named test citing `file:line`; a discrepancy between WO prose and legacy source is filed
   as a finding with the source winning.
5. **Typed refusals (P3-2).** Out-of-map focus tile, malformed/short map bytes, unknown tile
   ref, and absent fixture each refuse **by name** — never a panic, never a silent partial
   frame.
6. **Adversary probes.** ≥ 3 (default 3–4) named mutation probes per code row, each failing
   its named test at exit-101 with pristine restore and a green post-probe baseline
   (`WO-6.3.md` §9 ratification; `evidence/7.x/mutation-probes.md` discipline).
7. **Live visual verification (V-G4 / P5-C4).** Recorded as evidence only, in `evidence/9.x/`,
   with the run conditions stated; never a pass criterion.

---

## Multi-agent execution model (Phase V)

Identical to `CONTRIBUTING_PHASE2.md` "Multi-agent execution model" plus the Phase III/IV
clarifications: **Implementer → Verifier (+ Adversary for mutation probes) → Scribe (work
orders, this document, matrix structure) → Custodian (branches, merges, hygiene)**. Lane
forbidden-act lists are unchanged: an Implementer never writes status; the Scribe never
writes status or code; the Verifier never writes feature code for a row it signs; no row is
self-signed (`S1`).

`TASK_MATRIX.md` and this document: status cells Verifier-only (`docs(qc)`); this document
Scribe-only under directive; an Implementer never writes either.

---

## Steps in this phase

Strict bottom-up order — each step unlocks the next, and no row opens before its work order
exists.

| Step | Title | Work order | Status |
|:---:|:---|:---|:---|
| 9.0 | Phase V charter & matrix opening (docs-only kickoff) | `CONTRIBUTING_PHASE5.md` + this tracker + `docs/agents/WO-9.1.md` | `PASSED` (Scribe-lane kickoff under the Owner's PO; verdict recorded in this `docs(qc)` commit — 8.0 precedent) |
| 9.1 | World map loading & camera - bind real map/tile/palette loading (`src/graphics/`) to the 2D render loop; camera tracks the player tile, lifting the Phase IV Q4 `0,0` anchor | `docs/agents/WO-9.1.md` | `PASSED` (Verifier verdict in `WO-9.1.md` §13; both gate runs exit-0 at **431/431** on a clean clone at `e52f08c`, 5/5 probes independently reproduced at exit 101, D2/D4 + F-9.1-06/07/08 non-blocking, F-9.1-08 → 9.2; verdict in this `docs(qc)` commit) |
| 9.2 | Live entity rendering — local `CharClient`, nearby players and NPCs from `DispatcherState` (opcodes 6/11/200) drawn on their live world-map tile coordinates | `docs/agents/WO-9.2.md` | `PASSED` (Verifier verdict in `WO-9.2.md` §13; both gate runs exit-0 at **439/439** on a clean clone at `8177359`, 6/6 probes (+ T58) independently reproduced at exit 101, write guard exact 8 files, SHA256SUMS 31/31, F-9.2-07/08 + 6 deviations non-blocking; live evidence 6/6 PASS first attempt; verdict in this `docs(qc)` commit) |
| 9.3 | Minimal chat & status HUD — live HP/MP status (opcodes 200/215) plus an on-screen chat overlay (inbound `opcode=118` feed, live input line sending `opcode=117`) | `docs/agents/WO-9.3.md` (to author at opening) | `PENDING` |

**Bottom-up dependency chain:** 9.1 gives the renderer a real map and a moving camera;
9.2 puts entities on that map at their live tile; 9.3 draws persistent HUD state over the
world. Skipping a step would require stubbing the layer below it — forbidden by invariant 3.

**Scope boundary stated up front (9.1 vs 9.2):** 9.1 makes the camera *follow a focus tile
coordinate* as a pure, argument-driven function wired into the render loop. Sourcing that
focus tile from the live `CharClient` through a running session belongs to 9.2 (the demo
scene has no session, and `src/graphics/**` owns no network). This boundary is disclosed so
the Verifier can hold 9.1 to exactly it.

---

## Non-goals (whole phase)

- **No new crate** — no `winit`, no font atlas library, no ECS, no UI toolkit
  (zero-new-crates precedent, `WO-7.2.md` R1). `Cargo.toml` / `Cargo.lock` are read-only
  unless a WO names a feature add with disclosure.
- **No widget/dialog framework** — no `InterfaceMgr` port, no minimap, no inventory, no
  dialog boxes (Phase IV Q3 non-goal carried forward).
- **No chat widget beyond a line buffer + overlay** — 9.3 is an overlay over the existing
  minimal chat line buffer, not a chat UI subsystem.
- **No camera scrolling beyond player tracking** — the camera follows the focus tile; there is
  no free-scroll, no edge-pan, no zoom (Phase IV Q4's "no camera scrolling" is *narrowed* to
  "no camera scrolling other than following the player", not reversed).
- **No new opcodes or wire layouts** — 6/11/117/118/200/215/241 stay as frozen by
  `WO-7.3.md` §8.3 and `WO-8.x`. Phase V consumes frames; it does not add any.
- **No renderer rewrite** — the direct Win32 BitBlt present path (`WO-7.2.md` §7) stays as
  delivered; Phase V changes *what is drawn into* the backbuffer and *which sub-rectangle* is
  presented, not *how* it reaches the screen.
- **No live-server run as a gate** (P5-C4).
- **No change to `src/net/**`, `src/auth/**`, `src/protocol/**`, `src/client/**`** — Phase V
  is rendering and HUD only; a defect found there is a finding, not an edit.
