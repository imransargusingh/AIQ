//! AIQ home desktop shell (designs `docs/design/aiq-home-app.md`, `aiq-home-deferred-pages.md`, `auto-update.md`).
//! Its commands, each a thin call (the list is checked against build.rs and the capability file by a test):
//! reads go to the `aiq-home` read model (read-only store), changes go through `aiq_core::control` to the
//! core, the only writer. Each command's time and outcome is logged locally to `<data>/home.log`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use aiq_core::control::{self, ControlError};
use aiq_core::pack::BundledPack;
use aiq_core::paths::Paths;
use aiq_domain::PackSource;
use aiq_domain::clock::Clock;
use aiq_home::Snapshot;
use serde::Serialize;
use std::time::{Duration, Instant};

const CORE_TIMEOUT: Duration = Duration::from_secs(3);
const LOG_MAX: u64 = 256 * 1024;
const NOT_RUNNING: &str = "AIQ is starting, so this can't change yet. Try again in a moment.";

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Outcome {
    Ok { ok: bool },
    Err { ok: bool, message: String },
}

impl Outcome {
    fn from(r: Result<(), String>) -> Self {
        match r {
            Ok(()) => Outcome::Ok { ok: true },
            Err(message) => Outcome::Err { ok: false, message },
        }
    }
}

fn log(paths: &Paths, cmd: &str, started: Instant, result: &str) {
    let line = format!(
        "{} cmd={cmd} ms={} {result}\n",
        aiq_core::sysclock::format_rfc3339_ms(aiq_core::sysclock::SystemClock.now().utc_ms),
        started.elapsed().as_millis()
    );
    let _ = aiq_core::paths::bounded_append(&paths.data.join("home.log"), &line, LOG_MAX);
}

/// This window's starts since the core last answered (`aiq_home::keep_core`).
static CORE_TRIES: std::sync::Mutex<u32> = std::sync::Mutex::new(0);

fn read(paths: &Paths) -> Snapshot {
    let pack = BundledPack.load().expect("bundled pack is validated at build time by aiq-core's tests");
    let s = aiq_home::snapshot(paths, &pack, aiq_core::sysclock::SystemClock.now());
    let mut s = aiq_home::with_core(s, paths);
    // Home starts the core when none runs (design aiq-home-app, "Core down"), so the person never has to.
    let t = Instant::now();
    let mut tries = CORE_TRIES.lock().unwrap_or_else(|e| e.into_inner());
    match aiq_home::keep_core(&mut s, paths, &aiq_exe(), &mut tries) {
        aiq_home::StartOutcome::None => {}
        aiq_home::StartOutcome::Started => log(paths, "core_start", t, &format!("started try={}", *tries)),
        aiq_home::StartOutcome::Refused(e) => log(paths, "core_start", t, &format!("refused try={} {e}", *tries)),
    }
    s
}

/// `aiq-home.exe --start-core`: what Windows runs at sign-in. Starts the core when none runs, then exits without
/// opening a window (Home is a windowless exe, so nothing flashes).
fn start_core_only() {
    let t = Instant::now();
    let paths = Paths::from_env();
    // Signing in starts AIQ again after Quit AIQ (design presence.md, "Quit").
    aiq_core::autostart::clear_quit(&paths);
    let answered = aiq_home::core_answers(&paths, Duration::from_secs(2));
    let (state, _, outcome) = aiq_home::ensure_core(&paths, answered, &aiq_exe(), &mut 0);
    let r = match outcome {
        aiq_home::StartOutcome::None => format!("not needed state={state:?}"),
        aiq_home::StartOutcome::Started => "started".to_owned(),
        aiq_home::StartOutcome::Refused(e) => format!("refused {e}"),
    };
    log(&paths, "start_core", t, &r);
}

/// `aiq-home.exe --first-import`: what install.ps1 asks Explorer to run after a first install. Starts the core when
/// none runs, connects the AI tools it finds (`aiq install --yes`, as the installer itself did before) and waits for
/// that, starts `aiq import` (past sessions) hidden, then opens AIQ home. In that order, so AIQ home's setup finds
/// the tools connected and never writes their settings at the same time. install.ps1 never starts an AIQ exe
/// itself: Defender's ransomware ASR rule refuses a just-copied exe started by a script host (DC-041, DC-170).
fn first_import_only() {
    start_core_only();
    let paths = Paths::from_env();
    let hidden = |args: &[&str]| {
        let mut c = std::process::Command::new(aiq_exe());
        c.args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        c
    };
    if !aiq_core::control::setup_done(&paths) {
        let t = Instant::now();
        let r = hidden(&["install", "--yes"]).status();
        log(&paths, "first_connect", t, &r.map_or_else(|e| format!("error {e}"), |s| format!("exit={:?}", s.code())));
    }
    let t = Instant::now();
    let r = hidden(&["import"]).spawn();
    log(&paths, "first_import", t, if r.is_ok() { "ok" } else { "error" });
    let t = Instant::now();
    let r = std::env::current_exe().and_then(|me| std::process::Command::new(me).spawn());
    log(&paths, "first_open", t, if r.is_ok() { "ok" } else { "error" });
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn snapshot() -> Result<Snapshot, String> {
    blocking(|| {
        let t = Instant::now();
        let paths = Paths::from_env();
        let s = read(&paths);
        let r = match &s.status.error {
            Some(code) => format!("error={code}"),
            None => format!("ok read_ms={} open_ms={} core={}", s.status.read_ms, s.status.open_ms, s.status.core),
        };
        log(&paths, "snapshot", t, &r);
        if s.home.analysis.start {
            start_analysis(&paths);
        }
        s
    })
    .await
}

#[tauri::command]
async fn pause(on: bool) -> Result<Snapshot, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = control::set_paused(&paths, on, CORE_TIMEOUT);
        log(&paths, "pause", t, &format!("on={on} {}", if r.is_ok() { "ok" } else { "error" }));
        r.map_err(|e| format!("Could not change the pause setting: {e}"))?;
        Ok(read(&paths))
    })
    .await?
}

