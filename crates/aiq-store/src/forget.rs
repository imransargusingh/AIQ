//! Forget one prompt's text everywhere AIQ keeps it (DC-130, review finding D).
//!
//! A prompt's words can sit in four places: its `content` row, the imported copy of the same session
//! (`import_event.text`, the usual case: 51 of 67 live prompts had one, aiq-home `twins.rs`), the sentences an
//! analysis wrote about its task (`judgment.evidence`, `gap`, `blockers`), and the change files sync keeps on disk.
//! "Delete this prompt" here and the same delete arriving from another computer run the one function below, so both
//! clear the same places.
//!
//! The delete then stays as a standing fact (`sync_delete`, what = `content`): a copy that arrives later, from a
//! computer that had not heard of the delete, from a re-import, or from a change file still on disk, is cleared
//! before it is stored. Nothing here needs a new store format.
use super::{Result, err};
use aiq_contracts::codes;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

/// An imported prompt this close in time to a forgotten prompt of the same session is its copy and loses its text
/// too. Equal to aiq-home `twins::TWIN_MS` (a test there holds them equal). Applied by time alone, because the
/// forgotten words are gone and cannot be compared: a different prompt typed within 30 s of the deleted one in the
/// same session loses its imported text as well. That errs toward forgetting, never toward keeping.
pub const TWIN_MS: i64 = 30_000;

/// What a cleared analysis says in place of the model's own sentences, after AIQ's notes on how it placed the task.
pub const REMOVED: &str = "You deleted a prompt in this task, so AIQ removed what the analysis wrote about it.";

/// The tool whose session file holds a live surface's prompts: VS Code agent mode writes Copilot's (twins.rs).
fn family(surface: &str) -> &str {
    match surface {
        "vscode" => "copilot-cli",
        s => s,
    }
}

fn import_key(tool: &str, sid: &str, seq: i64) -> String {
    format!("import:{tool}:{sid}:{seq}")
}

fn has_deletes(conn: &Connection) -> Result<bool> {
    conn.query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'sync_delete')", [], |r| r.get(0))
        .map_err(err(codes::STORE_OPEN))
}

/// One synced row's columns by name (blobs as hex, as a change file carries them).
fn row_map(conn: &Connection, table: &str, rowid: i64) -> Result<Map<String, Value>> {
    let mut st =
        conn.prepare_cached(&format!("SELECT * FROM {table} WHERE rowid = ?1")).map_err(err(codes::STORE_WRITE))?;
    let names: Vec<String> = st.column_names().map(str::to_owned).collect();
    st.query_row([rowid], |r| super::sync::row_json(r, &names)).map_err(err(codes::STORE_WRITE))
}

/// Replace one row of an append-only table with a copy that differs only in `changes`: the person's delete is the
/// one thing allowed to change a stored fact. Delete then insert, as the tables refuse an update. The copy keeps
/// every column, `computer` included, so a row from another computer stays theirs and is never sent on.
fn rewrite(conn: &Connection, table: &str, rowid: i64, changes: &[(&str, Value)]) -> Result<()> {
    let mut obj = row_map(conn, table, rowid)?;
    for (k, v) in changes {
        obj.insert((*k).to_owned(), v.clone());
    }
    conn.execute(&format!("DELETE FROM {table} WHERE rowid = ?1"), [rowid]).map_err(err(codes::STORE_WRITE))?;
    let cols: Vec<&String> = obj.keys().collect();
    let marks = vec!["?"; cols.len()].join(", ");
    let sql = format!(
        "INSERT INTO {table} ({}) VALUES ({marks})",
        cols.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", ")
    );
    conn.execute(&sql, rusqlite::params_from_iter(obj.values().map(super::sync::sql_value)))
        .map_err(err(codes::STORE_WRITE))?;
    Ok(())
}

/// The analysis's prompt keys (`read.keys`): live event ids and `import:<tool>:<session>:<seq>`.
fn judgment_keys(read: &str) -> Vec<String> {
    serde_json::from_str::<Value>(read)
        .ok()
        .and_then(|v| v.get("keys").and_then(Value::as_array).cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|k| k.as_str().map(str::to_owned))
        .collect()
}

fn str_field<'a>(obj: &'a Map<String, Value>, k: &str) -> &'a str {
    obj.get(k).and_then(Value::as_str).unwrap_or_default()
}

