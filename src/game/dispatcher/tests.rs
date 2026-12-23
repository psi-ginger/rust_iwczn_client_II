// README Step 5, items 2-3 tests — falsifiable, byte-exact.
//
// F-01/F-02 (QC decisions on CAR-2026-10-24-RETRO01): the dispatcher is
// pure, so nothing here touches a socket — what the suite proves is that
// every field of every one of the five bodies is read at the offset its
// field table names, that each length gate fires in both directions *before*
// any field is read and *before* any state is touched, and that the
// self/other/unmatched routing and the reserved-life ratchet behave exactly
// as the legacy writers do.
//
// F-07: expectation sources are never the unit under test — every payload
// below is hand-placed from the field tables in the module docs
// (`CommonLogic.h:385-394`, `MsgType-System.h:1123-1160` and `:1139-1158`,
// `MsgType-Person.h:16-27`, `parametabox.h:107-111`/`:243-249` with the
// ability prefix at `CommonHeader.h:2746-2752`,
// `MsgType.h:2977-2983`) and the port's binary measurements
// (`game.rs:426`, `game.rs:1500`), built with independent byte math
// rather than by any function under test. The opcode-6 expectations reuse
// the Step 4.4 field table (`char_info`, QC'd) with a local record builder.
//
// Step 7 Phase 2 (WO §10 T8-T12): the 241 order echo — two-stage gate,
// unknown-kind refusal by name, the target triple, report-only. F-07 as
// always: goldens H/I are the frozen §8.3 literals; the task descriptor's
// Attack echo (char 1001) is a separate test hand-built from the §8.2
// layout, because §8.3-I is SitDown and stays frozen (§15).
use super::*;
use crate::game::char_info::{
    MAKECHARTYPE_NPC, MAKECHARTYPE_PC, MAKE_CHAR_INFO_COMMON_PAYLOAD_LEN,
    MAKE_CHAR_INFO_PAYLOAD_LEN,
};
use crate::game::login::PLAYER_NAME_LEN;
use crate::game::test_support::frame;
use crate::protocol::header::HEADER_SIZE;

/// The local avatar tests adopt: the Step 4.5-4.7 `CharClient` with values
/// every later write is distinguishable from.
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

/// A state with the local avatar adopted, ready for delta tests.
fn in_world_state() -> DispatcherState {
    let mut state = DispatcherState::new(7);
    state.adopt_local(&local_char_client());
    state
}

/// Builds a chat body the constructor's arithmetic produces: 20 fixed bytes,
/// then name + text + NUL (`MsgType-System.h:1139-1158`). The declared
/// `siDataSize` is computed here from the placed bytes, never copied from the
/// parser.
fn chat_body(
    char_unique: i16,
    player_name: &str,
    text: &str,
    mode: i16,
    is_game_master: bool,
    system_txt: i32,
    level: i32,
) -> Vec<u8> {
    let mut region = player_name.as_bytes().to_vec();
    region.extend_from_slice(text.as_bytes());
    region.push(0); // the NUL `_tcslen` counts
    let declared = (CHAT_FIXED_LEN + region.len()) as i16;
    let mut body = vec![0u8; CHAT_FIXED_LEN + region.len()];
    body[0..2].copy_from_slice(&declared.to_le_bytes());
    body[2..4].copy_from_slice(&char_unique.to_le_bytes());
    body[4..6].copy_from_slice(&(player_name.len() as i16).to_le_bytes());
    body[6..8].copy_from_slice(&mode.to_le_bytes());
    body[8] = u8::from(is_game_master);
    body[12..16].copy_from_slice(&system_txt.to_le_bytes());
    body[16..20].copy_from_slice(&level.to_le_bytes());
    body[CHAT_FIXED_LEN..].copy_from_slice(&region);
    body
}

/// Builds a 24-byte `cltBasicCharUpdateInfo` from the field table
/// (`CommonLogic.h:385-394`, /Zp8: the SI08 and bool pack at 2..4, the
/// tail byte is alignment pad).
#[allow(clippy::too_many_arguments)] // one arg per wire field keeps the byte placement explicit.
fn char_update_body(
    char_unique: i16,
    move_speed: i8,
    urgent_mode: bool,
    life: i32,
    reserved_life: i32,
    mana: i32,
    x: i16,
    y: i16,
    gm_mode: u8,
    pc_room: bool,
    make_ani_type: i8,
) -> Vec<u8> {
    let mut body = vec![0u8; CHAR_UPDATE_PAYLOAD_LEN];
    body[0..2].copy_from_slice(&char_unique.to_le_bytes());
    body[2] = move_speed as u8;
    body[3] = u8::from(urgent_mode);
    body[4..8].copy_from_slice(&life.to_le_bytes());
    body[8..12].copy_from_slice(&reserved_life.to_le_bytes());
    body[12..16].copy_from_slice(&mana.to_le_bytes());
    body[16..18].copy_from_slice(&x.to_le_bytes());
    body[18..20].copy_from_slice(&y.to_le_bytes());
    body[20] = gm_mode;
    body[21] = u8::from(pc_room);
    body[22] = make_ani_type as u8;
    body[23] = 0xEE; // alignment pad — parsers must ignore it
    body
}

/// The `PipInfo` opcode-215 tests place, every field at the top of a
/// distinguishable value.
fn wire_pip() -> PipInfo {
    PipInfo {
        str_: 11,
        dex: 12,
        vit: 13,
        mag: 14,
        hnd: 15,
        luk: 16,
        wis: 17,
        level: 34,
        bonus: 5,
        life: 161,
        mana: 40,
        exp: 0x0102_0304_0506_0708,
        fame_level: 1,
        skill_bonus: 2,
        fame_exp: 3,
        money: 999_999,
    }
}

