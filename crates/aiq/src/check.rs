//! `aiq check [--json]` and `aiq check --fix <tool>`: "Is AIQ getting your prompts?" (design prompt-check).
//!
//! One row per connected tool says, in plain words, whether its prompts reach AIQ and the one thing to do when they
//! don't. Home's dialog and the CLI print the same rows, built here once.
//!
//! The new fact is the history compare. Claude Code and Copilot keep their own history on this computer (the files
//! `aiq import` reads). A session in that history that holds a typed prompt and that AIQ's hooks never delivered,
//! counted or set aside, is a session AIQ missed. Leaving out what AIQ would leave out anyway: AIQ's own analysis
//! sessions (`judge-sessions.txt`), sessions the automated rule sets aside, folders set aside, prompts typed while
//! AIQ was paused or before the tool was connected, and the last [`GRACE_MS`] (the core may not have stored them yet).
//! Only whole sessions count: a prompt the hook missed inside a delivered session (a steering message) is the
//! import's job (twins.rs), not a sign that the connection is broken.
//!
//! assume: a tool's history holds every session its hooks would have fired for. To confirm: on the laptop, `aiq check`
//! shows no missed sessions for a tool whose prompts all arrived. If false: the row says prompts are missing when
//! they are not; the fix (reconnect, then import) changes nothing harmful.
//! assume: only Copilot CLI and VS Code agent mode write `~/.copilot/session-state` (the GitHub Copilot app keeps
//! its own folders). If false: the app's chats count as missed Copilot prompts. Asked the GitHub app thread 12-04.
//!
//! Reads only on this computer and sends nothing. It keeps one small file, `prompt-check.json` (counts and times per
//! tool, never a prompt or a folder), so the Copilot status line and Claude Code can say "prompts didn't arrive"
//! between checks (`aiq_core::presence`); the core reruns the check every hour to keep it current. `--fix` changes the tool's settings the way
//! `aiq install <tool> --yes` does (with its backup) and then runs `aiq import`.
use crate::import::{self, COPILOT, Parsed, RuleInput, judge_ids, tool_home};
use aiq_contracts::pack::AutomatedParams;
use aiq_core::paths::Paths;
use aiq_home::twins::family;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::process::ExitCode;
use std::time::Duration;

/// Days of history compared.
pub const DAYS: i64 = 7;
/// Prompts newer than this are not compared yet: the hook's spool drains on a 30 s tick.
pub const GRACE_MS: i64 = 5 * 60_000;
/// History files read, newest first. simplify: a cap keeps the dialog quick. Ceiling: 500 sessions in 7 days.
/// Upgrade trigger: a person with more (the row then undercounts, never overcounts).
pub const MAX_SESSIONS: usize = 500;
const DAY_MS: i64 = 86_400_000;
/// Surfaces AIQ can't read at all. Shown so nobody wonders where that work went.
pub const NOT_READ: [&str; 3] = ["GitHub Copilot app", "Claude on the web and phone", "cloud agents"];
/// Core counters that mean a prompt reached AIQ's hook but could not be saved.
const SAVE_ERRORS: [&str; 3] =
    [aiq_contracts::codes::API_AUTH, aiq_contracts::codes::SPOOL_UNREADABLE, aiq_contracts::codes::HOOK_TOO_LARGE];

/// Typed prompts in one tool's history that never reached AIQ.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Missed {
    pub sessions: u32,
    pub prompts: u32,
    pub first_ms: Option<i64>,
    pub last_ms: Option<i64>,
}

impl Missed {
    fn add(&mut self, ts: &[i64]) {
        self.sessions += 1;
        self.prompts += ts.len() as u32;
        let lo = ts.iter().copied().min();
        let hi = ts.iter().copied().max();
        self.first_ms = self.first_ms.into_iter().chain(lo).min();
        self.last_ms = self.last_ms.into_iter().chain(hi).max();
    }
}

/// What `missed` needs besides the history.
pub struct Compare<'a> {
    /// (surface, session id in lower case) the hooks delivered (`Store::live_session_ids`).
    pub live: &'a HashSet<(String, String)>,
    /// Folder keys set aside now (`folder_rule`).
    pub set_aside: &'a HashSet<String>,
    /// Folder keys the person included.
    pub include: &'a HashSet<String>,
    /// Per tool family, the window compared: from when (the window start or when AIQ was connected) to when.
    pub window: &'a HashMap<&'a str, (i64, i64)>,
    /// Times AIQ was paused, as [from, to).
    pub paused: &'a [(i64, i64)],
    pub params: &'a AutomatedParams,
}

