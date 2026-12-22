# Phase IV Final Sign-Off Report — 2026-12-22

| Field | Value |
|---|---|
| **Report** | `docs/audit/2026-12-22-phase-4-final-sign-off-report.md` |
| **Custodian directive** | "Phase IV Close-Out (Docs & Live Evidence) + Approved Push to `origin/main`" — record the Step 8.4 live acceptance evidence, author this final sign-off report, update `TASK_MATRIX.md` row 8.4 + append the Phase IV closure note; zero code changes; five gates re-run; commit the in-scope docs/evidence files only with `Approved-by: PsiGinger QC` and push (PsiGinger, 2026-12-22) |
| **Prepared by** | Verifier (acting under directive) |
| **Repository state at sign-off** | `main` @ `1aaae8c` at gate time; this docs-only commit lands on top (`src/**`, `tests/**`, `Cargo.toml`, `Cargo.lock` byte-identical); porcelain clean except the pre-existing untracked `evidence/7.2/*` files (8, left by decision) |
| **Verdict** | **Phase IV COMPLETE — all 5 Phase IV matrix rows `PASSED` (37/37 rows repo-wide), baseline 422/422 + 6 ignored under a five-gate clean run, `1aaae8c` live-verified on server `ce0f9d6`, live acceptance 6/6 green, evidence 138/138 hash-verified, zero open findings — ready for Phase V charter definition** |

This is the capstone record for Phase IV. It certifies the matrix as it stands in
`TASK_MATRIX.md` at `1aaae8c` (this commit appends the closure note recording that
certification, mirroring the Phase III precedent at `04b465a`).

## 1. Lineage — 5 Phase IV rows, all `PASSED` (37/37 repo-wide)

| Step | Delivery SHA | Verdict commit | Baseline move | Work order | Evidence |
|---|---|---|---|---|---|
| **8.0** Input Core | `fc1a7c7` (branch tip `89b9a9d`) | `a2a212f` + `f1fd508` (merged `7d76490`, lane reconcile `5e328ac`) | 360 → **371** | `docs/agents/WO-8.0.md` | `evidence/8.0/`, `evidence/8.0-verify2/` |
| **8.1** Mouse | `f91897e` (verdict `a8817e0`; merged `7844a37`) | `a8817e0` + dual `3440453` | 371 → 387 (consolidated **399**) | `docs/agents/WO-8.1.md` | `evidence/8.1/` |
| **8.2** Keyboard / Hotkeys | `26c07a7` (verdict `2fb7592`; merged `49eead6`) | `2fb7592` + dual `3440453` | 371 → 383 (consolidated **399**) | `docs/agents/WO-8.2.md` | `evidence/8.2/` |
| **8.3** Driver Wiring | `8e9ba02` (branch tip `90a0f07`; merged `ff4a1ed`) | `8a98d08` | 399 → **414** | `docs/agents/WO-8.3.md` | `evidence/8.3/` |
| **8.4** Live Acceptance | `d47d57c` (branch tip `19e603d`; merged `e09e862`) | `86ba76b` | 414 → **421** | `docs/agents/WO-8.4.md` (§14) | `evidence/8.4/` |

Post-row defect closure: **`1aaae8c`** (`fix(opcode-117): match the live server chat
wire layout (F1-F7)`) — the phase's final code commit, +1 test → **422**, live-verified
(§5, §6). Repo-wide: Phase II's certified 27 + Phase III's certified 32 + Phase IV's 5
= **37/37 rows `PASSED`**.

## 2. Deliverables & test growth

- **8.0** — `src/input/` core: pure `InputEvent → Intent → ClientCommand` two-hop (D2),
  `UiState` in-world guard, keybind table (D6 fresh VK_RETURN/INSERT/ESCAPE), pre-enqueue
  validation (D3 tile range, empty/over-cap chat refused never clamped), zero-queue
  direct feed into the frozen 7.4 channel (P4-C1, D7 no-await structural). T1–T11,
  **360 → 371**.
