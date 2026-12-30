use std::path::Path;

use rusqlite::{Connection, params};

use super::{
    BringResult, Error, bring_on_stage, clear_invalid_spotlight, clear_stage,
    compact_and_find_next_position, position, send_backstage, set_spotlight,
};
use crate::init_db;

fn roster() -> Connection {
    init_db(Path::new(":memory:")).unwrap()
}

fn add_character(conn: &Connection, id: &str, position: Option<u8>) {
    conn.execute(
        "INSERT INTO characters (id, name, rig_type, drawing_file, slot)
         VALUES (?1, ?1, 'wobble', 'drawing.png', ?2)",
        params![id, position],
    )
    .unwrap();
}

#[test]
fn publication_uses_the_next_position_until_stage_is_full() {
    let mut conn = roster();
    let tx = conn.transaction().unwrap();
    add_character(&tx, "first", Some(0));
    add_character(&tx, "second", Some(2));

    for position in 2u8..10 {
        assert_eq!(compact_and_find_next_position(&tx).unwrap(), Some(position));
        add_character(&tx, &format!("character-{position}"), Some(position));
    }
    assert_eq!(compact_and_find_next_position(&tx).unwrap(), None);
    add_character(&tx, "backstage", None);
    assert!(matches!(
        bring_on_stage(&tx, "backstage", None),
        Err(Error::StageFull)
    ));
    assert_eq!(position(&tx, "backstage").unwrap(), None);

    send_backstage(&tx, "first").unwrap();
    let result = bring_on_stage(&tx, "backstage", None).unwrap();
    assert!(matches!(result, BringResult::BroughtOnStage));
    assert_eq!(position(&tx, "second").unwrap(), Some(0));
    assert_eq!(position(&tx, "backstage").unwrap(), Some(9));
}

#[test]
fn a_replacement_keeps_its_position_and_has_a_safe_retry() {
    let mut conn = roster();
    let tx = conn.transaction().unwrap();
    add_character(&tx, "first", Some(0));
    add_character(&tx, "outgoing", Some(1));
    add_character(&tx, "last", Some(2));
    add_character(&tx, "incoming", None);
    set_spotlight(&tx, Some("outgoing")).unwrap();

    let result = bring_on_stage(&tx, "incoming", Some("outgoing")).unwrap();
    assert!(matches!(result, BringResult::BroughtOnStage));
    assert_eq!(position(&tx, "incoming").unwrap(), Some(1));
    assert_eq!(position(&tx, "outgoing").unwrap(), None);
    clear_invalid_spotlight(&tx).unwrap();
    assert_eq!(spotlight(&tx), None);

    let retry = bring_on_stage(&tx, "incoming", Some("outgoing")).unwrap();
    assert!(matches!(retry, BringResult::AlreadyOnStage));

    let conflict = bring_on_stage(&tx, "incoming", Some("last"));
    assert!(matches!(conflict, Err(Error::StageChanged)));
    assert_eq!(position(&tx, "last").unwrap(), Some(2));
}

fn spotlight(conn: &Connection) -> Option<String> {
    crate::read_room_state(
        conn,
        &crate::AppConfig {
            data_dir: Default::default(),
            join_url: "http://127.0.0.1:8080/join".into(),
            host_pin: None,
        },
    )
    .unwrap()
    .spotlight_character_id
}

#[test]
fn the_spotlight_clears_only_when_its_character_leaves() {
    let mut conn = roster();
    let tx = conn.transaction().unwrap();
    add_character(&tx, "first", Some(0));
    add_character(&tx, "spotlighted", Some(1));
    add_character(&tx, "last", Some(2));
    set_spotlight(&tx, Some("spotlighted")).unwrap();

    send_backstage(&tx, "first").unwrap();
    clear_invalid_spotlight(&tx).unwrap();
    assert_eq!(spotlight(&tx).as_deref(), Some("spotlighted"));
    assert_eq!(position(&tx, "spotlighted").unwrap(), Some(0));

    send_backstage(&tx, "spotlighted").unwrap();
    clear_invalid_spotlight(&tx).unwrap();
    assert_eq!(spotlight(&tx), None);
    assert_eq!(position(&tx, "last").unwrap(), Some(0));
}

#[test]
fn a_failed_replacement_rolls_back_the_outgoing_characters_position() {
    let mut conn = roster();
    add_character(&conn, "outgoing", Some(0));
    add_character(&conn, "incoming", None);
    conn.execute_batch(
        "CREATE TRIGGER fail_incoming_position BEFORE UPDATE OF slot ON characters
         WHEN NEW.id = 'incoming' AND NEW.slot IS NOT NULL
         BEGIN
             SELECT RAISE(ABORT, 'Could not set the Stage position');
         END;",
    )
    .unwrap();

    let tx = conn.transaction().unwrap();
    assert!(matches!(
        bring_on_stage(&tx, "incoming", Some("outgoing")),
        Err(Error::Database(_))
    ));
    drop(tx);

    assert_eq!(position(&conn, "outgoing").unwrap(), Some(0));
    assert_eq!(position(&conn, "incoming").unwrap(), None);
}

#[test]
fn clearing_the_stage_clears_the_spotlight() {
    let mut conn = roster();
    let tx = conn.transaction().unwrap();
    add_character(&tx, "first", Some(0));
    set_spotlight(&tx, Some("first")).unwrap();

    clear_stage(&tx).unwrap();
    clear_invalid_spotlight(&tx).unwrap();

    assert_eq!(position(&tx, "first").unwrap(), None);
    assert_eq!(spotlight(&tx), None);
    assert!(matches!(
        set_spotlight(&tx, Some("first")),
        Err(Error::StageChanged)
    ));
}
