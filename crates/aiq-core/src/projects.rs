//! Sessions driven through claude.ai Projects / Remote Control (import spec US-12, rule RC).
//!
//! The Claude desktop app runs Claude Code for a claude.ai Project thread (a Remote Control session) with
//! `CLAUDE_CODE_ENTRYPOINT=claude-desktop`, the same value as a session typed in the app, so the entrypoint
//! cannot tell them apart. The transcript can: every user record Claude Code writes for such a session
//! carries one of the markers below. Laptop measurement 2026-11-02 (Claude Code 2.1.299–2.1.316, 675
//! transcripts): 72 of 72 `turnOrigin=human` desktop records carried `projectsUserTurn: true`; relayed
//! briefs carry `origin.subkind = "projects-relay"`; other Claude sessions' messages carry
//! `turnOrigin = "peer"`; and the session's first record, written before the first prompt's hook fires
//! (64 ms–3.7 s earlier, within the first 4 KB, 11 of 11 live sessions), is a desktop `turnOrigin = "system"`
//! turn (14 of 14 Projects sessions; 0 in 9 terminal and 639 headless transcripts). These are Claude's own sessions working for the person, not the person's
//! hand-typed work, so AIQ sets them aside like other automated sessions; `aiq include <folder>` undoes it.
//! Live, the rule decides per turn (DC-043, 2026-11-08): every desktop session carries the head marker, so a turn the
//! person typed in such a session (on the computer or the phone) still counts; see `turn_at`.
//! assume: Claude Code keeps these field names. Confirm: a Remote Control session after an update shows up
//! as set aside in `aiq status`. If false: those sessions are recorded as tasks again (no data lost).
use serde_json::Value;
use std::io::Read;
use std::path::Path;

/// Bytes of a transcript the core reads once per live Claude Code session (it used to be the hook, but on
/// Imran's laptop just opening the transcript cost ~0.4 s of every prompt, measured 2026-11-02): the marker the hook relies on is the session's first record, measured
/// within the first 4 KB (11 of 11 live sessions); 32 KB leaves room for a long first prompt. Import keeps
/// reading whole transcripts.
/// assume: the first record stays within 32 KB. Confirm: a new Remote Control session shows as set aside in
/// `aiq status`. If false: that live session is recorded as a task, not set aside (no data lost).
pub const HEAD_BYTES: u64 = 32 * 1024;

/// True when this transcript record shows a Projects / Remote Control session.
pub fn is_marker(r: &Value) -> bool {
    r.get("projectsUserTurn").and_then(Value::as_bool) == Some(true)
        || r["origin"]["subkind"].as_str() == Some("projects-relay")
        || r.get("turnOrigin").and_then(Value::as_str) == Some("peer")
        || r["origin"]["kind"].as_str() == Some("peer")
        || (r.get("turnOrigin").and_then(Value::as_str) == Some("system")
            && r.get("entrypoint").and_then(Value::as_str) == Some("claude-desktop"))
}

/// What a transcript's head says about rule RC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head {
    Projects,
    /// A user record, or a full head, with no marker: the answer will not change.
    NotProjects,
    /// Missing, unreadable, or no user record yet: Claude Code had not written the session's first records.
    /// Laptop 2026-11-02 21:28Z: the first prompt's check found nothing in 0 ms, yet the transcript's
    /// marker record is stamped 51 ms before it; the session was then recorded as the person's work.
    Unknown,
}

/// Read the transcript's head (up to `max_bytes`) for a Projects marker.
pub fn scan(path: &Path, max_bytes: u64) -> Head {
    let Ok(f) = std::fs::File::open(path) else { return Head::Unknown };
    let mut buf = Vec::new();
    if f.take(max_bytes).read_to_end(&mut buf).is_err() {
        return Head::Unknown;
    }
    let text = String::from_utf8_lossy(&buf);
    let mut user = false;
    for r in text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        if is_marker(&r) {
            return Head::Projects;
        }
        user |= r.get("type").and_then(Value::as_str) == Some("user");
    }
    if user || buf.len() as u64 >= max_bytes { Head::NotProjects } else { Head::Unknown }
}

