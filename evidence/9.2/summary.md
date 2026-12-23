# Step 9.2 evidence — Live Entity Rendering (WO-9.2)

- **Captured:** 2026-12-23 (host local +07:00; exact stamp in `env.txt`).
- **Branch:** `step/9.2-live-entity-rendering`, cut from the sync point **`1db822a218c8a5802bd51240b6c6920c5a1189c8`**
  (= `origin/main` after `git pull --ff-only`; confirmed `HEAD == origin/main == 1db822a` before
  any edit; baseline suite **431/431** at this SHA).
- **Code delivery SHA:** **`8177359846f0c76ee8353e19a25783cc98475f60`** (parent `1db822a`) — the
  W1–W8 code commit. This note + `evidence/9.2/**` land in the follow-up docs commit on the same
  branch (a note commit cannot cite its own SHA).
- **Write guard (§5):** `git diff --name-only 1db822a..8177359` = exactly `src/game/entity_view.rs`
  (new), `src/game/dispatcher.rs`, `src/game/mod.rs`, `src/game/dispatcher/tests.rs`,
  `src/graphics/entity.rs` (new), `src/graphics/mod.rs`, `src/graphics/window.rs`,
  `src/graphics/window/tests.rs` — W1–W8 only; every read-only path empty (including all
  transient probe files). Full audit: `write-guard.txt`.
- **Baseline:** **431 → 439 (+8)** = T9.2-1 (in-place rename/re-scope of
  `a_login_many_npc_record_is_counted_and_skipped`, no count change) + T9.2-2…T9.2-9 new;
  390 lib (382 + 8) + 2 `goonzu_client` + 11 `asset_fixtures` + 25 `e2e_loopback` +
  11 `input_loopback` = 439 passed / 0 failed, **ignored 6 → 6 unchanged**, identical in all
  three recorded runs (in-tree pre-probe, in-tree post-probe, clean clone — V-G1).

## Five gates — run twice (pre-probe and post-probe), plus a clean clone

| Gate | pre-probe | post-probe | clean clone @ `8177359` |
|---|---|---|---|
| `RUSTFLAGS=-D warnings cargo check --all-targets` | 0 | 0 | 0 |
| `cargo clippy --all-targets -- -D warnings` | 0 | 0 | 0 |
| `cargo fmt --check` (0-byte log) | 0 | 0 | 0 |
| `cargo test` (439 passed / 0 failed / 6 ignored) | 0 | 0 | 0 |
| `cargo doc --no-deps` (0 warnings) | 0 | 0 | 0 |

Logs: `check.log`, `clippy.log`, `fmt.log`, `test.log`, `doc.log`, `gate-exits.txt` (pre-probe),
`postprobe/*` (post-probe), `clonecheck/*` (fresh `git clone` of this repo into a temp dir,
detached checkout of the delivery SHA, porcelain `[]` before gating — no gate reads an uncommitted
file, P5-C1). Exits: `gate-exits.txt`, `postprobe/gate-exits.txt`, `clonecheck/gate-exits.txt`.

## Mutation probes (WO-9.2 §7) — 6/6 at exit 101

Full record with mutations, failing assertions and restores: `mutation-probes.md`;
raw logs: `probe-logs/m1.log` … `m6.log`, `m5-t58.log`.

| Probe | Mutation | Named test | Exit |
|---|---|---|---|
| M1 | D1 reverted — NPC `continue` skip restored in `apply_login_many` | `a_login_many_npc_record_is_counted_and_retained` (T9.2-1) | 101 |
| M2 | `x`/`y` swapped in the `WorldChar → EntityView` projection | `the_entity_snapshot_projects_dispatcher_state_without_mutating_it` (T9.2-3) | 101 |
| M3 | 25-tile Chebyshev cull deleted in `marker` | `entities_beyond_the_25_tile_window_are_culled` (T9.2-6) | 101 |
| M4 | focus hard-coded `(32, 32)`, snapshot's local tile ignored | `the_local_character_tile_becomes_the_camera_focus` (T9.2-7) | 101 |
| M5 | `enter_world_view` ignores `center`, returns `(32, 32)` | `the_click_view_stays_in_sync_with_the_drawn_center` (T9.2-9) **+ amended T58** | 101 / 101 |
| M6 | `publish` call deleted from `DispatcherState::dispatch` | `published_snapshots_round_trip_through_the_read_only_store` (T9.2-4) | 101 |

Probes ran **against the committed delivery SHA** with `git checkout HEAD -- <file>` restores
(diff 0 after each); porcelain `?? evidence/9.2/` only. A first probe attempt against the
then-uncommitted tree mis-restored and was fully recovered before delivery — disclosed as
**F-9.2-08** in `mutation-probes.md`; every number in this bundle comes from the valid run.

## Write-guard & reproducibility cross-checks

- `write-guard.txt` — whitelist walk (W1–W10) + FORBIDDEN set all empty + probe-restore proof.
- `env.txt` — rustc 1.99.0, cargo 1.99.0, clippy 0.1.99, rustfmt 1.10.0-stable, OS, gate flags.
- `head.txt` — branch, baseline/delivery SHAs, test arithmetic.
- `status-pre.txt` — porcelain before the first gate run (code uncommitted at that point; the
  identical tree was committed as `8177359` after recovery verification).
- `SHA256SUMS` — hashes of every file in this bundle (except itself).
