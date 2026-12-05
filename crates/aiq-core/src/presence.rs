//! "Is AIQ here?" in the tools themselves (design `docs/design/presence.md`): when there is no tip, no trend and no
//! note, Copilot CLI's status line and Claude Code's first turn end still say AIQ's state in one line, so nobody has
//! to guess whether AIQ is running and connected (Imran, 2026-12-04).
//!
//! Four states, most important first: prompts missing (the "Is AIQ getting your prompts?" check found sessions that
//! never arrived), paused, an update waiting, connected. Cyan like the trend, so a yellow tip still stands out; the
//! missing state uses its own orange, because it asks the person to look. Every line ends with `aiq show` (or the
//! one command that fixes the state) and stays within [`MAX_CHARS`].
//!
//! Pure text from facts; the core reads the facts (`server`), the CLI writes the check's result (`write_gaps`).
use crate::paths::Paths;
use aiq_domain::clock::Now;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Copilot CLI's status line has about this many columns before it cuts (design U5n).
pub const MAX_CHARS: usize = 104;
/// A missed prompt older than this is not said on the line: the check's own window is a week, but a line that
/// warns all week about a gap fixed on Monday trains people to ignore it. Home's check still lists it.
pub const GAP_FRESH_MS: i64 = 24 * 3600 * 1000;
/// A check result older than this is not used: the core reruns the check hourly (`aiq` core), so an older file
/// means the check stopped running, and its result may no longer be true.
pub const GAPS_STALE_MS: i64 = 3 * 3600 * 1000;

/// What the last prompt check found, per surface family (`claude-code`, `copilot-cli`): counts and times only,
/// never a prompt's text or a folder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Gaps {
    pub checked_ms: i64,
    #[serde(default)]
    pub missing: BTreeMap<String, Gap>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Gap {
    pub prompts: u32,
    pub last_ms: i64,
}

pub fn gaps_path(paths: &Paths) -> std::path::PathBuf {
    paths.data.join("prompt-check.json")
}

/// The check's last result. Missing, unreadable or stale reads as "nothing found", so the line never warns on a guess.
pub fn read_gaps(paths: &Paths, now_ms: i64) -> Gaps {
    std::fs::read(gaps_path(paths))
        .ok()
        .and_then(|b| serde_json::from_slice::<Gaps>(&b).ok())
        .filter(|g| now_ms - g.checked_ms < GAPS_STALE_MS)
        .unwrap_or_default()
}

/// Written whole to a temp file and renamed, so the status line never reads half a file.
pub fn write_gaps(paths: &Paths, g: &Gaps) -> std::io::Result<()> {
    let p = gaps_path(paths);
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(g).map_err(std::io::Error::other)?)?;
    std::fs::rename(tmp, p)
}

/// An update downloaded, checked and waiting, as `update.json` says.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    pub version: String,
    /// "Update automatically" is on: it installs by itself when AIQ is idle.
    pub auto: bool,
}

pub fn waiting_update(st: &crate::update::State, mode: Option<&str>) -> Option<Waiting> {
    if st.state.as_deref() != Some("waiting") {
        return None;
    }
    let v = st.available.as_deref().or(st.latest.as_deref()).filter(|v| crate::update::worth_offering(v))?;
    Some(Waiting {
        version: v.trim_start_matches('v').to_owned(),
        auto: mode.unwrap_or(crate::update::DEFAULT_MODE) == "auto",
    })
}

/// How the line is coloured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// AIQ's own state: the trend's cyan.
    State,
    /// Something to look at: orange, never the tips' yellow.
    Attention,
}

/// Where the line shows: Copilot CLI's status line takes `!aiq` (its shell escape), Claude Code's conversation
/// line names the plain command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    CopilotStatusLine,
    ClaudeCodeTurnEnd,
}

impl Place {
    fn cmd(self, c: &str) -> String {
        match self {
            Place::CopilotStatusLine => format!("!aiq {c}"),
            Place::ClaudeCodeTurnEnd => format!("aiq {c}"),
        }
    }
}