/// Builds a 72-byte `cltGameMsgResponse_IP`: `siCharUnique` at 0, the
/// 64-byte block at 8, the /Zp8 pad between filled with a sentinel the
/// parser must ignore (`game.rs:426`).
fn person_ip_body(char_unique: i16, pip: &PipInfo) -> Vec<u8> {
    let mut body = vec![0u8; PERSON_IP_PAYLOAD_LEN];
    body[0..2].copy_from_slice(&char_unique.to_le_bytes());
    body[2..8].fill(0xEE); // /Zp8 pad
    let b = 8;
    body[b..b + 4].copy_from_slice(&pip.str_.to_le_bytes());
    body[b + 4..b + 8].copy_from_slice(&pip.dex.to_le_bytes());
    body[b + 8..b + 12].copy_from_slice(&pip.vit.to_le_bytes());
    body[b + 12..b + 16].copy_from_slice(&pip.mag.to_le_bytes());
    body[b + 16..b + 20].copy_from_slice(&pip.hnd.to_le_bytes());
    body[b + 20..b + 24].copy_from_slice(&pip.luk.to_le_bytes());
    body[b + 24..b + 28].copy_from_slice(&pip.wis.to_le_bytes());
    body[b + 28..b + 30].copy_from_slice(&pip.level.to_le_bytes());
    body[b + 30..b + 32].copy_from_slice(&pip.bonus.to_le_bytes());
    body[b + 32..b + 36].copy_from_slice(&pip.life.to_le_bytes());
    body[b + 36..b + 40].copy_from_slice(&pip.mana.to_le_bytes());
    body[b + 40..b + 48].copy_from_slice(&pip.exp.to_le_bytes());
    body[b + 48..b + 50].copy_from_slice(&pip.fame_level.to_le_bytes());
    body[b + 50..b + 52].copy_from_slice(&pip.skill_bonus.to_le_bytes());
    body[b + 52..b + 56].copy_from_slice(&pip.fame_exp.to_le_bytes());
    body[b + 56..b + 64].copy_from_slice(&pip.money.to_le_bytes());
    body
}

/// Builds one 592-byte `MAKECHARTYPE_PC` record from the Step 4.4 field
/// table (`CommonHeader.h:1969-1977`, low bits first, tail at the
/// binary-measured offsets).
fn pc_record(
    unique: u16,
    level: u8,
    life: u32,
    x: u16,
    y: u16,
    map_index: u16,
    speed: u8,
) -> Vec<u8> {
    let mut record = vec![0u8; MAKE_CHAR_INFO_PAYLOAD_LEN];
    let type_kind = MAKECHARTYPE_PC | (0x2A_u32 << 1);
    let unique_level = u32::from(unique) | (u32::from(level) << 16);
    let life_x = life | (u32::from(x) << 20);
    let y_map_speed = u32::from(y) | (u32::from(map_index) << 10) | (u32::from(speed) << 20);
    record[0..4].copy_from_slice(&type_kind.to_le_bytes());
    record[4..8].copy_from_slice(&unique_level.to_le_bytes());
    record[8..12].copy_from_slice(&life_x.to_le_bytes());
    record[12..16].copy_from_slice(&y_map_speed.to_le_bytes());
    record
}

/// One 68-byte `MAKECHARTYPE_NPC` common head — the record form the live
/// server's world-entry broadcast is made of (`evidence/live/decode2.log`:
/// 34 x 68, every head `uiType = 0`; stride dual-sourced at
/// `MAKE_CHAR_INFO_COMMON_PAYLOAD_LEN`, `char_info.rs`). Step 9.2 (D1):
/// `x`/`y` are parameters now, because the retention contract pins the
/// 68-byte head's `uiX`/`uiY` (T9.2-1) — `char_info.rs:502,505`.
fn npc_record(unique: u16, level: u8, x: u16, y: u16) -> Vec<u8> {
    let mut record = vec![0u8; MAKE_CHAR_INFO_COMMON_PAYLOAD_LEN];
    let type_kind = MAKECHARTYPE_NPC | (0x2A_u32 << 1); // uiType | uiMakeCharKind
    let unique_level = u32::from(unique) | (u32::from(level) << 16);
    let life_x = u32::from(x) << 20; // uiLife = 0 | uiX (bits 20-29)
    let y_map_speed = u32::from(y); // uiY (bits 0-9); map_index/speed 0
    record[0..4].copy_from_slice(&type_kind.to_le_bytes());
    record[4..8].copy_from_slice(&unique_level.to_le_bytes());
    record[8..12].copy_from_slice(&life_x.to_le_bytes());
    record[12..16].copy_from_slice(&y_map_speed.to_le_bytes());
    record
}

// ---------------------------------------------------------------------
// Opcode 118 — chat.
// ---------------------------------------------------------------------

#[test]
fn a_chat_body_lands_every_field_at_its_declared_offset() {
    let body = chat_body(1471, "haru", "hello", 2, true, 77, 34);
    // 20 fixed + 4 name + 5 text + 1 NUL — the constructor's own arithmetic.
    assert_eq!(body.len(), 30);

    let message = parse_chat(RESPONSE_CHAT, &body).unwrap();
    assert_eq!(message.declared_size, 30);
    assert_eq!(message.char_unique, 1471);
    assert_eq!(message.mode, 2, "CHATMODE_SECRET (MsgType-System.h:1086)");
    assert!(message.is_game_master);
    assert_eq!(message.system_txt, 77);
    assert_eq!(message.level, 34);
    assert_eq!(message.player_name, "haru");
    assert_eq!(message.text, "hello");
}

#[test]
fn a_chat_body_that_disagrees_with_its_si_data_size_is_refused() {
    let mut state = in_world_state();
    let before = state.clone();
    let declared_23 = chat_body(1, "a", "b", 1, false, 0, 1);
    assert_eq!(declared_23.len(), 23);

    let mut short = declared_23.clone();
    short.pop();
    let err = state.dispatch(RESPONSE_CHAT, &short).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::Truncated {
                opcode: RESPONSE_CHAT,
                expected: 23,
                got: 22
            }
        ),
        "{err:?}"
    );
    assert_eq!(state, before, "a refused chat frame touches nothing");

    let mut long = declared_23;
    long.push(0);
    let err = state.dispatch(RESPONSE_CHAT, &long).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::TrailingBytes {
                opcode: RESPONSE_CHAT,
                expected: 23,
                got: 24
            }
        ),
        "{err:?}"
    );
    assert_eq!(state, before);
}

#[test]
fn a_chat_si_data_size_the_constructor_cannot_produce_is_refused() {
    let mut state = in_world_state();
    let before = state.clone();

    // 20 fixed bytes leave no room for the NUL `_tcslen` counts (min 21).
    let mut at_min_minus_one = chat_body(1, "", "", 1, false, 0, 1);
    at_min_minus_one[0..2].copy_from_slice(&20i16.to_le_bytes());
    assert!(state.dispatch(RESPONSE_CHAT, &at_min_minus_one).is_err());

    // One past the constructor's maximum (20 + 19 name + 100 text + NUL).
    let mut over_max = chat_body(1, "", "", 1, false, 0, 1);
    over_max[0..2].copy_from_slice(&((CHAT_PAYLOAD_MAX + 1) as i16).to_le_bytes());
    let err = state.dispatch(RESPONSE_CHAT, &over_max).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::ChatDeclaredSize {
                declared,
                min: CHAT_PAYLOAD_MIN,
                max: CHAT_PAYLOAD_MAX,
            } if declared as usize == CHAT_PAYLOAD_MAX + 1
        ),
        "{err:?}"
    );

    // A negative SI16 declaration is below the minimum, never a size.
    let mut negative = chat_body(1, "", "", 1, false, 0, 1);
    negative[0..2].copy_from_slice(&(-5i16).to_le_bytes());
    assert!(state.dispatch(RESPONSE_CHAT, &negative).is_err());

    assert_eq!(state, before, "refused declarations touch nothing");
}