/// Team tips (Settings > Team tips): stop using them, go back to automatic, sign in once to the team's repo, refresh now, or
/// choose where the lines come from (Imran 2026-12-02): the built-in repo, another repo (`value`, an https address),
/// or a folder picked in the Windows folder picker. Sign-in runs git with its own sign-in window (Git Credential
/// Manager); AIQ never sees the sign-in. The picker runs here, in Rust: the page gets no file system access.
#[tauri::command]
async fn team_tips(app: tauri::AppHandle, action: String, value: Option<String>) -> Result<Snapshot, String> {
    let folder = if action == "choose_folder" {
        use tauri_plugin_dialog::DialogExt;
        match app.dialog().file().set_title("Choose your team tips folder").blocking_pick_folder() {
            Some(f) => Some(f.into_path().map_err(|e| e.to_string())?),
            None => return blocking(|| read(&Paths::from_env())).await, // cancelled: nothing changes
        }
    } else {
        None
    };
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let tt = aiq_core::team_tips::refresh_found;
        let r = match action.as_str() {
            "off" => aiq_core::team_tips::set_off(&paths).map(|_| "off").map_err(|e| e.to_string()),
            "auto" => aiq_core::team_tips::set_folder(&paths, None).map(|_| tt(&paths)).map_err(|e| e.to_string()),
            "sign_in" => Ok(aiq_core::team_tips::sign_in(&paths)),
            "refresh" => Ok(tt(&paths)),
            "use_built_in" => aiq_core::team_tips::set_repo(&paths, None).map(|_| tt(&paths)),
            "use_repo" => aiq_core::team_tips::set_repo(&paths, Some(value.as_deref().unwrap_or(""))).map(|_| tt(&paths)),
            "choose_folder" => {
                let f = folder.expect("picked above");
                if f.join(aiq_core::team_tips::FILE_NAME).is_file() {
                    aiq_core::team_tips::set_folder(&paths, Some(&f)).map(|_| "chosen").map_err(|e| e.to_string())
                } else {
                    Err(format!("that folder has no {}", aiq_core::team_tips::FILE_NAME))
                }
            }
            _ => Err(format!("AIQ home can't do {action}.")),
        };
        log(&paths, "team_tips", t, &format!("action={action} {}", r.as_deref().unwrap_or("error")));
        r.map_err(|e| format!("Could not change team tips: {e}"))?;
        Ok(read(&paths))
    })
    .await?
}

/// Only the settings AIQ home shows can be changed from it; the core validates the value.
fn allowed_setting(key: &str) -> bool {
    matches!(
        key,
        "daily_cap"
            | "copilot_tip_stays"
            | "copilot_tip_in_chat"
            | "tip_popup"
            | "tray_icon"
            | "tip_highlight"
            | "next_rung_tips"
            | "judge"
            | "judge_daily_tasks"
            | "copilot_mid_turn"
            | "agent_actions"
            | "live_trend"
            | "update"
            | "sync"
    ) || key.starts_with("keep_on.")
        || key.starts_with(aiq_home::PROJECT_NAME)
}

#[tauri::command]
async fn set_setting(key: String, value: String) -> Result<Outcome, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = if !allowed_setting(&key) {
            Err(format!("AIQ home can't change {key}."))
        } else {
            control::set_setting(&paths, &key, &value, CORE_TIMEOUT).map_err(|e| match e {
                ControlError::NotRunning => NOT_RUNNING.to_owned(),
                ControlError::Refused(m) => format!("Not changed: {m}"),
                ControlError::Io(m) => m,
            })
        };
        log(&paths, "set_setting", t, &format!("key={key} {}", if r.is_ok() { "ok" } else { "refused" }));
        Outcome::from(r)
    })
    .await
}

/// Delete everything. The typed word is checked here too, not only in the page (design: STRIDE, R/T).
#[tauri::command]
async fn forget_all(confirm: String) -> Result<Outcome, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = if confirm != "forget" {
            Err("Type forget to confirm.".to_owned())
        } else {
            control::forget_all(&paths, CORE_TIMEOUT).map_err(|e| match e {
                ControlError::NotRunning => NOT_RUNNING.to_owned(),
                ControlError::Refused(m) | ControlError::Io(m) => format!("Could not delete everything: {m}"),
            })
        };
        log(&paths, "forget_all", t, if r.is_ok() { "ok" } else { "refused" });
        Outcome::from(r)
    })
    .await
}

