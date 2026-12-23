# Step 9.2 live real-test - 6-stage matrix (2026-12-23)

Mandatory pre-merge live end-to-end run of the Step 9.2 binary against the live
ngrok tunnels, performed by the Verifier after the independent S4 audit and before
sign-off. Recorded as evidence only (V-G4 / P5-C4); never a gate criterion.

## Run conditions

- Date: 2026-12-23 - first live attempt, 6/6 PASS, harness exit 0.
- Binary: `goonzu_client.exe` built by the Verifier from the delivery code SHA
  `8177359` in a clean clone (porcelain empty before and after the build).
- Endpoints: front `0.tcp.ap.ngrok.io:27184`, game `0.tcp.ap.ngrok.io:27308`
  (operator-hosted tunnels).
- Account: `GOONZU_USER_ID` / `GOONZU_USER_PW` supplied by the Owner for the run,
  process environment only - deliberately NOT recorded here or in any script,
  log or file; cleared immediately after the run. `GOONZU_CHAR_SLOT=0`, synthetic
  `GOONZU_MAC_ADDRESS=00-11-22-33-44-55` (committed-harness convention).
- Harness: `Temp\opencode\gui_verify_91.ps1` (reconstructed `gui_verify`
  equivalent, 9.1-era, invoked with `-Exe` pointing at the 9.2 binary). No
  repository file was created or modified by the run.
- Client log: 65 stdout lines (DEBUG tracing, ANSI-stripped for matching),
  **stderr 0 bytes**; harness exit **0**; 0 residual client processes.

## Matrix (all PASS)

| # | Stage | Result | Evidence (client DEBUG, redacted) |
|---|---|---|---|
| 1 | Login (front + game handshake) | PASS | `entered=True exited=False`; front handshake `stage=SecretKey` -> `notice received` -> `world list worlds=1` -> `client handshake succeeded ... char_unique=22` -> `game handshake complete char_unique=22` |
| 2 | Enter World (opcode 6 / NPCs) | PASS | `character selected stage=CharSelected slot=0` -> `opcode=6 outcome=Entered { char_uniques: [], npcs: 34 }` |
| 3 | Move (click -> order echo + opcode 200) | PASS | baseline `echo=0 200=0` -> posted click `400,300` -> `in-world order echo reported char_unique=22 target=Local` + `opcode=200 outcome=Applied { char_unique: 22, target: Local }` |
| 4 | SitDown (Insert -> order echo) | PASS | posted `VK_INSERT` -> `in-world order echo reported char_unique=22 target=Local` (echo only) |
| 5 | Chat `"hi"` (117 -> 118 echo) | PASS | `opcode=118 outcome=Chat(ChatMessage { declared_size: 30, char_unique: 22, mode: 1, is_game_master: false, system_txt: 0, level: 0, player_name: "Tester2", text: "hi" })`; no disconnect |
| 6 | Heartbeat / Teardown | PASS | `heartbeat_after_chat=True` (2 heartbeats, 10 s cadence); `disconnect\|error\|warn\|refus = 0`; **stderr = 0 bytes**; process alive through the scan; 0 residual processes after stop |

- Window: `hwnd=263068`, client rect `0,0 - 784,561`.
- In-world opcodes observed during the window: 6, 118, 177, 200, 225, 244, 248,
  249, 2926, 5217, 6219, 7210, 7600, 7606, 7617, 8001, 8064, 8097 (50 unhandled
  entry-burst frames, identical in shape to the 9.1 live run).
- F-9.2-06 observation: no frame for any `char_unique != 22` and no non-local
  opcode-200 appeared in the ~20 s window - NPCs static in-window; a protocol
  opcode-discovery item if pursued, not a rendering defect.

## Redaction

- Credentials: process-env only for the invocation; values never printed, logged,
  written to any file, or committed.
- No raw front opcode 1 / game opcode 2 payload bytes appear in this record or the
  retained logs; all evidence lines are DEBUG text only.
- `char_unique` / `player_name` are the game's own public in-world fields.

## Retained artifacts (operator temp, deliberately not committed)

- `Temp\opencode\gui_verify_91.ps1` - harness.
- `Temp\opencode\live91\client_stdout.txt` (65 lines), `client_stderr.txt`
  (0 bytes) - raw run logs (run overwrote the 9.1 run's temp logs).
