# Step 9.1 - mutation probes (WO-9.1 §7) - Implementer record

- Probes applied to the **committed code tree** `e52f08c` (branch
  `step/9.1-world-map-camera`), one semantic break at a time, the tabled
  **named** test run with plain `cargo test` (§7 wording), then
  `git checkout -- <file>` restore + `git status --porcelain` verification
  after each. Default flags during probes (a probe may orphan an unused
  binding); the full `-D warnings` gate set re-ran green after every
  restore (run 2 in `postprobe/`, 431/431).
- **5/5 reproduced at exit 101** on the tabled named test, plus one
  **ad-hoc, disclosed reverse check** (M4-literal) recorded at the end -
  not a §7 probe.
- Probes M4 and M5 transiently mutate `src/graphics/screen.rs` and
  `src/graphics/map.rs`, which are **read-only under §5**. That is the
  §7 table's own intent (M4/M5 name those files' tests); each mutation
  was restored byte-identical by `git checkout --` and neither file is
  part of the delivered diff (`git diff --name-only abe9912..e52f08c`
  contains only W1-W5 paths).

captured: 2026-12-22 (+08:00 / host local -08:00), tree @ `e52f08c`,
`git status --porcelain` = `?? evidence/9.1/` only before every probe and
after every restore.

## PROBE 1 (M1): hard-code the camera to zero - silently restore Q4

- **File:** `src/graphics/camera.rs`, `camera_offset`'s return:

```diff
-    Ok((screen_x - mid_x, screen_y - mid_y))
+    let _probe = (screen_x, screen_y, mid_x, mid_y);
+    Ok((0, 0)) // PROBE M1: silently restore Q4
```

- **Named test:** `camera_offset_follows_the_focus_tile` (T9.1-2)
- **Result:** `FAILED`, exit **101** - `panicked at
  src\graphics\camera.rs:291:9`, the `step_x` assertion
  (`one +x tile step moves the offset by the legacy dot delta
  (MapCommon.cpp:751-752: +40, +20)`): expected `(40, 20)`, the constant
  camera produced `(0, 0)`.
- `test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 382
  filtered out`
- **Restore:** `git checkout -- src/graphics/camera.rs` -> porcelain
  clean (`?? evidence/9.1/` only).

## PROBE 2 (M2): swap `MAP_TILE_XSIZE_HALF` / `MAP_TILE_YSIZE_HALF` (40 <-> 20)

- **File:** `src/graphics/camera.rs`, `camera_offset`'s four half-size
  terms:

```diff
-    let real_x = focus_tile.0 * MAP_TILE_XSIZE_HALF - focus_tile.1 * MAP_TILE_XSIZE_HALF;
-    let real_y = focus_tile.1 * MAP_TILE_YSIZE_HALF + focus_tile.0 * MAP_TILE_YSIZE_HALF;
+    let real_x = focus_tile.0 * MAP_TILE_YSIZE_HALF - focus_tile.1 * MAP_TILE_YSIZE_HALF;
+    let real_y = focus_tile.1 * MAP_TILE_XSIZE_HALF + focus_tile.0 * MAP_TILE_XSIZE_HALF;
     ...
-        + (-view_center.0 * MAP_TILE_XSIZE_HALF + view_center.1 * MAP_TILE_XSIZE_HALF);
+        + (-view_center.0 * MAP_TILE_YSIZE_HALF + view_center.1 * MAP_TILE_YSIZE_HALF);
     ...
-        + (-view_center.1 * MAP_TILE_YSIZE_HALF - view_center.0 * MAP_TILE_YSIZE_HALF);
+        + (-view_center.1 * MAP_TILE_XSIZE_HALF - view_center.0 * MAP_TILE_XSIZE_HALF);
```

- **Named test:** `camera_offset_matches_the_legacy_screen_transform`
  (T9.1-3)
- **Result:** `FAILED`, exit **101** - the expectation is transcribed
  from `Map-Client.cpp:178-179` with the real 40/20 constants, so the
  swapped camera misses it at the first case `((32, 32), (32, 32))` ->
  focus-tile world dot computed with 20/40.
- `test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 382
  filtered out`
- **Restore:** `git checkout -- src/graphics/camera.rs` -> porcelain
  clean.

## PROBE 3 (M3): delete the map-edge clamp

- **File:** `src/graphics/camera.rs`, `clamp_view_center`:

```diff
-    Ok((focus.0.clamp(low_x, high_x), focus.1.clamp(low_y, high_y)))
+    Ok(focus) // PROBE M3: the [half, map - half] clamp is deleted
```