/// One task with its prompts' text, for the task detail page. None when it is no longer listed.
#[tauri::command]
async fn task(task_id: String) -> Result<Option<aiq_home::TaskDetail>, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let pack = BundledPack.load().expect("bundled pack is validated at build time by aiq-core's tests");
        let d = aiq_home::task_detail(&paths, &pack, aiq_core::sysclock::SystemClock.now(), &task_id);
        log(&paths, "task", t, if d.is_some() { "ok" } else { "not_found" });
        d
    })
    .await
}

/// Delete one prompt's text (design aiq-home-deferred-pages E1–E3). The log names the outcome only, never
/// the id's text.
#[tauri::command]
async fn forget_item(event_id: String) -> Result<Outcome, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = control::forget_item(&paths, &event_id, CORE_TIMEOUT).map_err(|e| match e {
            ControlError::NotRunning => NOT_RUNNING.to_owned(),
            ControlError::Refused(m) => format!("Not deleted: {m}."),
            ControlError::Io(m) => format!("Could not delete it: {m}"),
        });
        log(&paths, "forget_item", t, if r.is_ok() { "ok" } else { "refused" });
        Outcome::from(r)
    })
    .await
}

/// "This doesn't fit" (action `flag` with a reason) or its undo, for one kind of task's next step
/// (design coaching-from-rungs D8). Through the core when it runs, else directly in the store.
#[tauri::command]
async fn guidance_flag(
    job: String,
    task_type: String,
    move_id: String,
    action: String,
    reason: Option<String>,
) -> Result<Outcome, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r =
            control::guidance_flag(&paths, &job, &task_type, &move_id, &action, reason.as_deref(), None, CORE_TIMEOUT)
                .map_err(|e| match e {
                    ControlError::NotRunning => NOT_RUNNING.to_owned(),
                    ControlError::Refused(m) => format!("Not changed: {m}"),
                    ControlError::Io(m) => m,
                });
        log(&paths, "guidance_flag", t, &format!("action={action} {}", if r.is_ok() { "ok" } else { "refused" }));
        Outcome::from(r)
    })
    .await
}

/// "Turn back on" for a tip the person turned off.
#[tauri::command]
async fn tip_on(tip_id: String) -> Result<Outcome, String> {
    tip_switch(tip_id, "on").await
}

/// Settings' per-tip switch: turn a tip off without waiting for it to show (same record as "Don't show this again").
#[tauri::command]
async fn tip_off(tip_id: String) -> Result<Outcome, String> {
    tip_switch(tip_id, "off").await
}

async fn tip_switch(tip_id: String, answer: &'static str) -> Result<Outcome, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = control::tip_feedback(&paths, None, Some(&tip_id), answer, "home", CORE_TIMEOUT).map_err(|e| match e {
            ControlError::NotRunning => NOT_RUNNING.to_owned(),
            ControlError::Refused(m) => format!("Not changed: {m}"),
            ControlError::Io(m) => m,
        });
        log(&paths, &format!("tip_{answer}"), t, if r.is_ok() { "ok" } else { "refused" });
        Outcome::from(r)
    })
    .await
}

/// When Home last started an analysis run (ms since the epoch); 0 = not this session.
static ANALYSIS_STARTED: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Start `aiq judge --auto` hidden when the snapshot says work waits and nothing ran in the last 10 minutes
/// (design first-run-analysis): analysis begins right after setup instead of after the first prompt starts the
/// core. At most once per 10 minutes per Home; the judge's own lock keeps it to one run with the core's kicker.
fn start_analysis(paths: &Paths) {
    use std::sync::atomic::Ordering;
    let now = aiq_core::sysclock::SystemClock.now().utc_ms;
    let last = ANALYSIS_STARTED.load(Ordering::Relaxed);
    if now < last + aiq_home::START_AFTER_MS
        || ANALYSIS_STARTED.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_err()
    {
        return;
    }
    let t = Instant::now();
    let mut c = std::process::Command::new(aiq_exe());
    c.args(["judge", "--auto"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let r = c.spawn();
    log(paths, "start_analysis", t, if r.is_ok() { "ok" } else { "error" });
}

/// The `aiq` binary beside AIQ home (both live in `<data>/bin`), else `aiq` on PATH.
fn aiq_exe() -> std::path::PathBuf {
    let name = if cfg!(windows) { "aiq.exe" } else { "aiq" };
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join(name)))
        .filter(|p| p.exists())
        .unwrap_or_else(|| name.into())
}

/// What `connect_tools` did: the files `aiq install` reports it changed, or why it failed.
#[derive(Debug, Serialize)]
struct Connected {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    changed: Vec<String>,
}

/// The `Changed: <path>` lines `aiq install` ends with.
fn changed_lines(stdout: &str) -> Vec<String> {
    stdout.lines().filter_map(|l| l.strip_prefix("Changed: ")).map(str::to_string).collect()
}

/// Setup connects every tool it found (Imran, 2026-11-02): runs `aiq install --yes`, the same install the
/// CLI runs (diff, backup, self-test), so AIQ home never writes another tool's settings itself.
#[tauri::command]
async fn connect_tools() -> Result<Connected, String> {
    blocking(|| {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = match run_aiq(&["install", "--yes"]) {
            Ok((ok, out, err)) => (changed_lines(&out), (!ok).then_some(err)),
            Err(m) => (Vec::new(), Some(m)),
        };
        let (changed, why) = r;
        log(
            &paths,
            "connect_tools",
            t,
            &format!("{} changed={}", if why.is_none() { "ok" } else { "error" }, changed.len()),
        );
        Connected {
            ok: why.is_none(),
            message: why
                .map(|m| format!("AIQ couldn't connect your tools. {m} Run aiq install in a terminal to see why.")),
            changed,
        }
    })
    .await
}

