//! How analysis is going on this computer, in a form another computer can read (DC-161).
//!
//! A Devbox's analysis failed on every call for three weeks, and the reason sat in its own `judge.log`, which no
//! other computer can reach: the laptop saw only "error". So each analysis call leaves its outcome, its cause word
//! and its shape here (`analysis-health.json`, the data folder), and sync puts the file's contents in this
//! computer's `computer.json`, so every computer it syncs with can say why. Never the tool's words (DC-110): a cause
//! word, an exit code, byte counts, and the Copilot CLI version number.
//!
//! simplify: one snapshot per tool, not a history. Upgrade trigger: Home needs the causes over time, or the per-call
//! cause on each synced analysis call; then the cause word becomes a column of `judge_call` (a schema change).

use crate::paths::Paths;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FILE: &str = "analysis-health.json";

/// The newest analysis outcome per tool, and the Copilot CLI that analysis uses.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Health {
    /// By provider (`claude-code`, `copilot-cli`).
    #[serde(default)]
    pub tools: BTreeMap<String, Tool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copilot: Option<CopilotCheck>,
    /// By provider: what the tool's own sign-in check said last (DC-200). Only `claude-code` today.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sign_in: BTreeMap<String, SignInCheck>,
}

/// One answer of a tool's sign-in check (`claude auth status`), which costs no analysis request.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SignInCheck {
    pub signed_in: bool,
    /// The first check in the current unbroken run of this answer.
    pub since_ms: i64,
    /// The newest check.
    pub utc_ms: i64,
}

/// How often analysis asks a tool whether it is signed in.
pub const SIGN_IN_EVERY_MS: i64 = 3_600_000;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Tool {
    /// The last call that answered.
    pub ok_ms: Option<i64>,
    /// The last call that failed, and what it said, kept after a later call answers.
    pub failed_ms: Option<i64>,
    /// Calls that failed since the last one that answered.
    #[serde(default)]
    pub failed_in_a_row: u32,
    /// `error`, `timeout`, `not_signed_in`, `schema`, `missing`.
    pub outcome: Option<String>,
    /// The cause word (`aiq_contracts::judge::why_code`).
    pub why: Option<String>,
    /// `exit=1 out=0 err=152`: what the tool did, never its words.
    pub shape: Option<String>,
    pub model: Option<String>,
}

/// The Copilot CLI analysis picked, when it last checked: its version number and whether `--version` answered.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CopilotCheck {
    pub version: Option<String>,
    pub works: bool,
    pub utc_ms: i64,
}

/// One analysis call, as [`note`] records it.
pub struct Call<'a> {
    pub tool: &'a str,
    pub ok: bool,
    pub outcome: &'a str,
    pub why: &'a str,
    pub shape: Option<&'a str>,
    pub model: Option<&'a str>,
    pub utc_ms: i64,
}

/// This computer's health file; None when there is none or it does not parse.
pub fn read(paths: &Paths) -> Option<Health> {
    read_in(&paths.data)
}

/// The health file in a data folder; None when there is none or it does not parse.
pub fn read_in(data: &std::path::Path) -> Option<Health> {
    serde_json::from_slice(&std::fs::read(data.join(FILE)).ok()?).ok()
}

/// Record one call. A failure here never fails the call: the file is a report, not a record.
// simplify: read-modify-write without a lock; a label call and an analysis call finishing in the same instant can
// lose one of the two notes, and the next call writes it again. Since DC-200 the file's sign-in checks decide the
// banner; a lost sign-in note is written again by the next hourly check. Upgrade trigger: a banner that is wrong for
// more than an hour.
pub fn note(paths: &Paths, c: &Call<'_>) {
    let mut h = read(paths).unwrap_or_default();
    let t = h.tools.entry(c.tool.to_owned()).or_default();
    if c.ok {
        t.ok_ms = Some(c.utc_ms);
        t.failed_in_a_row = 0;
    } else {
        t.failed_ms = Some(c.utc_ms);
        t.failed_in_a_row = t.failed_in_a_row.saturating_add(1);
        t.outcome = Some(c.outcome.to_owned());
        t.why = Some(c.why.to_owned());
        t.shape = c.shape.map(str::to_owned);
    }
    if let Some(m) = c.model {
        t.model = Some(m.to_owned());
    }
    write(paths, &h);
}