- **8.1** — mouse: `screen_to_tile` exact inverse of the frozen `draw_center_xy`
  (`TransFromScreenToRealXY`/`GetRealTileByRealDot`), click-to-move / target selection
  (`FindLandChar` Chebyshev ≤ 3 + strict `RealRect`, nearest-center/first-on-tie),
  hand goldens G1–G5 incl. C-truncation, zero new wire surface (D16). T12–T27 (+16 →
  387; consolidated 399 with 8.2).
- **8.2** — keyboard/hotkeys: Enter chat focus/flush, Insert sit toggle (frozen
  `Order::SitDown`, 240 kind-2 per Q2), Escape close/cancel, auto-repeat guard, line
  editing. +12 → **399**.
- **8.3** — driver wiring: `wm_to_input` decode arms → translator → `CommandSender`
  pump thread, raw-message wire proof T40–T51; `src/client/**` untouched (row claim).
  **399 → 414**.
- **8.4** — live acceptance vehicle: composed window+driver entry, `WM_ENTER_WORLD`
  stage trigger, acceptance tests T52–T58 + the `#[ignore]`d credential-gated live
  vehicle; latency evidence vehicle per P4-C3. **414 → 421**.
- **`1aaae8c` (F1–F7)** — `encode_chat` rebuilt to the frozen live-server wire
  (`siDataSize i16 (=8+len+1) | siChatMode i16 | siSystemTxt i32 | text | NUL`),
  goldens updated byte-exact (`CHAT_NORMAL_HI_WIRE`/`CHAT_TOWN_WIRE` → `[u8;16]`,
  cipher roundtrip), F5 docs in `src/game/action.rs` + tests only, `siSystemTxt = 0`
  disclosed; `EmptyChat`, `MAX_CHAT_BYTES`, inbound 118 unchanged. +1 test
  (`the_stage_record_arms_the_feed_and_a_click_reaches_the_channel`) → **422**.

## 3. Findings & dispositions — zero open

| Finding | Row | Disposition |
|---|---|---|
| **F-8.0-01** | 8.0 | **UPHELD, non-blocking** — §11's literal zero-queue grep vs §7 contract prose: a spec-internal WO inconsistency, not a delivery defect; corrected pattern adopted by every later row |
| **F-8.1-01** | 8.1 | **Non-blocking** — same class: the literal pattern's one hit is the pre-existing `event.rs` `cltKey` prose citation already adjudicated under F-8.0-01; never edited (§1 write guard); machinery subset 0 |
| **F-8.3-01** | 8.3 | **Non-blocking** — same class: the T46 doc-comment prose line, byte-identical to base (step does not touch `src/input/**`); adjudicated exactly per F-8.0-01, DoD 13.7 recorded "PASS with F-8.3-01 adjudicated" |
| **F-8.4** | 8.4 | **None new** (WO-8.4 §14: "Findings: none new"; F-8.3-01 carry-over only) |
| **opcode-117 chat wire defect** | post-row | Found by live comparison against the real server; Owner-approved F1–F7 fix plan landed at `1aaae8c` with mutation probe + 6/6 live acceptance (§5) |
| **WO-7.1 prose correction** | inherited | Still deferred to the Scribe lane (Phase III disclosure, non-blocking) — carried forward unchanged |

## 4. Evidence integrity — 138/138 manifests re-verified

All **six** Phase IV `SHA256SUMS` manifests were re-hashed byte-for-byte during this
close-out against **git index blobs** (`git ls-files -s` + `git cat-file blob`
extraction), per the Phase III §4 method:

| Bundle | Manifest verify |
|---|---|
| `evidence/8.0/` | 19/19 |
| `evidence/8.0-verify2/` | 37/37 |
| `evidence/8.1/` | 19/19 |
| `evidence/8.2/` | 20/20 |
| `evidence/8.3/` | 20/20 |
| `evidence/8.4/` (after this close-out) | 23/23 |
| **Total** | **138/138** |