/// Run the `aiq` beside AIQ home with fixed arguments, no console window and no stdin: (succeeded, stdout,
/// the last stderr line). AIQ home never edits another tool's files itself; the CLI does, with its backups.
fn run_aiq(args: &[&str]) -> Result<(bool, String, String), String> {
    let mut c = std::process::Command::new(aiq_exe());
    c.args(args).stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let o = c.output().map_err(|e| format!("Could not run aiq ({e})."))?;
    let err = String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("").to_string();
    Ok((o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned(), err))
}

/// The tools Settings can disconnect: the same names `aiq uninstall` takes.
fn disconnectable(tool: &str) -> bool {
    matches!(tool, "claude-code" | "copilot" | "vscode")
}

/// Settings' Disconnect: runs `aiq uninstall <tool> --yes`, which restores the tool's settings from AIQ's
/// backup and lists what it changed. Run setup again connects it back.
#[tauri::command]
async fn disconnect_tool(tool: String) -> Result<Connected, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        if !disconnectable(&tool) {
            return Connected {
                ok: false,
                message: Some("Not changed: AIQ doesn't know that tool.".into()),
                changed: Vec::new(),
            };
        }
        let r = run_aiq(&["uninstall", &tool, "--yes"]);
        let c = match r {
            Ok((true, out, _)) => Connected { ok: true, message: None, changed: changed_lines(&out) },
            Ok((false, out, err)) => Connected {
                ok: false,
                message: Some(format!("AIQ couldn't disconnect it. {err}")),
                changed: changed_lines(&out),
            },
            Err(m) => Connected { ok: false, message: Some(m), changed: Vec::new() },
        };
        log(&paths, "disconnect_tool", t, if c.ok { "ok" } else { "error" });
        c
    })
    .await
}

/// "Include" on Home's Set aside list: AIQ watches that folder's sessions again.
#[tauri::command]
async fn include_folder(folder: String) -> Result<Outcome, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = control::include_folder(&paths, &folder, CORE_TIMEOUT).map_err(|e| match e {
            ControlError::NotRunning => NOT_RUNNING.to_owned(),
            ControlError::Refused(m) => format!("Not changed: {m}"),
            ControlError::Io(m) => m,
        });
        log(&paths, "include_folder", t, if r.is_ok() { "ok" } else { "refused" });
        Outcome::from(r)
    })
    .await
}

/// What `judge_preview` shows: `aiq judge --dry-run`'s text, which sends nothing.
#[derive(Debug, Serialize)]
struct Preview {
    ok: bool,
    text: String,
}

/// The preview stays readable: a long task is cut, and says so.
const PREVIEW_MAX: usize = 20_000;

/// Settings' "See what would be sent": the next task exactly as the judge would get it. Nothing is sent.
#[tauri::command]
async fn judge_preview() -> Result<Preview, String> {
    blocking(|| {
        let t = Instant::now();
        let paths = Paths::from_env();
        let p = match run_aiq(&["judge", "--dry-run"]) {
            Ok((ok, out, err)) => {
                let mut text = if ok { out } else { format!("{out}{err}") };
                if text.len() > PREVIEW_MAX {
                    let cut = (0..=PREVIEW_MAX).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
                    text.truncate(cut);
                    text.push_str("\n… (cut here; run aiq judge --dry-run in a terminal to see it all)");
                }
                Preview { ok, text }
            }
            Err(m) => Preview { ok: false, text: m },
        };
        log(&paths, "judge_preview", t, if p.ok { "ok" } else { "error" });
        p
    })
    .await
}

/// Home's "Look inside" on a folder AIQ set aside: `aiq aside <folder> --json`, which reads the runs' first prompts
/// from each tool's own history with secrets removed and stores nothing. The folder goes to AIQ's own binary as
/// one argument, never through a shell. Its time is logged (home.log), so a slow folder shows.
#[tauri::command]
async fn set_aside_peek(folder: String) -> Result<serde_json::Value, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = if folder.is_empty() || folder.starts_with('-') || folder.len() > 1024 {
            Err("Not a folder.".to_string())
        } else {
            match run_aiq(&["aside", &folder, "--json"]) {
                Ok((true, out, _)) => {
                    serde_json::from_str(out.trim()).map_err(|_| "AIQ answered in a way Home can't read.".to_string())
                }
                Ok((false, out, err)) => Err(if out.trim().is_empty() { err } else { out.trim().to_string() }),
                Err(m) => Err(m),
            }
        };
        log(&paths, "set_aside_peek", t, if r.is_ok() { "ok" } else { "error" });
        r
    })
    .await?
}

/// "Is AIQ getting your prompts?": `aiq check --json`, each tool against its own history on this computer. Reads
/// only; nothing is stored or sent. Its time is logged (home.log), so a slow history read shows.
#[tauri::command]
async fn prompt_check() -> Result<serde_json::Value, String> {
    blocking(|| {
        let t = Instant::now();
        let r = check_json(&["check", "--json"]);
        log(&Paths::from_env(), "prompt_check", t, if r.is_ok() { "ok" } else { "error" });
        r
    })
    .await?
}