/// Per tool family (claude-code, copilot-cli), the sessions in its history that never reached AIQ.
pub fn missed(history: &[Parsed], c: &Compare<'_>) -> BTreeMap<&'static str, Missed> {
    let inputs: Vec<RuleInput> = history.iter().map(|p| p.rule_input(c.params)).collect();
    let why = import::automated(&inputs, c.include, c.params);
    let live_families: HashSet<(&str, &str)> = c.live.iter().map(|(s, id)| (family(s), id.as_str())).collect();
    let mut out: BTreeMap<&'static str, Missed> = BTreeMap::new();
    for ((p, input), w) in history.iter().zip(&inputs).zip(&why) {
        if !w.is_empty() || input.human_turns == 0 || c.set_aside.contains(&input.folder) {
            continue;
        }
        if live_families.contains(&(p.tool, p.id.to_lowercase().as_str())) {
            continue;
        }
        let Some(&(from, to)) = c.window.get(p.tool) else { continue };
        let ts: Vec<i64> = p
            .events
            .iter()
            .filter(|e| e.kind == "prompt")
            .filter_map(|e| e.ts_utc_ms)
            .filter(|t| *t >= from && *t < to && !c.paused.iter().any(|(a, b)| t >= a && t < b))
            .collect();
        if !ts.is_empty() {
            out.entry(p.tool).or_default().add(&ts);
        }
    }
    out
}

/// When AIQ was paused, from the `paused` setting's history (true/false), as [from, to). An open pause ends now.
pub fn paused_spans(history: &[(i64, String)], now_ms: i64) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    let mut since: Option<i64> = None;
    for (at, v) in history {
        match (v.as_str(), since) {
            ("true", None) => since = Some(*at),
            ("false", Some(s)) => {
                out.push((s, *at));
                since = None;
            }
            _ => {}
        }
    }
    if let Some(s) = since {
        out.push((s, now_ms));
    }
    out
}

// ------------------------------------------------------------------ rows

/// A row's state. `missing` and `off` are the two a person can fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Prompts are coming in.
    Ok,
    /// Connected, nothing from it yet, and nothing missed either.
    Quiet,
    /// Its history holds prompts AIQ never got.
    Missing,
    /// Installed, AIQ isn't connected to it.
    Off,
    /// AIQ's hooks are in its settings, but the tool isn't on this computer.
    Absent,
}

/// What a row's button does. `Reconnect` and `Connect` run `aiq check --fix <tool>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fix {
    Reconnect,
    Connect,
    /// Nothing the person can change (Windows Defender, a save error): the diagnostics file says why.
    Diagnostics,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// claude-code, copilot, vscode (the names `aiq install` takes).
    pub tool: &'static str,
    pub name: &'static str,
    pub state: State,
    /// One sentence.
    pub say: String,
    pub installed: bool,
    pub connected: bool,
    /// This computer's newest prompt from it.
    pub last_ms: Option<i64>,
    pub missed: Missed,
    /// Its prompts AIQ left out today as automated.
    pub left_out_today: u32,
    /// Its prompts counted as typed that look automated, last `DAYS` days (`aiq typed-check`).
    pub maybe_automated: u32,
    pub fix: Option<Fix>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Check {
    pub checked_ms: i64,
    pub days: i64,
    /// ok, warn, paused, stopped.
    pub state: &'static str,
    pub head: String,
    pub sub: String,
    pub rows: Vec<Row>,
    pub not_read: Vec<&'static str>,
    /// Windows Defender blocked AIQ this often in the window; None when not read (not Windows, or not allowed).
    pub defender_blocks: Option<u32>,
    /// Prompts that reached AIQ's hook but could not be saved, since the core started.
    pub save_errors: u64,
}

/// Everything `rows` reads, gathered by `gather` (or a test).
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub now_ms: i64,
    pub offset_min: i32,
    pub tools: Vec<(&'static str, bool, bool)>,
    pub paused: bool,
    pub core: bool,
    pub newest: Vec<(String, i64)>,
    pub missed: BTreeMap<&'static str, Missed>,
    /// Per surface: prompts left out today.
    pub left_out_today: HashMap<String, u32>,
    /// Per surface: prompts that look automated.
    pub maybe_automated: HashMap<String, u32>,
    pub defender_blocks: Option<u32>,
    pub save_errors: u64,
}

fn name(tool: &str) -> &'static str {
    match tool {
        "claude-code" => "Claude Code",
        "copilot" => "GitHub Copilot",
        "vscode" => "VS Code",
        _ => "Another tool",
    }
}

/// The surfaces whose prompts reach AIQ through a tool's connection. Copilot's hooks carry Copilot CLI and VS Code
/// agent mode; VS Code's own row is AIQ's extension, which shows tips.
fn surfaces(tool: &str) -> &'static [&'static str] {
    match tool {
        "claude-code" => &["claude-code"],
        "copilot" => &["copilot-cli", "vscode"],
        _ => &[],
    }
}

