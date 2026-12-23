//! Step 9.2 (`WO-9.2.md` D2) — the read-only live entity binding (P5-C3):
//! a **pure projection** of [`DispatcherState`] into plain render data, plus
//! the process-global store the render loop reads once per frame.
//!
//! P5-C3 (`CONTRIBUTING_PHASE5.md`): entity truth stays in `src/game/**`;
//! `src/graphics/**` may read [`entity_view`] and never mutates this state.
//! Every store call site — [`publish`] from [`DispatcherState::dispatch`] and
//! [`DispatcherState::adopt_local`], [`clear`] from [`DispatcherState::new`] —
//! lives inside `src/game/**`, which is what keeps `WO-9.2.md` §5's write
//! guard to `src/game/**` + `src/graphics/**`.
//!
//! **Rejected alternative (disclosed, D2):** threading an `Arc<RwLock<…>>`
//! from the `main.rs` composition root (the `hwnd_slot` pattern,
//! `main.rs:95`). It would need `src/main.rs` **and** `src/client/driver.rs`
//! writes — both outside this work order's guard — and P5-C3 authorizes
//! graphics to *read* accessors, not the composition root to grow a second
//! channel.
//!
//! **Test isolation (disclosed, D2):** in `cfg(test)` builds the store only
//! accepts writes while the *capturing thread* has `CAPTURE` armed, so the
//! parallel dispatcher tests never write the store and only T9.2-4 (which
//! arms it for its body and clears the store before releasing it) ever
//! observes it — no other gate reads the store (V-G1, `WO-9.2.md` §6/DoD 7).
//! The flag is **thread-local**, not the work order's literal global
//! `AtomicBool`: a global flag would let a *parallel* test's `dispatch`
//! publish into the store during T9.2-4's capture window, defeating the
//! very isolation the rule states ("the parallel dispatcher tests never
//! write the store"). Disclosed as F-9.2-IMP-01 in the delivery note.
//! Non-test builds compile the gate out: live publish is unconditional.

use std::sync::RwLock;

use super::dispatcher::DispatcherState;

/// One renderable character: the fields the entity pass needs, in tile
/// coordinates (P5-C3 — a read-only copy; nothing here mutates dispatcher
/// state, and nothing here interprets `kind`, F-9.2-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityView {
    /// `MyCharUnique` / `uiMakeCharUnique` — the key shared with
    /// `DispatcherState::nearby` (`Client-Login.cpp:116`).
    pub char_unique: i32,
    /// The map tile x — `CharClient.x` (`uiX`, `world_entry.rs:610`) for the
    /// local avatar, `WorldChar.x` (`uiX` opcode 6 / `siX` opcode 200,
    /// `dispatcher.rs:828`) for everybody else.
    pub x: i32,
    /// The map tile y (`world_entry.rs:612`, `dispatcher.rs:830`).
    pub y: i32,
    /// `uiMakeCharKind` — carried as data, never interpreted (F-9.2-05).
    pub kind: u16,
    /// `uiLevel`.
    pub level: u8,
    /// `uiLife` / `SetLife` — `i32` so both sources fit (`WorldChar.life`
    /// is the legacy's unclamped `SI32`); the local widening is
    /// value-preserving because `uiLife` is a 20-bit field
    /// (`char_info.rs:500`), same authority as `WorldChar::from_record`
    /// (`dispatcher.rs:858`).
    pub life: i32,
}

/// The frame's entity truth: the local avatar plus every nearby entry, in
/// `BTreeMap` key order — deterministic output for identical input state
/// (V-G1, `WO-9.2.md` §6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntitySnapshot {
    /// The connection's `MyCharUnique` (`DispatcherState::my_char_unique`),
    /// read even before adoption so the local marker's identity is stable.
    pub local_unique: i32,
    /// The local `CharClient` when adopted (`world_entry.rs:597`).
    pub local: Option<EntityView>,
    /// `DispatcherState::nearby` projected in key order.
    pub nearby: Vec<EntityView>,
}

/// The process-global read-only store (D2). `RwLock` because the pump thread
/// reads while dispatcher frames write; `Option` because nothing has been
/// published yet before the first in-world frame.
static STORE: RwLock<Option<EntitySnapshot>> = RwLock::new(None);

// D2 test isolation: the capture flag, **thread-local** (see module docs —
// a global flag cannot keep parallel tests out of T9.2-4's window).
#[cfg(test)]
thread_local! {
    static CAPTURE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The store handle, poison-tolerant by construction: the critical section
/// is a single assignment that cannot panic, and a stale snapshot must never
/// brick every later reader (P3-2's "no panic" discipline extends here).
fn store() -> &'static RwLock<Option<EntitySnapshot>> {
    &STORE
}