/// The check's Reconnect / Connect button: `aiq check --fix <tool>` (the tool's settings change the way setup
/// changes them, with AIQ's backup, then `aiq import` adds the prompts AIQ missed), then the check again.
#[tauri::command]
async fn prompt_check_fix(tool: String) -> Result<serde_json::Value, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        if !disconnectable(&tool) {
            return Err("Not changed: AIQ doesn't know that tool.".to_string());
        }
        let r = match run_aiq(&["check", "--fix", &tool]) {
            Ok((true, _, _)) => check_json(&["check", "--json"]),
            Ok((false, out, err)) => {
                Err(if err.is_empty() { out.trim().lines().last().unwrap_or("").to_string() } else { err })
            }
            Err(m) => Err(m),
        };
        log(&paths, "prompt_check_fix", t, &format!("{tool} {}", if r.is_ok() { "ok" } else { "error" }));
        r
    })
    .await?
}

/// Home's Windows Security note and explanation: `aiq security --json`, Defender's own log on this computer (events
/// naming AIQ, last 7 days) and the update check's compare of AIQ's files with the release. Reads only; nothing sent.
#[tauri::command]
async fn windows_security() -> Result<serde_json::Value, String> {
    blocking(|| {
        let t = Instant::now();
        let r = check_json(&["security", "--json"]);
        log(&Paths::from_env(), "windows_security", t, if r.is_ok() { "ok" } else { "error" });
        r
    })
    .await?
}

fn check_json(args: &[&str]) -> Result<serde_json::Value, String> {
    match run_aiq(args) {
        Ok((true, out, _)) => {
            serde_json::from_str(out.trim()).map_err(|_| "AIQ answered in a way Home can't read.".to_string())
        }
        Ok((false, out, err)) => Err(if out.trim().is_empty() { err } else { out.trim().to_string() }),
        Err(m) => Err(m),
    }
}

/// The task page's "Try now": analyze this one task now (`aiq judge --task <id>`), whatever its retry wait says.
/// Waits for the run (one or two calls, each at most 2 minutes) so the page can show the result. The id goes to
/// AIQ's own binary as one argument, never through a shell.
#[tauri::command]
async fn analyze_task(task_id: String) -> Result<Outcome, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = if task_id.is_empty() || task_id.starts_with('-') || task_id.len() > 512 {
            Err("Not a task id.".to_string())
        } else {
            match run_aiq(&["judge", "--task", &task_id]) {
                Ok((true, out, _)) if out.contains("already analyzing") => Err(out.trim().to_string()),
                Ok((true, _, _)) => Ok(()),
                Ok((false, out, err)) => Err(if err.is_empty() { out.trim().to_string() } else { err }),
                Err(m) => Err(m),
            }
        };
        log(&paths, "analyze_task", t, if r.is_ok() { "ok" } else { "error" });
        Outcome::from(r)
    })
    .await
}

/// The privacy page for alpha users (docs/privacy-and-terms.md on GitHub until it has its own address).
const PRIVACY_URL: &str = "https://github.com/imransargusingh/AIQ/blob/main/docs/privacy-and-terms.md";

/// Open the privacy page in the default browser. A fixed address only: the page can't open anything else.
#[tauri::command]
async fn open_privacy() -> Result<Outcome, String> {
    blocking(|| {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = open_url(PRIVACY_URL);
        log(&paths, "open_privacy", t, if r.is_ok() { "ok" } else { "error" });
        Outcome::from(r)
    })
    .await
}

/// First-run setup finished: AIQ home opens on Home from now on.
#[tauri::command]
async fn finish_setup() -> Result<Snapshot, String> {
    blocking(|| {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = control::finish_setup(&paths);
        log(&paths, "finish_setup", t, if r.is_ok() { "ok" } else { "error" });
        r.map_err(|e| format!("Could not save that setup is done: {e}"))?;
        Ok(read(&paths))
    })
    .await?
}

/// The tour was taken, skipped or declined (design home-tour T3): Home stops offering it.
#[tauri::command]
async fn tour_seen() -> Result<Snapshot, String> {
    blocking(|| {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = control::mark_tour_seen(&paths);
        log(&paths, "tour_seen", t, if r.is_ok() { "ok" } else { "error" });
        r.map_err(|e| format!("Could not save that the tour was seen: {e}"))?;
        Ok(read(&paths))
    })
    .await?
}

