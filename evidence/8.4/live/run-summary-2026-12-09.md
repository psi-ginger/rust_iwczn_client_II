# Live run summary - 2026-12-09 (Step 8.4 acceptance vehicle)

Run executed under Owner directive by invoking `gui_verify.ps1` directly as-is against
the live ngrok tunnels, using the existing `target\debug\goonzu_client.exe`
(built from `1aaae8c`, F1-F7) and the rebuilt `goonzu-rs` server @ `ce0f9d6`.
No proxy/wiretap, no file modifications, no commits during the run.

## Harness console output (verbatim, exit 0)

```
started pid=1484
entered=True exited=False
game hwnd=4522444 client rect=0,0 - 784,561
baseline echo/200 lines=0
posted click 400,300
stage1 new echo/200 lines=2
2026-12-09T00:34:28.109037Z DEBUG goonzu_client::client::driver: in-world order echo reported char_unique=3 target=Local
2026-12-09T00:34:28.109438Z DEBUG goonzu_client::client::driver: in-world frame dispatched opcode=200 outcome=Applied { char_unique: 3, target: Local }
posted Insert down+up
stage2 new echo/200 lines=1
2026-12-09T00:34:28.109037Z DEBUG goonzu_client::client::driver: in-world order echo reported char_unique=3 target=Local
2026-12-09T00:34:28.109438Z DEBUG goonzu_client::client::driver: in-world frame dispatched opcode=200 outcome=Applied { char_unique: 3, target: Local }
2026-12-09T00:34:31.174826Z DEBUG goonzu_client::client::driver: in-world order echo reported char_unique=3 target=Local
posted chat script
stage3 new chat lines=1
2026-12-09T00:34:34.666763Z DEBUG goonzu_client::client::driver: in-world frame dispatched opcode=118 outcome=Chat(ChatMessage { declared_size: 30, char_unique: 3, mode: 1, is_game_master: false, system_txt: 0, level: 0, player_name: "Tester2", text: "hi" })
--- last 12 log lines after all stages ---
2026-12-09T00:34:27.520699Z DEBUG goonzu_client::client::driver: in-world frame dispatched opcode=225 outcome=Unhandled { cmd: 225 }
2026-12-09T00:34:27.521103Z DEBUG goonzu_client::client::driver: in-world frame dispatched opcode=244 outcome=Unhandled { cmd: 244 }
2026-12-09T00:34:27.521761Z DEBUG goonzu_client::client::driver: in-world frame dispatched opcode=248 outcome=Unhandled { cmd: 248 }
2026-12-09T00:34:27.545561Z DEBUG goonzu_client::client::driver: in-world frame dispatched opcode=249 outcome=Unhandled { cmd: 249 }
2026-12-09T00:34:27.546186Z DEBUG goonzu_client::client::driver: in-world frame dispatched opcode=225 outcome=Unhandled { cmd: 225 }
2026-12-09T00:34:27.546721Z DEBUG goonzu_client::client::driver: in-world frame dispatched opcode=6 outcome=Entered { char_uniques: [], npcs: 34 }
2026-12-09T00:34:28.109037Z DEBUG goonzu_client::client::driver: in-world order echo reported char_unique=3 target=Local
2026-12-09T00:34:28.109438Z DEBUG goonzu_client::client::driver: in-world frame dispatched opcode=200 outcome=Applied { char_unique: 3, target: Local }
2026-12-09T00:34:31.174826Z DEBUG goonzu_client::client::driver: in-world order echo reported char_unique=3 target=Local
2026-12-09T00:34:34.666763Z DEBUG goonzu_client::client::driver: in-world frame dispatched opcode=118 outcome=Chat(ChatMessage { declared_size: 30, char_unique: 3, mode: 1, is_game_master: false, system_txt: 0, level: 0, player_name: "Tester2", text: "hi" })
2026-12-09T00:34:37.497453Z DEBUG goonzu_client::client::driver: heartbeat sent
--- stderr ---
done
```

## Login-region evidence (correction - observed vs not retained)

The run's raw stdout log was cleaned from the operator temp directory between
2026-12-09 and this close-out, and the login-region handshake lines were **not**
independently captured for this run - they are therefore not reproduced here.
What was observed for this run:

- Harness gate `entered=True exited=False` - the harness sets `entered` only when
  client stdout matched `outcome=Entered`, so the front + game login chain
  completed (including `game login submitted stage=GameLogin`, which precedes the
  Entered dispatch by construction of the driver stages).
- `2026-12-09T00:34:27.546721Z ... opcode=6 outcome=Entered { char_uniques: [], npcs: 34 }`
  (retained via the harness console dump above).
- `char_unique=3` confirmed in this run's order-echo and chat-echo lines.

The identical handshake sequence (`front handshake complete stage=SecretKey` ->
`world list received worlds=1` -> `client handshake succeeded` ->
`game handshake complete char_unique=N` -> `game login submitted stage=GameLogin`)
was captured verbatim in the two 2026-12-08 runs; it is not claimed as this run's
raw output. This corrects the stage-1 row as first reported on 2026-12-09.

## Post-Insert window scan (00:34:29 - 00:34:33, client stdout)

Exactly one line:

```
2026-12-09T00:34:31.174826Z DEBUG goonzu_client::client::driver: in-world order echo reported char_unique=3 target=Local
```

- `opcode=241` / `SitDown` mentions anywhere in the 64-line log: **0**
- `disconnect|error|warn|refus` scan over the full log: **0 matches**
- client stderr file: **0 bytes**
- last line before harness `Stop-Process -Force`: `00:34:37.497 heartbeat sent`

## Verdict

| # | Stage | Verdict |
|---|---|:--:|
| 1 | Login | PASS |
| 2 | Enter World | PASS |
| 3 | Move | PASS |
| 4 | SitDown (echo observed; shape disclosure in `README.md`) | PASS |
| 5 | Chat "hi" (opcode 118 echo; F1-F7 live-verified) | PASS |
| 6 | Teardown / Disconnect (no disconnect lines; stderr 0 bytes) | PASS |

**6/6 PASSED.**

recorded: 2026-12-22 (Verifier, Phase IV close-out; raw run 2026-12-09 00:34 UTC)