/// The tool's own name for its family in the check (`claude-code`, `copilot-cli`).
fn tool_name(family: &str) -> &'static str {
    match family {
        "claude-code" => "Claude Code",
        _ => "Copilot",
    }
}

/// "10:42" today, else "Thu 3 Dec", in the person's local time.
fn at_words(ms: i64, now: Now) -> String {
    let off =
        chrono::FixedOffset::east_opt(now.offset_min * 60).unwrap_or_else(|| chrono::FixedOffset::east_opt(0).unwrap());
    let at = |t: i64| chrono::DateTime::from_timestamp_millis(t).map(|d| d.with_timezone(&off));
    match (at(ms), at(now.utc_ms)) {
        (Some(a), Some(b)) if a.date_naive() == b.date_naive() => a.format("%H:%M").to_string(),
        (Some(a), _) => a.format("%a %-d %b").to_string(),
        _ => String::new(),
    }
}

/// "just now", "4 min ago", "at 10:42", "on Thu 3 Dec".
pub fn ago_words(ms: i64, now: Now) -> String {
    let m = (now.utc_ms - ms) / 60_000;
    match m {
        ..1 => "just now".into(),
        1..60 => format!("{m} min ago"),
        _ => {
            let w = at_words(ms, now);
            if w.contains(':') { format!("at {w}") } else { format!("on {w}") }
        }
    }
}

/// "some prompts from Copilot didn't arrive, latest 10:42" for `family`, when the check found a fresh gap there.
pub fn gap_words(family: &str, gaps: &Gaps, now: Now) -> Option<String> {
    let g = gaps.missing.get(family).filter(|g| g.prompts > 0 && now.utc_ms - g.last_ms < GAP_FRESH_MS)?;
    let what = if g.prompts == 1 { "a prompt" } else { "some prompts" };
    Some(format!("{what} from {} didn't arrive, latest {}", tool_name(family), at_words(g.last_ms, now)))
}

/// The newest fresh gap on any tool, for the tray icon.
pub fn any_gap_words(gaps: &Gaps, now: Now) -> Option<String> {
    let newest =
        gaps.missing.iter().filter(|(f, _)| gap_words(f, gaps, now).is_some()).max_by_key(|(_, g)| g.last_ms)?;
    gap_words(newest.0, gaps, now)
}

/// The missing-prompts line for `family`, when the check found a fresh gap there.
pub fn gap_line(family: &str, gaps: &Gaps, now: Now, place: Place) -> Option<(String, Tone)> {
    let words = gap_words(family, gaps, now)?;
    let text = format!("AIQ: {words} · check: {} · more: {}", place.cmd("check"), place.cmd("show"));
    Some((text, Tone::Attention))
}

/// The facts the "AIQ is here" line reads.
pub struct Facts<'a> {
    /// The surface family the line is for (`claude-code`, `copilot-cli`).
    pub family: &'a str,
    pub paused: bool,
    /// This session's newest prompt AIQ stored.
    pub last_prompt_ms: Option<i64>,
    pub waiting: Option<Waiting>,
    pub gaps: &'a Gaps,
    pub now: Now,
}

