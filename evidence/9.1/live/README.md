# Step 9.1 live real-test - 6-stage matrix (2026-12-23)

Owner-directed mandatory live end-to-end run of the Step 9.1 binary against the
live ngrok tunnels, executed after Verifier sign-off (PASSED at `e52f08c`,
verdict `96d7824`) and before merge approval. Recorded as evidence only
(V-G4 / P5-C4); it is never a gate criterion.

## Run conditions

- Date: 2026-12-23 (local) - harness attempt 4, explicitly Owner-approved
  after the 3-attempt ceiling (see Attempt history).
- Binary: `target\debug\goonzu_client.exe` built from `96d7824` (the verdict
  commit; zero code delta from the signed-off `e52f08c`).
- Endpoints: front `0.tcp.ap.ngrok.io:27184`, game `0.tcp.ap.ngrok.io:27308`
  (operator-hosted tunnels).
- Account: `GOONZU_USER_ID` / `GOONZU_USER_PW` supplied by the Owner for the
  run and present in the process environment only - deliberately NOT recorded
  here, in any script, log or file; cleared immediately after the run.
  `GOONZU_CHAR_SLOT=0`, synthetic `GOONZU_MAC_ADDRESS=00-11-22-33-44-55`
  (committed-harness convention, non-secret).
- Harness: reconstructed `gui_verify` equivalent in operator temp
  (`Temp\opencode\gui_verify_91.ps1`), rebuilt from the verbatim console
  contract in `evidence/8.4/live/run-summary-2026-12-09.md`; the original was
  cleaned from operator temp after the 2026-12-09 run. No repository file was
  created or modified by the run (0 modified tracked files at report time).
- Client log: 69 stdout lines (DEBUG tracing, ANSI-stripped for matching),
  **stderr 0 bytes**; harness exit **0**.
- Window: `hwnd=918678`, client rect `0,0 - 784,561` - identical geometry to
  the 2026-12-09 acceptance run.

## Matrix (all PASS, harness exit 0)

| # | Stage | Result | Evidence (client DEBUG, redacted) |
|---|---|---|---|
| 1 | Login (front + game handshake) | PASS | `entered=True exited=False`; front handshake `stage=SecretKey` -> `notice received` -> `world list worlds=1` -> `client handshake succeeded ... char_unique=19` -> `game handshake complete char_unique=19` |
| 2 | Enter World (opcode 6 / NPCs) | PASS | `character selected stage=CharSelected slot=0` -> `opcode=6 outcome=Entered { char_uniques: [], npcs: 34 }` |
| 3 | Move (click -> order echo + opcode 200) | PASS | baseline `echo=0 200=0` -> posted click `400,300` -> `in-world order echo reported char_unique=19 target=Local` + `opcode=200 outcome=Applied { char_unique: 19, target: Local }` x5 |
| 4 | SitDown (Insert -> order echo) | PASS | posted `VK_INSERT` -> `in-world order echo reported char_unique=19 target=Local` (echo only, no 241 line - same shape as the 8.4 record) |
| 5 | Chat `"hi"` (117 -> 118 echo) | PASS | `opcode=118 outcome=Chat(ChatMessage { declared_size: 30, char_unique: 19, mode: 1, is_game_master: false, system_txt: 0, level: 0, player_name: "Tester2", text: "hi" })`; no disconnect |
| 6 | Heartbeat / Teardown | PASS | `heartbeat_after_chat=True` (2 heartbeats, 10 s cadence); `disconnect\|error\|warn\|refus = 0`; **stderr = 0 bytes**; process alive through the scan; 0 residual client processes after stop |

## Attempt history (3-attempt ceiling honored)

1. Front login rejected with `result 1` = **ID error** (decoded from
   `GoonZu_Source/Server/FrontServer/FrontMsg.h:423`; CP949 legend: 0 success
   / 1 ID error / 2 password error / 3 not monarch staff / 4 auth-server error
   / 5 DB error). The first Owner-supplied account was absent on the fresh
   server deployment; the Owner then supplied a corrected account (values not
   recorded here).
2. Harness defect: the ANSI strip used the PowerShell 7 `` `e `` escape while
   the run executes under Windows PowerShell 5.1, so `outcome=Entered` never
   matched and the script aborted after stage 2. Root cause proven against the
   captured log: `outcome=Entered { char_uniques: [], npcs: 34 }` present -
   product stages 1-2 already green.
3. Harness defect: `FindWindowW` returned NULL for an existing window in this
   environment; an `EnumWindows` diagnostic found
   `hwnd=0x110498 class='GoonZuRustWindow72' visible=True`. Lookup switched
   to `EnumWindows` filtered by client PID + class.
4. Full run - **6/6 PASS** (this record).

The ceiling (3 failed attempts = halt for human guidance) was honored: the
Owner approved attempt 4 explicitly before it ran. No product stage failed in
any run; attempts 1-3 were an account-availability issue and two
root-caused harness defects.

## Redaction

- Credentials: process-env only for the invocation; values never printed,
  logged, written to any file, or committed.
- No raw front opcode 1 / game opcode 2 payload bytes appear in this record or
  in the retained harness output; all evidence lines are DEBUG text only.
- `char_unique` / `player_name` values are the game's own public in-world
  fields, not credentials.

## Retained artifacts (operator temp, deliberately not committed)

- `Temp\opencode\gui_verify_91.ps1` - reconstructed harness.
- `Temp\opencode\live91\client_stdout.txt` (69 lines),
  `Temp\opencode\live91\client_stderr.txt` (0 bytes) - raw run logs.