/// Who typed one turn of a Projects / Remote Control session. Measured on Imran's laptop 2026-11-08 (field names and
/// counts only): a desktop session he drove by hand from the laptop and from the phone app carried the session-head
/// marker, so rule RC set all of it aside, yet 33 of its 40 typed records were his own (`turnOrigin = "human"`,
/// `origin.kind = "human"`, `projectsUserTurn = true`) and 7 were relayed briefs (`origin.subkind = "projects-relay"`).
/// The person's own turns count; Claude's relayed ones do not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// The person typed it (on the computer or through Remote Control).
    Own,
    /// A relayed brief, another Claude's message, a scheduled run, a turn the desktop app started (`turnOrigin =
    /// "sdk"`): a record that names an origin other than a person.
    Other,
    /// A typed record with no `turnOrigin` at all (an older Claude Code, or the brief that starts a Remote Control
    /// session): the caller decides from the session.
    Unmarked,
    /// No typed record near the prompt's time yet (not written, or the file is unreadable).
    Unknown,
}

/// Bytes from the end of a transcript the core reads per prompt of a Projects session to find that prompt's record.
/// simplify: a fixed tail. Ceiling: a turn whose record sits more than 256 KB before the file's end when the core
/// reads it (the record is written before the prompt's hook runs, so normally it is the last lines). Upgrade
/// trigger: `rc.turn` log lines with `turn = "unknown"` for prompts whose session had a Stop.
pub const TAIL_BYTES: u64 = 256 * 1024;

/// How far a typed record's time may sit before the prompt's hook time and still be that prompt's record.
pub const TURN_MATCH_MS: i64 = 60_000;

/// A record that is a typed turn (by the person or relayed), not a tool result, a meta line, a sub-agent's or the summary
/// Claude Code writes in place of a session's past when it compacts it (`isCompactSummary`: a `user` record with text and
/// no origin, written just before the next prompt, so a prompt could be matched to it). A record whose content is in
/// parts (a prompt sent with a picture) is a turn when it names its origin; parts with no origin are tool results and
/// Claude Code's own notes ("[Request interrupted by user]").
pub fn typed(r: &Value) -> bool {
    let flag = |k: &str| r.get(k).and_then(Value::as_bool) == Some(true);
    r.get("type").and_then(Value::as_str) == Some("user")
        && !flag("isMeta")
        && !flag("isSidechain")
        && !flag("isCompactSummary")
        && (r["message"]["content"].is_string() || r.get("turnOrigin").is_some() || r.get("origin").is_some())
}

/// Who wrote a typed record, by its own fields: the person (`is_own`), anyone else (another origin), or no origin at all
/// (`Turn::Unmarked`, for the caller to decide from the session).
pub fn origin(r: &Value) -> Turn {
    if is_own(r) {
        Turn::Own
    } else if r.get("turnOrigin").is_none() && r.get("origin").is_none() {
        Turn::Unmarked
    } else {
        Turn::Other
    }
}

/// True when the person typed this record. Measured 2026-11-09 (829 transcripts): every person-typed record carries
/// `turnOrigin = "human"` (72 desktop or phone, with `projectsUserTurn`; 29 terminal); no other kind of turn does.
pub fn is_own(r: &Value) -> bool {
    r.get("turnOrigin").and_then(Value::as_str) == Some("human")
}

