//! The core's icon next to the Windows clock (design `docs/design/presence.md`): reads the facts for
//! `aiq_tray::view` and acts on the menu. The Win32 side is `aiq_tray::run`, on its own thread in the core.
//! Off Windows only `facts` is built (and tested); nothing is shown.
#![cfg_attr(not(windows), allow(dead_code))]
use aiq_core::paths::Paths;
use aiq_core::presence;
use aiq_tray::{Facts, Note};

/// The tools whose prompts reach AIQ, by the names people know them by.
fn connected() -> Vec<String> {
    aiq_core::tools::found()
        .iter()
        .filter(|t| t.hooked)
        .map(|t| match t.tool {
            "claude-code" => "Claude Code".to_owned(),
            "copilot" => "Copilot".to_owned(),
            "vscode" => "VS Code".to_owned(),
            other => other.to_owned(),
        })
        .collect()
}

/// Every fact the icon shows. Best-effort: an unreadable source reads as "nothing to say", never as a warning.
/// `security`: Windows Security stopped or flagged AIQ in the last 7 days (read less often, `SECURITY_EVERY`).
pub fn facts(paths: &Paths, security: bool) -> Facts {
    let now = aiq_domain::clock::Clock::now(&aiq_core::sysclock::SystemClock);
    let store = aiq_store::Store::open_read_only(&paths.db()).ok();
    let setting = |k: &str| store.as_ref().and_then(|s| s.setting(k).ok().flatten());
    let last_prompt = store
        .as_ref()
        .and_then(|s| s.newest_prompt_by_surface().ok())
        .and_then(|v| v.into_iter().map(|(_, ms)| ms).max())
        .map(|ms| presence::ago_words(ms, now));
    // A tip delivered in the last day and not opened yet.
    let tip_waiting = store.as_ref().is_some_and(|s| {
        let fresh = s.last_delivery_ms().ok().flatten().is_some_and(|t| now.utc_ms - t < 24 * 3_600_000);
        fresh && s.last_delivered_card_id().ok().flatten().is_some_and(|id| !s.opened(&id).unwrap_or(true))
    });
    let mode = setting(aiq_core::update::SETTING_UPDATE);
    let update = presence::waiting_update(&aiq_core::update::read_state(paths), mode.as_deref()).map(|w| w.version);
    Facts {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        connected: connected(),
        last_prompt,
        tip_waiting,
        gap: presence::any_gap_words(&presence::read_gaps(paths, now.utc_ms), now),
        paused: paths.pause_flag().exists() || setting(aiq_core::service::SETTING_PAUSED).as_deref() == Some("true"),
        update,
        hidden: setting(aiq_core::service::SETTING_TRAY_ICON).as_deref() == Some("off"),
        security,
    }
}

/// Windows Security's report, and the notification it calls for: AIQ home flagged since the last one shown.
fn security(paths: &Paths) -> (bool, Option<Note>) {
    let r = crate::security::gather(paths);
    let note = crate::security::home_note_due(paths, &r).then(|| {
        crate::security::mark_home_note_shown(paths, &r);
        tracing::info!(at_ms = r.home_flagged_ms, "core.tray_security_note");
        aiq_tray::security_note()
    });
    (r.any(), note)
}

/// The install page's answers, in the browser, through Explorer (AIQ home may be the file Windows stopped).
fn about_security() -> std::io::Result<()> {
    std::process::Command::new("explorer.exe").arg(aiq_tray::SECURITY_URL).spawn().map(|_| ())
}

/// The check's result in the icon's words: per tool, the prompts that never arrived.
fn check_note(paths: &Paths) -> Note {
    let f = crate::check::gather_and_record(paths);
    let name = |fam: &str| if fam == "claude-code" { "Claude Code" } else { "Copilot" };
    let missing: Vec<(String, u32)> = f.missed.iter().map(|(fam, m)| (name(fam).to_owned(), m.prompts)).collect();
    aiq_tray::check_note(&missing)
}

/// AIQ home, started from the same folder as this exe (the core never starts it through a script host).
fn open_home() -> std::io::Result<()> {
    let exe = std::env::current_exe()?.with_file_name(if cfg!(windows) { "aiq-home.exe" } else { "aiq-home" });
    std::process::Command::new(exe).spawn().map(|_| ())
}

/// Show the icon on its own thread. Windows only; a no-op elsewhere.
pub fn start_background(paths: Paths) {
    #[cfg(windows)]
    std::thread::spawn(move || win::run(paths));
    #[cfg(not(windows))]
    let _ = paths;
}