/// "Thu 29 Oct" in local time.
pub fn day_words(ms: i64, offset_min: i32) -> String {
    let off =
        chrono::FixedOffset::east_opt(offset_min * 60).unwrap_or_else(|| chrono::FixedOffset::east_opt(0).unwrap());
    chrono::DateTime::from_timestamp_millis(ms)
        .map_or_else(String::new, |t| t.with_timezone(&off).format("%a %-d %b").to_string())
}

/// "4 min ago", "today 11:20", "Thu 29 Oct 09:36" in local time, for the CLI's facts line.
pub fn when_words(ms: i64, now_ms: i64, offset_min: i32) -> String {
    let m = (now_ms - ms) / 60_000;
    if (0..60).contains(&m) {
        return if m < 1 { "just now".into() } else { format!("{m} min ago") };
    }
    let off =
        chrono::FixedOffset::east_opt(offset_min * 60).unwrap_or_else(|| chrono::FixedOffset::east_opt(0).unwrap());
    let at = |t: i64| chrono::DateTime::from_timestamp_millis(t).map(|d| d.with_timezone(&off));
    match (at(ms), at(now_ms)) {
        (Some(a), Some(b)) if a.date_naive() == b.date_naive() => a.format("today %H:%M").to_string(),
        (Some(a), _) => a.format("%a %-d %b %H:%M").to_string(),
        _ => String::new(),
    }
}