/// "Install now" (`install`) or "Go back to the previous version" (`rollback`), design auto-update U5: start
/// `upgrade.ps1`, which waits for this window to close, swaps the exes and opens AIQ home again. The window
/// closes itself right after replying, so the swap never waits on it.
#[tauri::command]
async fn run_update(app: tauri::AppHandle, action: String) -> Result<Outcome, String> {
    use aiq_core::update::{self, Action};
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        // AIQ home asks once a minute while open: "install_if_away" when its window has been in the background for
        // update::AWAY_INSTALL_MS while an update waits (design auto-update U5n), else "check_if_due". One ask starts
        // at most one run (update::home_step): an away install under "Update automatically", at most once per
        // update::AWAY_RETRY_MS, which closes Home (upgrade.ps1 reopens it minimised); otherwise a check when one is
        // due (update::home_check_due, 15 minutes), so a new release shows on Home within about 15 minutes. Two asks
        // in the same minute raced for the script's lock (laptop 2026-11-09 02:52:28Z) and the install gave up.
        // "check_on_open": a check when AIQ home opens, due 10 minutes after the last check (update::HOME_OPEN_MS).
        if action == "check_if_due" || action == "install_if_away" || action == "check_on_open" {
            let now = aiq_core::sysclock::SystemClock.now().utc_ms;
            let mode = update::stored_mode(&paths);
            let st = update::read_state(&paths);
            let step = if !update::supported(&paths) {
                update::HomeStep::Nothing
            } else if action == "check_on_open" {
                if update::home_open_check_due(now, &st, mode.as_deref()) {
                    update::HomeStep::Check
                } else {
                    update::HomeStep::Nothing
                }
            } else {
                update::home_step(&paths, now, &st, mode.as_deref(), action == "install_if_away")
            };
            let r = match step {
                update::HomeStep::Nothing => return Outcome::from(Ok(())),
                update::HomeStep::Check => update::start(&paths, Action::Check { apply: false }, None, false),
                update::HomeStep::AwayInstall => update::start(&paths, Action::Apply, Some(std::process::id()), true),
            }
            .map_err(|e| format!("Could not start: {e}."));
            let what = if step == update::HomeStep::Check { "check" } else { "install" };
            log(
                &paths,
                "run_update",
                t,
                &format!("action={action} {what} {}", if r.is_ok() { "started" } else { "refused" }),
            );
            if step == update::HomeStep::AwayInstall {
                if r.is_ok() {
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(400));
                        app.exit(0);
                    });
                } else {
                    update::cancel_reopen_minimized(&paths);
                }
            }
            return Outcome::from(r);
        }
        // "check": look for a newer release and download it without installing (the person asked, so it runs
        // even with updates off); AIQ home stays open and shows "ready to install" once the script is done.
        let check = action == "check";
        let r = match action.as_str() {
            "install" => Ok(Action::Apply),
            "rollback" => Ok(Action::Rollback),
            "check" => Ok(Action::Check { apply: false }),
            _ => Err(format!("AIQ home can't run update action {action}.")),
        }
        .and_then(|a| {
            let (wait, relaunch) = if check { (None, false) } else { (Some(std::process::id()), true) };
            update::start(&paths, a, wait, relaunch).map_err(|e| format!("Could not start: {e}."))
        });
        log(&paths, "run_update", t, &format!("action={action} {}", if r.is_ok() { "ok" } else { "refused" }));
        if r.is_ok() && !check {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(400));
                app.exit(0);
            });
        }
        Outcome::from(r)
    })
    .await
}

/// Quit AIQ (tray menu, `aiq quit`) closes AIQ home too: it looks for the flag every 2 s and exits when it appears.
fn watch_quit(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let paths = Paths::from_env();
        loop {
            std::thread::sleep(Duration::from_secs(2));
            if aiq_core::autostart::quit_set(&paths) {
                log(&paths, "quit", Instant::now(), "AIQ quit; closing");
                app.exit(0);
                return;
            }
        }
    });
}

/// A second launch of AIQ home (a shortcut, an upgrade relaunch, a script) shows the window already open and
/// exits, so the person never has two AIQ home windows. The plugin must be the first one registered.
fn show_open_window(app: &tauri::AppHandle, cwd: &str) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
    // home.log keeps the second launch's working folder: the only trace of who started it.
    log(&Paths::from_env(), "second_launch", Instant::now(), &format!("focused the open window cwd={cwd}"));
}

/// At open, connect a tool installed since setup (`aiq install --new --yes`), so a person who installs Claude Code
/// or Copilot later doesn't have to run setup again. A tool AIQ saw before, so one the person disconnected, is
/// left alone. Runs beside the window; home.log records what changed.
fn connect_new_tools() {
    std::thread::spawn(|| {
        let t = Instant::now();
        let detail = match run_aiq(&["install", "--new", "--yes"]) {
            Ok((ok, out, _)) => format!("{} changed={}", if ok { "ok" } else { "error" }, changed_lines(&out).len()),
            Err(m) => format!("error {m}"),
        };
        log(&Paths::from_env(), "connect_new_tools", t, &detail);
    });
}

/// The tools Home can open for sign-in or point to an install page: the providers AIQ analyzes through.
fn analysis_tool(tool: &str) -> Option<(&'static str, &'static str)> {
    // assume: these install pages stay put; a moved page shows the browser's 404, never a wrong action.
    match tool {
        "copilot-cli" => Some(("copilot", "https://github.com/github/copilot-cli")),
        "claude-code" => Some(("claude", "https://code.claude.com/docs/en/setup")),
        _ => None,
    }
}

/// Open the tool in a new terminal window so the person can sign in there (`/login`). A fixed command per
/// tool: the page can't run anything else. Windows only, like the install.
#[tauri::command]
async fn open_sign_in(tool: String) -> Result<Outcome, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = match analysis_tool(&tool) {
            None => Err("Not a tool AIQ analyzes through.".to_string()),
            #[cfg(windows)]
            Some((exe, _)) => std::process::Command::new("cmd")
                .args(["/c", "start", "", "cmd", "/k", exe])
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("Couldn't open a terminal ({e}). Open one and run {exe}, then /login.")),
            #[cfg(not(windows))]
            Some((exe, _)) => Err(format!("Open a terminal and run {exe}, then /login.")),
        };
        log(&paths, "open_sign_in", t, if r.is_ok() { "ok" } else { "error" });
        Outcome::from(r)
    })
    .await
}