#[test]
fn a_chat_player_name_length_outside_the_transmitted_region_is_refused() {
    let mut state = in_world_state();
    let before = state.clone();
    let mut body = chat_body(1, "haru", "text", 1, false, 0, 1);
    let region = body.len() - CHAT_FIXED_LEN; // 4 + 4 + 1

    // The handler's own guard: >= MAX_PLAYER_NAME returns
    // (Client-System.cpp:1473).
    body[4..6].copy_from_slice(&(PLAYER_NAME_LEN as i16).to_le_bytes());
    let err = state.dispatch(RESPONSE_CHAT, &body).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::ChatNameLength {
                player_name_length,
                region: got_region,
            } if player_name_length as usize == PLAYER_NAME_LEN && got_region == region
        ),
        "{err:?}"
    );
    assert_eq!(state, before);

    // A name longer than the transmitted region cannot be a prefix of it
    // (Client-System.cpp:1484 reads the name out of the same buffer).
    body[4..6].copy_from_slice(&((region + 5) as i16).to_le_bytes());
    assert!(state.dispatch(RESPONSE_CHAT, &body).is_err());

    // A negative length is not a length.
    body[4..6].copy_from_slice(&(-1i16).to_le_bytes());
    assert!(state.dispatch(RESPONSE_CHAT, &body).is_err());

    assert_eq!(state, before);
}

#[test]
fn a_chat_frame_never_mutates_state() {
    // The handler pushes into dialogs only (Client-System.cpp:1468-1597);
    // the parsed message is the whole outcome.
    let mut state = in_world_state();
    let before = state.clone();
    let outcome = state
        .dispatch(
            RESPONSE_CHAT,
            &chat_body(3, "someone", "hi all", 1, false, 0, 9),
        )
        .unwrap();
    match outcome {
        DispatchOutcome::Chat(message) => {
            assert_eq!(message.player_name, "someone");
            assert_eq!(message.text, "hi all");
        }
        other => panic!("expected a chat outcome, got {other:?}"),
    }
    assert_eq!(state, before);
}

// ---------------------------------------------------------------------
// Opcode 200 — character state sync.
// ---------------------------------------------------------------------

#[test]
fn a_char_update_lands_every_field_and_self_skips_move_speed() {
    let mut state = in_world_state();
    assert_eq!(state.local_char().unwrap().move_speed, 9);

    let outcome = state
        .dispatch(
            RESPONSE_CHARUPDATE,
            &char_update_body(7, 3, true, 4321, 90, 88, 300, 400, 1, true, 6),
        )
        .unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Applied {
            char_unique: 7,
            target: ApplyTarget::Local,
        }
    );

    let local = state.local_char().unwrap();
    assert_eq!(local.life, 4321, "SetLife (Client-Person-BigInfo.cpp:1228)");
    assert_eq!(local.x, 300, "MoveTo (Client-Person-BigInfo.cpp:1218)");
    assert_eq!(local.y, 400);
    assert_eq!(
        local.move_speed, 9,
        "GivenMoveSpeed is others-only (Client-Person-BigInfo.cpp:1241-1244)"
    );

    let delta = state.local_delta();
    assert_eq!(delta.reserved_life, Some(90));
    assert_eq!(delta.mana, Some(88), "SetMana (:1238)");
    assert_eq!(delta.gm_mode, Some(1), ":1255");
    assert_eq!(delta.pc_room, Some(true), ":1256");
    assert_eq!(delta.make_ani_type, Some(6), ":1257");
}

/// The blind spot Step 4 §8 disclosed, characterized from the dispatcher
/// side: the self path guards its `life`/`x`/`y` store with `local_char`
/// (`dispatcher.rs` `if let Some(local) = self.local_char.as_mut()`), so a
/// state that never adopted reports the *same* outcome and lands the *same*
/// delta overlay while the avatar write is dropped without a trace.
///
/// This is exactly why deleting the driver's adoption call left the whole
/// suite green (`docs/audit/2026-11-02-step-4-refactor-verification.md`,
/// §7 "adopt_local blind spot"): every observable outside that store is
/// adoption-independent. The counterpart assertion — that the driver *does*
/// adopt at world entry — is the wiring test in `crate::client::driver::
/// tests` (`world_entry_adoption_is_wired_before_the_in_world_loop_starts`).
#[test]
fn a_self_char_update_before_adoption_reports_the_same_outcome_and_drops_the_write() {
    // The window `game_phase`'s adoption call closes: the state exists with
    // the connection's `MyCharUnique`, but the opcode-5 record is not in it.
    let mut state = DispatcherState::new(7);

    let outcome = state
        .dispatch(
            RESPONSE_CHARUPDATE,
            &char_update_body(7, 3, true, 4321, 90, 88, 300, 400, 1, true, 6),
        )
        .expect("a 24-byte self update dispatches");

    assert_eq!(
        outcome,
        DispatchOutcome::Applied {
            char_unique: 7,
            target: ApplyTarget::Local,
        },
        "the outcome must not reveal adoption — that is the blind spot"
    );
    assert!(
        state.local_char().is_none(),
        "before adoption there is nowhere for life/x/y to land"
    );
    let delta = state.local_delta();
    assert_eq!(
        delta.reserved_life,
        Some(90),
        "the delta overlay exists from construction and lands unconditionally"
    );
    assert_eq!(delta.mana, Some(88), "SetMana lands without adoption too");
    assert_eq!(delta.gm_mode, Some(1));
    assert_eq!(delta.pc_room, Some(true));
    assert_eq!(delta.make_ani_type, Some(6));
}