/// The one line when there is nothing else to say. Never None: the point is that AIQ always says it is here.
pub fn line(f: &Facts<'_>, place: Place) -> (String, Tone) {
    if let Some(g) = gap_line(f.family, f.gaps, f.now, place) {
        return g;
    }
    let show = place.cmd("show");
    if f.paused {
        return (format!("AIQ: paused, no tips or prompts kept · turn back on: {}", place.cmd("resume")), Tone::State);
    }
    if let Some(w) = &f.waiting {
        let text = if w.auto {
            format!("AIQ: connected · {} installs when you step away · more: {show}", w.version)
        } else {
            format!("AIQ: connected · {} is ready · install: {}", w.version, place.cmd("update --now"))
        };
        return (text, Tone::State);
    }
    let text = match (place, f.last_prompt_ms) {
        (Place::ClaudeCodeTurnEnd, _) => {
            format!("AIQ: connected for this session · tips show here when there's a next step · more: {show}")
        }
        (Place::CopilotStatusLine, Some(ms)) => {
            format!("AIQ: connected · prompt received {} · more: {show}", ago_words(ms, f.now))
        }
        (Place::CopilotStatusLine, None) => format!("AIQ: connected · tips show here as you work · more: {show}"),
    };
    (text, Tone::State)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: i64 = 1_796_385_600_000; // 2026-12-04 12:00 UTC
    fn now() -> Now {
        Now { utc_ms: NOON, offset_min: -480 } // 04:00 Pacific
    }
    fn facts(g: &Gaps) -> Facts<'_> {
        Facts { family: "copilot-cli", paused: false, last_prompt_ms: None, waiting: None, gaps: g, now: now() }
    }
    fn gaps(family: &str, prompts: u32, last_ms: i64) -> Gaps {
        Gaps { checked_ms: NOON, missing: [(family.to_owned(), Gap { prompts, last_ms })].into() }
    }

    fn every_line() -> Vec<String> {
        let none = Gaps::default();
        let gap = gaps("copilot-cli", 3, NOON - 60_000);
        let gap_cc = gaps("claude-code", 1, NOON - 60_000);
        let mut out = Vec::new();
        for place in [Place::CopilotStatusLine, Place::ClaudeCodeTurnEnd] {
            let fam = if place == Place::CopilotStatusLine { "copilot-cli" } else { "claude-code" };
            let g = if place == Place::CopilotStatusLine { &gap } else { &gap_cc };
            let base = |gs| Facts { family: fam, ..facts(gs) };
            out.push(line(&base(g), place).0);
            out.push(line(&Facts { paused: true, ..base(&none) }, place).0);
            for auto in [true, false] {
                let w = Some(Waiting { version: "0.1.82".into(), auto });
                out.push(line(&Facts { waiting: w, ..base(&none) }, place).0);
            }
            out.push(line(&Facts { last_prompt_ms: Some(NOON - 23 * 3_600_000), ..base(&none) }, place).0);
            out.push(line(&base(&none), place).0);
        }
        out
    }

    #[test]
    fn every_line_fits_the_status_line_and_names_a_command() {
        for l in every_line() {
            assert!(l.chars().count() <= MAX_CHARS, "{} chars: {l}", l.chars().count());
            assert!(l.starts_with("AIQ"), "{l}");
            assert!(l.ends_with("aiq show") || l.contains("aiq resume") || l.contains("aiq update --now"), "{l}");
        }
    }

    #[test]
    fn user_facing_words_follow_the_wording_rules() {
        for l in every_line() {
            let low = l.to_lowercase();
            for bad in ["watch", "monitor", "judge", "track", "fail"] {
                assert!(!low.contains(bad), "{bad} in: {l}");
            }
        }
    }

    #[test]
    fn a_fresh_gap_leads_in_orange_and_names_the_tool_and_local_time() {
        let g = gaps("copilot-cli", 3, NOON - 2 * 3_600_000); // 02:00 Pacific
        let (text, tone) = line(&facts(&g), Place::CopilotStatusLine);
        assert_eq!(tone, Tone::Attention);
        assert_eq!(
            text,
            "AIQ: some prompts from Copilot didn't arrive, latest 02:00 · check: !aiq check · more: !aiq show"
        );
    }

    #[test]
    fn a_gap_on_the_other_tool_or_a_day_old_one_is_not_said() {
        let other = gaps("claude-code", 3, NOON - 60_000);
        assert_eq!(line(&facts(&other), Place::CopilotStatusLine).1, Tone::State);
        let old = gaps("copilot-cli", 3, NOON - GAP_FRESH_MS - 1);
        assert_eq!(line(&facts(&old), Place::CopilotStatusLine).1, Tone::State);
    }

    #[test]
    fn the_tray_takes_the_newest_fresh_gap_on_any_tool() {
        let mut g = gaps("copilot-cli", 2, NOON - 3 * 3_600_000);
        g.missing.insert("claude-code".into(), Gap { prompts: 1, last_ms: NOON - 60_000 });
        assert_eq!(any_gap_words(&g, now()).as_deref(), Some("a prompt from Claude Code didn't arrive, latest 03:59"));
        assert_eq!(any_gap_words(&Gaps::default(), now()), None);
    }

    #[test]
    fn connected_says_when_the_last_prompt_arrived() {
        let none = Gaps::default();
        let at = |ago| line(&Facts { last_prompt_ms: Some(NOON - ago), ..facts(&none) }, Place::CopilotStatusLine).0;
        assert_eq!(at(10_000), "AIQ: connected · prompt received just now · more: !aiq show");
        assert_eq!(at(4 * 60_000), "AIQ: connected · prompt received 4 min ago · more: !aiq show");
        assert_eq!(at(3 * 3_600_000), "AIQ: connected · prompt received at 01:00 · more: !aiq show");
        assert_eq!(at(20 * 3_600_000), "AIQ: connected · prompt received on Thu 3 Dec · more: !aiq show");
        assert_eq!(
            line(&facts(&none), Place::CopilotStatusLine).0,
            "AIQ: connected · tips show here as you work · more: !aiq show"
        );
    }

    #[test]
    fn paused_and_update_come_before_connected() {
        let none = Gaps::default();
        let w = Some(Waiting { version: "0.1.82".into(), auto: true });
        let p = line(&Facts { paused: true, waiting: w.clone(), ..facts(&none) }, Place::CopilotStatusLine).0;
        assert!(p.starts_with("AIQ: paused"), "{p}");
        let u = line(&Facts { waiting: w, ..facts(&none) }, Place::CopilotStatusLine).0;
        assert_eq!(u, "AIQ: connected · 0.1.82 installs when you step away · more: !aiq show");
    }

    #[test]
    fn only_a_waiting_update_is_said() {
        let mut st = crate::update::State {
            state: Some("current".into()),
            available: Some("v99.0.0".into()),
            ..Default::default()
        };
        assert_eq!(waiting_update(&st, None), None);
        st.state = Some("waiting".into());
        assert_eq!(waiting_update(&st, None), Some(Waiting { version: "99.0.0".into(), auto: true }));
        assert_eq!(waiting_update(&st, Some("ask")).map(|w| w.auto), Some(false));
    }

    /// The status line and the tray say an update waits exactly when AIQ home and `aiq update` do (`update::view`):
    /// never for a release that is this build or older (DC-171).
    #[test]
    fn a_waiting_release_is_said_only_where_aiq_home_offers_it() {
        let d = tempfile::tempdir().unwrap();
        let paths = Paths::at(d.path());
        let me = env!("CARGO_PKG_VERSION");
        for (tag, said) in [
            (format!("v{me}"), None),
            ("v0.0.1".into(), None),
            ("v99.0.0".into(), Some("99.0.0")),
            ("v99.0.0-rc1".into(), Some("99.0.0-rc1")),
        ] {
            let json = format!(r#"{{"state":"waiting","available":"{tag}","latest":"{tag}"}}"#);
            std::fs::write(crate::update::state_path(&paths), json).unwrap();
            let st = crate::update::read_state(&paths);
            assert_eq!(waiting_update(&st, None).map(|w| w.version).as_deref(), said, "{tag}");
            let home_offers = crate::update::view(&paths, None, NOON).note == "waiting";
            assert_eq!(home_offers, said.is_some(), "{tag}: AIQ home and the status line say the same");
        }
    }

    #[test]
    fn a_missing_broken_or_stale_check_file_reads_as_nothing_found() {
        let d = tempfile::tempdir().unwrap();
        let paths = Paths { data: d.path().to_path_buf(), runtime: d.path().to_path_buf() };
        assert_eq!(read_gaps(&paths, NOON), Gaps::default());
        std::fs::write(gaps_path(&paths), b"{not json").unwrap();
        assert_eq!(read_gaps(&paths, NOON), Gaps::default());
        let g = gaps("copilot-cli", 2, NOON);
        write_gaps(&paths, &g).unwrap();
        assert_eq!(read_gaps(&paths, NOON + 60_000), g);
        assert_eq!(read_gaps(&paths, NOON + GAPS_STALE_MS), Gaps::default());
    }
}