/// Open the tool's install page in the default browser (a fixed address per tool).
#[tauri::command]
async fn open_tool_help(tool: String) -> Result<Outcome, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = match analysis_tool(&tool) {
            None => Err("Not a tool AIQ analyzes through.".to_string()),
            Some((_, url)) => open_url(url),
        };
        log(&paths, "open_tool_help", t, if r.is_ok() { "ok" } else { "error" });
        Outcome::from(r)
    })
    .await
}

/// The diagnostics file the dialog last showed, so "Save to Downloads" writes exactly what the person read, and
/// the file it last saved, so "Show in folder" can only ever open that one (the window never passes a path).
static DIAG_SHOWN: std::sync::Mutex<Option<(bool, aiq_home::diagnostics::Diagnostics)>> = std::sync::Mutex::new(None);
static DIAG_SAVED: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

fn diag_build(paths: &Paths, prompts: bool) -> Result<aiq_home::diagnostics::Diagnostics, String> {
    let pack = BundledPack.load().expect("bundled pack is validated at build time by aiq-core's tests");
    let core = aiq_home::core_answers(paths, Duration::from_millis(500));
    aiq_home::diagnostics::build(
        paths,
        &pack,
        aiq_core::sysclock::SystemClock.now(),
        aiq_home::diagnostics::Options { prompts },
        &aiq_home::diagnostics::scrub_from_env(),
        Some(core),
    )
}

/// Your data's "Save a diagnostics file": the file as it would be saved, for the dialog's preview. Nothing is saved
/// or sent.
#[tauri::command]
async fn diagnostics(prompts: bool) -> Result<aiq_home::diagnostics::Diagnostics, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let r = diag_build(&paths, prompts);
        log(&paths, "diagnostics", t, &match &r {
            Ok(d) => format!("ok prompts={prompts} tasks={} bytes={}", d.tasks, d.bytes),
            Err(e) => format!("error {e}"),
        });
        if let Ok(d) = &r {
            *DIAG_SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some((prompts, d.clone()));
        }
        r
    })
    .await?
}

#[derive(Debug, Serialize)]
struct Saved {
    ok: bool,
    /// The file's name, as the "Saved … in Downloads" line shows it.
    name: String,
    /// The folder it was saved in, as the person would read it.
    folder: String,
    message: Option<String>,
}

/// Save the file the dialog showed (built again only if it showed none with this choice) into Downloads. AIQ sends
/// it nowhere.
#[tauri::command]
async fn save_diagnostics(prompts: bool) -> Result<Saved, String> {
    blocking(move || {
        let t = Instant::now();
        let paths = Paths::from_env();
        let shown = DIAG_SHOWN.lock().unwrap_or_else(|e| e.into_inner()).take().filter(|(p, _)| *p == prompts);
        let d = match shown {
            Some((_, d)) => Ok(d),
            None => diag_build(&paths, prompts),
        };
        let dir = aiq_home::diagnostics::downloads();
        let r = d.and_then(|d| aiq_home::diagnostics::save(&dir, &d.name, &d.text).map_err(|e| e.to_string()));
        log(&paths, "save_diagnostics", t, if r.is_ok() { "ok" } else { "error" });
        match r {
            Ok(p) => {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                *DIAG_SAVED.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
                Saved { ok: true, name, folder: dir.display().to_string(), message: None }
            }
            Err(e) => Saved {
                ok: false,
                name: String::new(),
                folder: dir.display().to_string(),
                message: Some(format!("Couldn't save the file in {}. Nothing was saved. ({e})", dir.display())),
            },
        }
    })
    .await
}

/// Open the folder of the file just saved, with the file selected. Only that file: the window passes no path.
#[tauri::command]
async fn show_diagnostics() -> Result<Outcome, String> {
    blocking(|| {
        let t = Instant::now();
        let paths = Paths::from_env();
        let saved = DIAG_SAVED.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let r = match saved {
            None => Err("No diagnostics file was saved in this window yet.".to_owned()),
            Some(p) => show_file(&p),
        };
        log(&paths, "show_diagnostics", t, if r.is_ok() { "ok" } else { "error" });
        Outcome::from(r)
    })
    .await
}

fn show_file(p: &std::path::Path) -> Result<(), String> {
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg("-R").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(p.parent().unwrap_or(p)).spawn();
    r.map(|_| ()).map_err(|e| format!("Could not open the folder ({e}). The file is at {}", p.display()))
}

fn open_url(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    r.map(|_| ()).map_err(|e| format!("Could not open the browser ({e}). The page is at {url}"))
}