#[test]
fn a_char_update_for_a_nearby_character_writes_move_speed_too() {
    let mut state = in_world_state();
    state
        .dispatch(RESPONSE_LOGINMANY, &pc_record(42, 12, 777, 11, 22, 3, 4))
        .unwrap();

    let outcome = state
        .dispatch(
            RESPONSE_CHARUPDATE,
            &char_update_body(42, 5, false, 650, 40, 33, 55, 66, 0, false, 1),
        )
        .unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Applied {
            char_unique: 42,
            target: ApplyTarget::Nearby,
        }
    );

    let entry = state.nearby().get(&42).unwrap();
    assert_eq!(entry.life, 650);
    assert_eq!(entry.reserved_life, Some(40));
    assert_eq!(entry.mana, Some(33));
    assert_eq!(entry.x, 55);
    assert_eq!(entry.y, 66);
    assert_eq!(entry.move_speed, 5);
    assert_eq!(entry.gm_mode, 0);
    assert!(!entry.pc_room);
    assert_eq!(entry.make_ani_type, 1);
    assert_eq!(entry.map_index, 3, "the birth field survives the delta");
}

#[test]
fn a_char_update_reserved_life_ratchets_and_never_regresses() {
    let mut state = in_world_state();
    state
        .dispatch(RESPONSE_LOGINMANY, &pc_record(42, 12, 777, 11, 22, 3, 4))
        .unwrap();

    for (incoming, expected) in [(100, Some(100)), (50, Some(100)), (150, Some(150))] {
        state
            .dispatch(
                RESPONSE_CHARUPDATE,
                &char_update_body(42, 1, false, 1, incoming, 1, 1, 1, 0, false, 0),
            )
            .unwrap();
        assert_eq!(
            state.nearby().get(&42).unwrap().reserved_life,
            expected,
            "incoming {incoming}"
        );
    }
}

#[test]
fn a_char_update_mana_is_clamped_to_zero_and_life_is_not() {
    // The legacy SetMana store chain clamps a negative mana to 0
    // (Char-Common.cpp:1295-1298 -> parametabox.h:194-198); the SetLife chain
    // is an unclamped store (Char-Common.cpp:1333 -> parametabox.h:179).
    let mut state = in_world_state();
    state
        .dispatch(RESPONSE_LOGINMANY, &pc_record(42, 12, 777, 11, 22, 3, 4))
        .unwrap();

    state
        .dispatch(
            RESPONSE_CHARUPDATE,
            &char_update_body(7, 1, false, -5, 1, -9, 1, 1, 0, false, 0),
        )
        .unwrap();
    assert_eq!(state.local_delta().mana, Some(0), "negative mana clamps");
    assert_eq!(
        state.local_char().unwrap().life,
        (-5i32) as u32,
        "life is stored unclamped, bit-reinterpreted"
    );

    state
        .dispatch(
            RESPONSE_CHARUPDATE,
            &char_update_body(42, 1, false, 1, 1, -3, 1, 1, 0, false, 0),
        )
        .unwrap();
    assert_eq!(
        state.nearby().get(&42).unwrap().mana,
        Some(0),
        "the same chain runs for other characters"
    );
}

#[test]
fn a_char_update_for_an_unknown_character_is_dropped_without_touching_state() {
    let mut state = in_world_state();
    let before = state.clone();
    let outcome = state
        .dispatch(
            RESPONSE_CHARUPDATE,
            &char_update_body(999, 1, false, 1, 1, 1, 1, 1, 0, false, 0),
        )
        .unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Applied {
            char_unique: 999,
            target: ApplyTarget::Unmatched,
        }
    );
    assert_eq!(state, before, "the legacy's charid <= 0 return (:1169)");
}

#[test]
fn a_char_update_length_boundary_is_refused_exactly() {
    let mut state = in_world_state();
    let before = state.clone();
    let full = char_update_body(7, 1, false, 2, 3, 4, 5, 6, 0, false, 0);
    assert_eq!(full.len(), CHAR_UPDATE_PAYLOAD_LEN);

    let mut short = full.clone();
    short.pop();
    let err = state.dispatch(RESPONSE_CHARUPDATE, &short).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::Truncated {
                opcode: RESPONSE_CHARUPDATE,
                expected: CHAR_UPDATE_PAYLOAD_LEN,
                got: 23,
            }
        ),
        "{err:?}"
    );
    assert_eq!(state, before);

    let mut long = full;
    long.push(0);
    let err = state.dispatch(RESPONSE_CHARUPDATE, &long).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::TrailingBytes {
                opcode: RESPONSE_CHARUPDATE,
                expected: CHAR_UPDATE_PAYLOAD_LEN,
                got: 25,
            }
        ),
        "{err:?}"
    );
    assert_eq!(state, before);
}

// ---------------------------------------------------------------------
// Opcode 215 — the parameta box (HP/MP).
// ---------------------------------------------------------------------

#[test]
fn a_person_ip_lands_the_cl_block_at_offset_8_for_self() {
    let mut state = in_world_state();
    let outcome = state
        .dispatch(RESPONSE_PERSON_IP, &person_ip_body(7, &wire_pip()))
        .unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Applied {
            char_unique: 7,
            target: ApplyTarget::Local,
        }
    );
    assert_eq!(state.local_delta().pip, Some(wire_pip()));

    // clIP.Set writes the parameta box only: the opcode-5 mirrors stay put
    // (Client-Person-BigInfo.cpp:243 vs :1228/:1238).
    let local = state.local_char().unwrap();
    assert_eq!(local.life, 500, "215 never touches the SetLife mirror");
    assert_eq!(state.local_delta().mana, None, "nor the SetMana mirror");
}

#[test]
fn a_person_ip_lands_on_a_nearby_character_and_an_unknown_one_is_dropped() {
    let mut state = in_world_state();
    state
        .dispatch(RESPONSE_LOGINMANY, &pc_record(42, 12, 777, 11, 22, 3, 4))
        .unwrap();

    let outcome = state
        .dispatch(RESPONSE_PERSON_IP, &person_ip_body(42, &wire_pip()))
        .unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Applied {
            char_unique: 42,
            target: ApplyTarget::Nearby,
        }
    );
    assert_eq!(state.nearby().get(&42).unwrap().pip, Some(wire_pip()));
    assert_eq!(
        state.nearby().get(&42).unwrap().life,
        777,
        "215 never touches the SetLife mirror"
    );

    let before = state.clone();
    let outcome = state
        .dispatch(RESPONSE_PERSON_IP, &person_ip_body(999, &wire_pip()))
        .unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Applied {
            char_unique: 999,
            target: ApplyTarget::Unmatched,
        }
    );
    assert_eq!(state, before, "IsValidID false (:241) leaves state alone");
}

