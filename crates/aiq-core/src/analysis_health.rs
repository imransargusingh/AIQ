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
}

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
    serde_json::from_slice(&std::fs::read(paths.data.join(FILE)).ok()?).ok()
}

/// Record one call. A failure here never fails the call: the file is a report, not a record.
// simplify: read-modify-write without a lock; a label call and an analysis call finishing in the same instant can
// lose one of the two notes, and the next call writes it again. Upgrade trigger: the file is ever read for a decision.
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
