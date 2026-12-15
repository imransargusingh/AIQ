//! `aiq security --json`: what Windows Security did to AIQ in the last 7 days, and whether AIQ's files match the
//! release published on GitHub (design `docs/design/windows-security-note.md`, Imran 2026-12-15 "Build all five
//! places").
//!
//! Two different Windows messages reach people, and they mean different things:
//! - "Risky action blocked": the attack surface reduction rule "Use advanced protection against ransomware"
//!   (C1DB55AB), event 1121. IT sets it. It refused a new, unsigned AIQ program that a script or command window
//!   started. The person can't allow it; there is nothing for them to do.
//! - "Virus or potentially unwanted software": Defender's antivirus flagged an AIQ file, events 1116 (found) and
//!   1117 (acted). On 2026-12-01 that file was `aiq-home.exe`, and AIQ home never opened again while nothing told
//!   the person why (the update log alone said so; DC-215).
//!
//! AIQ home's note and explanation, the tray's notification and `aiq check` all read the events here, once.
//! Reads only: Defender's own log on this computer (through `wevtutil`, a Windows program) and `files-check.json`,
//! which the update check writes. Nothing is sent.
use aiq_core::paths::Paths;
use serde::{Deserialize, Serialize};
use std::process::ExitCode;

/// Days of Defender's log read.
pub const DAYS: i64 = 7;
const DAY_MS: i64 = 86_400_000;
/// "Risky action blocked": an attack surface reduction rule blocked something (1122 is audit only, not read).
pub const ASR_BLOCK: u32 = 1121;
/// Antivirus: malware or unwanted software found, and the action taken on it.
pub const AV_FOUND: u32 = 1116;
pub const AV_ACTED: u32 = 1117;

/// One Defender event that names a file under AIQ's folder (`\.aiq\`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub id: u32,
    pub utc_ms: i64,
    /// The AIQ file it names, lower case (`aiq-home.exe`), or "" when the path has no file name.
    pub file: String,
}

/// The events in `wevtutil qe ... /f:xml` output that name a path under `.aiq`. Events naming anything else, and
/// events whose time can't be read, are left out.
pub fn parse_events(xml: &str) -> Vec<Event> {
    xml.split("<Event ")
        .skip(1)
        .filter_map(|e| {
            let lower = e.to_lowercase();
            let at = lower.find("\\.aiq\\")?;
            let id: u32 = between(e, "<EventID", "</EventID>")?.rsplit('>').next()?.trim().parse().ok()?;
            let time = between(e, "SystemTime='", "'").or_else(|| between(e, "SystemTime=\"", "\""))?;
            let utc_ms = chrono::DateTime::parse_from_rfc3339(time).ok()?.timestamp_millis();
            let rest = &lower[at + "\\.aiq\\".len()..];
            let end = rest.find(['<', '\'', '"', ' ', ';']).unwrap_or(rest.len());
            let file = rest[..end].rsplit('\\').next().unwrap_or("").to_owned();
            Some(Event { id, utc_ms, file })
        })
        .collect()
}

fn between<'a>(s: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let i = s.find(from)? + from.len();
    let j = s[i..].find(to)?;
    Some(&s[i..i + j])
}

/// Defender's events naming AIQ in the last `days` days, oldest first. None off Windows or when the log can't be
/// read (then nothing is said: an unread log is never "no blocks").
/// assume: a person's own account may read Defender's Operational log (the same belief `aiq check` has held since
/// 12-04). To confirm: `aiq security --json` on the laptop without admin rights while a 1121 exists. If false: Home
/// shows no note and the tray no notification; nothing wrong is said.
pub fn read_events(days: i64) -> Option<Vec<Event>> {
    if !cfg!(windows) {
        return None;
    }
    let query = format!(
        "*[System[(EventID={ASR_BLOCK} or EventID={AV_FOUND} or EventID={AV_ACTED}) and TimeCreated[timediff(@SystemTime) <= {}]]]",
        days * DAY_MS
    );
    let mut c = std::process::Command::new("wevtutil");
    c.args(["qe", "Microsoft-Windows-Windows Defender/Operational", &format!("/q:{query}"), "/f:xml", "/c:500"])
        .stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let o = c.output().ok()?;
    if !o.status.success() {
        return None;
    }
    let mut v = parse_events(&String::from_utf8_lossy(&o.stdout));
    v.sort_by_key(|e| e.utc_ms);
    Some(v)
}

/// What the update check found when it compared AIQ's files with the release's FILES-SHA256SUMS on GitHub
/// (`upgrade.ps1`, Check-Files). Written by the script, read here.
#[derive(Debug, Clone, Default, Deserialize)]
struct FilesFile {
    #[serde(default)]
    version: String,
    #[serde(default)]
    result: String,
    #[serde(default)]
    checked_at: String,
}

/// Whether AIQ's files match the published release.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Files {
    /// "match", "differ", or "unknown" (not checked yet, an older release with no file list, or a check made for
    /// another version than the one running).
    pub state: String,
    pub version: String,
    pub checked_at: Option<String>,
}