#[cfg(windows)]
mod win {
    use super::{Paths, about_security, check_note, facts, open_home, security};
    use aiq_tray::{Action, Note, View};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    /// How often the facts are read again (two small files and three store reads). A menu choice reads them at once.
    const FACTS_EVERY: Duration = Duration::from_secs(30);
    /// How often Defender's log is read (one `wevtutil` run).
    const SECURITY_EVERY: Duration = Duration::from_secs(600);
    const CONTROL_TIMEOUT: Duration = Duration::from_secs(3);

    struct Shared {
        note: Option<Note>,
        stale: bool,
    }

    pub fn run(paths: Paths) {
        let shared = Arc::new(Mutex::new(Shared { note: None, stale: true }));
        let (src_paths, src_shared) = (paths.clone(), shared.clone());
        let mut cached: Option<(Instant, View)> = None;
        let mut sec: Option<(Instant, bool)> = None;
        let source = move || {
            let (stale, mut note) = {
                let mut s = src_shared.lock().unwrap_or_else(|e| e.into_inner());
                (std::mem::take(&mut s.stale), s.note.take())
            };
            let mut due = stale || cached.as_ref().is_none_or(|(at, _)| at.elapsed() >= FACTS_EVERY);
            if sec.as_ref().is_none_or(|(at, _)| at.elapsed() >= SECURITY_EVERY) {
                let (any, n) = security(&src_paths);
                sec = Some((Instant::now(), any));
                note = note.or(n);
                due = true;
            }
            if due {
                let any = sec.as_ref().is_some_and(|(_, a)| *a);
                cached = Some((Instant::now(), aiq_tray::view(&facts(&src_paths, any))));
            }
            (cached.as_ref().map(|(_, v)| v.clone()).expect("set above"), note)
        };
        let act = move |a: Action| {
            let (paths, shared) = (paths.clone(), shared.clone());
            // Off the icon's thread: the check reads a week of history, and the core answers its own socket.
            std::thread::spawn(move || {
                let started = Instant::now();
                let ok = match a {
                    Action::OpenHome => open_home().is_ok(),
                    Action::AboutSecurity => about_security().is_ok(),
                    Action::RunCheck => {
                        let n = check_note(&paths);
                        shared.lock().unwrap_or_else(|e| e.into_inner()).note = Some(n);
                        true
                    }
                    Action::Pause | Action::Resume => {
                        aiq_core::control::set_paused(&paths, a == Action::Pause, CONTROL_TIMEOUT).is_ok()
                    }
                    Action::Hide => aiq_core::control::set_setting(
                        &paths,
                        aiq_core::service::SETTING_TRAY_ICON,
                        "off",
                        CONTROL_TIMEOUT,
                    )
                    .is_ok(),
                    // The core stops itself cleanly and exits this process (`Dispatch::Quit`). Still here two
                    // seconds later means it could not be asked: mark AIQ quit and end it, as the icon is gone.
                    Action::Quit => {
                        let r = aiq_core::control::quit(&paths, CONTROL_TIMEOUT);
                        std::thread::sleep(Duration::from_secs(2));
                        tracing::warn!(reply = ?r, "core.tray_quit_direct");
                        let _ = aiq_core::autostart::mark_quit(&paths);
                        std::process::exit(0);
                    }
                };
                shared.lock().unwrap_or_else(|e| e.into_inner()).stale = true;
                tracing::info!(action = ?a, ok, ms = started.elapsed().as_millis() as u64, "core.tray_action");
            });
        };
        tracing::info!("core.tray_start");
        aiq_tray::run(source, act);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_from_an_empty_folder_say_nothing_alarming() {
        let d = tempfile::tempdir().unwrap();
        let paths = Paths::at(d.path());
        let f = facts(&paths, false);
        assert_eq!(f.gap, None);
        assert!(!f.paused && !f.tip_waiting && !f.hidden);
        assert_eq!(f.update, None);
        assert_eq!(f.last_prompt, None);
        assert_eq!(aiq_tray::view(&f).look, aiq_tray::Look::Connected);
    }

    #[test]
    fn a_fresh_gap_file_and_the_pause_flag_show_on_the_icon() {
        let d = tempfile::tempdir().unwrap();
        let paths = Paths::at(d.path());
        let now = chrono::Utc::now().timestamp_millis();
        let g = presence::Gaps {
            checked_ms: now,
            missing: [("copilot-cli".to_owned(), presence::Gap { prompts: 2, last_ms: now - 60_000 })].into(),
        };
        presence::write_gaps(&paths, &g).unwrap();
        std::fs::write(paths.pause_flag(), b"").unwrap();
        let f = facts(&paths, false);
        assert!(f.gap.as_deref().unwrap().starts_with("some prompts from Copilot didn't arrive"), "{:?}", f.gap);
        assert!(f.paused);
        assert_eq!(aiq_tray::view(&f).look, aiq_tray::Look::Gap, "a gap outranks paused");
    }
}