**EOL disclosure:** this repository has `core.autocrlf = true`, so a *working-tree*
pass yields only 24/138 — pure LF→CRLF checkout drift, the same EOL class as the
Phase III `evidence/7.1/` L-2 disclosure, not content corruption; every entry matches
its committed bytes. The two close-out-edited files (`evidence/8.4/live/README.md`,
`evidence/8.4/live/run-summary-2026-12-09.md`) are LF-native new/edited bytes: verified
over working bytes pre-add (they match) and re-verified against their **index blobs**
after staging — i.e. against the exact bytes this commit ships. `evidence/8.4/SHA256SUMS`
was refreshed for exactly those two entries (all other lines untouched).

## 5. Verification discipline across the phase

- **Five gates at every row sign-off** — check/clippy/fmt/test/doc all exit 0 at each
  delivery SHA, re-run post-probe where recorded; `fmt.log` 0 bytes, `doc.log` 0
  warnings at every row.
- **Adversary lane — 20 mutation probes, 20/20 discharged:** 8.0 ×4 (T9/T6/T5/T11),
  8.1 ×4 (T14/T13/T17/T21), 8.2 ×4, 8.3 ×4, 8.4 ×4 — each breaks a **named** test at
  exit 101, restores the tree pristine, and re-runs the full suite green. Plus the
  `1aaae8c` F6 probe: the superseded 3-byte chat layout temporarily injected → T48 **and**
  T53 FAILED (exit 101) → restored byte-exact → gates re-run green (the T5 rename to
  `chat_payload_is_the_frozen_live_server_contract` is recorded so no test asserts the
  superseded layout).
- **F-07, no circularity:** chat wire goldens were frozen from live-server observation
  (opcode-118 echo shape, `CHAT_NORMAL_HI_WIRE`/`CHAT_TOWN_WIRE`) against the encoder
  under test; mouse goldens G1–G5 hand-placed; zero-queue audits run under the
  F-8.0-01-corrected pattern at every row (machinery subset 0).
- **Live runs are evidence only, never a gate** (`CONTRIBUTING.md:28-46`): three live
  ngrok runs on 2026-12-08/09 via `gui_verify.ps1` invoked as-is (no proxy, no
  wiretap); the final run — **6/6 stages PASSED**, server `ce0f9d6`, stderr 0 bytes,
  chat F1–F7 live-verified — is recorded in `evidence/8.4/live/README.md` +
  `run-summary-2026-12-09.md` at this close-out, superseding the §11 `NOT RUN`
  disclosure (the row verdict itself was and remains unaffected: live is evidence,
  never a gate).
- **Redaction held throughout:** no credential values and no raw front-opcode-1 /
  game-opcode-2 payload bytes in any committed artifact; credentials were process-env
  only.

## 6. Post-merge baseline — `main` @ `1aaae8c` (+ this docs commit)

Five gates re-run at this close-out (`src/**`, `tests/**`, `Cargo.*` byte-identical to
`1aaae8c`; only docs/evidence differ):

```
check=0   clippy=0   fmt=0   test=0   doc=0
test result: ok. 373 passed; 0 failed; 1 ignored
test result: ok. 2 passed;   0 failed; 0 ignored
test result: ok. 11 passed;  0 failed; 0 ignored
test result: ok. 25 passed;  0 failed; 0 ignored
test result: ok. 11 passed;  0 failed; 0 ignored
test result: ok. 0 passed;   0 failed; 1 ignored
test result: ok. 0 passed;   0 failed; 4 ignored
test result: ok. 0 passed;   0 failed; 0 ignored
```