pub fn files(paths: &Paths, running: &str) -> Files {
    let f: FilesFile = std::fs::read(paths.data.join("files-check.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(strip_bom(&b)).ok())
        .unwrap_or_default();
    let state = if f.version == running && (f.result == "match" || f.result == "differ") {
        f.result.clone()
    } else {
        "unknown".to_owned()
    };
    let checked_at = (state != "unknown" && !f.checked_at.is_empty()).then(|| f.checked_at.clone());
    Files { state, version: running.to_owned(), checked_at }
}

fn strip_bom(b: &[u8]) -> &[u8] {
    b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b)
}

/// Everything Home's note and explanation say, built once.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    /// False when Defender's log couldn't be read: say nothing.
    pub read: bool,
    /// "Risky action blocked" events naming AIQ.
    pub blocked: u32,
    /// Antivirus events naming AIQ (found or acted), counted once per file and minute.
    pub flagged: u32,
    /// The oldest and newest of all of them.
    pub first_ms: Option<i64>,
    pub newest_ms: Option<i64>,
    /// The newest antivirus event naming AIQ home.
    pub home_flagged_ms: Option<i64>,
    /// Some(true) when the last prompt check found every prompt, Some(false) when some were missing, None when no
    /// fresh check says either way.
    pub prompts_arrived: Option<bool>,
    pub files: Files,
}

impl Report {
    pub fn any(&self) -> bool {
        self.blocked + self.flagged > 0
    }
}

/// The report from the events read, the prompt check's file and the files check. Pure apart from `files`.
pub fn report(events: Option<&[Event]>, prompts_arrived: Option<bool>, files: Files) -> Report {
    let Some(events) = events else {
        return Report { files, ..Default::default() };
    };
    let blocked = events.iter().filter(|e| e.id == ASR_BLOCK).count() as u32;
    // 1116 and 1117 come in pairs for one detection: count each file once a minute.
    let mut seen = std::collections::HashSet::new();
    let flagged = events
        .iter()
        .filter(|e| e.id == AV_FOUND || e.id == AV_ACTED)
        .filter(|e| seen.insert((e.file.clone(), e.utc_ms / 60_000)))
        .count() as u32;
    let home_flagged_ms = events
        .iter()
        .filter(|e| (e.id == AV_FOUND || e.id == AV_ACTED) && e.file.starts_with("aiq-home"))
        .map(|e| e.utc_ms)
        .max();
    Report {
        read: true,
        blocked,
        flagged,
        first_ms: events.iter().map(|e| e.utc_ms).min(),
        newest_ms: events.iter().map(|e| e.utc_ms).max(),
        home_flagged_ms,
        prompts_arrived,
        files,
    }
}

/// From the prompt check's file: whether a check in the last 3 hours found every prompt.
pub fn prompts_arrived(paths: &Paths, now_ms: i64) -> Option<bool> {
    let g = aiq_core::presence::read_gaps(paths, now_ms);
    if g.checked_ms == 0 || now_ms - g.checked_ms > aiq_core::presence::GAPS_STALE_MS {
        return None;
    }
    Some(g.missing.values().all(|m| m.prompts == 0))
}

/// The report for this computer now.
pub fn gather(paths: &Paths) -> Report {
    let now = chrono::Utc::now().timestamp_millis();
    report(read_events(DAYS).as_deref(), prompts_arrived(paths, now), files(paths, env!("CARGO_PKG_VERSION")))
}