impl DispatcherState {
    /// The pure projection the render loop reads (D2): the local avatar
    /// (when adopted) plus every nearby entry in key order. Reads
    /// `my_char_unique`, `local_char` and `nearby` only; mutates nothing —
    /// T9.2-3 pins the value *and* the non-mutation.
    #[must_use]
    pub fn entity_snapshot(&self) -> EntitySnapshot {
        EntitySnapshot {
            local_unique: self.my_char_unique(),
            local: self.local_char().map(|character| EntityView {
                char_unique: i32::from(character.char_unique),
                x: i32::from(character.x),
                y: i32::from(character.y),
                kind: character.kind,
                level: character.level,
                life: character.life as i32,
            }),
            nearby: self
                .nearby()
                .values()
                .map(|entry| EntityView {
                    char_unique: entry.char_unique,
                    x: i32::from(entry.x),
                    y: i32::from(entry.y),
                    kind: entry.kind,
                    level: entry.level,
                    life: entry.life,
                })
                .collect(),
        }
    }
}

/// Publishes a snapshot into the read-only store — called only from
/// `src/game/**` (`DispatcherState::dispatch` on `Ok`, `adopt_local`).
///
/// In `cfg(test)` builds this is a no-op unless the calling thread armed
/// `CAPTURE` (module docs, D2 test isolation); every other build
/// publishes unconditionally — live behaviour is the work order's.
pub fn publish(snapshot: EntitySnapshot) {
    #[cfg(test)]
    {
        if !CAPTURE.with(|flag| flag.get()) {
            return;
        }
    }
    *store()
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(snapshot);
}

