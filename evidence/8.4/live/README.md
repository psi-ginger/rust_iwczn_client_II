# evidence/8.4/live - Step 8.4 live acceptance record

**RECORDED - 6/6 stages PASSED** (2026-12-09 00:34:27-00:34:37 UTC retained window, server `ce0f9d6`).

This supersedes the earlier `NOT RUN - no reachable game service` disclosure that stood
in this file at the step-8.4 sign-off (`d47d57c`, recorded 2026-11-09). Per
WO-8.4 section 11 and CONTRIBUTING.md:28-46 a live pass is *evidence, not a gate* -
the row-8.4 verdict (`PASSED` at 421/421) was and remains unaffected by its presence or
absence; this run is the recorded live acceptance on top of it.

## Run metadata

| Field | Value |
|---|---|
| Run window | 2026-12-09 00:34:27.520 - 00:34:37.497 UTC (first/last retained client-log lines; login preceded them - disclosure 5) |
| Operator harness | `gui_verify.ps1` invoked directly as-is (no proxy, no wiretap, no edits) |
| Client binary | `target\debug\goonzu_client.exe` built from `1aaae8c` (`fix(opcode-117)`, F1-F7) |
| Server | `goonzu-rs` @ `ce0f9d6` (modern 240 SitDown dispatch returning the 5-byte 241 echo) |
| Tunnels | `0.tcp.ap.ngrok.io:17848` (front) / `0.tcp.ap.ngrok.io:20089` (game) |
| Harness exit | 0 (`entered=True exited=False`, game window `rect=0,0 - 784,561`) |
| Client stdout | 64 lines (ANSI-stripped for reading) |
| Client stderr | **0 bytes** |
| Session facts | `char_unique=3`, `npcs=34`, echo `player_name: "Tester2"` |

## Live Real-Test Matrix (6/6 PASSED)

Raw client `stdout` evidence lines (decoded echo/outcome lines only):

| # | Stage | Observed evidence | Verdict |
|---|---|---|:--:|
| 1 | Login | harness `entered=True exited=False` - the harness sets `entered` only when client stdout matched `outcome=Entered`, so the front + game login chain completed; `char_unique=3` is confirmed in this run's later echo lines (handshake-region detail disclosure 5) | PASS |
| 2 | Enter World | `00:34:27.546 opcode=6 outcome=Entered { char_uniques: [], npcs: 34 }` | PASS |
| 3 | Move (click 400,300) | `stage1 new echo/200 lines=2`: `00:34:28.109 order echo reported char_unique=3 target=Local` + `00:34:28.109 opcode=200 outcome=Applied { char_unique: 3, target: Local }` | PASS |
| 4 | SitDown (Insert) | `stage2 new echo/200 lines=1`: `00:34:31.174 in-world order echo reported char_unique=3 target=Local` (first run where this echo appears; prior runs against `e815338` and earlier showed 0) - disclosure below | PASS |
| 5 | Chat "hi" | `stage3 new chat lines=1`: `00:34:34.666 opcode=118 outcome=Chat(ChatMessage { declared_size: 30, char_unique: 3, mode: 1, is_game_master: false, system_txt: 0, level: 0, player_name: "Tester2", text: "hi" })` | PASS |
| 6 | Teardown / Disconnect | full-log scan `disconnect|error|warn|refus` = **0 matches**; last line `00:34:37.497 heartbeat sent` (>= 2.8 s after chat, connection alive); process ended by harness `Stop-Process -Force`; stderr 0 bytes | PASS |

## Disclosures

1. **Stage 4 (SitDown) echo shape.** The inbound order echo is reported
   (`order echo reported char_unique=3 target=Local`) but, unlike the Move stage, it is
   *not* accompanied by a `frame dispatched opcode=... outcome=...` line; no
   `opcode=241` or `SitDown` string appears anywhere in the 64-line log. Recorded as an
   observation from client stdout only (no root-cause analysis in this bundle).
2. **Chat F1-F7 verification.** Stage 5 is the live confirmation of `1aaae8c`: the
   16-byte `siDataSize | siChatMode | siSystemTxt | text | NUL` frame is accepted by the
   live server and echoed as opcode 118 with `text: "hi"` and `system_txt: 0`. The
   pre-fix failure mode (no 118 + `ServerDisconnect` ~0.15 s after chat flush) did not
   recur in this or the two later runs.
3. **Latency (P4-C3 <= 16 ms / < 50 ms).** Not captured in this run - the harness posts
   raw messages without per-event timestamps, so no input->wire figures are claimed
   here. Row 8.4's latency evidence remains the committed vehicle
   (`tests/live_acceptance.rs`, `#[ignore]`d); this run is functional-matrix evidence
   only.
4. **Redaction.** No credential values and no raw front-opcode-1 / game-opcode-2
   payload bytes (those legs carry userid/password/MAC) appear anywhere in this
   bundle; credentials were supplied to the process environment only.
5. **Raw-log retention / login-region correction.** The run's raw stdout log
   (`gui_verify_log.txt`) was cleaned from the operator temp directory between
   2026-12-09 and this close-out. Stage 1's handshake-region lines were never
   independently captured for *this* run and are therefore **not** reproduced here;
   what was observed for this run is the harness `entered=True` gate, the
   `00:34:27.546 opcode=6 outcome=Entered` line (retained via the harness console
   dump) and `char_unique=3` in later echo lines. The identical handshake sequence
   was captured verbatim in the two 2026-12-08 runs. This corrects the stage-1 row
   as first reported on 2026-12-09 (which listed the handshake lines from the prior
   runs' pattern rather than this run's log - not observed for this run).

## Vehicle test (present, ignored, never a gate)

`tests/live_acceptance.rs::live_session_walks_chats_sits_and_cancels_within_budget` -
`#[ignore]`d with a reachable-service + credential ignore message (GOONZU_GAME_ADDR,
GOONZU_USER_ID, GOONZU_USER_PW, GOONZU_MAC_ADDRESS, GOONZU_CHAR_SLOT), confirmed
1 ignored in both gate runs (6 ignored total).

## Files

- `README.md` (this file): recorded run summary, matrix, disclosures.
- `run-summary-2026-12-09.md`: the verified run's harness console output and extracted
  client stdout/stderr evidence, verbatim.
- `../SHA256SUMS`: bundle manifest - `live/README.md` hash refreshed and the run
  summary added at this close-out (2026-12-22), all entries re-verified.

recorded: 2026-12-22 (Verifier, Phase IV close-out; run executed 2026-12-09 by the
operator harness under Owner directive)