/// The turn of the prompt whose hook ran at `prompt_ms`: the newest typed record stamped at or before it, else the
/// first one stamped at most 2 s after it, if that record is at most `TURN_MATCH_MS` older. The core may read the
/// transcript after later turns are written, so a later record never wins over one stamped before the hook.
/// Reads the last `max_bytes` only.
/// `taken`: the times of the records the session's earlier prompts were matched to. Each record matches one prompt only
/// (laptop 2026-11-09 14:12Z: a relayed brief queued during a busy turn ran the prompt hook but wrote no record of its
/// own, and took the person's record from the turn before, so it counted as theirs). Returns the turn and the time of
/// the record it was matched to, and the project message the record delivers (`delivered_id`).
pub fn turn_at(path: &Path, prompt_ms: i64, taken: &[i64], max_bytes: u64) -> Matched {
    let Some(records) = tail_records(path, max_bytes) else { return (Turn::Unknown, None, None) };
    let mut before: Option<(i64, Turn, Option<String>)> = None;
    let mut after: Option<(i64, Turn, Option<String>)> = None;
    for r in records.iter().filter(|r| typed(r)) {
        let Some(ts) = r["timestamp"].as_str().and_then(crate::sysclock::parse_rfc3339_ms) else { continue };
        if taken.contains(&ts) || ts > prompt_ms + 2_000 {
            continue;
        }
        let turn = origin(r);
        if ts <= prompt_ms {
            if before.as_ref().is_none_or(|(b, ..)| ts >= *b) {
                before = Some((ts, turn, delivered_id(r)));
            }
        } else if after.as_ref().is_none_or(|(b, ..)| ts < *b) {
            after = Some((ts, turn, delivered_id(r)));
        }
    }
    match before.or(after) {
        Some((ts, turn, id)) if ts >= prompt_ms - TURN_MATCH_MS => (turn, Some(ts), id),
        _ => (Turn::Unknown, None, None),
    }
}

