//! The person's controls, shared by the `aiq` CLI and AIQ home: ask the running core, pause, change a
//! setting, delete everything. One definition, so both front ends behave the same.
use crate::ipc;
use crate::paths::Paths;
use aiq_contracts::frames::{OkReply, Request};
use std::time::Duration;

/// Send one request to the running core and return its reply line. None when the core is not reachable.
pub fn ask(paths: &Paths, timeout: Duration, req: impl FnOnce(String) -> Request) -> Option<String> {
    let token = ipc::read_token(paths)?;
    let frame = serde_json::to_string(&req(token)).ok()?;
    ipc::request(paths, &frame, true, timeout).ok().flatten()
}

/// A core is running and answers within `timeout`. Asks with `Ping`, which the core answers without its writer; an
/// older core (before 0.1.104) does not know `Ping` and sends nothing back, so it is asked for `Status` once more.
pub fn core_answers(paths: &Paths, timeout: Duration) -> bool {
    ask(paths, timeout, |token| Request::Ping { token }).is_some()
        || ask(paths, timeout, |token| Request::Status { token }).is_some()
}

/// Paused is the flag file: hooks and the status line read it without the core.
pub fn is_paused(paths: &Paths) -> bool {
    paths.pause_flag().exists()
}

/// Pause or resume. The flag file is the switch: the core reads it at every event (DC-185), so the change holds
/// even when the ask below never reaches the core.
pub fn set_paused(paths: &Paths, on: bool, timeout: Duration) -> std::io::Result<()> {
    let _ = paths.ensure_dirs();
    if on {
        crate::paths::write_user_only(&paths.pause_flag(), b"paused\n")?;
    } else {
        match std::fs::remove_file(paths.pause_flag()) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    let value = if on { "true" } else { "false" };
    let _ = ask(paths, timeout, |token| Request::Setting { token, key: "paused".into(), value: value.into() });
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlError {
    /// The core is not running, so a change that only the core may write cannot be made.
    NotRunning,
    /// The core refused, with its reason.
    Refused(String),
    /// A local file operation failed.
    Io(String),
}

fn ok_reply(line: Option<String>) -> Result<(), ControlError> {
    match line.and_then(|l| serde_json::from_str::<OkReply>(&l).ok()) {
        Some(OkReply { ok: true, .. }) => Ok(()),
        Some(OkReply { message, .. }) => Err(ControlError::Refused(message.unwrap_or_default())),
        None => Err(ControlError::NotRunning),
    }
}

/// Change a setting through the core (the only writer). The core validates the value.
pub fn set_setting(paths: &Paths, key: &str, value: &str, timeout: Duration) -> Result<(), ControlError> {
    ok_reply(ask(paths, timeout, |token| Request::Setting { token, key: key.into(), value: value.into() }))
}

/// "Include them" (AIQ home's Set aside list, `aiq include`): a folder AIQ set aside as automated is the
/// person's own work. Through the core only, as it holds the set-aside list in memory.
pub fn include_folder(paths: &Paths, folder: &str, timeout: Duration) -> Result<(), ControlError> {
    ok_reply(ask(paths, timeout, |token| Request::IncludeFolder { token, folder: folder.into() }))
}

/// Delete everything AIQ stored: through the core when it runs, else by deleting the files.
pub fn forget_all(paths: &Paths, timeout: Duration) -> Result<(), ControlError> {
    match ok_reply(ask(paths, timeout, |token| Request::Forget { token })) {
        Err(ControlError::NotRunning) => {
            crate::server::forget_files(paths).map_err(|e| ControlError::Io(e.to_string()))
        }
        other => other,
    }
}

/// "Quit AIQ": the core stops and stays stopped until sign-in or AIQ home (design presence.md, "Quit"). When no core
/// runs, the flag alone keeps a prompt's hook from starting one.
pub fn quit(paths: &Paths, timeout: Duration) -> Result<(), ControlError> {
    match ok_reply(ask(paths, timeout, |token| Request::Quit { token })) {
        Err(ControlError::NotRunning) => {
            crate::autostart::mark_quit(paths).map_err(|e| ControlError::Io(e.to_string()))
        }
        other => other,
    }
}

/// Delete one prompt's text (design aiq-home-deferred-pages E3): through the core when it runs, because it
/// also holds the text in memory; else directly in the store, as nobody else writes while the core is down.
pub fn forget_item(paths: &Paths, event_id: &str, timeout: Duration) -> Result<(), ControlError> {
    match ok_reply(ask(paths, timeout, |token| Request::ForgetItem { token, event_id: event_id.into() })) {
        Err(ControlError::NotRunning) => {
            let db = paths.db();
            if !db.exists() {
                return Err(ControlError::Refused("that item has no stored text to delete".into()));
            }
            let mut store = aiq_store::Store::open(&db).map_err(|e| ControlError::Io(e.to_string()))?;
            match store.forget_content(event_id) {
                Ok(true) => {
                    // And out of the change files sync keeps on disk (DC-130).
                    crate::sync::scrub(&store, paths);
                    Ok(())
                }
                Ok(false) => Err(ControlError::Refused("that item has no stored text to delete".into())),
                Err(e) => Err(ControlError::Io(e.to_string())),
            }
        }
        other => other,
    }
}

/// AIQ home's first-run setup finished.
pub fn setup_done(paths: &Paths) -> bool {
    paths.setup_flag().exists()
}

pub fn finish_setup(paths: &Paths) -> std::io::Result<()> {
    paths.ensure_dirs()?;
    crate::paths::write_user_only(&paths.setup_flag(), b"done\n")
}

/// AIQ home's tour was taken, skipped or declined once.
pub fn tour_seen(paths: &Paths) -> bool {
    paths.tour_flag().exists()
}

pub fn mark_tour_seen(paths: &Paths) -> std::io::Result<()> {
    paths.ensure_dirs()?;
    crate::paths::write_user_only(&paths.tour_flag(), b"seen\n")
}

/// Record the person's answer to a tip (coaching-from-rungs D8): through the core when it runs, else
/// directly in the store, as nobody else writes while the core is down.
pub fn tip_feedback(
    paths: &Paths,
    card_id: Option<&str>,
    tip_id: Option<&str>,
    answer: &str,
    surface: &str,
    timeout: Duration,
) -> Result<(), ControlError> {
    let req = |token| Request::TipFeedback {
        token,
        card_id: card_id.map(str::to_owned),
        tip_id: tip_id.map(str::to_owned),
        answer: answer.into(),
        surface: surface.into(),
    };
    match ok_reply(ask(paths, timeout, req)) {
        Err(ControlError::NotRunning) => {
            let store = direct_store(paths)?;
            crate::coaching::record_feedback(&store, card_id, tip_id, answer, surface, now_ms())
                .map(|_| ())
                .map_err(ControlError::Refused)
        }
        other => other,
    }
}

/// "This doesn't fit" (`flag`) or its undo, through the core when it runs, else directly in the store.
#[allow(clippy::too_many_arguments)]
pub fn guidance_flag(
    paths: &Paths,
    job: &str,
    task_type: &str,
    move_id: &str,
    action: &str,
    reason: Option<&str>,
    note: Option<&str>,
    timeout: Duration,
) -> Result<(), ControlError> {
    let req = |token| Request::GuidanceFlag {
        token,
        job: job.into(),
        task_type: task_type.into(),
        move_id: move_id.into(),
        action: action.into(),
        reason: reason.map(str::to_owned),
        note: note.map(str::to_owned),
    };
    match ok_reply(ask(paths, timeout, req)) {
        Err(ControlError::NotRunning) => {
            let store = direct_store(paths)?;
            let pack = crate::pack::parse(crate::pack::BUNDLED_TOML).map_err(ControlError::Io)?;
            crate::coaching::record_flag(&store, &pack, job, task_type, move_id, action, reason, note, now_ms())
                .map_err(ControlError::Refused)
        }
        other => other,
    }
}

fn direct_store(paths: &Paths) -> Result<aiq_store::Store, ControlError> {
    if !paths.db().exists() {
        return Err(ControlError::Refused("AIQ has no data yet".into()));
    }
    aiq_store::Store::open(&paths.db()).map_err(|e| ControlError::Io(e.to_string()))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_flag_round_trip_without_core() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::at(d.path());
        assert!(!is_paused(&p));
        set_paused(&p, true, Duration::from_millis(50)).unwrap();
        assert!(is_paused(&p));
        set_paused(&p, false, Duration::from_millis(50)).unwrap();
        set_paused(&p, false, Duration::from_millis(50)).unwrap();
        assert!(!is_paused(&p));
    }

    #[test]
    fn setting_without_core_is_not_running() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::at(d.path());
        assert_eq!(set_setting(&p, "daily_cap", "3", Duration::from_millis(50)), Err(ControlError::NotRunning));
    }

    #[test]
    fn setup_flag_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::at(&d.path().join("fresh"));
        assert!(!setup_done(&p));
        finish_setup(&p).unwrap();
        assert!(setup_done(&p));
    }

    #[test]
    fn tour_flag_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::at(&d.path().join("fresh"));
        assert!(!tour_seen(&p));
        mark_tour_seen(&p).unwrap();
        assert!(tour_seen(&p));
    }

    #[test]
    fn forget_item_without_core_deletes_in_the_store() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::at(d.path());
        assert!(matches!(forget_item(&p, "e1", Duration::from_millis(50)), Err(ControlError::Refused(_))));
        let s = aiq_store::Store::open(&p.db()).unwrap();
        s.raw()
            .execute_batch(
                "INSERT INTO surface_session (surface, surface_session_id, first_seen_utc_ms) VALUES ('claude-code', 's', 0);
                 INSERT INTO event (event_id, surface, surface_session_id, kind, ts_utc_ms, received_utc_ms, prompt_id, trace_id,
                   collector_version, prompt_chars, payload_meta) VALUES ('e1', 'claude-code', 's', 'prompt', 1, 1, 'p1', NULL, 't', 5, '{\"has_text\":1}');
                 INSERT INTO content (event_id, text) VALUES ('e1', 'hello');",
            )
            .unwrap();
        drop(s);
        forget_item(&p, "e1", Duration::from_millis(50)).unwrap();
        let s = aiq_store::Store::open(&p.db()).unwrap();
        let n: i64 = s.raw().query_row("SELECT count(*) FROM content", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
        assert!(matches!(forget_item(&p, "e1", Duration::from_millis(50)), Err(ControlError::Refused(_))));
    }

    #[test]
    fn forget_without_core_deletes_files() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::at(d.path());
        p.ensure_dirs().unwrap();
        std::fs::write(p.spool(), "x\n").unwrap();
        crate::spool::append_frame(&p.spool_dir(), "e1", "x", crate::spool::MAX_SPOOL_BYTES).unwrap();
        forget_all(&p, Duration::from_millis(50)).unwrap();
        assert!(!p.spool().exists() && !p.spool_dir().exists());
    }
}
