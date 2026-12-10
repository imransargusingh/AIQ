//! Task detail (design aiq-home-deferred-pages E8, E9): one task as the Tasks page lists it, plus the text
//! of its prompts in order. The task comes from the same read as the snapshot, so the two always agree.
use crate::{Analysis, Blocked, Retry, Snapshot, TaskRow, TipRow, analysis_provider, retries, snapshot};
use aiq_contracts::card::CardV1;
use aiq_contracts::pack::PackV1;
use aiq_core::paths::Paths;
use aiq_domain::clock::Now;
use aiq_store::Store;
use rusqlite::OptionalExtension;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TaskDetail {
    pub task: TaskRow,
    pub prompts: Vec<TaskPromptText>,
    /// Where this task's analysis stands, so the page says "waiting", "trying again at" or "stopped trying"
    /// instead of one "Not analyzed yet" for all of them (DC-055).
    pub analysis: TaskAnalysis,
    /// The tip AIQ showed for this task, or the one it held back, or why there was none (design task-tips).
    pub tips: TaskTips,
    /// Measured: how long this read took.
    pub read_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TaskPromptText {
    pub event_id: String,
    pub ts_ms: Option<i64>,
    /// The person's own prompt text. None when deleted (or never captured).
    pub text: Option<String>,
    /// A live prompt whose text was captured and later deleted.
    pub deleted: bool,
}

/// The tips for one task, read from the same rows as Tip history and the tip funnel. Every field is stored; nothing
/// is forecast. A team tip's "Tool to try" line is never here: the page reads it from the team file by `tip_id`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TaskTips {
    /// Tips shown for this task, newest first (Tip history's rows for it, so the two pages always agree).
    pub shown: Vec<TipRow>,
    /// The newest tip AIQ decided for this task but never showed. None when every decided tip was shown.
    pub held: Option<HeldTip>,
    /// The tip funnel's last step for this task (a `funnel::Step` code). None when AIQ didn't record one: tasks
    /// before the funnel (2026-11-08), imported tasks, and tasks whose path is still running.
    pub step: Option<String>,
    /// The step in plain words, and what helps (empty when nothing does). Empty when `step` is None.
    pub step_words: String,
    pub step_help: String,
}

/// A decided tip that was not shown, and why (the newest decision's reason code in plain words).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HeldTip {
    pub card_id: String,
    pub decided_ms: i64,
    pub noticed: String,
    pub try_this: String,
    pub tip_id: String,
    /// show_ready (ready, not shown yet) · hold · drop
    pub outcome: String,
    pub reason: String,
    pub reason_words: String,
    pub reason_help: String,
}

