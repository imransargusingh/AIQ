//! `aiq aside <folder> [--json]`: look inside a folder AIQ set aside as automated (Home's "Look inside").
//!
//! AIQ keeps no prompt text for a left-out run, by design (`aiq_domain::automated`). So this reads each run's
//! first prompt from the tool's own history, now, removes secrets (`clean_text`, the same redaction every stored
//! prompt gets) and stores nothing. Runs are grouped by the automated rule's own first-prompt normalisation
//! (`template_of`), so a group is exactly what the rule saw as "the same first prompt".
//!
//! Where the history lives (read-only, the same files `aiq import` reads):
//!   Claude Code         `<claude home>/projects/<folder slug>/<session>.jsonl`
//!   Copilot CLI, VS Code `<copilot home>/session-state/<session>/events.jsonl` (`copilot_log::session_log`)
//! A tool may clear old sessions (Claude Code's `cleanupPeriodDays`); those runs are counted as `cleared`.
use crate::import::tool_home;
use aiq_contracts::pack::AutomatedParams;
use aiq_core::agent_actions::clean_text;
use aiq_core::paths::Paths;
use aiq_domain::automated::{folder_key, template_of};
use aiq_store::Store;
use serde::Serialize;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Runs whose history is read: the newest ones. Older runs still count in `total` and `hours`.
/// simplify: a fixed cap keeps the panel quick (one small read per run). Ceiling: a folder's groups describe its
/// newest 1,000 runs. Upgrade trigger: someone needs a group that only older runs had.
pub const MAX_READ: usize = 1000;
/// Characters of a first prompt shown. Longer ones end in "...".
const MAX_CHARS: usize = 300;
/// Bytes read from one history file while looking for its first prompt.
const MAX_SCAN_BYTES: u64 = 4 * 1024 * 1024;

/// One left-out run (newest first).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Run {
    pub at_ms: Option<i64>,
    /// claude-code, copilot-cli, vscode
    pub surface: String,
    /// Why it was left out: template, burst, folder, program, projects, aiq-check.
    pub why: String,
    /// Index into `groups`; None when its history is gone or holds no typed prompt.
    pub group: Option<usize>,
    /// False when the tool no longer has this run's history.
    pub found: bool,
}

/// Runs that started with the same first prompt (as the automated rule normalises it).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Group {
    /// The newest run's first prompt, secrets removed, whitespace collapsed, cut to `MAX_CHARS`.
    pub text: String,
    pub runs: u32,
    pub surfaces: Vec<String>,
    pub last_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Peek {
    pub folder: String,
    /// Every run left out here (live and imported). Additive.
    pub total: u32,
    /// Runs read, newest first (at most `MAX_READ`).
    pub read: u32,
    /// Of those, runs whose history the tool has cleared.
    pub cleared: u32,
    /// Busiest first.
    pub groups: Vec<Group>,
    /// The runs read, newest first.
    pub runs: Vec<Run>,
    /// Every run's start by local hour of day (0 = midnight).
    pub hours: [u32; 24],
}

/// The tools' own folders.
pub struct Homes {
    pub claude: PathBuf,
    pub copilot: PathBuf,
}

impl Homes {
    pub fn from_env() -> Self {
        Homes { claude: tool_home("CLAUDE_CONFIG_DIR", ".claude"), copilot: tool_home("COPILOT_HOME", ".copilot") }
    }
}

/// One word for why a run was left out. Live rows carry the rule's reason; imported rows carry its signals
/// (`import::automated`), strongest first.
fn why_word(raw: &str) -> String {
    let w: Vec<&str> = raw.split(',').collect();
    for (sig, word) in [
        ("AIQ", "aiq-check"),
        ("RC", "projects"),
        ("T", "template"),
        ("B", "burst"),
        ("F", "folder"),
        ("NI", "program"),
    ] {
        if w.contains(&sig) {
            return word.to_owned();
        }
    }
    raw.to_owned()
}

/// Claude Code's project folder name for a working folder: every character but ASCII letters and digits becomes
/// '-' (`C:\repos\a` is `C--repos-a`). Compared case-insensitively, because AIQ's folder key is lowercase.
/// assume: Claude Code keeps this naming. Confirm: Look inside shows first prompts for a Claude Code folder.
/// If false: its runs show as cleared (nothing wrong is shown).
fn claude_slug(folder: &str) -> String {
    folder.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect()
}