#[test]
fn a_person_ip_length_boundary_is_refused_exactly() {
    let mut state = in_world_state();
    let before = state.clone();
    let full = person_ip_body(7, &wire_pip());
    assert_eq!(full.len(), PERSON_IP_PAYLOAD_LEN);

    let mut short = full.clone();
    short.pop();
    let err = state.dispatch(RESPONSE_PERSON_IP, &short).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::Truncated {
                opcode: RESPONSE_PERSON_IP,
                expected: PERSON_IP_PAYLOAD_LEN,
                got: 71,
            }
        ),
        "{err:?}"
    );
    assert_eq!(state, before);

    let mut long = full;
    long.push(0);
    let err = state.dispatch(RESPONSE_PERSON_IP, &long).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::TrailingBytes {
                opcode: RESPONSE_PERSON_IP,
                expected: PERSON_IP_PAYLOAD_LEN,
                got: 73,
            }
        ),
        "{err:?}"
    );
    assert_eq!(state, before);
}

#[test]
fn the_person_ip_body_is_the_ports_measured_frame_minus_its_header() {
    // The port pins the whole frame at 77 bytes (game.rs:1500) with the
    // same 5-byte header this client reads (header.rs:44-45).
    assert_eq!(PERSON_IP_PAYLOAD_LEN + HEADER_SIZE, 77);
}

// ---------------------------------------------------------------------
// Opcode 6 — nearby players.
// ---------------------------------------------------------------------

#[test]
fn a_login_many_body_upserts_one_entry_per_record() {
    let mut state = in_world_state();
    let body = [
        pc_record(42, 12, 777, 11, 22, 3, 4),
        pc_record(43, 60, 4000, 300, 400, 5, 6),
    ]
    .concat();

    let outcome = state.dispatch(RESPONSE_LOGINMANY, &body).unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Entered {
            char_uniques: vec![42, 43],
            npcs: 0,
        },
        "an all-PC batch counts no NPCs"
    );
    assert_eq!(state.nearby().len(), 2);

    let first = state.nearby().get(&42).unwrap();
    assert_eq!(first.kind, 0x2A);
    assert_eq!(first.level, 12);
    assert_eq!(first.life, 777);
    assert_eq!(first.x, 11);
    assert_eq!(first.y, 22);
    assert_eq!(first.map_index, 3);
    assert_eq!(first.move_speed, 4);
    assert_eq!(first.reserved_life, None, "no frame has carried it yet");
}

#[test]
fn a_re_received_record_refreshes_the_birth_fields_and_keeps_the_deltas() {
    let mut state = in_world_state();
    state
        .dispatch(RESPONSE_LOGINMANY, &pc_record(42, 12, 777, 11, 22, 3, 4))
        .unwrap();
    state
        .dispatch(
            RESPONSE_CHARUPDATE,
            &char_update_body(42, 5, false, 650, 40, 33, 55, 66, 0, false, 1),
        )
        .unwrap();

    state
        .dispatch(RESPONSE_LOGINMANY, &pc_record(42, 13, 900, 12, 23, 3, 4))
        .unwrap();
    let entry = state.nearby().get(&42).unwrap();
    assert_eq!(entry.level, 13, "the record is the birth state");
    assert_eq!(entry.life, 900);
    assert_eq!(entry.reserved_life, Some(40), "deltas are not reset");
    assert_eq!(entry.mana, Some(33));
}

#[test]
fn a_login_many_npc_record_is_counted_and_retained() {
    // T9.2-1 (WO-9.2.md §6, re-scopes `..._counted_and_skipped`; F-9.1-04
    // resolved by D1). LIVE-01: the live world-entry broadcast is NPC-led
    // (34 x 68-byte records, `evidence/live/decode2.log`), so an NPC record
    // is the normal case, not an error. E10 (`Client-Login.cpp:79`): the
    // legacy walk `PushChar`es every record it reads from **both**
    // branches — an NPC record now upserts into `nearby` through the same
    // `WorldChar::from_record` path, while the outcome keeps its verbatim
    // semantics: players-only `char_uniques` in body order + the NPC count
    // (the read-only pins `main.rs:340` / `soak.rs:217` stay green).
    let mut state = in_world_state();
    let body = [
        npc_record(8500, 1, 7, 9),
        pc_record(42, 12, 777, 11, 22, 3, 4),
        npc_record(8501, 5, 30, 40),
    ]
    .concat();

    let outcome = state.dispatch(RESPONSE_LOGINMANY, &body).unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Entered {
            char_uniques: vec![42],
            npcs: 2,
        },
        "the PC record upserts; both NPC records are counted, in body order — \
         players-only char_uniques, npcs = the NPC-record count (D1 preserved)"
    );
    let nearby: Vec<i32> = state.nearby().keys().copied().collect();
    assert_eq!(
        nearby,
        vec![42, 8500, 8501],
        "NPC uniques enter the nearby table too (D1 retention, E10 PushChar)"
    );

    // The retained NPC carries its 68-byte-head render fields
    // (`char_info.rs:487-536` common head: uiX :502, uiY :505, kind :491,
    // level :498).
    let first = state.nearby().get(&8500).unwrap();
    assert_eq!(first.x, 7, "uiX at 0x08 bits 20-29 (char_info.rs:502)");
    assert_eq!(first.y, 9, "uiY at 0x0C bits 0-9 (char_info.rs:505)");
    assert_eq!(first.kind, 0x2A, "uiMakeCharKind at bits 1-16 (:491)");
    assert_eq!(first.level, 1, "uiLevel at 0x06 (:498)");
    let second = state.nearby().get(&8501).unwrap();
    assert_eq!(
        (second.x, second.y, second.kind, second.level),
        (30, 40, 0x2A, 5),
        "the second NPC record lands its own head fields"
    );
}

