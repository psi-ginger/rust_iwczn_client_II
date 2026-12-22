# Step 9.1 evidence — World Map Loading & Camera (WO-9.1)

- **Captured:** 2026-12-22 (host local −08:00; exact stamp in `env.txt`).
- **Branch:** `step/9.1-world-map-camera`, cut from the sync point **`abe991243bd807e1ba9cadf301a9d4b09381e7a8`**
  (= `origin/main` after `git pull`; confirmed `HEAD == abe9912` before any edit).
- **Code delivery SHA:** **`e52f08c1b7e27e5b078ffc6d7a9731971f5d472a`** (parent `abe9912`) — the
  W1/W3/W4/W5 code commit. This note + `evidence/9.1/**` land in the follow-up docs commit on the
  same branch (a note commit cannot cite its own SHA).
- **Write guard (§5):** `git diff --name-only abe9912..e52f08c` = exactly
  `src/graphics/camera.rs` (new), `src/graphics/mod.rs`, `src/graphics/present.rs`,
  `src/graphics/window.rs`, `src/graphics/window/tests.rs` — W1/W3/W4/W5 only; every read-only
  path (including transient probe files `screen.rs`/`map.rs`) empty. Full audit:
  `write-guard.txt`.
- **Baseline:** **422 → 431 (+9)** = the nine named acceptance tests T9.1-1…T9.1-9
  (5 inline in `camera.rs`, 1 in `present.rs`, 3 in `window/tests.rs`); 431 passed / 0 failed /
  6 ignored, identical in all three recorded runs (in-tree pre-probe, in-tree post-probe, clean
  clone — V-G1). Ignored count 6 → 6 unchanged: the `#[ignore]` attribute set is byte-identical
  across `abe9912..e52f08c` (`git grep '#\[ignore'`), so no test was ignored or deleted.

## Five gates — run twice (pre-probe and post-probe), plus a clean clone

| Gate | pre-probe | post-probe | clean clone @ `e52f08c` |
|---|---|---|---|
| `RUSTFLAGS=-D warnings cargo check --all-targets` | 0 | 0 | 0 |
| `cargo clippy --all-targets -- -D warnings` | 0 | 0 | 0 |
| `cargo fmt --check` (0-byte log) | 0 | 0 | 0 |
| `cargo test` (431 passed / 0 failed / 6 ignored) | 0 | 0 | 0 |
| `cargo doc --no-deps` (0 warnings) | 0 | 0 | 0 |

Logs: `check.log`, `clippy.log`, `fmt.log`, `test.log`, `doc.log`, `gate-exits.txt` (pre-probe),
`postprobe/*` (post-probe), `clonecheck/*` (fresh `git clone` of this repo into a temp dir,
checkout of the delivery SHA, porcelain `[]` before gating — no gate reads an uncommitted file,
P5-C1). Exits: `gate-exits.txt`, `postprobe/gate-exits.txt`, `clonecheck/gate-exits.txt`.

## Mutation probes (WO-9.1 §7) — 5/5 at exit 101

Full record with diffs, failing assertions and restores: `mutation-probes.md`.

| Probe | Mutation | Named test | Exit |
|---|---|---|---|
| M1 | `camera_offset` hard-coded to `(0, 0)` (silent Q4 restore) | `camera_offset_follows_the_focus_tile` | 101 |
| M2 | `MAP_TILE_XSIZE_HALF`/`MAP_TILE_YSIZE_HALF` swapped (40↔20) | `camera_offset_matches_the_legacy_screen_transform` | 101 |
| M3 | map-edge clamp deleted from `clamp_view_center` | `camera_offset_clamps_at_the_map_edge` | 101 |
| M4 | off-by-one screen centre in `draw_center_xy` | `the_tile_at_the_view_center_lands_on_the_screen_center` | 101 |
| M5 | `parse_map` header length 176 → 175 | `real_map_bytes_parse_and_reach_the_framebuffer` **and** `malformed_map_bytes_are_refused_by_name` | 101 / 101 |

Every probe: `git checkout -- <file>` restore + `git status --porcelain` = `?? evidence/9.1/`
only. M4/M5 transiently touched read-only `screen.rs`/`map.rs` (the §7 table's own target files);
both are byte-identical to `abe9912` in the delivered diff. One **ad-hoc, disclosed reverse
check** (M4-literal variable swap — provably unobservable on the tabled test, see
`mutation-probes.md`) was run outside the gate set; no gate result was produced from a mutated
tree.

## Write-guard & reproducibility cross-checks

- `write-guard.txt` — whitelist walk (W1–W7) + FORBIDDEN set all empty + probe-restore proof.
- `env.txt` — rustc 1.100.1, cargo 1.100.1, clippy 0.1.100, rustfmt 1.11.0, OS, gate-1 flags.
- `head.txt` — branch and baseline/delivery SHAs.
- `status-pre.txt` — porcelain before the first gate run.
- `SHA256SUMS` — hashes of every file in this bundle (except itself).