/// Session id -> transcript, for the Claude Code project folders that match `folder`.
fn claude_index(claude_home: &Path, folder: &str) -> HashMap<String, PathBuf> {
    let slug = claude_slug(folder);
    let mut out = HashMap::new();
    for d in std::fs::read_dir(claude_home.join("projects")).into_iter().flatten().flatten() {
        if d.file_name().to_string_lossy().to_ascii_lowercase() != slug {
            continue;
        }
        for f in std::fs::read_dir(d.path()).into_iter().flatten().flatten() {
            let p = f.path();
            if p.extension().is_some_and(|x| x == "jsonl") {
                out.insert(p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), p);
            }
        }
    }
    out
}

/// The first typed prompt in a history file, as shown: secrets removed, whitespace collapsed, cut.
/// None when the file holds no typed prompt in its first `MAX_SCAN_BYTES`.
pub fn first_prompt(path: &Path, claude: bool) -> std::io::Result<Option<String>> {
    let f = std::fs::File::open(path)?;
    // The readers `aiq import` reads with, so the first prompt is the one the automated rule saw (its template).
    let mut transcript = aiq_core::projects::TranscriptTurns::for_file(path, false);
    let mut log = aiq_core::copilot_log::LogTurns::default();
    for line in BufReader::new(f.take(MAX_SCAN_BYTES)).lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
        let said = if claude { transcript.take(&v) } else { log.take(&v) };
        if let Some(s) = said.filter(|s| s.person) {
            return Ok(Some(shown(&s.text)));
        }
    }
    Ok(None)
}

fn shown(raw: &str) -> String {
    let clean = clean_text(raw, raw.len()).split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= MAX_CHARS {
        return clean;
    }
    let mut s: String = clean.chars().take(MAX_CHARS).collect();
    s.push_str("...");
    s
}

/// Look inside one set-aside folder. `folder` may be the key or the path as typed.
pub fn peek(store: &Store, folder: &str, homes: &Homes, p: &AutomatedParams, offset_min: i32) -> Result<Peek, String> {
    let key = folder_key(folder);
    let mut all: Vec<(String, String, String, Option<i64>)> = store
        .set_aside_sessions_in(&key)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(surface, id, reason, at)| (surface, id, why_word(&reason), Some(at)))
        .collect();
    for (tool, id, f, started, why) in store.automated_imports().map_err(|e| e.to_string())? {
        if folder_key(&f) == key {
            all.push((tool, id, why_word(&why), started));
        }
    }
    all.sort_by_key(|r| std::cmp::Reverse(r.3)); // newest first; unknown start last
    let mut hours = [0u32; 24];
    for at in all.iter().filter_map(|r| r.3) {
        let min = (at.div_euclid(60_000) + i64::from(offset_min)).rem_euclid(1440);
        hours[(min / 60) as usize] += 1;
    }
    let mut claude: Option<HashMap<String, PathBuf>> = None;
    let mut groups: Vec<Group> = Vec::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    let mut runs = Vec::new();
    let mut cleared = 0u32;
    for (surface, id, why, at) in all.iter().take(MAX_READ) {
        let path = match surface.as_str() {
            "claude-code" => claude.get_or_insert_with(|| claude_index(&homes.claude, &key)).get(id).cloned(),
            "copilot-cli" | "vscode" => aiq_core::copilot_log::session_log(&homes.copilot, id).filter(|p| p.is_file()),
            _ => None,
        };
        let text = path.as_deref().and_then(|p| first_prompt(p, surface == "claude-code").ok().flatten());
        cleared += u32::from(path.is_none());
        let group = text.map(|t| {
            let k = template_of(&t, p.template_chars).unwrap_or_else(|| t.clone());
            let i = *by_key.entry(k).or_insert_with(|| {
                groups.push(Group { text: t, runs: 0, surfaces: Vec::new(), last_ms: *at });
                groups.len() - 1
            });
            let g = &mut groups[i];
            g.runs += 1;
            if !g.surfaces.contains(surface) {
                g.surfaces.push(surface.clone());
            }
            i
        });
        runs.push(Run { at_ms: *at, surface: surface.clone(), why: why.clone(), group, found: path.is_some() });
    }
    // Busiest first; runs keep pointing at the right group.
    let mut order: Vec<usize> = (0..groups.len()).collect();
    order.sort_by(|&a, &b| groups[b].runs.cmp(&groups[a].runs).then(groups[b].last_ms.cmp(&groups[a].last_ms)));
    let mut new_index = vec![0; groups.len()];
    for (new, &old) in order.iter().enumerate() {
        new_index[old] = new;
    }
    for r in &mut runs {
        r.group = r.group.map(|g| new_index[g]);
    }
    let groups = order.into_iter().map(|i| groups[i].clone()).collect();
    Ok(Peek { folder: key, total: all.len() as u32, read: runs.len() as u32, cleared, groups, runs, hours })
}

