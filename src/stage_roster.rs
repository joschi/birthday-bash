#[cfg(test)]
mod tests;

use rusqlite::{Connection, Transaction, params};

const CAPACITY: u8 = 10;

pub(super) fn compact_and_find_next_position(tx: &Transaction<'_>) -> rusqlite::Result<Option<u8>> {
    let count = compact_positions(tx)?;
    Ok((count < CAPACITY).then_some(count))
}

pub(super) fn compact_positions(tx: &Transaction<'_>) -> rusqlite::Result<u8> {
    let positions = tx
        .prepare("SELECT slot FROM characters WHERE slot IS NOT NULL ORDER BY slot")?
        .query_map([], |row| row.get::<_, u8>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (index, &old) in (0u8..).zip(&positions) {
        if index != old {
            tx.execute(
                "UPDATE characters SET slot = ?1 WHERE slot = ?2",
                params![index, old],
            )?;
        }
    }
    Ok(positions.len() as u8)
}

#[derive(Debug)]
pub(super) enum Error {
    CharacterMissing,
    StageChanged,
    StageFull,
    Database(rusqlite::Error),
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        match error {
            rusqlite::Error::QueryReturnedNoRows => Self::CharacterMissing,
            error => Self::Database(error),
        }
    }
}

#[derive(Debug)]
pub(super) enum BringResult {
    BroughtOnStage,
    AlreadyOnStage,
}

pub(super) fn position(conn: &Connection, id: &str) -> rusqlite::Result<Option<u8>> {
    conn.query_row("SELECT slot FROM characters WHERE id = ?1", [id], |row| {
        row.get(0)
    })
}

pub(super) fn bring_on_stage(
    tx: &Transaction<'_>,
    id: &str,
    replace_id: Option<&str>,
) -> Result<BringResult, Error> {
    if position(tx, id)?.is_some() {
        if let Some(replace_id) = replace_id
            && position(tx, replace_id)?.is_some()
        {
            return Err(Error::StageChanged);
        }
        return Ok(BringResult::AlreadyOnStage);
    }

    let target = if let Some(replace_id) = replace_id {
        let target = position(tx, replace_id)?.ok_or(Error::StageChanged)?;
        set_position(tx, replace_id, None)?;
        target
    } else {
        compact_and_find_next_position(tx)?.ok_or(Error::StageFull)?
    };
    set_position(tx, id, Some(target))?;
    Ok(BringResult::BroughtOnStage)
}

fn set_position(tx: &Transaction<'_>, id: &str, position: Option<u8>) -> Result<(), Error> {
    let affected = tx.execute(
        "UPDATE characters SET slot = ?2 WHERE id = ?1",
        params![id, position],
    )?;
    if affected == 0 {
        return Err(Error::CharacterMissing);
    }
    Ok(())
}

pub(super) fn send_backstage(tx: &Transaction<'_>, id: &str) -> Result<(), Error> {
    set_position(tx, id, None)?;
    compact_positions(tx)?;
    Ok(())
}

pub(super) fn set_spotlight(tx: &Transaction<'_>, id: Option<&str>) -> Result<(), Error> {
    if let Some(id) = id
        && position(tx, id)?.is_none()
    {
        return Err(Error::StageChanged);
    }
    tx.execute(
        "UPDATE room_state SET spotlight_character_id = ?1 WHERE id = 1",
        [id],
    )?;
    Ok(())
}

pub(super) fn clear_stage(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE characters SET slot = NULL WHERE slot IS NOT NULL",
        [],
    )?;
    Ok(())
}

/// Clear an invalid spotlight before the Host transaction commits.
pub(super) fn clear_invalid_spotlight(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE room_state SET spotlight_character_id = NULL
         WHERE spotlight_character_id IS NOT NULL AND NOT EXISTS (
             SELECT 1 FROM characters WHERE id = spotlight_character_id AND slot IS NOT NULL
         )",
        [],
    )?;
    Ok(())
}