/// Record the Copilot CLI analysis picked.
pub fn note_copilot(paths: &Paths, version: Option<String>, works: bool, utc_ms: i64) {
    let mut h = read(paths).unwrap_or_default();
    h.copilot = Some(CopilotCheck { version, works, utc_ms });
    write(paths, &h);
}

/// Record a sign-in check's answer. `since_ms` stays while the answer stays the same.
pub fn note_sign_in(paths: &Paths, tool: &str, signed_in: bool, utc_ms: i64) {
    let mut h = read(paths).unwrap_or_default();
    let e = h.sign_in.entry(tool.to_owned()).or_insert(SignInCheck { signed_in, since_ms: utc_ms, utc_ms });
    if e.signed_in != signed_in {
        e.since_ms = utc_ms;
    }
    e.signed_in = signed_in;
    e.utc_ms = utc_ms;
    write(paths, &h);
}

/// Whether `tool`'s sign-in check is due: never checked, or the newest check is an hour old.
pub fn sign_in_due(h: Option<&Health>, tool: &str, now_ms: i64) -> bool {
    h.and_then(|h| h.sign_in.get(tool)).is_none_or(|c| now_ms - c.utc_ms >= SIGN_IN_EVERY_MS)
}

/// The tools that can't run now (`Store::tools_down`: provider, why, since), corrected by any sign-in check newer
/// than the tool's newest analysis call: a check that found it signed out adds it (`not_signed_in`, since the first
/// such check), one that found it signed in clears a `not_signed_in` the store still holds. Without this, a sign-in
/// that ran out when no task waited showed nothing until a task needed it, hours later (laptop, 2026-12-10), and
/// one that came back stayed on the banner until the next task (DC-200).
pub fn with_sign_in(
    mut down: Vec<(String, String, i64)>,
    newest: &[(String, String, i64)],
    h: Option<&Health>,
) -> Vec<(String, String, i64)> {
    let Some(h) = h else { return down };
    for (tool, c) in &h.sign_in {
        let last_call = newest.iter().find(|(p, _, _)| p == tool).map_or(i64::MIN, |(_, _, at)| *at);
        if c.utc_ms <= last_call {
            continue;
        }
        if c.signed_in {
            down.retain(|(p, why, _)| !(p == tool && why == "not_signed_in"));
        } else if !down.iter().any(|(p, why, _)| p == tool && why == "not_signed_in") {
            down.retain(|(p, _, _)| p != tool);
            down.push((tool.clone(), "not_signed_in".to_owned(), c.since_ms));
            down.sort();
        }
    }
    down
}

/// The version number in a `--version` answer ("GitHub Copilot CLI 1.0.119-0. Run 'copilot update' ..." gives
/// `1.0.119-0`): the first word that starts with a digit and holds a dot, with only digits, dots, dashes and letters
/// kept, so none of the tool's other words travel.
pub fn version_in(said: &str) -> Option<String> {
    said.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_ascii_alphanumeric()))
        .find(|w| w.starts_with(|c: char| c.is_ascii_digit()) && w.contains('.'))
        .filter(|w| w.len() <= 40 && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'))
        .map(str::to_owned)
}