fn tool_label(s: &str) -> &str {
    match s {
        "claude-code" => "Claude Code",
        "copilot-cli" => "Copilot CLI",
        "vscode" => "VS Code",
        other => other,
    }
}

/// Plain text for the terminal (ASCII only, defect class OUT-A).
pub fn render(pk: &Peek) -> String {
    let mut out = format!("{}: {} runs left out, not counted.\n", pk.folder, pk.total);
    if pk.total == 0 {
        out.push_str("Nothing left out here.\n");
        return out;
    }
    if pk.read < pk.total {
        out.push_str(&format!("First prompts of the newest {} runs:\n", pk.read));
    } else {
        out.push_str("First prompts:\n");
    }
    for g in &pk.groups {
        let tools: Vec<&str> = g.surfaces.iter().map(|s| tool_label(s)).collect();
        let text: String = g.text.chars().map(|c| if c.is_ascii() { c } else { '?' }).collect();
        out.push_str(&format!("  {:>5}  {}  \"{}\"\n", g.runs, tools.join(", "), text));
    }
    if pk.cleared > 0 {
        out.push_str(&format!("{} runs: the tool has cleared their history.\n", pk.cleared));
    }
    out.push_str("Read just now from each tool's own history. AIQ keeps none of it, and secrets are removed.\n");
    out
}