fn main() {
    if std::env::args().skip(1).any(|a| a == "--start-core") {
        return start_core_only();
    }
    if std::env::args().skip(1).any(|a| a == "--first-import") {
        return first_import_only();
    }
    // Opening AIQ home starts AIQ again after Quit AIQ (design presence.md, "Quit").
    aiq_core::autostart::clear_quit(&Paths::from_env());
    connect_new_tools();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, cwd| show_open_window(app, &cwd)))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            use tauri::Manager;
            // An away install closed AIQ home and upgrade.ps1 reopened it (design auto-update U5n): open minimised,
            // so it never covers what the person is doing. The "AIQ updated itself" line waits on Home.
            let now = aiq_core::sysclock::SystemClock.now().utc_ms;
            if aiq_core::update::take_reopen_minimized(&Paths::from_env(), now) {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.minimize();
                }
                log(&Paths::from_env(), "reopen", Instant::now(), "minimized after an away install");
            }
            watch_quit(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            pause,
            team_tips,
            set_setting,
            forget_all,
            task,
            forget_item,
            finish_setup,
            tour_seen,
            guidance_flag,
            tip_on,
            tip_off,
            connect_tools,
            run_update,
            disconnect_tool,
            include_folder,
            set_aside_peek,
            prompt_check,
            prompt_check_fix,
            windows_security,
            judge_preview,
            open_privacy,
            open_sign_in,
            open_tool_help,
            analyze_task,
            diagnostics,
            save_diagnostics,
            show_diagnostics
        ])
        .run(tauri::generate_context!())
        .expect("AIQ home could not start its window");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_shown_settings_can_change() {
        assert!(allowed_setting("daily_cap"));
        assert!(allowed_setting("copilot_tip_stays"));
        assert!(allowed_setting("next_rung_tips"));
        assert!(
            allowed_setting("tip_popup") && allowed_setting("copilot_tip_in_chat") && allowed_setting("tip_highlight")
        );
        assert!(allowed_setting("judge_daily_tasks"));
        assert!(allowed_setting("copilot_mid_turn"));
        assert!(allowed_setting("agent_actions"));
        assert!(allowed_setting("live_trend"));
        assert!(allowed_setting("tray_icon"));
        assert!(allowed_setting("update"));
        assert!(!allowed_setting("paused"));
        assert!(!allowed_setting("anything"));
    }

    /// Every command the window can call is in generate_handler!, build.rs and the capability file, so a new
    /// command can't be built but denied at run time (guidance_flag and tip_on were missing from both).
    #[test]
    fn handler_build_manifest_and_capability_list_the_same_commands() {
        let src = include_str!("main.rs");
        let start = src.find("generate_handler![").unwrap() + "generate_handler![".len();
        let handler: Vec<&str> =
            src[start..].split(']').next().unwrap().split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
        let build = include_str!("../build.rs");
        let cap: serde_json::Value = serde_json::from_str(include_str!("../capabilities/main.json")).unwrap();
        let all: Vec<String> =
            cap["permissions"].as_array().unwrap().iter().map(|p| p.as_str().unwrap().to_string()).collect();
        // Tauri's own permissions: only the title bar following the theme picked in Settings (theme.ts).
        let (core, perms): (Vec<String>, Vec<String>) = all.into_iter().partition(|p| p.starts_with("core:"));
        assert_eq!(core, ["core:window:allow-set-theme"], "the window may use no other Tauri permission");
        for c in &handler {
            assert!(build.contains(&format!("\"{c}\"")), "{c} missing from build.rs");
            assert!(
                perms.contains(&format!("allow-{}", c.replace('_', "-"))),
                "{c} missing from capabilities/main.json"
            );
        }
        assert_eq!(perms.len(), handler.len(), "capability file allows a command that doesn't exist");
    }

    /// The single-instance guard is registered before anything else (the plugin's own rule), so a second
    /// launch exits before it opens a window. CI's Windows job also launches the exe twice and counts processes.
    #[test]
    fn single_instance_guard_is_the_first_plugin() {
        let src = include_str!("main.rs");
        let main = &src[src.find("fn main() {").unwrap()..];
        let first = main.find(".plugin(").expect("no plugin registered");
        assert!(main[first..].starts_with(".plugin(tauri_plugin_single_instance::init("));
        assert!(first < main.find(".invoke_handler(").unwrap());
    }

    #[test]
    fn only_known_tools_can_be_disconnected() {
        assert!(disconnectable("claude-code"));
        assert!(disconnectable("copilot"));
        assert!(!disconnectable("--all"));
        assert!(disconnectable("vscode"), "AIQ's VS Code extension");
        assert!(!disconnectable("copilot-cli"));
    }

    #[test]
    fn connect_reports_only_the_changed_lines() {
        let out = "GitHub Copilot:\nAIQ will write C:\\x\\aiq.json\nUndo: aiq uninstall copilot\n\nChanged: C:\\x\\aiq.json\n";
        assert_eq!(changed_lines(out), vec![r"C:\x\aiq.json".to_string()]);
        let c = Connected { ok: true, message: None, changed: vec!["a".into()] };
        assert_eq!(serde_json::to_string(&c).unwrap(), r#"{"ok":true,"changed":["a"]}"#);
    }

    #[test]
    fn outcome_wire_shape_matches_the_ui_type() {
        assert_eq!(serde_json::to_string(&Outcome::from(Ok(()))).unwrap(), r#"{"ok":true}"#);
        assert_eq!(serde_json::to_string(&Outcome::from(Err("x".into()))).unwrap(), r#"{"ok":false,"message":"x"}"#);
    }
}