- **Named test:** `camera_offset_clamps_at_the_map_edge` (T9.1-5)
- **Result:** `FAILED`, exit **101** - the first sweep case `focus
  (0, 0)` must clamp to `(14, 14)` (`Map-Client.cpp:233`, half 14) and
  the unclamped focus returns `(0, 0)`.
- `test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 382
  filtered out`
- **Restore:** `git checkout -- src/graphics/camera.rs` -> porcelain
  clean.

## PROBE 4 (M4): off-by-one screen centre in `draw_center_xy`

- **File:** `src/graphics/screen.rs` (read-only file, transient §7
  probe), `draw_center_xy`'s x centre term:

```diff
         + screen.left
-        + (screen.right - screen.left + 1) / 2;
+        + (screen.right - screen.left) / 2; // PROBE M4: classic off-by-one centre
```

- **Named test (regression):** `the_tile_at_the_view_center_lands_on_the_screen_center`
  (`src/graphics/screen.rs:265`)
- **Result:** `FAILED`, exit **101** - the pinned `(480, 340)` centre
  becomes `(479, 340)` (`(959 - 0 + 1) / 2 = 480` vs `959 / 2 = 479`).
- `test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 382
  filtered out`
- **Restore:** `git checkout -- src/graphics/screen.rs` -> porcelain
  clean.

### Disclosure - M4 executed in its "classic off-by-one centre" form

The §7 wording is "Feed `tile_x/tile_y` where `center_x/center_y`
belongs in `draw_center_xy` (classic off-by-one centre)". The **literal
variable-swap form cannot fail the tabled named test**: that test's only
call is `draw_center_xy(100, 100, 100, 100, &screen)` - centre == tile -
so every centre/tile permutation is observationally identical there (see
the ad-hoc reverse check below, which proves it empirically). The probe
was therefore executed in the wording's own parenthetical form - the
**classic off-by-one centre** (the `(n + 1) / 2 -> n / 2` mid-point
off-by-one) - which is a single semantic break in the same function and
does fail the tabled regression at exit 101 as §7 requires. Disclosed so
the Verifier can adjudicate; no test was edited to make it fail.

## PROBE 5 (M5): point `parse_map` at a wrong header length

- **File:** `src/graphics/map.rs` (read-only file, transient §7 probe),
  `parse_map`'s header gate:

```diff
-    let header = parse_header(cursor.take(MAP_HEADER_LEN, MapSection::Header)?)?;
+    // PROBE M5: parse_map pointed at a wrong header length (175 != 176).
+    let header = parse_header(cursor.take(MAP_HEADER_LEN - 1, MapSection::Header)?)?;
```

- **Named tests:** `real_map_bytes_parse_and_reach_the_framebuffer`
  (T9.1-6) **and** `malformed_map_bytes_are_refused_by_name` (T9.1-7) -
  §7 allows either; both were run.
- **Result:** T9.1-6 `FAILED` exit **101** (the committed fixture bytes
  are refused: `parse_header` still demands 176 while the cursor handed
  it 175 - `Truncated { Header, needed: 176, got: 175 }` - so
  `load_map_bytes(&bytes).expect(...)` panics); T9.1-7 `FAILED` exit
  **101** (the truncated-header case's `needed: 176, got: 100` pattern no
  longer matches `needed: 175`).
- `test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 382
  filtered out` (both runs)
- **Restore:** `git checkout -- src/graphics/map.rs` -> porcelain clean.

## Ad-hoc reverse check (disclosed, NOT a §7 probe): M4-literal

Applying the §7 wording **literally** - feeding `tile_x/tile_y` where
`center_x/center_y` belongs in both centre terms of `draw_center_xy` - and
running the tabled named test:

- `test graphics::screen::tests::the_tile_at_the_view_center_lands_on_the_screen_center ...
  ok` -> **the named test PASSES** (exit 0).

This empirically confirms the disclosure above: the literal swap is
unobservable on that test because its arguments have centre == tile. The
mutation was restored (`git checkout -- src/graphics/screen.rs`,
porcelain clean). Like 8.4's ad-hoc Item-7 check, this is a reverse check
of the work order's wording, not a gate result - no gate result was
produced from a mutated tree.

## Post-probe verification

- `git status --porcelain` after the final restore: `?? evidence/9.1/`
  only - the committed tree `e52f08c` is byte-identical to the
  pre-probe tree.
- Full gate set re-run green after the probes (`postprobe/gate-exits.txt`):
  `check=0 clippy=0 fmt=0 test=0 doc=0`, **431 passed / 0 failed /
  6 ignored**, `fmt.log` 0 bytes, `doc.log` 0 warnings.
- Determinism: `cargo test` was executed three times on this tree
  (pre-probe, post-probe, plus the clean-clone run in `clonecheck/`) -
  identical counts every time (V-G1).