#[test]
fn npc_entries_are_maintained_by_logout_and_move_frames() {
    // T9.2-2 (WO-9.2.md §6): the previous skip doc's objection —
    // "fabricate entries no later frame can maintain" — is falsified with
    // evidence: after retention, opcode 200 moves the NPC's x/y through
    // `ApplyTarget::Nearby` (`dispatcher.rs` `apply_char_update`) and
    // opcode 11 removes it (`apply_logout`) — both already act on `nearby`
    // by key (D1).
    let mut state = in_world_state();
    state
        .dispatch(RESPONSE_LOGINMANY, &npc_record(8500, 3, 7, 9))
        .unwrap();
    assert!(
        state.nearby().contains_key(&8500),
        "retention first: the NPC is in the table (T9.2-1)"
    );

    // Opcode 200 moves it — the Nearby path writes x/y
    // (`dispatcher.rs` apply_char_update: entry.x = update.x, entry.y = update.y).
    let moved = state
        .dispatch(
            RESPONSE_CHARUPDATE,
            &char_update_body(8500, 5, false, 100, 0, 0, 55, 66, 0, false, 1),
        )
        .unwrap();
    assert_eq!(
        moved,
        DispatchOutcome::Applied {
            char_unique: 8500,
            target: ApplyTarget::Nearby,
        },
        "opcode 200 resolves an NPC entry to ApplyTarget::Nearby"
    );
    let entry = state.nearby().get(&8500).unwrap();
    assert_eq!(
        (entry.x, entry.y),
        (55, 66),
        "opcode 200 moved the NPC's position — a retained entry is maintainable"
    );
    assert_eq!(entry.life, 100, "the same frame's SetLife landed too");

    // Opcode 11 removes it — `apply_logout` deletes by key.
    let removed = state
        .dispatch(RESPONSE_LOGOUT, &8500i32.to_le_bytes())
        .unwrap();
    assert_eq!(
        removed,
        DispatchOutcome::Removed {
            char_unique: 8500,
            applied: true,
        }
    );
    assert!(
        state.nearby().get(&8500).is_none(),
        "opcode 11 removed the NPC entry — retention creates nothing \
         logout cannot clean up"
    );
}

#[test]
fn an_empty_or_partial_login_many_body_is_refused() {
    let mut state = in_world_state();
    let before = state.clone();

    let err = state.dispatch(RESPONSE_LOGINMANY, &[]).unwrap_err();
    assert!(matches!(
        err,
        DispatchError::CharInfo(CharInfoError::Truncated { .. })
    ));

    // A PC head at offset 592 declares a 592-byte record
    // (`Client-Login.cpp:64-67`); 100 bytes is refused as a partial one,
    // and the refusal names offset, shortfall and demanded stride.
    let mut partial = pc_record(42, 12, 777, 11, 22, 3, 4);
    partial.extend_from_slice(&pc_record(43, 9, 100, 1, 1, 1, 1)[..100]);
    let err = state.dispatch(RESPONSE_LOGINMANY, &partial).unwrap_err();
    assert!(matches!(
        err,
        DispatchError::CharInfo(CharInfoError::PartialRecord {
            offset: 592,
            have: 100,
            expected: MAKE_CHAR_INFO_PAYLOAD_LEN
        })
    ));
    assert_eq!(state, before, "a refused body touches no state");
}

// ---------------------------------------------------------------------
// Opcode 11 — logout.
// ---------------------------------------------------------------------

#[test]
fn a_logout_removes_a_nearby_character() {
    let mut state = in_world_state();
    state
        .dispatch(RESPONSE_LOGINMANY, &pc_record(42, 12, 777, 11, 22, 3, 4))
        .unwrap();

    let outcome = state
        .dispatch(RESPONSE_LOGOUT, &42i32.to_le_bytes())
        .unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Removed {
            char_unique: 42,
            applied: true,
        }
    );
    assert!(state.nearby().get(&42).is_none());
}

#[test]
fn a_logout_naming_the_local_avatar_is_never_applied() {
    let mut state = in_world_state();
    let before = state.clone();
    let outcome = state
        .dispatch(RESPONSE_LOGOUT, &7i32.to_le_bytes())
        .unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Removed {
            char_unique: 7,
            applied: false,
        }
    );
    assert_eq!(
        state, before,
        "the legacy's quitid == 1 early return (Client-Login.cpp:402-405)"
    );
    assert_eq!(state.local_char().unwrap().life, 500);
}

#[test]
fn a_logout_naming_an_unknown_character_is_a_no_op() {
    let mut state = in_world_state();
    let before = state.clone();
    let outcome = state
        .dispatch(RESPONSE_LOGOUT, &999i32.to_le_bytes())
        .unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Removed {
            char_unique: 999,
            applied: false,
        }
    );
    assert_eq!(state, before, "IsValidID false (Client-Login.cpp:408-411)");
}

#[test]
fn a_logout_length_boundary_is_refused_exactly() {
    let mut state = in_world_state();
    let before = state.clone();

    let err = state
        .dispatch(RESPONSE_LOGOUT, &[0u8; LOGOUT_PAYLOAD_LEN - 1])
        .unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::Truncated {
                opcode: RESPONSE_LOGOUT,
                expected: LOGOUT_PAYLOAD_LEN,
                got: 3,
            }
        ),
        "{err:?}"
    );

    let err = state
        .dispatch(RESPONSE_LOGOUT, &[0u8; LOGOUT_PAYLOAD_LEN + 1])
        .unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::TrailingBytes {
                opcode: RESPONSE_LOGOUT,
                expected: LOGOUT_PAYLOAD_LEN,
                got: 5,
            }
        ),
        "{err:?}"
    );
    assert_eq!(state, before);
}

// ---------------------------------------------------------------------
// The router itself.
// ---------------------------------------------------------------------

#[test]
fn a_foreign_opcode_is_unhandled_not_an_error() {
    let mut state = in_world_state();
    let before = state.clone();
    let outcome = state.dispatch(999, &[]).unwrap();
    assert_eq!(outcome, DispatchOutcome::Unhandled { cmd: 999 });
    assert_eq!(state, before);
}

#[test]
fn every_parser_checks_its_opcode_before_any_length() {
    // An empty body under the wrong opcode must report the opcode, never a
    // length: the gate order is the world-entry convention.
    let empty: &[u8] = &[];
    assert!(matches!(
        parse_chat(RESPONSE_CHARUPDATE, empty).unwrap_err(),
        DispatchError::UnexpectedOpcode {
            expected: RESPONSE_CHAT,
            cmd: RESPONSE_CHARUPDATE,
        }
    ));
    assert!(matches!(
        parse_char_update(RESPONSE_PERSON_IP, empty).unwrap_err(),
        DispatchError::UnexpectedOpcode {
            expected: RESPONSE_CHARUPDATE,
            cmd: RESPONSE_PERSON_IP,
        }
    ));
    assert!(matches!(
        parse_person_ip(RESPONSE_LOGOUT, empty).unwrap_err(),
        DispatchError::UnexpectedOpcode {
            expected: RESPONSE_PERSON_IP,
            cmd: RESPONSE_LOGOUT,
        }
    ));
    assert!(matches!(
        parse_logout(RESPONSE_CHAT, empty).unwrap_err(),
        DispatchError::UnexpectedOpcode {
            expected: RESPONSE_LOGOUT,
            cmd: RESPONSE_CHAT,
        }
    ));
    assert!(matches!(
        parse_make_char_info_many(RESPONSE_LOGOUT, empty).unwrap_err(),
        CharInfoError::UnexpectedOpcode {
            expected: RESPONSE_LOGINMANY,
            cmd: RESPONSE_LOGOUT,
        }
    ));
}

