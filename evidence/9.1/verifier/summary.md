# Step 9.1 - Verifier run record (S4 independent verification)

- **Date:** 2026-12-22. **Lane:** Verifier (+ Adversary probes). **Verdict:** PASSED
  (`docs/agents/WO-9.1.md` §13 `### Verdict - Verifier`).
- **Clone:** fresh `git clone --branch step/9.1-world-map-camera --single-branch`
  from origin, checked out at the code delivery SHA **`e52f08c`**; porcelain clean
  before every run and after every restore (no untracked residue - stricter than
  the implementer's record, which showed `?? evidence/9.1/` only).
- Nothing in this bundle is copied from `evidence/9.1/*.log` - all results below
  were produced by the Verifier's own runs.

## Five gates - two runs (pre-probe / post-probe)

| Gate | Command | Run 1 (pre-probe) | Run 2 (post-probe) |
|---|---|---:|---:|
| 1 | `RUSTFLAGS=-D warnings cargo check --all-targets` | 0 | 0 |
| 2 | `cargo clippy --all-targets -- -D warnings` | 0 | 0 |
| 3 | `cargo fmt --check` | 0 (0 diffs) | 0 (0 diffs) |
| 4 | `cargo test` | 0 - 431 passed / 0 failed / 6 ignored | 0 - 431 passed / 0 failed / 6 ignored |
| 5 | `cargo doc --no-deps` | 0 (0 warnings) | 0 (0 warnings) |

- Composition: 382 lib + 2 `goonzu_client` + 11 `asset_fixtures` + 25
  `e2e_loopback` + 11 `input_loopback` = **431**; 6 ignored (byte-identical
  `#[ignore]` set). Raw exits: `gate-exits-run1.txt`, `gate-exits-run2.txt`.

## Mutation probes - 5/5 independently reproduced at exit 101

One semantic break at a time, plain `cargo test <name>`, then
`git checkout -- <file>` + porcelain clean after each (raw output:
`probe-summary.txt`):

| # | Mutation (file) | Named test | Exit |
|---|---|---|---:|
| M1 | `camera.rs` - `camera_offset` returns `(0,0)` | `camera_offset_follows_the_focus_tile` (T9.1-2) | 101 |
| M2 | `camera.rs` - 40 <-> 20 half-size swap, all four terms | `camera_offset_matches_the_legacy_screen_transform` (T9.1-3) | 101 |
| M3 | `camera.rs` - map-edge clamp deleted (`Ok(focus)`) | `camera_offset_clamps_at_the_map_edge` (T9.1-5) | 101 |
| M4 | `screen.rs` - classic off-by-one x centre in `draw_center_xy` | `the_tile_at_the_view_center_lands_on_the_screen_center` | 101 |
| M5 | `map.rs` - `parse_map` header length 176 -> 175 | `real_map_bytes_parse_and_reach_the_framebuffer` (T9.1-6) **and** `malformed_map_bytes_are_refused_by_name` (T9.1-7) | 101 + 101 |

M4/M5 transiently touched read-only `screen.rs`/`map.rs` (the §7 table's own
targets); restored byte-identical, neither file appears in the delivery diff.
Post-probe: porcelain clean + full gate set green (run 2 above).

## Evidence integrity

- `evidence/9.1/SHA256SUMS`: **24/24 verified** against git blobs at `189ba34` -
  17 byte-identical as committed; the 7 `.txt` files match their CRLF checkout
  form (manifest hashed over working bytes vs LF blobs; content identical - the
  Phase III L-2 EOL class, disclosed).
- Implementer `clonecheck/` (same SHA `e52f08c`, same gate exits, same counts)
  matches Verifier run 1 exactly.
- Write guard: `git diff --name-only abe9912..e52f08c` = exactly the five
  W-files; docs commit = WO + evidence only; `screen.rs`/`map.rs` untouched.

## Live smoke (V-G4 / P5-C4 - evidence only, never a gate)

- TCP reachability from this host, **connect-only, zero payload bytes, no
  credentials**: `0.tcp.ap.ngrok.io:27184` (front) CONNECTED 360 ms;
  `0.tcp.ap.ngrok.io:27308` (game) CONNECTED 35 ms. Local counterparts
  `localhost:5700` / `localhost:4010` not listening on this host at check time
  (tunnels are operator-hosted).
- A full on-screen run requires the operator GUI screen and was **not
  performed** - no `live/` bundle exists and WO-9.1 §9 requires none; `PASSED`
  is unaffected (live = evidence, never a pass criterion).