pub fn cli(folder: &str, rest: &[&str]) -> ExitCode {
    use aiq_domain::PackSource;
    let paths = Paths::from_env();
    let db = paths.db();
    if !db.exists() {
        println!("AIQ has stored nothing yet.");
        return ExitCode::from(1);
    }
    let made = aiq_core::pack::BundledPack.load().map_err(|e| e.to_string()).and_then(|pack| {
        let store = Store::open_read_only(&db).map_err(|e| format!("{}: {}", e.code, e.detail))?;
        let offset = chrono::Local::now().offset().local_minus_utc() / 60;
        peek(&store, folder, &Homes::from_env(), &pack.automated, offset)
    });
    match made {
        Ok(pk) if rest.contains(&"--json") => {
            println!("{}", serde_json::to_string(&pk).unwrap_or_default());
            ExitCode::SUCCESS
        }
        Ok(pk) => {
            print!("{}", render(&pk));
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("Couldn't look inside that folder. ({e})");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn write_lines(path: &Path, rows: &[serde_json::Value]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text: String = rows.iter().map(|r| format!("{r}\n")).collect();
        std::fs::write(path, text).unwrap();
    }

    fn claude_run(home: &Path, slug: &str, id: &str, prompt: &str) {
        write_lines(
            &home.join("projects").join(slug).join(format!("{id}.jsonl")),
            &[
                json!({"type": "user", "isMeta": true, "message": {"content": "caveat"}}),
                json!({"type": "user", "isSidechain": true, "message": {"content": "sub-agent"}}),
                json!({"type": "user", "timestamp": "2026-11-20T10:00:00Z", "message": {"content": prompt}}),
            ],
        );
    }

    fn copilot_run(home: &Path, id: &str, prompt: &str) {
        write_lines(
            &home.join("session-state").join(id).join("events.jsonl"),
            &[
                json!({"type": "session.start", "data": {"context": {"cwd": "C:\\Repos\\Bot"}}}),
                json!({"type": "user.message", "agentId": "sub", "data": {"content": "sub-agent", "delivery": "idle"}}),
                json!({"type": "user.message", "timestamp": "2026-11-20T10:00:00Z", "data": {"content": prompt, "delivery": "idle"}}),
            ],
        );
    }

    struct Fx {
        _dir: tempfile::TempDir,
        store: Store,
        homes: Homes,
    }

    fn fx() -> Fx {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("aiq.db")).unwrap();
        let homes = Homes { claude: dir.path().join("claude"), copilot: dir.path().join("copilot") };
        Fx { _dir: dir, store, homes }
    }

    const KEY: &str = "c:\\repos\\bot";
    const H: i64 = 3_600_000;

    #[test]
    fn groups_first_prompts_hides_secrets_and_counts_cleared_runs() {
        let f = fx();
        let secret = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
        // Three runs of one script prompt (numbers differ, so the rule saw them as the same), one other prompt,
        // one run whose history is gone.
        for (i, n) in [(1, 41), (2, 42), (3, 43)] {
            let id = format!("c{i}");
            copilot_run(&f.homes.copilot, &id, &format!("Summarize PR {n} and post it. Token: {secret}"));
            f.store.insert_set_aside_session("copilot-cli", &id, KEY, "template", i * H).unwrap();
        }
        claude_run(&f.homes.claude, "C--Repos-Bot", "k1", "Run the nightly check");
        f.store.insert_set_aside_session("claude-code", "k1", KEY, "folder", 4 * H).unwrap();
        f.store.insert_set_aside_session("copilot-cli", "gone", KEY, "folder", 5 * H).unwrap();
        // Another folder's run is not listed.
        f.store.insert_set_aside_session("copilot-cli", "o1", "c:\\other", "template", 6 * H).unwrap();

        let pk = peek(&f.store, "C:\\Repos\\Bot\\", &f.homes, &AutomatedParams::default(), 0).unwrap();
        assert_eq!((pk.total, pk.read, pk.cleared), (5, 5, 1));
        assert_eq!(pk.groups.len(), 2);
        assert_eq!(pk.groups[0].runs, 3);
        assert_eq!(pk.groups[0].surfaces, vec!["copilot-cli"]);
        assert!(pk.groups[0].text.starts_with("Summarize PR 43 and post it."), "{}", pk.groups[0].text);
        assert!(!pk.groups.iter().any(|g| g.text.contains(secret)), "a secret was shown");
        assert!(pk.groups[0].text.contains(aiq_domain::secrets::MARKER));
        assert_eq!(pk.groups[1].text, "Run the nightly check");
        // Newest first, each run pointing at its group.
        let r: Vec<(Option<usize>, bool, &str)> = pk.runs.iter().map(|r| (r.group, r.found, r.why.as_str())).collect();
        assert_eq!(
            r,
            vec![
                (None, false, "folder"),
                (Some(1), true, "folder"),
                (Some(0), true, "template"),
                (Some(0), true, "template"),
                (Some(0), true, "template")
            ]
        );
        assert_eq!(pk.hours[1..=5], [1, 1, 1, 1, 1]);
    }

    #[test]
    fn a_session_that_got_a_second_prompt_is_not_listed() {
        let f = fx();
        f.store.insert_set_aside_session("claude-code", "s1", KEY, "folder", H).unwrap();
        f.store.insert_set_aside_session("claude-code", "s2", KEY, "folder", 2 * H).unwrap();
        f.store
            .raw()
            .execute(
                "INSERT INTO surface_session (surface, surface_session_id, first_seen_utc_ms) VALUES ('claude-code', 's2', 1)",
                [],
            )
            .unwrap();
        let pk = peek(&f.store, KEY, &f.homes, &AutomatedParams::default(), 0).unwrap();
        assert_eq!(pk.total, 1);
        assert_eq!(pk.runs[0].at_ms, Some(H));
    }

    #[test]
    fn long_prompts_are_cut_and_hours_use_local_time() {
        assert_eq!(shown(&"word ".repeat(200)).chars().count(), MAX_CHARS + 3);
        assert_eq!(shown("  two\n\n lines "), "two lines");
        let f = fx();
        f.store.insert_set_aside_session("vscode", "v1", KEY, "burst", 23 * H).unwrap();
        // UTC 23:00 is 15:00 at UTC-8.
        let pk = peek(&f.store, KEY, &f.homes, &AutomatedParams::default(), -480).unwrap();
        assert_eq!(pk.hours[15], 1);
        assert_eq!(pk.runs[0].why, "burst");
    }

    #[test]
    fn imported_signals_become_one_word() {
        assert_eq!(why_word("NI,T,F"), "template");
        assert_eq!(why_word("NI"), "program");
        assert_eq!(why_word("AIQ"), "aiq-check");
        assert_eq!(why_word("burst"), "burst");
    }

    #[test]
    fn render_is_ascii() {
        let pk = Peek {
            folder: KEY.into(),
            total: 2,
            read: 1,
            cleared: 0,
            groups: vec![Group {
                text: "caf\u{e9} run".into(),
                runs: 1,
                surfaces: vec!["vscode".into()],
                last_ms: None,
            }],
            runs: vec![],
            hours: [0; 24],
        };
        let t = render(&pk);
        assert!(t.is_ascii(), "{t}");
        assert!(t.contains("newest 1 runs"));
    }
}