/// The whole records in the last `max_bytes` of a transcript, oldest first. None when it cannot be read.
fn tail_records(path: &Path, max_bytes: u64) -> Option<Vec<Value>> {
    use std::io::{Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let start = f.metadata().ok()?.len().saturating_sub(max_bytes);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::new();
    f.take(max_bytes).read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
    let lines = text.lines().skip(usize::from(start > 0)); // a cut first line is not a record
    Some(lines.filter_map(|l| serde_json::from_str(l).ok()).collect())
}

/// `turn_at`'s result: the turn, the time of the record matched, and the project message that record delivers.
pub type Matched = (Turn, Option<i64>, Option<String>);

/// The project message a Projects record delivers: the `id` of the wake envelope's `<message>` element that triggered
/// the turn, else of its first `<message>`. Measured 2026-11-09 (848 transcripts): 206 of 236 person records carry one;
/// no structured field does (`turnAttributionKey` and `promptId` are the record's own). A session started later is
/// handed an older message again, and its record carries the same id (3 pairs, always across sessions).
pub fn delivered_id(r: &Value) -> Option<String> {
    delivered_id_in(&text_of(&r["message"]["content"])?)
}

/// A message's words: its text, or its text parts joined by new lines. None when it has neither.
fn text_of(c: &Value) -> Option<String> {
    match c {
        Value::String(s) => Some(s.clone()),
        Value::Array(parts) => Some(parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n")),
        _ => None,
    }
}

/// A message Claude Code handed to the running turn. Claude Code 2.1.101 and later write a message sent while the agent
/// works as a main-line `attachment` record of type `queued_command`, never as a `user` record, so `turn_at` finds no
/// record of its own for the prompt hook's copy. The hook does run for it (laptop 2026-11-09, see `turn_at`; Claude Code
/// 2.1.337's code runs it as the turn takes the message in). The attachment says who sent it with the fields a `user`
/// record carries (Claude Code 2.1.337 reads `origin.kind = "human"` on it as the person's, `projectsUserTurn` as a
/// Projects turn) and what it is with `commandMode` (`prompt`, `task-notification`, `bash`). On the laptop (2026-12-05,
/// 123 transcripts, read-only) its 180 such records were Claude's relays (125), task notices (50) and Claude Code's own
/// notes (5), none the person's: the person's shape is taken from Claude Code 2.1.337's code.
/// assume: an older Claude Code that writes these attachments either names the origin as 2.1.337 does or names none.
/// Confirm: `survey.py claude` on a computer's transcripts counts "the core's rule" per Claude Code version. If false:
/// such a message is read as unmarked (the person's outside a Projects session, not counted inside one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Queued {
    /// When the record was written: when the turn was handed the message.
    pub ts_ms: Option<i64>,
    /// When the message was sent: its `enqueue` record's time, when the part of the log read holds one with the same
    /// words (`QueueReader`).
    pub sent_ms: Option<i64>,
    pub text: String,
    /// A message to the agent: `commandMode` is `prompt` (or missing), and it is not a note Claude Code itself adds
    /// (`isMeta`, such as a plugin's).
    pub prompt: bool,
    /// Who sent it, from the attachment's own fields: the person (`origin.kind` or `turnOrigin` is `human`), anyone else
    /// (another origin), or no origin at all (`Unmarked`, for the caller to decide as for a `user` record).
    pub turn: Turn,
}

/// The message a transcript record hands to the running turn (`Queued`), or None for any other record, a sub-agent's,
/// or one with no words.
pub fn queued(r: &Value) -> Option<Queued> {
    let a = &r["attachment"];
    if r.get("type").and_then(Value::as_str) != Some("attachment")
        || a.get("type").and_then(Value::as_str) != Some("queued_command")
        || r.get("isSidechain").and_then(Value::as_bool) == Some(true)
    {
        return None;
    }
    let text = text_of(&a["prompt"]).filter(|t| !t.trim().is_empty())?;
    let human = a.get("turnOrigin").and_then(Value::as_str) == Some("human") || a["origin"]["kind"] == "human";
    let turn = if human {
        Turn::Own
    } else if a.get("turnOrigin").is_some() || a.get("origin").is_some() {
        Turn::Other
    } else {
        Turn::Unmarked
    };
    Some(Queued {
        ts_ms: r["timestamp"].as_str().and_then(crate::sysclock::parse_rfc3339_ms),
        sent_ms: None,
        text,
        prompt: a.get("commandMode").and_then(Value::as_str).is_none_or(|m| m == "prompt")
            && a.get("isMeta").and_then(Value::as_bool) != Some(true),
        turn,
    })
}

/// Reads, record by record in file order, the messages Claude Code handed to running turns (`queued`), and gives each
/// the time of the newest `enqueue` record with the same words written at or before its hand-over: when it was sent.
#[derive(Debug, Default)]
pub struct QueueReader {
    /// `enqueue` records not yet matched to a message: (words, time).
    enqueued: Vec<(String, i64)>,
    pub found: Vec<Queued>,
}

impl QueueReader {
    /// Takes one record. True when it was a handed-over message or an `enqueue` record.
    pub fn take(&mut self, r: &Value) -> bool {
        if let Some(mut q) = queued(r) {
            let at = self.enqueued.iter().rposition(|(w, ts)| *w == q.text && q.ts_ms.is_none_or(|h| *ts <= h));
            q.sent_ms = at.map(|i| self.enqueued.remove(i).1);
            self.found.push(q);
            return true;
        }
        if r["type"] != "queue-operation" || r["operation"] != "enqueue" {
            return false;
        }
        let ts = r["timestamp"].as_str().and_then(crate::sysclock::parse_rfc3339_ms);
        if let (Some(words), Some(ts)) = (r["content"].as_str(), ts) {
            self.enqueued.push((words.to_owned(), ts));
        }
        true
    }
}

/// The messages the last `max_bytes` of a transcript hand to running turns, oldest first (`QueueReader`).
pub fn queued_in(path: &Path, max_bytes: u64) -> Vec<Queued> {
    let mut q = QueueReader::default();
    for r in tail_records(path, max_bytes).unwrap_or_default() {
        q.take(&r);
    }
    q.found
}

/// A Claude Code transcript read whole, record by record in file order, by the live core's per-turn rules (`history`): a
/// typed record (`typed`) is the person's when its origin is (`origin`), and one with no origin is the person's outside a
/// Projects session only (`rc_prompt_turn`); a message handed to a running turn is the person's by its own record, when it
/// is a prompt to the agent (`store_queued`). In a folder the person counts ("Count this folder") every turn's origin is
/// theirs, as live, where rule RC does not run there. Rules TOOL and WRAP then apply to the words.
#[derive(Debug, Default)]
pub struct TranscriptTurns {
    /// A Projects / Remote Control session: the live core's head check (`scan` over `HEAD_BYTES`).
    pub marker: bool,
    /// The session's folder is one the person counts.
    pub included: bool,
    queue: QueueReader,
}

impl TranscriptTurns {
    pub fn new(marker: bool, included: bool) -> Self {
        Self { marker, included, queue: QueueReader::default() }
    }

    /// The transcript's head, read as the live core reads it, says whether the session is a Projects one.
    pub fn for_file(path: &Path, included: bool) -> Self {
        Self::new(scan(path, HEAD_BYTES) == Head::Projects, included)
    }

    fn theirs(&self, turn: Turn) -> bool {
        self.included
            || match turn {
                Turn::Own => true,
                Turn::Unmarked => !self.marker,
                Turn::Other | Turn::Unknown => false,
            }
    }

    /// The turn one record holds, or None for a record that is no turn.
    pub fn take(&mut self, r: &Value) -> Option<crate::history::Said> {
        let before = self.queue.found.len();
        if self.queue.take(r) {
            let q = (self.queue.found.len() > before).then(|| self.queue.found.pop()).flatten()?;
            let by_record = q.prompt && self.theirs(q.turn);
            return Some(crate::history::said(q.sent_ms.or(q.ts_ms), q.text, None, by_record));
        }
        if !typed(r) {
            return None;
        }
        let text = text_of(&r["message"]["content"]).filter(|t| !t.trim().is_empty())?;
        let ts = r["timestamp"].as_str().and_then(crate::sysclock::parse_rfc3339_ms);
        let mode = aiq_domain::text::mode_of(&text);
        Some(crate::history::said(ts, text, mode, self.theirs(origin(r))))
    }
}

/// `delivered_id` of a message's words.
pub fn delivered_id_in(text: &str) -> Option<String> {
    let mut first = None;
    for tag in text.split("<message ").skip(1).filter_map(|t| t.split('>').next()) {
        // The `id` attribute itself, not one that ends in it: the laptop's envelope has `author-id` before `id`
        // (2026-11-10 14:43Z, 0.1.32: the seeded message was counted again, no `rc.delivered` row written).
        let Some(id) = tag.split_whitespace().find_map(|a| a.strip_prefix("id=\"")).and_then(|v| v.split('"').next())
        else {
            continue;
        };
        if !id.starts_with("cmsg_") {
            continue;
        }
        if tag.contains("trigger=\"true\"") {
            return Some(id.to_owned());
        }
        first.get_or_insert_with(|| id.to_owned());
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn markers_are_the_measured_projects_fields_only() {
        assert!(is_marker(&json!({"type":"user","turnOrigin":"human","projectsUserTurn":true})));
        assert!(is_marker(&json!({"type":"user","origin":{"kind":"task-notification","subkind":"projects-relay"}})));
        assert!(is_marker(&json!({"type":"user","turnOrigin":"peer"})));
        assert!(is_marker(&json!({"type":"user","origin":{"kind":"peer"}})));
        assert!(is_marker(&json!({"type":"user","isMeta":true,"turnOrigin":"system","entrypoint":"claude-desktop"})));
        assert!(!is_marker(&json!({"type":"user","isMeta":true,"turnOrigin":"system","entrypoint":"cli"})));
        // A person typing in a terminal, a headless run, a background task's notice: not Projects.
        assert!(!is_marker(&json!({"type":"user","turnOrigin":"human","origin":{"kind":"human"}})));
        assert!(!is_marker(&json!({"type":"user","turnOrigin":"sdk"})));
        assert!(!is_marker(
            &json!({"type":"user","turnOrigin":"task_notification","origin":{"kind":"task-notification"}})
        ));
        assert!(!is_marker(&json!({"type":"user","projectsUserTurn":false})));
    }

    #[test]
    fn scan_reads_only_the_head_and_never_fails_loudly() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("t.jsonl");
        assert_eq!(scan(&p, HEAD_BYTES), Head::Unknown, "missing file");
        let pad = json!({"type":"assistant","message":{"content":"x".repeat(1000)}}).to_string();
        let mark = json!({"type":"user","projectsUserTurn":true}).to_string();
        std::fs::write(&p, format!("{pad}\n{mark}\n")).unwrap();
        assert_eq!(scan(&p, HEAD_BYTES), Head::Projects);
        assert_eq!(scan(&p, 500), Head::NotProjects, "marker past a full head is not read");
        std::fs::write(&p, format!("{pad}\nnot json \"peer\"\n")).unwrap();
        assert_eq!(scan(&p, HEAD_BYTES), Head::Unknown, "no user record yet");
    }

    #[test]
    fn only_a_user_record_or_a_full_head_settles_not_projects() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("t.jsonl");
        // Claude Code 2.1.3xx writes queue records before the session's first user record (laptop, 2026-11-02).
        let queue = json!({"type":"queue-operation","operation":"enqueue"}).to_string();
        std::fs::write(&p, format!("{queue}\n")).unwrap();
        assert_eq!(scan(&p, HEAD_BYTES), Head::Unknown);
        std::fs::write(&p, "").unwrap();
        assert_eq!(scan(&p, HEAD_BYTES), Head::Unknown, "empty file");
        let marker = json!({"type":"user","isMeta":true,"turnOrigin":"system","entrypoint":"claude-desktop"});
        std::fs::write(&p, format!("{queue}\n{marker}\n")).unwrap();
        assert_eq!(scan(&p, HEAD_BYTES), Head::Projects);
        let human = json!({"type":"user","turnOrigin":"human","entrypoint":"cli"});
        std::fs::write(&p, format!("{queue}\n{human}\n")).unwrap();
        assert_eq!(scan(&p, HEAD_BYTES), Head::NotProjects);
    }

    #[test]
    fn the_delivered_message_is_the_triggering_one_in_the_wake_envelope() {
        let wake = |body: &str| json!({"type":"user","turnOrigin":"human","message":{"content":body}});
        let two = r#"<wake><message id="cmsg_old" from="human">a</message><message trigger="true" id="cmsg_new">b</message></wake>"#;
        assert_eq!(delivered_id(&wake(two)).as_deref(), Some("cmsg_new"), "the trigger wins");
        // Attribute order as measured on the laptop (2026-11-10): `author-id` comes before `id`.
        let real = r#"<wake><message trigger="true" from="human" trust="principal" author-id="user_01x" id="cmsg_real" sent-at="2026-11-10T00:02:25Z" mention="false">a</message></wake>"#;
        assert_eq!(delivered_id(&wake(real)).as_deref(), Some("cmsg_real"), "author-id is not the id");
        let one = r#"<wake><message from="human" id="cmsg_only">a</message></wake>"#;
        assert_eq!(delivered_id(&wake(one)).as_deref(), Some("cmsg_only"), "else the first");
        let parts = json!({"type":"user","message":{"content":[{"type":"text","text":one}]}});
        assert_eq!(delivered_id(&parts).as_deref(), Some("cmsg_only"), "content as parts");
        assert_eq!(delivered_id(&wake("fix the <message id=\"x\"> parser")), None, "not a project message id");
        assert_eq!(delivered_id(&wake("fix the login test")), None, "a terminal turn delivers none");
    }

    #[test]
    fn a_message_handed_to_the_running_turn_says_who_sent_it_by_its_own_fields() {
        let at = "2026-12-05T10:00:00.000Z";
        let q = |a: Value| queued(&json!({"type":"attachment","timestamp":at,"attachment":a}));
        // Claude Code 2.1.337's shapes: the person's message, a relay, a task notice, a plugin's note, a shell line.
        let own = q(json!({"type":"queued_command","prompt":"and the docs","commandMode":"prompt",
            "origin":{"kind":"human"},"projectsUserTurn":true}))
        .unwrap();
        assert_eq!((own.turn, own.prompt, own.text.as_str()), (Turn::Own, true, "and the docs"));
        assert_eq!((own.ts_ms, own.sent_ms), (crate::sysclock::parse_rfc3339_ms(at), None), "the reader sets sent_ms");
        let relay = q(json!({"type":"queued_command","prompt":"<coordinator-relay>x</coordinator-relay>",
            "commandMode":"prompt","origin":{"kind":"peer"}}))
        .unwrap();
        assert_eq!((relay.turn, relay.prompt), (Turn::Other, true));
        let notice = q(json!({"type":"queued_command","prompt":"<task-notification>x</task-notification>",
            "commandMode":"task-notification","origin":{"kind":"task-notification"}}))
        .unwrap();
        assert_eq!((notice.turn, notice.prompt), (Turn::Other, false));
        let note = q(json!({"type":"queued_command","prompt":"x","commandMode":"prompt","isMeta":true,
            "origin":{"kind":"plugin","name":"p"}}))
        .unwrap();
        assert!(!note.prompt, "a note Claude Code adds is not a prompt");
        let shell = q(json!({"type":"queued_command","prompt":"ls","commandMode":"bash","origin":{"kind":"human"}}));
        assert!(!shell.unwrap().prompt, "a shell line is not a prompt to the agent");
        // An older Claude Code: no origin and no mode, for the caller to decide as for a `user` record.
        let old = q(json!({"type":"queued_command","prompt":"and the tests"})).unwrap();
        assert_eq!((old.turn, old.prompt), (Turn::Unmarked, true));
        assert_eq!(q(json!({"type":"queued_command","prompt":"x","turnOrigin":"human"})).unwrap().turn, Turn::Own);
        // A message sent with a picture keeps its text parts.
        let parts = q(json!({"type":"queued_command","prompt":[{"type":"text","text":"look"},{"type":"image"}],
            "origin":{"kind":"human"}}));
        assert_eq!(parts.unwrap().text, "look");
        // Not one: another attachment, a sub-agent's, no words, a user record.
        assert_eq!(q(json!({"type":"plugin_note","content":["x"]})), None);
        let side = json!({"type":"attachment","isSidechain":true,"attachment":{"type":"queued_command","prompt":"x"}});
        assert_eq!(queued(&side), None);
        assert_eq!(q(json!({"type":"queued_command","prompt":"  "})), None);
        assert_eq!(queued(&json!({"type":"user","message":{"content":"x"}})), None);
        let wake = r#"<wake><message trigger="true" from="human" id="cmsg_q">a</message></wake>"#;
        assert_eq!(delivered_id_in(wake).as_deref(), Some("cmsg_q"), "a queued project message names its id too");
    }

    #[test]
    fn a_persons_typed_turn_is_told_from_a_relayed_one_by_its_own_record() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("t.jsonl");
        let at = |s: u32| format!("2026-11-08T22:54:{s:02}.000Z");
        let ms = |s: u32| crate::sysclock::parse_rfc3339_ms(&at(s)).unwrap();
        let head =
            json!({"type":"user","isMeta":true,"turnOrigin":"system","entrypoint":"claude-desktop","timestamp":at(0)});
        // Shaped like the laptop's records (2026-11-08): the person's turn, a relayed brief, a tool result.
        let own = json!({"type":"user","turnOrigin":"human","origin":{"kind":"human"},"projectsUserTurn":true,
            "message":{"content":"fix the login test"},"timestamp":at(10)});
        let relay = json!({"type":"user","turnOrigin":"peer","origin":{"kind":"task-notification","subkind":"projects-relay"},
            "message":{"content":"brief"},"timestamp":at(30)});
        let tool = json!({"type":"user","message":{"content":[{"type":"tool_result"}]},"timestamp":at(40)});
        let rows = [&head, &own, &relay, &tool].map(|r| r.to_string()).join("\n");
        std::fs::write(&p, format!("{rows}\n")).unwrap();
        assert_eq!(turn_at(&p, ms(10), &[], TAIL_BYTES).0, Turn::Own);
        assert_eq!(turn_at(&p, ms(11), &[], TAIL_BYTES).0, Turn::Own, "hook a moment after the record");
        assert_eq!(
            turn_at(&p, ms(31), &[], TAIL_BYTES).0,
            Turn::Other,
            "a relayed brief; the tool result is not a turn"
        );
        // A record already matched to the previous prompt is not matched again (laptop 14:12Z, 2026-11-09).
        assert_eq!(turn_at(&p, ms(11), &[], TAIL_BYTES), (Turn::Own, Some(ms(10)), None));
        assert_eq!(turn_at(&p, ms(20), &[ms(10)], TAIL_BYTES), (Turn::Unknown, None, None), "no record of its own yet");
        // Read after the next turn was written: the record stamped before the hook wins over the later one.
        assert_eq!(turn_at(&p, ms(29), &[], TAIL_BYTES), (Turn::Own, Some(ms(10)), None), "core read late");
        assert_eq!(
            turn_at(&p, ms(9), &[], TAIL_BYTES),
            (Turn::Own, Some(ms(10)), None),
            "record a moment after the hook"
        );
        assert_eq!(
            turn_at(&p, ms(10) + TURN_MATCH_MS + 31_000, &[], TAIL_BYTES).0,
            Turn::Unknown,
            "record not written yet"
        );
        assert_eq!(turn_at(&d.path().join("gone.jsonl"), ms(10), &[], TAIL_BYTES).0, Turn::Unknown);
        // Measured shapes, 829 transcripts (2026-11-09): a scheduled run and a desktop-app turn name another origin;
        // a terminal turn is the person's; a record with no origin at all is left to the caller.
        let shape = |extra: serde_json::Value| {
            let mut r = json!({"type":"user","message":{"content":"x"},"timestamp":at(50)});
            r.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            std::fs::write(&p, format!("{r}\n")).unwrap();
            turn_at(&p, ms(50), &[], TAIL_BYTES).0
        };
        assert_eq!(
            shape(
                json!({"turnOrigin":"scheduled","origin":{"kind":"task-notification","subkind":"scheduled-trigger"}})
            ),
            Turn::Other
        );
        assert_eq!(shape(json!({"turnOrigin":"sdk","entrypoint":"claude-desktop"})), Turn::Other);
        assert_eq!(shape(json!({"turnOrigin":"task_notification","origin":{"kind":"task-notification"}})), Turn::Other);
        assert_eq!(shape(json!({"turnOrigin":"human","origin":{"kind":"human"},"entrypoint":"cli"})), Turn::Own);
        assert_eq!(shape(json!({})), Turn::Unmarked);
        assert!(is_own(&json!({"type":"user","turnOrigin":"human"})));
        // The tail cut mid-record skips the cut line and still finds the turn.
        let pad = json!({"type":"assistant","message":{"content":"x".repeat(5000)}}).to_string();
        std::fs::write(&p, format!("{pad}\n{own}\n")).unwrap();
        assert_eq!(turn_at(&p, ms(10), &[], own.to_string().len() as u64 + 100).0, Turn::Own);
    }
}