fn write(paths: &Paths, h: &Health) {
    let Ok(bytes) = serde_json::to_vec_pretty(h) else { return };
    let path = paths.data.join(FILE);
    let tmp = path.with_extension("part");
    if std::fs::write(&tmp, &bytes).is_ok() && std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::write(&path, &bytes);
        let _ = std::fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(d: &tempfile::TempDir) -> Paths {
        Paths { data: d.path().to_path_buf(), runtime: d.path().to_path_buf() }
    }

    fn call(ok: bool, at: i64) -> Call<'static> {
        Call {
            tool: "copilot-cli",
            ok,
            outcome: if ok { "ok" } else { "error" },
            why: if ok { "none" } else { "bad_option" },
            shape: (!ok).then_some("exit=1 out=0 err=40"),
            model: Some("gpt-6.1-sol"),
            utc_ms: at,
        }
    }

    fn down(v: &[(&str, &str, i64)]) -> Vec<(String, String, i64)> {
        v.iter().map(|(p, w, a)| (p.to_string(), w.to_string(), *a)).collect()
    }

    /// DC-200: the laptop, 2026-12-10. Claude Code's newest analysis call worked at 00:03; its sign-in ran out later
    /// with no Claude Code task waiting, so nothing said so until 20:34. An hourly check now says so within the hour.
    #[test]
    fn a_sign_in_check_newer_than_the_newest_call_decides_whether_the_tool_is_signed_out() {
        let d = tempfile::tempdir().unwrap();
        let p = paths(&d);
        let newest = down(&[("claude-code", "ok", 1_000)]);
        assert_eq!(with_sign_in(vec![], &newest, read(&p).as_ref()), vec![], "no check: the store decides");
        assert!(sign_in_due(read(&p).as_ref(), "claude-code", 5_000));
        note_sign_in(&p, "claude-code", false, 5_000);
        note_sign_in(&p, "claude-code", false, 5_000 + SIGN_IN_EVERY_MS);
        let h = read(&p);
        assert!(!sign_in_due(h.as_ref(), "claude-code", 5_000 + SIGN_IN_EVERY_MS + 1));
        assert_eq!(
            with_sign_in(vec![], &newest, h.as_ref()),
            down(&[("claude-code", "not_signed_in", 5_000)]),
            "signed out since the first check that said so"
        );
        // A call after the check is newer news: the store decides again.
        let later = down(&[("claude-code", "ok", 9_000_000)]);
        assert_eq!(with_sign_in(vec![], &later, h.as_ref()), vec![]);
        // The store says signed out; a newer check found it signed in again: cleared without waiting for a task.
        note_sign_in(&p, "claude-code", true, 20_000_000);
        let stale = down(&[("claude-code", "not_signed_in", 10_000_000)]);
        assert_eq!(with_sign_in(stale.clone(), &stale, read(&p).as_ref()), vec![]);
        assert_eq!(read(&p).unwrap().sign_in["claude-code"].since_ms, 20_000_000, "a new answer starts a new run");
        // Another tool's entry is left alone.
        let copilot = down(&[("copilot-cli", "missing", 7)]);
        assert_eq!(with_sign_in(copilot.clone(), &copilot, read(&p).as_ref()), copilot);
    }

    #[test]
    fn failures_count_up_and_an_answer_resets_the_count_but_keeps_the_last_cause() {
        let d = tempfile::tempdir().unwrap();
        let p = paths(&d);
        assert_eq!(read(&p), None, "no file: nothing to say");
        note(&p, &call(false, 1));
        note(&p, &call(false, 2));
        let t = &read(&p).unwrap().tools["copilot-cli"];
        assert_eq!((t.failed_in_a_row, t.failed_ms, t.ok_ms), (2, Some(2), None));
        assert_eq!((t.why.as_deref(), t.shape.as_deref()), (Some("bad_option"), Some("exit=1 out=0 err=40")));
        note(&p, &call(true, 3));
        let t = &read(&p).unwrap().tools["copilot-cli"];
        assert_eq!((t.failed_in_a_row, t.ok_ms, t.failed_ms), (0, Some(3), Some(2)));
        assert_eq!(t.why.as_deref(), Some("bad_option"), "the last failure's cause stays for the record");
        note_copilot(&p, Some("1.0.119-0".into()), true, 4);
        let h = read(&p).unwrap();
        assert_eq!(h.copilot, Some(CopilotCheck { version: Some("1.0.119-0".into()), works: true, utc_ms: 4 }));
        assert_eq!(h.tools["copilot-cli"].ok_ms, Some(3), "the Copilot check keeps the tools' notes");
    }

    #[test]
    fn only_the_version_number_leaves_a_version_answer() {
        let said = "GitHub Copilot CLI 1.0.119-0. Run 'copilot update' to check for updates.";
        assert_eq!(version_in(said).as_deref(), Some("1.0.119-0"));
        assert_eq!(version_in("2.1.4 (Claude Code)").as_deref(), Some("2.1.4"));
        assert_eq!(version_in("GitHub Copilot CLI was not found."), None);
        assert_eq!(version_in("error 42 at C:\\Users\\someone"), None, "a number without a dot is not a version");
    }
}