fn n(count: u32, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// Build the rows and the headline from the facts. No I/O: the CLI, Home and the tests share it.
pub fn rows(f: &Facts) -> Check {
    let mut rows = Vec::new();
    for &(tool, hooked, present) in &f.tools {
        if !hooked && !present {
            continue;
        }
        let surf = surfaces(tool);
        let last_ms = if tool == "vscode" {
            f.newest.iter().find(|(s, _)| s == "vscode").map(|x| x.1)
        } else {
            f.newest.iter().filter(|(s, _)| surf.contains(&s.as_str())).map(|x| x.1).max()
        };
        let missed = match tool {
            "claude-code" => f.missed.get("claude-code").cloned().unwrap_or_default(),
            "copilot" => f.missed.get(COPILOT).cloned().unwrap_or_default(),
            _ => Missed::default(),
        };
        let left: u32 = surf.iter().map(|s| f.left_out_today.get(*s).copied().unwrap_or(0)).sum();
        let auto: u32 = if tool == "vscode" {
            0
        } else {
            surf.iter().map(|s| f.maybe_automated.get(*s).copied().unwrap_or(0)).sum()
        };
        let (state, say, fix) = if !present {
            (State::Absent, "Not on this computer. AIQ's connection waits in its settings.".to_string(), None)
        } else if !hooked {
            let say = if tool == "vscode" {
                "AIQ's extension isn't in VS Code, so tips can't show there.".to_string()
            } else {
                "AIQ isn't connected to it, so its prompts don't reach AIQ.".to_string()
            };
            (State::Off, say, Some(Fix::Connect))
        } else if missed.sessions > 0 {
            let since = missed.first_ms.map(|t| format!(" since {}", day_words(t, f.offset_min))).unwrap_or_default();
            let mut say =
                format!("{} in its own history{since} never reached AIQ.", n(missed.prompts, "prompt", "prompts"));
            let fix = match (f.defender_blocks, f.save_errors) {
                (Some(b), _) if b > 0 => {
                    say += &format!(" Windows Defender blocked AIQ {} in that time.", n(b, "time", "times"));
                    Fix::Diagnostics
                }
                _ => Fix::Reconnect,
            };
            (State::Missing, say, Some(fix))
        } else if tool == "vscode" {
            (State::Ok, "Tips show in VS Code. Its prompts come through GitHub Copilot.".to_string(), None)
        } else if last_ms.is_none() {
            (State::Quiet, "Connected. Nothing from it yet.".to_string(), None)
        } else {
            let mut say = "Your prompts are coming in.".to_string();
            if left > 0 {
                say += &format!(
                    " {} an app started today {} counted.",
                    n(left, "run", "runs"),
                    if left == 1 { "isn't" } else { "aren't" }
                );
            }
            if auto > 0 {
                say += &format!(" {} counted as typed {} automated.", auto, if auto == 1 { "looks" } else { "look" });
            }
            (State::Ok, say, None)
        };
        rows.push(Row {
            tool,
            name: name(tool),
            state,
            say,
            installed: present,
            connected: hooked,
            last_ms,
            missed,
            left_out_today: left,
            maybe_automated: auto,
            fix,
        });
    }
    let missing: Vec<&Row> = rows.iter().filter(|r| r.state == State::Missing).collect();
    let off: Vec<&Row> = rows.iter().filter(|r| r.state == State::Off && r.tool != "vscode").collect();
    let names = |rs: &[&Row]| rs.iter().map(|r| r.name).collect::<Vec<_>>().join(" and ");
    let (state, head, sub) = if f.paused {
        (
            "paused",
            "AIQ is paused, so it saves no prompts".to_string(),
            "Resume AIQ and your next prompt counts.".to_string(),
        )
    } else if !f.core {
        (
            "stopped",
            "AIQ isn't running".to_string(),
            "Prompts wait in a queue and are saved once AIQ starts.".to_string(),
        )
    } else if !missing.is_empty() {
        let lost: u32 = missing.iter().map(|r| r.missed.prompts).sum();
        let verb = if missing.len() == 1 { "isn't" } else { "aren't" };
        let defender = missing.iter().any(|r| r.fix == Some(Fix::Diagnostics));
        let sub = if defender {
            format!(
                "AIQ found {} in the tools' own history that never arrived. Windows Defender stops AIQ there; a diagnostics file gives your IT team the details.",
                n(lost, "prompt", "prompts")
            )
        } else {
            format!(
                "AIQ found {} in the tools' own history that never arrived. Reconnect and AIQ adds them.",
                n(lost, "prompt", "prompts")
            )
        };
        ("warn", format!("{} {verb} reaching AIQ", names(&missing)), sub)
    } else if !off.is_empty() {
        let verb = if off.len() == 1 { "isn't" } else { "aren't" };
        ("warn", format!("{} {verb} connected", names(&off)), "Connect it and its prompts start counting.".to_string())
    } else if rows.iter().any(|r| r.connected && r.present()) {
        (
            "ok",
            "Every connected tool is reaching AIQ".to_string(),
            format!("Nothing is missing from the tools' own history in the last {DAYS} days."),
        )
    } else {
        (
            "warn",
            "No tool connected".to_string(),
            "Connect Claude Code or GitHub Copilot and your prompts start counting.".to_string(),
        )
    };
    let sub = if f.save_errors > 0 && state != "paused" {
        format!(
            "{sub} {} couldn't be saved; a diagnostics file shows why.",
            if f.save_errors == 1 { "1 prompt".to_string() } else { format!("{} prompts", f.save_errors) }
        )
    } else {
        sub
    };
    Check {
        checked_ms: f.now_ms,
        days: DAYS,
        state,
        head,
        sub,
        rows,
        not_read: NOT_READ.to_vec(),
        defender_blocks: f.defender_blocks,
        save_errors: f.save_errors,
    }
}

impl Row {
    fn present(&self) -> bool {
        self.installed
    }
}

/// The check as text, for `aiq check`.
pub fn render(c: &Check, when: &dyn Fn(i64) -> String) -> String {
    let mut out = format!("{}.\n{}\n\n", c.head, c.sub);
    for r in &c.rows {
        let mark = match r.state {
            State::Ok => "ok  ",
            State::Quiet => "--  ",
            State::Missing | State::Off => "!!  ",
            State::Absent => "    ",
        };
        out += &format!("{mark}{}: {}\n", r.name, r.say);
        let mut facts = vec![
            if r.installed { "installed" } else { "not installed" }.to_string(),
            if r.connected { "connected" } else { "not connected" }.to_string(),
        ];
        if let Some(t) = r.last_ms {
            facts.push(format!("last prompt {}", when(t)));
        }
        out += &format!("    {}\n", facts.join(", "));
        match r.fix {
            Some(Fix::Reconnect) => out += &format!("    Fix: aiq check --fix {}\n", r.tool),
            Some(Fix::Connect) => out += &format!("    Fix: aiq check --fix {}\n", r.tool),
            Some(Fix::Diagnostics) => out += "    Save a diagnostics file in Home > Your data for your IT team.\n",
            None => {}
        }
        if r.maybe_automated > 0 {
            out += "    See them: aiq typed-check\n";
        }
    }
    out += &format!("\nNot read by AIQ: {}. Work there won't show.\n", c.not_read.join(", "));
    out += "Checked against each tool's own history on this computer. Nothing was sent anywhere.\n";
    out
}

// ------------------------------------------------------------------ gather

fn mtime_ms(p: &std::path::Path) -> Option<i64> {
    let t = std::fs::metadata(p).ok()?.modified().ok()?;
    Some(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64)
}

/// Read every fact the rows need. Best-effort per fact: one that can't be read is left at its "nothing found"
/// value, so the check never fails because one source is missing.
pub fn gather(paths: &Paths) -> Facts {
    gather_with(paths, true)
}

/// `gather`, and Defender's log only when `why` (the hourly background check needs only the counts, so it starts no
/// `wevtutil`).
fn gather_with(paths: &Paths, why: bool) -> Facts {
    let local = chrono::Local::now();
    let now = local.timestamp_millis();
    let offset_min = local.offset().local_minus_utc() / 60;
    let mut f = Facts { now_ms: now, offset_min, ..Default::default() };
    f.tools = aiq_core::tools::found().iter().map(|t| (t.tool, t.hooked, t.present)).collect();
    f.core = aiq_home::core_answers(paths, Duration::from_millis(1500));
    let pack = aiq_domain::PackSource::load(&aiq_core::pack::BundledPack).ok();
    let store = paths.db().exists().then(|| aiq_store::Store::open_read_only(&paths.db()).ok()).flatten();
    let since = now - DAYS * DAY_MS;
    let mut paused = Vec::new();
    let mut live = HashSet::new();
    let mut set_aside = HashSet::new();
    let mut include = HashSet::new();
    if let Some(s) = &store {
        f.paused = paths.pause_flag().exists() || s.setting("paused").ok().flatten().as_deref() == Some("true");
        f.newest = s.newest_prompt_by_surface().unwrap_or_default();
        paused = paused_spans(&s.setting_history("paused").unwrap_or_default(), now);
        live = s.live_session_ids().unwrap_or_default();
        for (folder, action) in s.folder_rules_now().unwrap_or_default() {
            if action == "include" {
                include.insert(folder);
            } else {
                set_aside.insert(folder);
            }
        }
        let now_local = aiq_domain::clock::Now { utc_ms: now, offset_min };
        for a in aiq_core::service::aside_now(s, now_local).unwrap_or_default() {
            *f.left_out_today.entry(a.surface.clone()).or_default() += a.left_out_today;
        }
        if let Some(pack) = &pack
            && let Ok(t) = aiq_home::typed_check::from_store(s, pack, now, DAYS)
        {
            for g in &t.groups {
                *f.maybe_automated.entry(g.tool.clone()).or_default() += g.prompts as u32;
            }
        }
    } else {
        f.paused = paths.pause_flag().exists();
    }
    // The history compare. When AIQ was connected bounds each tool's window: its own hook file (Copilot) or install
    // record (Claude Code), whichever AIQ last wrote.
    let claude_home = tool_home("CLAUDE_CONFIG_DIR", ".claude");
    let copilot_home = tool_home("COPILOT_HOME", ".copilot");
    let to = now - GRACE_MS;
    let mut window: HashMap<&str, (i64, i64)> = HashMap::new();
    let connected_since = |p: Option<i64>| p.map_or(since, |t| t.max(since));
    let hooked = |tool: &str| f.tools.iter().any(|(t, h, _)| *t == tool && *h);
    if hooked("claude-code") {
        window.insert(import::CLAUDE, (connected_since(mtime_ms(&paths.install_record())), to));
    }
    if hooked("copilot") {
        window.insert(COPILOT, (connected_since(mtime_ms(&aiq_core::tools::copilot_hook_file(&copilot_home))), to));
    }
    if let (Some(pack), false) = (&pack, window.is_empty()) {
        let skip = judge_ids(paths);
        let mut sources: Vec<_> = import::discover(&claude_home, &copilot_home)
            .into_iter()
            .filter(|s| s.mtime_ms >= since && !skip.contains(&s.id) && window.contains_key(s.tool))
            .collect();
        sources.sort_by_key(|s| std::cmp::Reverse(s.mtime_ms));
        sources.truncate(MAX_SESSIONS);
        let history: Vec<Parsed> = sources.iter().filter_map(|s| import::read(s, &include).ok()).collect();
        let c = Compare {
            live: &live,
            set_aside: &set_aside,
            include: &include,
            window: &window,
            paused: &paused,
            params: &pack.automated,
        };
        f.missed = missed(&history, &c);
    }
    // Why, when something is missing: only then is Defender's log read.
    if why && f.missed.values().any(|m| m.sessions > 0) {
        f.defender_blocks = defender_blocks(DAYS);
    }
    if f.core
        && let Some(reply) = aiq_core::control::ask(paths, Duration::from_millis(1500), |token| {
            aiq_contracts::frames::Request::Status { token }
        })
        && let Ok(s) = serde_json::from_str::<aiq_contracts::frames::StatusReply>(&reply)
    {
        f.save_errors = s.core_counters.iter().filter(|(k, _)| SAVE_ERRORS.contains(&k.as_str())).map(|(_, n)| n).sum();
    }
    f
}

/// Windows Defender's attack surface reduction blocks (event 1121) that name AIQ's folder, last `days` days.
/// None when not on Windows or the log can't be read.
/// assume: a person's own account may read Defender's Operational log. To confirm: run `aiq check` on the laptop
/// without admin rights while a 1121 exists. If false: this stays None and the row names no cause.
pub fn defender_blocks(days: i64) -> Option<u32> {
    if !cfg!(windows) {
        return None;
    }
    let query = format!("*[System[(EventID=1121) and TimeCreated[timediff(@SystemTime) <= {}]]]", days * DAY_MS);
    let mut c = std::process::Command::new("wevtutil");
    c.args(["qe", "Microsoft-Windows-Windows Defender/Operational", &format!("/q:{query}"), "/f:text", "/c:500"])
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
    Some(count_aiq_blocks(&String::from_utf8_lossy(&o.stdout)))
}

/// Events in `wevtutil /f:text` output that name a path under `.aiq`.
pub fn count_aiq_blocks(text: &str) -> u32 {
    text.split("Event[").skip(1).filter(|e| e.to_lowercase().contains("\\.aiq\\")).count() as u32
}

// ------------------------------------------------------------------ cli

/// `aiq check [--json]` | `aiq check --fix <claude-code|copilot|vscode>`
pub fn cli(args: &[&str]) -> ExitCode {
    let paths = Paths::from_env();
    match args {
        [] => {
            let f = gather_and_record(&paths);
            let off = f.offset_min;
            let nowv = f.now_ms;
            let c = rows(&f);
            print!("{}", render(&c, &|t| when_words(t, nowv, off)));
            ExitCode::SUCCESS
        }
        ["--json"] => {
            let c = rows(&gather_and_record(&paths));
            println!("{}", serde_json::to_string(&c).unwrap_or_else(|_| "{}".into()));
            ExitCode::SUCCESS
        }
        ["--fix", tool] => fix(tool),
        _ => {
            // Refused before anything runs: an unread flag must never change a tool's settings (DC-093).
            eprintln!("Usage: aiq check [--json] | aiq check --fix <claude-code|copilot|vscode>");
            ExitCode::from(2)
        }
    }
}

/// Connect the tool again the way setup does (its own backup kept), then add the sessions AIQ missed from the
/// tool's history (`aiq import`). Copilot is connected without turning on its experimental mode, as setup does.
fn fix(tool: &str) -> ExitCode {
    let code = match tool {
        "claude-code" => crate::install::install(true),
        "copilot" => crate::install_copilot::install_with(true, false),
        "vscode" => crate::install_vscode::install(true),
        other => {
            eprintln!("AIQ can't fix {other}. Use claude-code, copilot or vscode.");
            return ExitCode::from(2);
        }
    };
    if code != ExitCode::SUCCESS || tool == "vscode" {
        return code;
    }
    let code = crate::import::cli(&[]);
    // The import added the missed sessions: say so on the status line now, not at the next hourly check.
    gather_and_record(&Paths::from_env());
    code
}

/// What the status line reads: per tool family, the prompts that never arrived and the newest one's time.
pub fn gaps(f: &Facts) -> aiq_core::presence::Gaps {
    let missing = f
        .missed
        .iter()
        .filter_map(|(fam, m)| {
            Some(((*fam).to_owned(), aiq_core::presence::Gap { prompts: m.prompts, last_ms: m.last_ms? }))
        })
        .filter(|(_, g)| g.prompts > 0)
        .collect();
    aiq_core::presence::Gaps { checked_ms: f.now_ms, missing }
}

/// Run the check and keep its result for the status line. Best-effort: a file that can't be written leaves the
/// last one, which goes stale and is then ignored (`presence::GAPS_STALE_MS`).
pub fn gather_and_record(paths: &Paths) -> Facts {
    record(paths, gather(paths))
}

fn record(paths: &Paths, f: Facts) -> Facts {
    if let Err(e) = aiq_core::presence::write_gaps(paths, &gaps(&f)) {
        tracing::warn!(error = %e, "prompt check result not kept");
    }
    f
}

/// First check this long after the core starts (its own start work goes first), then every [`RECHECK_EVERY`].
const RECHECK_FIRST: Duration = Duration::from_secs(10 * 60);
/// simplify: a fixed hour. Ceiling: a gap shows up to an hour late on the status line (Home's check is live).
/// Upgrade trigger: a person reports a gap the line said nothing about for over an hour.
const RECHECK_EVERY: Duration = Duration::from_secs(3600);

/// The core's hourly prompt check, so "prompts didn't arrive" reaches the status line without anyone opening Home.
pub fn start_background(paths: Paths) {
    std::thread::spawn(move || {
        std::thread::sleep(RECHECK_FIRST);
        loop {
            let started = std::time::Instant::now();
            let f = record(&paths, gather_with(&paths, false));
            let missing: u32 = f.missed.values().map(|m| m.prompts).sum();
            tracing::info!(ms = started.elapsed().as_millis() as u64, missing, "core.prompt_check");
            std::thread::sleep(RECHECK_EVERY);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiq_domain::automated::folder_key;
    use aiq_store::ImportedEvent;

    const NOW: i64 = 1_796_000_000_000;
    const H: i64 = 3_600_000;

    fn params() -> AutomatedParams {
        aiq_domain::PackSource::load(&aiq_core::pack::BundledPack).unwrap().automated
    }

    fn session(tool: &'static str, id: &str, folder: &str, prompts: &[i64]) -> Parsed {
        Parsed {
            tool,
            id: id.into(),
            folder: folder.into(),
            started_ms: prompts.first().copied(),
            events: prompts
                .iter()
                .enumerate()
                .map(|(i, t)| ImportedEvent {
                    kind: "prompt".into(),
                    ts_utc_ms: Some(*t),
                    text: Some(format!("{id} prompt {i} about the parser")),
                    actions: None,
                    mode: None,
                })
                .collect(),
            ..Default::default()
        }
    }

    fn compare<'a>(
        live: &'a HashSet<(String, String)>,
        empty: &'a HashSet<String>,
        window: &'a HashMap<&'a str, (i64, i64)>,
        paused: &'a [(i64, i64)],
        p: &'a AutomatedParams,
    ) -> Compare<'a> {
        Compare { live, set_aside: empty, include: empty, window, paused, params: p }
    }

    #[test]
    fn the_status_line_file_keeps_only_tools_with_missed_prompts_and_no_text() {
        let mut f = Facts { now_ms: NOW, ..Default::default() };
        f.missed.insert(
            import::COPILOT,
            Missed { sessions: 1, prompts: 3, first_ms: Some(NOW - 2 * H), last_ms: Some(NOW - H) },
        );
        f.missed.insert(import::CLAUDE, Missed::default());
        let g = gaps(&f);
        assert_eq!(g.checked_ms, NOW);
        assert_eq!(g.missing.len(), 1);
        assert_eq!(g.missing["copilot-cli"], aiq_core::presence::Gap { prompts: 3, last_ms: NOW - H });
        let json = serde_json::to_string(&g).unwrap();
        assert_eq!(
            json,
            format!(r#"{{"checked_ms":{NOW},"missing":{{"copilot-cli":{{"prompts":3,"last_ms":{}}}}}}}"#, NOW - H)
        );
    }

    #[test]
    fn only_whole_sessions_the_hooks_never_delivered_count() {
        let p = params();
        let live: HashSet<(String, String)> =
            [("claude-code".into(), "seen".into()), ("vscode".into(), "abc-vs".into())].into_iter().collect();
        let empty = HashSet::new();
        let window: HashMap<&str, (i64, i64)> =
            [(import::CLAUDE, (NOW - 7 * 24 * H, NOW)), (COPILOT, (NOW - 7 * 24 * H, NOW))].into_iter().collect();
        let history = vec![
            session(import::CLAUDE, "seen", "C:\\work\\app", &[NOW - 5 * H, NOW - 4 * H]), // delivered live
            session(import::CLAUDE, "lost", "C:\\work\\app", &[NOW - 3 * H, NOW - 2 * H]), // never delivered
            session(COPILOT, "ABC-VS", "C:\\work\\app", &[NOW - 2 * H, NOW - H]),          // VS Code's, id case differs
            session(COPILOT, "old", "C:\\work\\app", &[NOW - 9 * 24 * H, NOW - 8 * 24 * H]), // before the window
        ];
        let m = missed(&history, &compare(&live, &empty, &window, &[], &p));
        assert_eq!(
            m.get(import::CLAUDE),
            Some(&Missed { sessions: 1, prompts: 2, first_ms: Some(NOW - 3 * H), last_ms: Some(NOW - 2 * H) })
        );
        assert_eq!(m.get(COPILOT), None);
    }

    #[test]
    fn paused_time_automated_runs_and_set_aside_folders_are_not_missed() {
        let p = params();
        let live = HashSet::new();
        let window: HashMap<&str, (i64, i64)> = [(import::CLAUDE, (NOW - 7 * 24 * H, NOW))].into_iter().collect();
        let paused = [(NOW - 6 * H, NOW - 4 * H)];
        let mut history = vec![session(import::CLAUDE, "while-paused", "C:\\a", &[NOW - 5 * H, NOW - 5 * H + 60_000])];
        // A script's one-prompt runs with the same first prompt (the pack's template_sessions is 11): rule T.
        for i in 0..12 {
            let mut s = session(import::CLAUDE, &format!("run{i}"), "C:\\bot", &[NOW - (20 + i) * H]);
            s.events[0].text = Some("Summarise the nightly build log and post it".into());
            history.push(s);
        }
        history.push(session(import::CLAUDE, "in-aside", "C:\\aside", &[NOW - 3 * H, NOW - 2 * H]));
        let aside: HashSet<String> = [folder_key("C:\\aside")].into_iter().collect();
        let empty = HashSet::new();
        let c =
            Compare { live: &live, set_aside: &aside, include: &empty, window: &window, paused: &paused, params: &p };
        assert_eq!(missed(&history, &c).get(import::CLAUDE), None);
    }

    #[test]
    fn a_tool_not_connected_or_prompts_before_it_was_connected_are_not_compared() {
        let p = params();
        let live = HashSet::new();
        let empty = HashSet::new();
        // Claude Code connected 2 h ago; Copilot not connected (no window).
        let window: HashMap<&str, (i64, i64)> = [(import::CLAUDE, (NOW - 2 * H, NOW))].into_iter().collect();
        let history = vec![
            session(import::CLAUDE, "before", "C:\\a", &[NOW - 3 * H, NOW - 3 * H + 1]),
            session(COPILOT, "unhooked", "C:\\a", &[NOW - H, NOW - H + 1]),
        ];
        assert!(missed(&history, &compare(&live, &empty, &window, &[], &p)).is_empty());
    }

    #[test]
    fn paused_spans_come_from_the_settings_history() {
        let h = vec![(10, "true".to_string()), (20, "false".into()), (30, "false".into()), (40, "true".into())];
        assert_eq!(paused_spans(&h, 50), vec![(10, 20), (40, 50)]);
    }

    fn facts() -> Facts {
        Facts {
            now_ms: NOW,
            offset_min: 0,
            tools: vec![("claude-code", true, true), ("copilot", true, true), ("vscode", true, true)],
            core: true,
            newest: vec![
                ("claude-code".into(), NOW - 240_000),
                ("vscode".into(), NOW - 3 * H),
                ("copilot-cli".into(), NOW - 80 * H),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn all_coming_in_says_so_in_one_line() {
        let c = rows(&facts());
        assert_eq!(c.state, "ok");
        assert_eq!(c.head, "Every connected tool is reaching AIQ");
        assert!(c.rows.iter().all(|r| r.state == State::Ok && r.fix.is_none()));
        // Copilot's row takes VS Code agent mode's prompts too: its newest is VS Code's.
        assert_eq!(c.rows[1].last_ms, Some(NOW - 3 * H));
        assert_eq!(c.not_read, NOT_READ);
    }

    #[test]
    fn missed_prompts_name_the_tool_the_count_and_the_fix() {
        let mut f = facts();
        f.missed
            .insert(COPILOT, Missed { sessions: 2, prompts: 6, first_ms: Some(NOW - 80 * H), last_ms: Some(NOW - H) });
        f.left_out_today.insert("claude-code".into(), 14);
        f.maybe_automated.insert("copilot-cli".into(), 2);
        let c = rows(&f);
        assert_eq!(c.state, "warn");
        assert_eq!(c.head, "GitHub Copilot isn't reaching AIQ");
        assert_eq!(
            c.sub,
            "AIQ found 6 prompts in the tools' own history that never arrived. Reconnect and AIQ adds them."
        );
        let cop = &c.rows[1];
        assert_eq!(cop.state, State::Missing);
        assert_eq!(cop.fix, Some(Fix::Reconnect));
        assert_eq!(
            cop.say,
            format!("6 prompts in its own history since {} never reached AIQ.", day_words(NOW - 80 * H, 0))
        );
        assert_eq!(c.rows[0].say, "Your prompts are coming in. 14 runs an app started today aren't counted.");
        assert!(render(&c, &|_| "x".into()).contains("Fix: aiq check --fix copilot"));
    }

    #[test]
    fn defender_turns_the_fix_into_a_diagnostics_file_never_a_settings_change() {
        let mut f = facts();
        f.missed.insert(
            import::CLAUDE,
            Missed { sessions: 1, prompts: 3, first_ms: Some(NOW - 5 * H), last_ms: Some(NOW - H) },
        );
        f.defender_blocks = Some(4);
        let c = rows(&f);
        let r = &c.rows[0];
        assert_eq!(r.fix, Some(Fix::Diagnostics));
        assert!(r.say.ends_with("Windows Defender blocked AIQ 4 times in that time."));
        assert!(c.sub.contains("IT team"));
    }

    #[test]
    fn unconnected_paused_and_stopped_lead_the_headline() {
        let mut f = facts();
        f.tools[0] = ("claude-code", false, true);
        let c = rows(&f);
        assert_eq!((c.state, c.head.as_str()), ("warn", "Claude Code isn't connected"));
        assert_eq!(c.rows[0].fix, Some(Fix::Connect));
        f.paused = true;
        assert_eq!(rows(&f).state, "paused");
        f.paused = false;
        f.core = false;
        assert_eq!(rows(&f).state, "stopped");
        f.core = true;
        f.save_errors = 2;
        assert!(rows(&f).sub.ends_with("2 prompts couldn't be saved; a diagnostics file shows why."));
    }

    #[test]
    fn defender_blocks_count_only_events_naming_aiq() {
        let text = "Event[0]:\n  Path: C:\\Users\\a\\.aiq\\bin\\aiq.exe\nEvent[1]:\n  Path: C:\\Tools\\other.exe\nEvent[2]:\n  Path: c:\\users\\a\\.AIQ\\bin\\aiq-home.exe\n";
        assert_eq!(count_aiq_blocks(text), 2);
        assert_eq!(count_aiq_blocks(""), 0);
    }

    #[test]
    fn unknown_arguments_change_nothing() {
        assert_eq!(cli(&["--fix"]), ExitCode::from(2));
        assert_eq!(cli(&["--yes"]), ExitCode::from(2));
    }
}