// ---------------------------------------------------------------------
// Step 7 Phase 2 — opcode 241 order echo (WO §10 T8-T12).
// ---------------------------------------------------------------------

// T8 goldens — WO §8.3-H/I, frozen literals (F-07: hand-placed here, never
// derived from the parser). Frame bytes are composed with the shared
// plaintext `frame` builder (`game/test_support.rs`), which encodes the
// 5-byte header contract — neither the parser nor the builder is its own
// expectation.
#[test]
fn golden_h_move_and_i_sitdown_parse_from_the_frozen_frames() {
    // §7 file plan: the opcode lives in both module homes — one number,
    // pinned equal so the two can never drift.
    assert_eq!(
        RESPONSE_ORDER,
        crate::game::action::RESPONSE_ORDER,
        "§7 — dispatcher::RESPONSE_ORDER == action::RESPONSE_ORDER"
    );
    assert_eq!(
        RESPONSE_ORDER, 241,
        "MsgType.h:290 — GAMEMSG_RESPONSE_USERORDER (D1: opcode identity retained)"
    );

    // Golden H — Move, char 12345, x=100, y=200 (§8.3-H).
    let h_payload = [0x39, 0x30, 0x00, 0x00, 0x00, 0x64, 0x00, 0xC8, 0x00];
    assert_eq!(
        frame(RESPONSE_ORDER, &h_payload),
        [0x0E, 0x00, 0x00, 0xF1, 0x00, 0x39, 0x30, 0x00, 0x00, 0x00, 0x64, 0x00, 0xC8, 0x00,],
        "§8.3-H frame: usSize 14, ucChk 0, cmd 241 = 0x00F1"
    );
    let h = parse_response_order(RESPONSE_ORDER, &h_payload).expect("golden H parses");
    assert_eq!(
        h.char_unique, 12345,
        "§8.3-H char_unique 12345 = 0x00003039 LE (Q-4: 4 LE bytes)"
    );
    assert_eq!(
        h.order,
        Order::Move { x: 100, y: 200 },
        "§8.3-H kind 00, x = 0x0064 LE, y = 0x00C8 LE"
    );

    // Golden I — SitDown, char 12345 (§8.3-I).
    let i_payload = [0x39, 0x30, 0x00, 0x00, 0x02];
    assert_eq!(
        frame(RESPONSE_ORDER, &i_payload),
        [0x0A, 0x00, 0x00, 0xF1, 0x00, 0x39, 0x30, 0x00, 0x00, 0x02],
        "§8.3-I frame: usSize 10, cmd 241 = 0x00F1"
    );
    let i = parse_response_order(RESPONSE_ORDER, &i_payload).expect("golden I parses");
    assert_eq!(i.char_unique, 12345, "§8.3-I char_unique 12345");
    assert_eq!(
        i.order,
        Order::SitDown,
        "§8.3-I kind 02 — the tag is the whole variant payload (D3)"
    );

    // Both dispatch as reports (D8): parse, resolve, report — nothing else.
    // 12345 is absent from this state, so both resolve Unmatched.
    let mut state = in_world_state();
    assert_eq!(
        state.dispatch(RESPONSE_ORDER, &h_payload).unwrap(),
        DispatchOutcome::Ordered {
            char_unique: 12345,
            target: ApplyTarget::Unmatched,
            order: Order::Move { x: 100, y: 200 },
        },
        "golden H dispatched"
    );
    assert_eq!(
        state.dispatch(RESPONSE_ORDER, &i_payload).unwrap(),
        DispatchOutcome::Ordered {
            char_unique: 12345,
            target: ApplyTarget::Unmatched,
            order: Order::SitDown,
        },
        "golden I dispatched"
    );
}

// The task descriptor's Attack-echo case (char 1001, target 12345) is NOT
// golden I — frozen §8.3-I is SitDown (§15: editing a golden requires a
// WO revision) — so it is asserted against the §8.2 layout instead:
// `char_unique u32 | kind 1 | target_char u32`, hand-built byte by byte.
#[test]
fn an_attack_echo_parses_from_the_section_8_2_layout() {
    let payload = [0xE9, 0x03, 0x00, 0x00, 0x01, 0x39, 0x30, 0x00, 0x00];
    let parsed = parse_response_order(RESPONSE_ORDER, &payload).expect("attack echo parses");
    assert_eq!(
        parsed.char_unique, 1001,
        "§8.2 char_unique u32 — 1001 = 0x03E9 LE"
    );
    assert_eq!(
        parsed.order,
        Order::Attack { target_char: 12345 },
        "§8.2 kind 1 + target_char u32 — 12345 = 0x00003039 LE"
    );

    let mut state = in_world_state();
    assert_eq!(
        state.dispatch(RESPONSE_ORDER, &payload).unwrap(),
        DispatchOutcome::Ordered {
            char_unique: 1001,
            target: ApplyTarget::Unmatched,
            order: Order::Attack { target_char: 12345 },
        },
        "the echo reports; 1001 is unknown to this state (D8 report-only)"
    );
}

// T8 — the two-stage gate's length refusals, by name (D8, §8.3 refusal
// fixtures): stage 1 guards the 5-byte prefix, stage 2 the kind's exact
// length, and the opcode gate still precedes both.
#[test]
fn the_two_stage_length_gates_refuse_by_name() {
    // Stage 1: 4 bytes cannot hold char_unique + kind.
    let err = parse_response_order(RESPONSE_ORDER, &[0x39, 0x30, 0x00, 0x00]).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::Truncated {
                opcode: RESPONSE_ORDER,
                expected: 5,
                got: 4,
            }
        ),
        "expected Truncated {{ expected: 5, got: 4 }}, got {err:?}"
    );

    // Stage 2 short: Move needs exactly 9.
    let mut move8 = [0u8; 8];
    move8[..4].copy_from_slice(&12345_i32.to_le_bytes());
    move8[4] = 0; // kind Move
    let err = parse_response_order(RESPONSE_ORDER, &move8).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::Truncated {
                opcode: RESPONSE_ORDER,
                expected: 9,
                got: 8,
            }
        ),
        "expected Truncated {{ expected: 9, got: 8 }}, got {err:?}"
    );

    // Stage 2 long: Move needs exactly 9.
    let mut move10 = [0u8; 10];
    move10[..4].copy_from_slice(&12345_i32.to_le_bytes());
    move10[4] = 0;
    let err = parse_response_order(RESPONSE_ORDER, &move10).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::TrailingBytes {
                opcode: RESPONSE_ORDER,
                expected: 9,
                got: 10,
            }
        ),
        "expected TrailingBytes {{ expected: 9, got: 10 }}, got {err:?}"
    );

    // Stage 2 long: SitDown needs exactly 5 — a 6th byte is refused too.
    let mut sit6 = [0u8; 6];
    sit6[..4].copy_from_slice(&12345_i32.to_le_bytes());
    sit6[4] = 2;
    let err = parse_response_order(RESPONSE_ORDER, &sit6).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::TrailingBytes {
                opcode: RESPONSE_ORDER,
                expected: 5,
                got: 6,
            }
        ),
        "expected TrailingBytes {{ expected: 5, got: 6 }}, got {err:?}"
    );

    // The opcode gate still precedes every length gate (the file's
    // convention, `every_parser_checks_its_opcode_before_any_length`).
    let err = parse_response_order(RESPONSE_CHAT, &[]).unwrap_err();
    assert!(
        matches!(
            err,
            DispatchError::UnexpectedOpcode {
                expected: RESPONSE_ORDER,
                cmd: RESPONSE_CHAT,
            }
        ),
        "expected UnexpectedOpcode {{ expected: 241, cmd: 118 }}, got {err:?}"
    );
}