/// The published snapshot the render loop reads once per frame
/// (`graphics::window::render_and_present`, D4), or `None` when nothing has
/// been published — the render falls back to its scripted focus then.
#[must_use]
pub fn entity_view() -> Option<EntitySnapshot> {
    store()
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

/// Clears the store — the D2 **clear-on-`new`** half, called from
/// `DispatcherState::new`, plus T9.2-4's explicit teardown. Same
/// `CAPTURE` gate as [`publish`] in test builds: a parallel test's
/// construction can never wipe T9.2-4's window, and a test that never
/// armed capture can never touch the store.
pub fn clear() {
    #[cfg(test)]
    {
        if !CAPTURE.with(|flag| flag.get()) {
            return;
        }
    }
    *store()
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::char_info::{
        MAKECHARTYPE_NPC, MAKE_CHAR_INFO_COMMON_PAYLOAD_LEN, RESPONSE_LOGINMANY,
    };
    use crate::game::world_entry::CharClient;

    /// The local avatar T9.2-3 projects: values every later write is
    /// distinguishable from (mirrors `dispatcher/tests.rs`'s helper).
    fn local_char_client() -> CharClient {
        CharClient {
            char_unique: 7,
            kind: 1,
            level: 10,
            life: 500,
            x: 10,
            y: 20,
            map_index: 5,
            move_speed: 9,
            home_village: 1,
            gm_level: 0,
            map_unique: 0,
        }
    }

    /// One or more 68-byte `MAKECHARTYPE_NPC` heads — the record form of the
    /// live world-entry broadcast (`char_info.rs:129`, LIVE-01): `uiType`
    /// bit 0 = 0, PC tail absent, `uiMakeCharKind` carried at bits 1-16.
    /// Built to the literal bit layout of `char_info.rs:487-536` (F-07:
    /// expectations never read back from the code under test).
    fn npc_body(records: &[(u16, u8, u16, u16)]) -> Vec<u8> {
        let mut out = Vec::new();
        for &(unique, level, x, y) in records {
            let mut record = vec![0u8; MAKE_CHAR_INFO_COMMON_PAYLOAD_LEN];
            let type_kind = MAKECHARTYPE_NPC | (0x2A_u32 << 1); // uiType | uiMakeCharKind
            let unique_level = u32::from(unique) | (u32::from(level) << 16);
            let life_x = u32::from(x) << 20; // uiLife = 0 | uiX (bits 20-29)
            let y_map_speed = u32::from(y); // uiY (bits 0-9); map_index/speed 0
            record[0..4].copy_from_slice(&type_kind.to_le_bytes());
            record[4..8].copy_from_slice(&unique_level.to_le_bytes());
            record[8..12].copy_from_slice(&life_x.to_le_bytes());
            record[12..16].copy_from_slice(&y_map_speed.to_le_bytes());
            out.extend_from_slice(&record);
        }
        out
    }

    /// T9.2-4's capture window (D2): arms the thread-local [`CAPTURE`] and
    /// clears the store on construction; on drop — panic-safely — clears the
    /// store again while still armed, then disarms, so a failing assertion
    /// never leaks capture into the tests sharing this thread afterwards.
    struct Capture;

    impl Capture {
        fn arm() -> Self {
            CAPTURE.with(|flag| flag.set(true));
            let guard = Self;
            clear();
            guard
        }
    }

    impl Drop for Capture {
        fn drop(&mut self) {
            clear();
            CAPTURE.with(|flag| flag.set(false));
        }
    }

    /// T9.2-3 (`WO-9.2.md` §6): `entity_snapshot()` equals hand-built
    /// expected data — local from `CharClient.x/y` (`world_entry.rs:610-612`),
    /// nearby in `BTreeMap` key order — and is a pure projection: two reads
    /// are identical and the state compares equal before/after.
    #[test]
    fn the_entity_snapshot_projects_dispatcher_state_without_mutating_it() {
        let mut state = DispatcherState::new(7);
        state.adopt_local(&local_char_client());
        // Insertion order is deliberately descending — the projection must
        // come back in key order, not body order (V-G1 determinism).
        state
            .dispatch(
                RESPONSE_LOGINMANY,
                &npc_body(&[(8500, 3, 7, 9), (8499, 5, 11, 13)]),
            )
            .unwrap();

        let before = state.clone();
        let first = state.entity_snapshot();
        let second = state.entity_snapshot();
        assert_eq!(
            first, second,
            "two reads of the same state are identical (pure)"
        );
        assert_eq!(
            state, before,
            "entity_snapshot mutates nothing (P5-C3 read-only)"
        );

        assert_eq!(
            first,
            EntitySnapshot {
                local_unique: 7,
                local: Some(EntityView {
                    char_unique: 7,
                    x: 10,
                    y: 20,
                    kind: 1,
                    level: 10,
                    life: 500,
                }),
                nearby: vec![
                    EntityView {
                        char_unique: 8499,
                        x: 11,
                        y: 13,
                        kind: 0x2A,
                        level: 5,
                        life: 0,
                    },
                    EntityView {
                        char_unique: 8500,
                        x: 7,
                        y: 9,
                        kind: 0x2A,
                        level: 3,
                        life: 0,
                    },
                ],
            },
            "hand-built expectation: local from CharClient.x/y (world_entry.rs:610-612), \
             nearby sorted by char_unique (BTreeMap key order)"
        );

        // `local_unique` reads `my_char_unique` even before adoption — the
        // connection's own id, not `local_char.char_unique`'s absence.
        assert_eq!(
            DispatcherState::new(7).entity_snapshot(),
            EntitySnapshot {
                local_unique: 7,
                local: None,
                nearby: vec![],
            },
            "local_unique comes from my_char_unique, local stays None until adopt_local"
        );
    }

    /// T9.2-4 (`WO-9.2.md` §6): the store round-trips exactly what
    /// `entity_snapshot()` projects, under the D2 capture discipline —
    /// armed: a dispatch publishes and an empty store reads back as `None`
    /// and `DispatcherState::new` clears it; disarmed: a dispatch leaves the
    /// store untouched. No other gate reads this store (DoD 7).
    #[test]
    fn published_snapshots_round_trip_through_the_read_only_store() {
        let mut state = DispatcherState::new(7);
        state.adopt_local(&local_char_client());
        state
            .dispatch(RESPONSE_LOGINMANY, &npc_body(&[(8500, 1, 7, 9)]))
            .unwrap();

        // Armed: the store opens empty (a refused/absent publish reads as
        // `None` — named absence, never junk) …
        let capture = Capture::arm();
        assert_eq!(
            entity_view(),
            None,
            "an empty store reads back as None before any captured publish"
        );

        // … a dispatch round-trips exactly the state's snapshot …
        state
            .dispatch(RESPONSE_LOGINMANY, &npc_body(&[(8501, 2, 30, 40)]))
            .unwrap();
        assert_eq!(
            entity_view(),
            Some(state.entity_snapshot()),
            "a dispatch publishes exactly entity_snapshot() — round trip, field for field"
        );

        // … clear-on-new (D2) empties it …
        let _fresh = DispatcherState::new(99);
        assert_eq!(
            entity_view(),
            None,
            "DispatcherState::new clears the store (D2 clear-on-new)"
        );

        // … and with the flag released, a dispatch leaves the store alone.
        drop(capture); // clears (still armed) then disarms
        state
            .dispatch(RESPONSE_LOGINMANY, &npc_body(&[(8502, 3, 1, 2)]))
            .unwrap();
        assert_eq!(
            entity_view(),
            None,
            "with CAPTURE clear the store is untouched — parallel tests cannot publish (V-G1)"
        );
    }
}