**422 passed / 0 failed / 6 ignored** (373 lib + 2 + 11 asset_fixtures + 25 e2e +
11 = 422; the 6 ignored are the credential/live-operator vehicles, including
`tests/live_acceptance.rs`, all `#[ignore]`d by design). Row 8.4's certified
`Tests Baseline` stays **421/421**, copyable from `evidence/8.4/test.log`; the +1 to
422 is `1aaae8c`'s added stage-record test (§2). This 422/422 five-gate state is the
recorded baseline handed to Phase V.

## 7. Merge lineage & governance

Phase IV chain from the signed-off Phase III baseline `0458e95`:

- **charter:** `d1a5267` (charter sign-off, `CONTRIBUTING_PHASE4.md`, WO-8.0; rows open
  `PENDING` — definition-before-implementation) → 8.0 delivery `fc1a7c7` →
  `a2a212f` (verdict) → `f1fd508` (matrix flip) → **`5e328ac` + `7d76490`**
  (Custodian-directed `--no-ff` merges, parallel-lane reconcile) → 8.1 `f91897e` →
  `a8817e0` → **`7844a37`** → 8.2 `26c07a7` → `2fb7592` → **`49eead6`** → `3440453`
  (dual 8.1/8.2 flip) → 8.3 `8e9ba02` → `8a98d08` → **`ff4a1ed`** → 8.4 `d47d57c` →
  `86ba76b` → **`e09e862`** → `1aaae8c` (opcode-117 fix) → this close-out commit.

Governance conformance:

- **S1** — code authored in the Implementer lane under `CONTRIBUTING_PHASE4.md`; no lane
  signed its own work (every verdict is a `docs(qc)` Verifier commit).
- **S3** — status changed only by the Verifier, only in `docs(qc)` commits (`f1fd508`,
  `a8817e0`, `2fb7592`, `3440453`, `8a98d08`, `86ba76b`).
- **S4 / S5** — every row verified at its delivery SHA with the five gates; this
  close-out re-hashed 138/138 manifests and re-ran all five gates rather than trusting
  prose.
- **S7** — no force-push; every cited SHA above is unchanged on `origin`.
- **Merge policy** — all Phase IV merges were Custodian-directed `--no-ff` per the 7.2
  precedent `0e86e3a` (recorded in each merge subject); no policy line was rewritten.
- **This close-out's write guard:** zero changes to `src/**`, `tests/**`, `Cargo.toml`,
  `Cargo.lock` — the commit contains only `evidence/8.4/live/README.md`,
  `evidence/8.4/live/run-summary-2026-12-09.md`, `evidence/8.4/SHA256SUMS`,
  `TASK_MATRIX.md`, and this report.

## 8. Repository hygiene (executed this close-out)

- **Untracked files:** the eight pre-existing `evidence/7.2/*` files remain untracked by
  decision (not part of any certified bundle) and were excluded from this commit, as
  from every prior commit.
- **`NOT RUN` pointer disclosure (scope-limited):** `evidence/8.4/summary.md:153`
  (states the live bundle "carries the section-11 NOT RUN disclosure") and the
  historical verdict records in `docs/agents/WO-8.4.md` still describe the pre-record
  state. They are sign-off-time records outside this directive's explicit file scope
  and were left byte-untouched; the authoritative current state is
  `evidence/8.4/live/README.md` + matrix row 8.4. Flagged as an optional Scribe-lane
  alignment rather than made unilaterally.
- **Working tree:** clean at sign-off apart from `evidence/7.2/*`.

## 9. Declaration

**Phase IV is COMPLETE.** All 5 Phase IV matrix rows are `PASSED` (37/37 rows repo-wide
including Phase II's certified 27 and Phase III's certified 32); the suite stands at
**422 green / 0 failed / 6 ignored on `main` @ `1aaae8c`** under a five-gate clean run;
every committed Phase IV evidence manifest re-verifies **138/138** over committed bytes;
the opcode-117 fix is live-verified on `ce0f9d6` with the 6/6 live acceptance recorded in
`evidence/8.4/live/`; zero open findings. **Phase V may be defined under a fresh
charter** (Phase III §9 precedent).