/// The tray's one-time notification when Windows Security flagged AIQ home: AIQ home can't open to say it.
/// Shown once per detection (`security-note.txt` keeps the newest one shown).
pub fn home_note_due(paths: &Paths, r: &Report) -> bool {
    let Some(at) = r.home_flagged_ms else { return false };
    let shown: i64 = std::fs::read_to_string(paths.data.join("security-note.txt"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    at > shown
}

pub fn mark_home_note_shown(paths: &Paths, r: &Report) {
    if let Some(at) = r.home_flagged_ms {
        let _ = std::fs::write(paths.data.join("security-note.txt"), at.to_string());
    }
}

/// `aiq security [--json]`
pub fn cli(args: &[&str]) -> ExitCode {
    let paths = Paths::from_env();
    let r = gather(&paths);
    match args {
        ["--json"] => {
            println!("{}", serde_json::to_string(&r).unwrap_or_else(|_| "{}".into()));
            ExitCode::SUCCESS
        }
        [] => {
            if !r.read {
                println!("AIQ couldn't read Windows Security's log on this computer.");
            } else if !r.any() {
                println!("Windows Security hasn't stopped AIQ in the last {DAYS} days.");
            } else {
                println!(
                    "In the last {DAYS} days Windows Security stopped AIQ {} and flagged an AIQ file {}.",
                    times(r.blocked),
                    times(r.flagged)
                );
            }
            match r.files.state.as_str() {
                "match" => println!("AIQ's files match AIQ {} as published on GitHub.", r.files.version),
                "differ" => println!("AIQ's files don't match AIQ {} as published on GitHub.", r.files.version),
                _ => {}
            }
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("Usage: aiq security [--json]");
            ExitCode::from(2)
        }
    }
}

fn times(n: u32) -> String {
    if n == 1 { "once".to_owned() } else { format!("{n} times") }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><Provider Name='Microsoft-Windows-Windows Defender'/><EventID>1121</EventID><TimeCreated SystemTime='2026-12-04T18:16:16.1234567Z'/></System><EventData><Data Name='Path'>C:\\Users\\a\\.aiq\\bin\\aiq.exe</Data><Data Name='Process Name'>C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe</Data></EventData></Event>\
<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><EventID Qualifiers='0'>1121</EventID><TimeCreated SystemTime='2026-12-04T19:00:00.0000000Z'/></System><EventData><Data Name='Path'>C:\\Tools\\other.exe</Data></EventData></Event>\
<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><EventID>1116</EventID><TimeCreated SystemTime='2026-12-01T16:56:56.0000000Z'/></System><EventData><Data Name='Path'>file:_C:\\Users\\a\\.AIQ\\bin\\AIQ-Home.exe</Data></EventData></Event>\
<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><EventID>1117</EventID><TimeCreated SystemTime='2026-12-01T16:56:57.0000000Z'/></System><EventData><Data Name='Path'>file:_C:\\Users\\a\\.aiq\\bin\\aiq-home.exe</Data></EventData></Event>";

    fn ms(s: &str) -> i64 {
        chrono::DateTime::parse_from_rfc3339(s).unwrap().timestamp_millis()
    }

    #[test]
    fn events_naming_aiq_are_read_with_their_id_time_and_file() {
        let v = parse_events(XML);
        assert_eq!(v.len(), 3, "the event naming another program is left out");
        assert_eq!(v[0], Event { id: 1121, utc_ms: ms("2026-12-04T18:16:16.123Z"), file: "aiq.exe".into() });
        assert_eq!((v[1].id, v[1].file.as_str()), (1116, "aiq-home.exe"));
        assert!(parse_events("").is_empty());
    }

    #[test]
    fn report_counts_blocks_and_one_flag_per_detection_and_names_aiq_home() {
        let v = parse_events(XML);
        let r = report(Some(&v), Some(true), Files::default());
        assert!(r.read && r.any());
        assert_eq!((r.blocked, r.flagged), (1, 1), "1116 and 1117 a second apart are one detection");
        assert_eq!(r.home_flagged_ms, Some(ms("2026-12-01T16:56:57Z")));
        assert_eq!(r.first_ms, Some(ms("2026-12-01T16:56:56Z")));
        assert_eq!(r.newest_ms, Some(ms("2026-12-04T18:16:16.123Z")));
    }

    #[test]
    fn an_unread_log_says_nothing_rather_than_no_blocks() {
        let r = report(None, Some(true), Files::default());
        assert!(!r.read && !r.any());
        assert_eq!(r.prompts_arrived, None);
    }

    #[test]
    fn files_match_only_for_the_version_running() {
        let d = tempfile::tempdir().unwrap();
        let paths = Paths::at(d.path());
        assert_eq!(files(&paths, "0.1.100").state, "unknown", "no check yet");
        let w = |v: &str, r: &str| {
            std::fs::write(
                d.path().join("files-check.json"),
                format!("\u{feff}{{\"version\":\"{v}\",\"result\":\"{r}\",\"checked_at\":\"2026-12-15T05:00:00Z\"}}"),
            )
            .unwrap()
        };
        w("0.1.100", "match");
        let f = files(&paths, "0.1.100");
        assert_eq!((f.state.as_str(), f.checked_at.as_deref()), ("match", Some("2026-12-15T05:00:00Z")));
        assert_eq!(files(&paths, "0.1.101").state, "unknown", "a check of another version says nothing");
        w("0.1.100", "differ");
        assert_eq!(files(&paths, "0.1.100").state, "differ");
        w("0.1.100", "unlisted");
        assert_eq!(files(&paths, "0.1.100").state, "unknown", "an older release has no file list");
    }

    #[test]
    fn the_tray_says_a_flagged_aiq_home_once_per_detection() {
        let d = tempfile::tempdir().unwrap();
        let paths = Paths::at(d.path());
        let v = parse_events(XML);
        let r = report(Some(&v), None, Files::default());
        assert!(home_note_due(&paths, &r));
        mark_home_note_shown(&paths, &r);
        assert!(!home_note_due(&paths, &r), "shown once");
        let later = Report { home_flagged_ms: r.home_flagged_ms.map(|t| t + 60_000), ..r.clone() };
        assert!(home_note_due(&paths, &later), "a new detection is said again");
        let blocks_only = report(Some(&v[..1]), None, Files::default());
        assert!(!home_note_due(&paths, &blocks_only), "a blocked start doesn't stop AIQ home: no notification");
    }
}