// T9 — an unknown kind refuses by name BEFORE any length pass (D3/D8): at
// both lengths a known kind would gate, the kind is what gets reported.
#[test]
fn an_unknown_order_kind_refuses_before_any_length_pass() {
    // 5 bytes: stage 1 passes; a length-first gate would say Truncated{9}.
    let short = [0x01, 0x00, 0x00, 0x00, 200];
    let err = parse_response_order(RESPONSE_ORDER, &short).unwrap_err();
    assert!(
        matches!(err, DispatchError::UnknownOrderKind { kind: 200 }),
        "expected UnknownOrderKind {{ kind: 200 }}, got {err:?}"
    );

    // 10 bytes: stage 2 for a known kind would say TrailingBytes{9}; the
    // reserved kind still wins — no length pass has run yet.
    let long = [0x01, 0x00, 0x00, 0x00, 200, 0, 0, 0, 0, 0];
    let err = parse_response_order(RESPONSE_ORDER, &long).unwrap_err();
    assert!(
        matches!(err, DispatchError::UnknownOrderKind { kind: 200 }),
        "expected UnknownOrderKind {{ kind: 200 }}, got {err:?}"
    );

    // The dispatch arm surfaces the same refusal and touches nothing.
    let mut state = in_world_state();
    let before = state.clone();
    let err = state.dispatch(RESPONSE_ORDER, &short).unwrap_err();
    assert!(
        matches!(err, DispatchError::UnknownOrderKind { kind: 200 }),
        "expected UnknownOrderKind {{ kind: 200 }} through dispatch, got {err:?}"
    );
    assert_eq!(state, before, "a refused echo leaves the state identical");
}

// T10 — the target resolution triple, reported read-only
// (`Client-SystemNPC.cpp:546-553`): self unique -> Local, table id ->
// Nearby, unknown -> Unmatched — never an error (the 200/215 convention).
#[test]
fn an_order_echo_resolves_the_target_triple() {
    let mut state = in_world_state(); // local avatar = 7
    state
        .dispatch(RESPONSE_LOGINMANY, &pc_record(42, 12, 777, 11, 22, 3, 4))
        .unwrap(); // the nearby table gains 42

    // char_unique LE + kind + the variant's tail (§8.2), by hand.
    let echo = |char_unique: i32, kind: u8, tail: &[u8]| {
        let mut body = char_unique.to_le_bytes().to_vec();
        body.push(kind);
        body.extend_from_slice(tail);
        body
    };

    let outcome = state.dispatch(RESPONSE_ORDER, &echo(7, 2, &[])).unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Ordered {
            char_unique: 7,
            target: ApplyTarget::Local,
            order: Order::SitDown,
        },
        "the local unique resolves Local"
    );

    let outcome = state.dispatch(RESPONSE_ORDER, &echo(42, 2, &[])).unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Ordered {
            char_unique: 42,
            target: ApplyTarget::Nearby,
            order: Order::SitDown,
        },
        "a table id resolves Nearby"
    );

    let outcome = state.dispatch(RESPONSE_ORDER, &echo(9999, 2, &[])).unwrap();
    assert_eq!(
        outcome,
        DispatchOutcome::Ordered {
            char_unique: 9999,
            target: ApplyTarget::Unmatched,
            order: Order::SitDown,
        },
        "an unknown id resolves Unmatched — reported, never an error"
    );
}

// T11 — report-only: the whole DispatcherState (local avatar, LocalDelta,
// WorldChar table) is bit-identical before and after every kind of echo,
// and a Move echo naming the local avatar does not move it — position
// authority is opcode 200 alone (D8, WO §3.2).
#[test]
fn an_order_echo_never_writes_state() {
    let mut state = in_world_state();
    state
        .dispatch(RESPONSE_LOGINMANY, &pc_record(42, 12, 777, 11, 22, 3, 4))
        .unwrap(); // a non-empty table to protect
    let before = state.clone();

    // Golden H's Move naming an absent character (12345)…
    let absent_move = [0x39, 0x30, 0x00, 0x00, 0x00, 0x64, 0x00, 0xC8, 0x00];
    // …a Move naming the LOCAL avatar (it would move the avatar if 241
    // wrote)…
    let mut local_move = [0u8; 9];
    local_move[..4].copy_from_slice(&7_i32.to_le_bytes());
    local_move[4] = 0;
    local_move[5..].copy_from_slice(&[0x64, 0x00, 0xC8, 0x00]);
    // …and a SitDown naming the nearby entry (42).
    let mut nearby_sit = [0u8; 5];
    nearby_sit[..4].copy_from_slice(&42_i32.to_le_bytes());
    nearby_sit[4] = 2;

    for payload in [&absent_move[..], &local_move[..], &nearby_sit[..]] {
        let outcome = state.dispatch(RESPONSE_ORDER, payload).unwrap();
        assert!(
            matches!(outcome, DispatchOutcome::Ordered { .. }),
            "each echo reports, got {outcome:?}"
        );
    }

    assert_eq!(
        state, before,
        "T11 — the whole DispatcherState is bit-identical: no WorldChar, \
         no LocalDelta, no local-avatar write"
    );
    let local = state.local_char().unwrap();
    assert_eq!(
        (local.x, local.y),
        (10, 20),
        "the Move echo did not move the avatar — position authority stays \
         opcode 200 (WO §3.2, T11)"
    );
}