/// Read the task's tips. Shown tips come from the snapshot's Tip history; the rest from the store.
fn task_tips(c: &rusqlite::Connection, tips: &[TipRow], task_id: &str) -> TaskTips {
    let shown: Vec<TipRow> = tips.iter().filter(|t| t.task_id.as_deref() == Some(task_id)).cloned().collect();
    let held = c
        .query_row(
            "SELECT d.card_id, d.utc_ms, d.card_json, d.outcome, d.reason_code
             FROM card_decision d JOIN signal s ON s.signal_id = d.signal_id
             WHERE s.task_id = ?1
               AND d.rowid = (SELECT max(x.rowid) FROM card_decision x WHERE x.card_id = d.card_id)
               AND NOT EXISTS (SELECT 1 FROM card_delivery v WHERE v.card_id = d.card_id)
             ORDER BY d.utc_ms DESC, d.rowid DESC LIMIT 1",
            [task_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .optional()
        .ok()
        .flatten()
        .map(|(card_id, decided_ms, json, outcome, reason)| {
            let card = serde_json::from_str::<CardV1>(&json).ok();
            let (noticed, try_this, tip_id) = card.map_or_else(Default::default, |c| (c.noticed, c.try_this, c.tip_id));
            let reason_words = if outcome == "show_ready" {
                "ready, not shown yet".to_owned()
            } else {
                aiq_domain::funnel::words(&reason).to_owned()
            };
            let reason_help = aiq_domain::funnel::help(&reason).to_owned();
            HeldTip { card_id, decided_ms, noticed, try_this, tip_id, outcome, reason, reason_words, reason_help }
        });
    // tip_path arrived in schema v11; an older store has no table, so no step.
    let step = c
        .query_row("SELECT step FROM tip_path WHERE task_id = ?1 ORDER BY rowid DESC LIMIT 1", [task_id], |r| {
            r.get::<_, String>(0)
        })
        .optional()
        .ok()
        .flatten();
    let (step_words, step_help) = step.as_deref().map_or_else(Default::default, |st| {
        (aiq_domain::funnel::words(st).to_owned(), aiq_domain::funnel::help(st).to_owned())
    });
    TaskTips { shown, held, step, step_words, step_help }
}

/// Where one task's analysis stands. Every field is read from the store or judge.log; nothing is forecast.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TaskAnalysis {
    /// analyzed · elsewhere · off · paused · no_tool · blocked · open · gave_up · retrying · today_done · queued
    pub state: &'static str,
    /// open: when the task counts as finished (quiet for the idle gap).
    pub closes_ms: Option<i64>,
    /// retrying: when AIQ tries again.
    pub next_try_ms: Option<i64>,
    /// Failed tries so far, and when the newest one started.
    pub tries: u32,
    pub last_try_ms: Option<i64>,
    /// What went wrong on the newest failed try, in AIQ's words (from judge.log's cause word, never the tool's
    /// words, DC-110). None when not recorded.
    pub reply: Option<String>,
    /// queued: tasks waiting now that AIQ analyzes first (newer ones).
    pub ahead: u32,
    /// blocked: the tool and why (missing or not_signed_in), as Home's analysis card says it.
    pub blocked: Option<Blocked>,
}

/// Tries before AIQ stops trying a task (`GIVE_UP` failed calls, two calls a try).
pub const TRIES: u32 = (crate::GIVE_UP / 2) as u32;

/// The task's state from the window's tasks, the last week's calls (as the judge's queue reads them) and Home's
/// analysis card. `reply` says in AIQ's words what went wrong on the newest failed try.
pub fn task_analysis(
    t: &TaskRow,
    tasks: &[TaskRow],
    calls: &[aiq_store::CallOutcome],
    home: &Analysis,
    now_ms: i64,
    idle_gap_ms: i64,
    reply: Option<String>,
) -> TaskAnalysis {
    let fails = retries(calls, |_| None);
    let r: Retry = fails.get(t.task_id.as_str()).copied().unwrap_or_default();
    let mut a = TaskAnalysis {
        state: "queued",
        closes_ms: None,
        next_try_ms: None,
        tries: r.tries as u32,
        last_try_ms: (r.calls > 0).then_some(r.last_ms),
        reply: if r.calls > 0 { reply } else { None },
        ahead: 0,
        blocked: None,
    };
    let provider = analysis_provider(&t.tool);
    let blocked = home.blocked.as_ref().filter(|b| Some(b.tool.as_str()) == provider);
    a.state = if t.judgment.is_some() {
        "analyzed"
    } else if t.computer.is_some() {
        // Another computer's task: that computer analyzes it and its analysis arrives by sync (`own_tasks`).
        "elsewhere"
    } else if home.state == "off" {
        "off"
    } else if home.state == "paused" {
        "paused"
    } else if provider.is_none() {
        "no_tool"
    } else if let Some(b) = blocked {
        a.blocked = Some(b.clone());
        "blocked"
    } else if t.last_ms + idle_gap_ms >= now_ms {
        a.closes_ms = Some(t.last_ms + idle_gap_ms);
        "open"
    } else if r.given_up() {
        "gave_up"
    } else if let Some(at) = r.next_try_ms().filter(|at| *at > now_ms) {
        a.next_try_ms = Some(at);
        "retrying"
    } else if home.state == "today_done" {
        "today_done"
    } else {
        "queued"
    };
    if a.state == "queued" {
        // The judge takes waiting tasks newest first, so the ones ahead are the newer waiting ones.
        let due =
            |o: &TaskRow| fails.get(o.task_id.as_str()).is_none_or(|r| r.next_try_ms().is_some_and(|at| at <= now_ms));
        a.ahead = tasks
            .iter()
            .filter(|o| {
                o.task_id != t.task_id && o.first_ms > t.first_ms && o.judgment.is_none() && o.computer.is_none()
            })
            .filter(|o| analysis_provider(&o.tool).is_some() && o.last_ms + idle_gap_ms < now_ms && due(o))
            .count() as u32;
    }
    a
}

/// What went wrong on a task's newest failed try, in AIQ's words: read from the last element of judge.log's
/// `failed <task> <tool> ["<outcome> <cause>", ...]` line. The log holds a cause word, never the tool's words
/// (DC-110); a line from before that change is read through the same word list, so its text never shows. None
/// when nothing is logged or the cause has no name.
pub fn judge_log_reply(log: &str, task_id: &str) -> Option<String> {
    let prefix = format!("failed {task_id} ");
    let line = log.lines().rev().find(|l| l.starts_with(&prefix))?;
    let list = &line[line.find('[')?..];
    let items: Vec<String> = serde_json::from_str(list).ok()?;
    let last = items.last()?.trim();
    let (outcome, words) = last.split_once(' ').unwrap_or((last, ""));
    // Since DC-161 the cause word is followed by the call's shape (`signed_out exit=1 out=1251 err=0`): read the word
    // through the same parser the log was written with, or every shaped line reads as "other" (DC-199).
    let cause = aiq_contracts::judge::cause_and_shape(words);
    let word = cause.split_whitespace().next().unwrap_or("none");
    let why = match (outcome, aiq_contracts::judge::why_code(word)) {
        ("timeout", _) => "It didn't answer in time.",
        (_, "not_sealed") => "It loaded a tool or server AIQ doesn't allow, so AIQ set the answer aside.",
        (_, "model_unavailable") => "The model AIQ asked for isn't available to this account.",
        (_, "rate_limited") => "It asked AIQ to slow down (too many requests).",
        (_, "quota") => "This account's allowance of requests is used up for now.",
        (_, "signed_out" | "sign_in_expired") => "It isn't signed in.",
        (_, "network") => "It couldn't reach the network.",
        (_, "bad_option") => "It didn't accept AIQ's options. An update to AIQ or the tool may fix this.",
        (_, "local_folder") => "AIQ couldn't prepare its work folder on this computer.",
        (_, "no_answer") => "It finished without an answer.",
        (_, "not_json" | "shape" | "answer_check") => "Its answer wasn't in the shape AIQ needs.",
        (_, "other") => "It stopped with an error AIQ has no name for yet.",
        _ => return None,
    };
    Some(why.to_owned())
}

/// None when the task is not in the current window (or the store can't be read).
pub fn task_detail(paths: &Paths, pack: &PackV1, now: Now, task_id: &str) -> Option<TaskDetail> {
    let started = std::time::Instant::now();
    let s: Snapshot = snapshot(paths, pack, now);
    let store = Store::open_read_only(&paths.db()).ok()?;
    let calls = store.judge_calls_since(now.utc_ms - 7 * aiq_domain::clock::DAY_MS).unwrap_or_default();
    let log = std::fs::read_to_string(paths.data.join("judge.log")).unwrap_or_default();
    let analysis = {
        let t = s.tasks.iter().find(|t| t.task_id == task_id)?;
        let idle = pack.idle_gap_min as i64 * 60_000;
        task_analysis(t, &s.tasks, &calls, &s.home.analysis, now.utc_ms, idle, judge_log_reply(&log, task_id))
    };
    let c = store.raw();
    let tips = task_tips(c, &s.tips, task_id);
    let task = s.tasks.into_iter().find(|t| t.task_id == task_id)?;
    let mut prompts = Vec::with_capacity(task.members.len());
    for (id, _) in &task.members {
        let p = match parse_import_id(id) {
            Some((tool, sid, seq)) => c
                .query_row(
                    "SELECT ts_utc_ms, text FROM import_event WHERE tool = ?1 AND source_session_id = ?2 AND seq = ?3",
                    rusqlite::params![tool, sid, seq],
                    |r| Ok(TaskPromptText { event_id: id.clone(), ts_ms: r.get(0)?, text: r.get(1)?, deleted: false }),
                )
                .optional()
                .ok()
                .flatten(),
            None => c
                .query_row(
                    "SELECT e.ts_utc_ms, t.text,
                            t.event_id IS NULL AND coalesce(json_extract(e.payload_meta, '$.has_text'), 0) = 1
                     FROM event e LEFT JOIN content t ON t.event_id = e.event_id WHERE e.event_id = ?1",
                    [id],
                    |r| {
                        Ok(TaskPromptText {
                            event_id: id.clone(),
                            ts_ms: r.get(0)?,
                            text: r.get(1)?,
                            deleted: r.get(2)?,
                        })
                    },
                )
                .optional()
                .ok()
                .flatten(),
        };
        // A row deleted between the two reads (delete everything) is left out, never invented. An envelope stored
        // before rule WRAP shows the person's own words.
        let p = p.map(|mut p| {
            if let Some(w) = p.text.as_deref().and_then(aiq_domain::automated::person_words) {
                p.text = Some(w.into_owned());
            }
            p
        });
        if let Some(p) = p {
            prompts.push(p);
        }
    }
    Some(TaskDetail { task, prompts, analysis, tips, read_ms: started.elapsed().as_millis() as u64 })
}

/// `import:{tool}:{source session id}:{seq}`, as the snapshot names imported prompts. Session ids may hold `:`.
fn parse_import_id(id: &str) -> Option<(&str, &str, i64)> {
    let rest = id.strip_prefix("import:")?;
    let (tool, rest) = rest.split_once(':')?;
    let (sid, seq) = rest.rsplit_once(':')?;
    Some((tool, sid, seq.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::parse_import_id;

    #[test]
    fn import_ids_parse_with_colons_in_the_session() {
        assert_eq!(parse_import_id("import:copilot-cli:a:b:7"), Some(("copilot-cli", "a:b", 7)));
        assert_eq!(parse_import_id("0190-live-id"), None);
        assert_eq!(parse_import_id("import:claude-code:s:x"), None);
    }
}
