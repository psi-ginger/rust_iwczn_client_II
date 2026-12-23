# Step 9.2 mutation probes (WO-9.2 §7) — 6/6 at exit 101

- **Run at:** 2026-12-23, on the pristine tree at the delivery SHA
  `8177359846f0c76ee8353e19a25783cc98475f60` (code committed **before** probing so every
  restore is `git checkout HEAD -- <file>` — byte-exact by construction).
- **Method per probe:** apply exactly one semantic mutation (regex hit-count asserted == 1),
  plain `cargo test <named> --lib` (no `-D warnings` — the probe proves the *test* catches the
  defect, not the lint set), record exit code and failing assertion, restore, verify
  `git diff --quiet -- <file>` = 0, confirm `git status --porcelain` = `?? evidence/9.2/` only.
- **Logs:** `probe-logs/m1.log` … `probe-logs/m6.log`, `probe-logs/m5-t58.log`.
- **Suite after all restores:** full five-gate set green (see `postprobe/`) — 439 passed / 0
  failed / 6 ignored.

| ID | Mutation (file) | Named test (§7 table) | Exit | Restore |
|:--:|:--|:--|:--:|:--|
| **M1** | `dispatcher.rs` — `continue` re-added after `npcs += 1` in `apply_login_many` (the D1 NPC skip restored) | `a_login_many_npc_record_is_counted_and_retained` (T9.2-1) | **101** | `git checkout HEAD -- src/game/dispatcher.rs`, diff 0 |
| **M2** | `entity_view.rs` — `x`/`y` swapped in the `WorldChar → EntityView` projection | `the_entity_snapshot_projects_dispatcher_state_without_mutating_it` (T9.2-3) | **101** | `git checkout HEAD -- src/game/entity_view.rs`, diff 0 |
| **M3** | `entity.rs` — the 25-tile Chebyshev cull block deleted from `marker` (draw every entity) | `entities_beyond_the_25_tile_window_are_culled` (T9.2-6) | **101** | `git checkout HEAD -- src/graphics/entity.rs`, diff 0 |
| **M4** | `window.rs` — `state.focus = (local.x, local.y)` → `state.focus = (32, 32)` (hard-coded centre, snapshot's local tile ignored) | `the_local_character_tile_becomes_the_camera_focus` (T9.2-7) | **101** | `git checkout HEAD -- src/graphics/window.rs`, diff 0 |
| **M5** | `window.rs` — `enter_world_view` ignores its `center` argument, returns the `(32, 32)` literal | `the_click_view_stays_in_sync_with_the_drawn_center` (T9.2-9) **+ amended T58** (separate run, `m5-t58.log`) | **101** (+ **101**) | `git checkout HEAD -- src/graphics/window.rs`, diff 0 |
| **M6** | `dispatcher.rs` — the `entity_view::publish(self.entity_snapshot())` call deleted from `dispatch` | `published_snapshots_round_trip_through_the_read_only_store` (T9.2-4) | **101** | `git checkout HEAD -- src/game/dispatcher.rs`, diff 0 |

## Failing assertions (verbatim from the probe logs)

- **M1** `dispatcher/tests.rs:807` — `NPC uniques enter the nearby table too (D1 retention, E10 PushChar)`
  → `left: [42]` / `right: [42, 8500, 8501]` (NPC records no longer retained).
- **M2** `entity_view.rs:272` — `hand-built expectation: local from CharClient.x/y … nearby sorted by char_unique`
  → nearby `x/y` come back swapped (`13,11` vs expected `11,13`).
- **M3** `entity.rs:282` — `distance 26 on either axis/quadrant is beyond ENTITY_VIEW_CULL (mapdraw.cpp:359)`
  → `left: 8` / `right: 0` (eight culled entities were drawn).
- **M4** `window/tests.rs:711` — `the snapshot's local tile became the camera focus (D4) …`
  → `left: (32, 32)` / `right: (41, 17)`.
- **M5** `window/tests.rs:851` — `the stored click view was re-armed to the centre the frame drew with — F-9.1-08 drift closed (D5)`
  → `left: (32, 32)` / `right: (41, 17)`.
  **M5 addendum (T58, D5.2):** `window/tests.rs:346` — `D5.2: the supplied centre — a non-(32, 32) one — passes through verbatim …`
  → exit **101**, confirming the amended T58 assertion also pins the contract (WO §7 names both).
- **M6** `entity_view.rs:346` — `a dispatch publishes exactly entity_snapshot() — round trip, field for field`
  → `left: None` (no publish) / `right: Some(EntitySnapshot { … })`.

## Disclosed process incident (F-9.2-08, for the Verifier)

The **first** probe attempt ran against the then-**uncommitted** tree and mis-restored:

1. M1's restore used `git checkout -- <file>` on a tracked but uncommitted file, which reverted
   `src/game/dispatcher.rs` to `HEAD` and **discarded the uncommitted W2 edits** (the restore is
   correct against a commit, wrong against a working-tree edit).
2. With W2's `my_char_unique()` accessor gone, the first M2/M3 runs failed to **compile**
   (`E0599`), so those two runs proved nothing — and because `entity_view.rs`/`entity.rs` were
   untracked, `git checkout --` could not restore their mutations at all; both residues were
   reverted by hand immediately.

**Recovery:** W2 was re-applied (identical content to what was later committed), M2/M3 residues
reverted, the full five-gate set re-run green, and the tree committed at `8177359`. Probes were
then **re-run from scratch against the commit** with `git checkout HEAD --` restores — the
results in this file and in `probe-logs/` are from that second, valid run only (first-attempt
logs were overwritten in place). No gate result in this bundle was produced from a mutated tree;
the only artifact of the incident is this disclosure.

## Why each probe is a real semantic break (not a compile trick)

Every mutation compiles cleanly (the M4 `local` binding and M5 `center` parameter are the only
unused-variable warnings, warnings not being denied in probe runs) and fails **only** at the
tabled assertion — each log shows `test result: FAILED. 0 passed; 1 failed; … 390 filtered out`,
i.e. exactly one test ran and it failed. No test was edited to force a failure; the pristine
tree after all restores is proven green by `postprobe/`.