/// The cleared analysis: AIQ's own placement notes (never the prompt's words), then [`REMOVED`]; no gap, no
/// blockers. Rung, state and facts stay, so counts and coaching do not move.
fn cleared_judgment(obj: &Map<String, Value>) -> Vec<(&'static str, Value)> {
    let mut evidence: Vec<String> = serde_json::from_str(str_field(obj, "placement")).unwrap_or_default();
    evidence.push(REMOVED.to_owned());
    vec![
        ("evidence", Value::String(serde_json::to_string(&evidence).unwrap_or_default())),
        ("gap", Value::String(String::new())),
        ("blockers", Value::String("[]".into())),
    ]
}

/// Already cleared: by this module (ends with [`REMOVED`]) or in a change file on disk (only `*`), with no gap and
/// no blockers left.
fn judgment_cleared(obj: &Map<String, Value>) -> bool {
    let ev: Vec<String> = serde_json::from_str(str_field(obj, "evidence")).unwrap_or_default();
    let ev_done =
        ev.last().is_some_and(|l| l == REMOVED) || (!ev.is_empty() && ev.iter().all(|e| e.chars().all(|c| c == '*')));
    let blockers: Vec<Value> = serde_json::from_str(str_field(obj, "blockers")).unwrap_or_default();
    ev_done && str_field(obj, "gap").trim().is_empty() && blockers.is_empty()
}

/// The one forget path (DC-130), inside the caller's transaction: the prompt's `content` row, the text of its
/// imported copies, and the model's sentences in every analysis that read either. Returns true when the prompt still
/// had its text here. Safe to run again: what is already cleared is left as it is.
pub(crate) fn forget_text_in(conn: &Connection, event_id: &str) -> Result<bool> {
    conn.execute_batch("PRAGMA secure_delete = ON;").map_err(err(codes::STORE_WRITE))?;
    let had = conn.execute("DELETE FROM content WHERE event_id = ?1", [event_id]).map_err(err(codes::STORE_WRITE))? > 0;
    let mut keys = vec![event_id.to_owned()];
    let ev: Option<(String, String, i64)> = conn
        .query_row("SELECT surface, surface_session_id, ts_utc_ms FROM event WHERE event_id = ?1", [event_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()
        .map_err(err(codes::STORE_WRITE))?;
    if let Some((surface, sid, ts)) = ev {
        let tool = family(&surface).to_owned();
        let copies: Vec<(i64, i64, bool)> = {
            let mut st = conn
                .prepare_cached(
                    "SELECT rowid, seq, text IS NOT NULL FROM import_event
                     WHERE tool = ?1 AND source_session_id = ?2 AND kind = 'prompt'
                       AND ts_utc_ms BETWEEN ?3 AND ?4",
                )
                .map_err(err(codes::STORE_WRITE))?;
            st.query_map(params![tool, sid, ts - TWIN_MS, ts + TWIN_MS], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .and_then(|r| r.collect())
                .map_err(err(codes::STORE_WRITE))?
        };
        for (rowid, seq, has_text) in copies {
            keys.push(import_key(&tool, &sid, seq));
            if has_text {
                rewrite(conn, "import_event", rowid, &[("text", Value::Null)])?;
            }
        }
    }
    clear_judgments(conn, &keys)?;
    Ok(had)
}

/// Clear the model's sentences in every analysis that read one of `keys`.
fn clear_judgments(conn: &Connection, keys: &[String]) -> Result<()> {
    let wanted: HashSet<&str> = keys.iter().map(String::as_str).collect();
    let mut found: Vec<i64> = Vec::new();
    {
        let mut st = conn
            .prepare_cached("SELECT rowid, read FROM judgment WHERE read LIKE '%' || ?1 || '%'")
            .map_err(err(codes::STORE_WRITE))?;
        for k in keys {
            let rows: Vec<(i64, String)> = st
                .query_map([k], |r| Ok((r.get(0)?, r.get(1)?)))
                .and_then(|r| r.collect())
                .map_err(err(codes::STORE_WRITE))?;
            for (rowid, read) in rows {
                if !found.contains(&rowid) && judgment_keys(&read).iter().any(|x| wanted.contains(x.as_str())) {
                    found.push(rowid);
                }
            }
        }
    }
    for rowid in found {
        let obj = row_map(conn, "judgment", rowid)?;
        if !judgment_cleared(&obj) {
            rewrite(conn, "judgment", rowid, &cleared_judgment(&obj))?;
        }
    }
    Ok(())
}

/// What to do with one synced row before it is stored, or kept in a change file on disk.
#[derive(Debug, Clone, PartialEq)]
pub enum Redact {
    /// Nothing forgotten in it.
    Keep,
    /// A forgotten prompt's `content` row: not stored at all.
    Drop,
    /// Store it with these columns changed (the text of an imported copy, an analysis's sentences).
    Change(Vec<(&'static str, Value)>),
}

/// The standing forget facts, read once per apply or file sweep: which prompts the person deleted, and the session
/// times their imported copies fall near.
#[derive(Debug, Default, Clone)]
pub struct Forgotten {
    events: HashSet<String>,
    /// (tool, session) -> the forgotten prompts' times.
    near: HashMap<(String, String), Vec<i64>>,
    /// Imported copies of forgotten prompts (keys as analyses name them).
    import_keys: HashSet<String>,
}

impl Forgotten {
    /// Read every delete the person made, here or on another computer.
    pub fn load(conn: &Connection) -> Result<Self> {
        let mut f = Self::default();
        if !has_deletes(conn)? {
            return Ok(f);
        }
        let ids: Vec<String> = {
            let mut st = conn
                .prepare_cached("SELECT DISTINCT key FROM sync_delete WHERE what = 'content'")
                .map_err(err(codes::STORE_OPEN))?;
            st.query_map([], |r| r.get(0)).and_then(|r| r.collect()).map_err(err(codes::STORE_OPEN))?
        };
        for id in ids {
            f.note(conn, &id)?;
        }
        Ok(f)
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// How much is known: a sweep of the files on disk runs again in full when this changes (a new delete, or the
    /// prompt row of an earlier one arriving, which tells where its imported copies are).
    pub fn generation(&self) -> String {
        format!("{}:{}:{}", self.events.len(), self.near.values().map(Vec::len).sum::<usize>(), self.import_keys.len())
    }

    /// Add one forgotten prompt (its row may not be here yet: then only its own text is known to be forgotten).
    pub(crate) fn note(&mut self, conn: &Connection, event_id: &str) -> Result<()> {
        self.events.insert(event_id.to_owned());
        let ev: Option<(String, String, i64)> = conn
            .query_row(
                "SELECT surface, surface_session_id, ts_utc_ms FROM event WHERE event_id = ?1",
                [event_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(err(codes::STORE_OPEN))?;
        let Some((surface, sid, ts)) = ev else { return Ok(()) };
        let tool = family(&surface).to_owned();
        let times = self.near.entry((tool.clone(), sid.clone())).or_default();
        if !times.contains(&ts) {
            times.push(ts);
        }
        let mut st = conn
            .prepare_cached(
                "SELECT seq FROM import_event WHERE tool = ?1 AND source_session_id = ?2 AND kind = 'prompt'
                   AND ts_utc_ms BETWEEN ?3 AND ?4",
            )
            .map_err(err(codes::STORE_OPEN))?;
        let seqs: Vec<i64> = st
            .query_map(params![tool, sid, ts - TWIN_MS, ts + TWIN_MS], |r| r.get(0))
            .and_then(|r| r.collect())
            .map_err(err(codes::STORE_OPEN))?;
        self.import_keys.extend(seqs.into_iter().map(|s| import_key(&tool, &sid, s)));
        Ok(())
    }

    pub fn is_forgotten(&self, event_id: &str) -> bool {
        self.events.contains(event_id)
    }

    fn near_forgotten(&self, tool: &str, sid: &str, ts: Option<i64>) -> bool {
        let Some(ts) = ts else { return false };
        self.near.get(&(tool.to_owned(), sid.to_owned())).is_some_and(|v| v.iter().any(|t| (t - ts).abs() <= TWIN_MS))
    }

    /// What a standing delete changes in one row of `table` (as a change file carries it). An imported copy it
    /// clears is remembered, so an analysis of it later in the same file is cleared too.
    pub fn redact(&mut self, table: &str, obj: &Map<String, Value>) -> Redact {
        match table {
            "content" if self.events.contains(str_field(obj, "event_id")) => Redact::Drop,
            "import_event" if str_field(obj, "kind") == "prompt" => {
                let (tool, sid) = (str_field(obj, "tool"), str_field(obj, "source_session_id"));
                if !self.near_forgotten(tool, sid, obj.get("ts_utc_ms").and_then(Value::as_i64)) {
                    return Redact::Keep;
                }
                if let Some(seq) = obj.get("seq").and_then(Value::as_i64) {
                    self.import_keys.insert(import_key(tool, sid, seq));
                }
                if obj.get("text").is_none_or(Value::is_null) {
                    Redact::Keep
                } else {
                    Redact::Change(vec![("text", Value::Null)])
                }
            }
            "judgment" => {
                let read = judgment_keys(str_field(obj, "read"));
                if read.iter().any(|k| self.events.contains(k) || self.import_keys.contains(k))
                    && !judgment_cleared(obj)
                {
                    Redact::Change(cleared_judgment(obj))
                } else {
                    Redact::Keep
                }
            }
            _ => Redact::Keep,
        }
    }

    /// One line of a change file with what the standing deletes clear blanked out, at exactly the same length in
    /// bytes; None when the line keeps everything. Same length, because sync copies a change file again only when
    /// its size differs: a cleared copy is then never overwritten by an uncleared one, and clearing a file does not
    /// send it anywhere. A blanked text is `*` (a `content` row's text cannot be empty); a blanked field that may be
    /// empty or null is padded with spaces after its value, which JSON allows. The line still parses and applies.
    pub fn redact_line(&mut self, line: &str) -> Option<String> {
        let v: Value = serde_json::from_str(line).ok()?;
        let table = v.get("t")?.as_str()?;
        let obj = v.get("r")?.as_object()?;
        let changes: Vec<(&str, Value)> = match self.redact(table, obj) {
            Redact::Keep => return None,
            Redact::Drop => vec![("text", Value::Null)],
            Redact::Change(c) => c,
        };
        let mut out = line.to_owned();
        let mut changed = false;
        for (field, want) in changes {
            let Some(old) = obj.get(field) else { continue };
            let old_lit = serde_json::to_string(old).ok()?;
            let pat = format!("\"{field}\":{old_lit}");
            let at = out.find(&pat)? + field.len() + 3;
            let len = old_lit.len();
            let stars = |inner: usize| format!("\"{}\"", "*".repeat(inner));
            let new_lit = match (field, &want) {
                // content.text cannot be null or empty: stars.
                ("text", Value::Null) if table == "content" => stars(len.checked_sub(2)?),
                ("text", Value::Null) if len >= 4 => format!("{:<len$}", "null"),
                ("text", Value::Null) => stars(len.checked_sub(2)?),
                ("evidence", Value::String(s)) => {
                    let lit = serde_json::to_string(s).ok()?;
                    if lit.len() <= len {
                        format!("{lit:<len$}")
                    } else {
                        // `["***"]` as a JSON string: 8 bytes around the stars.
                        let inner = len.checked_sub(8).filter(|n| *n > 0)?;
                        serde_json::to_string(&format!("[\"{}\"]", "*".repeat(inner))).ok()?
                    }
                }
                (_, w) => {
                    let lit = serde_json::to_string(w).ok()?;
                    if lit.len() > len {
                        return None;
                    }
                    format!("{lit:<len$}")
                }
            };
            if new_lit.len() != len {
                return None;
            }
            if out[at..at + len] != new_lit {
                out.replace_range(at..at + len, &new_lit);
                changed = true;
            }
        }
        (changed && out.len() == line.len()).then_some(out)
    }
}

/// Apply the standing deletes to everything stored here (a delete made before this fix left imported copies and
/// analyses as they were; a prompt row that arrived after its delete leaves its copies to clear). Safe to run at
/// every start: what is already cleared is not touched.
pub(crate) fn sweep_in(conn: &Connection) -> Result<u64> {
    if !has_deletes(conn)? {
        return Ok(0);
    }
    let ids: Vec<String> = {
        let mut st = conn
            .prepare_cached("SELECT DISTINCT key FROM sync_delete WHERE what = 'content'")
            .map_err(err(codes::STORE_OPEN))?;
        st.query_map([], |r| r.get(0)).and_then(|r| r.collect()).map_err(err(codes::STORE_OPEN))?
    };
    for id in &ids {
        forget_text_in(conn, id)?;
    }
    Ok(ids.len() as u64)
}
