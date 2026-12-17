//! The Copilot status line is never blank while the core answers (design presence), even when the writer is
//! busy past the renderers' wait (DC-172: Windows CI, 0.1.82 bump, the line came back "" right after `aiq show`).
use aiq_contracts::codes;
use aiq_contracts::frames::{Request, TipLineReply};
use aiq_core::counters::Counters;
use aiq_core::server::{Cmd, Dispatch, RENDER_WAIT, dispatch};
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn ask(tx: &mpsc::SyncSender<Cmd>, c: &Counters, surface: &str, session: &str) -> TipLineReply {
    let req = Request::TipLine { token: "t".into(), surface: surface.into(), session: Some(session.into()) };
    match dispatch(req, tx, c, Instant::now()) {
        Dispatch::Reply(l) => serde_json::from_str(&l).unwrap(),
        other => panic!("{other:?}"),
    }
}

fn line(r: &TipLineReply) -> &str {
    r.line_plain.as_deref().unwrap_or("")
}

/// A writer that answers each status-line request with `answer`, after `delay`.
fn writer(answer: TipLineReply, delay: Duration) -> mpsc::SyncSender<Cmd> {
    let (tx, rx) = mpsc::sync_channel::<Cmd>(8);
    std::thread::spawn(move || {
        while let Ok(cmd) = rx.recv() {
            if let Cmd::TipLine { reply, .. } = cmd {
                std::thread::sleep(delay);
                let _ = reply.send(answer.clone());
            }
        }
    });
    tx
}

fn tip(text: &str) -> TipLineReply {
    TipLineReply { line: Some(text.into()), line_plain: Some(text.into()), ..Default::default() }
}

#[test]
fn writer_late_with_nothing_shown_yet_says_connected_not_blank() {
    let c = Counters::default();
    let tx = writer(tip("never in time"), RENDER_WAIT * 4);
    let t0 = Instant::now();
    let r = ask(&tx, &c, "copilot-cli", "late-first");
    assert!(t0.elapsed() < RENDER_WAIT * 3, "answered at the wait, not after the writer");
    assert_eq!(line(&r), "AIQ: connected · tips show here as you work · more: !aiq show");
    assert!(r.line.as_deref().is_some_and(|l| l.contains("AIQ: connected")));
    assert!(r.card.is_none() && r.waiting_card_id.is_none(), "a stand-in line is never a tip");
    assert_eq!(c.get(codes::TIP_LINE_LATE), 1);
}

#[test]
fn writer_late_keeps_the_line_this_session_last_showed() {
    let c = Counters::default();
    let on_time = writer(tip("AIQ tip: Recently, you reworded the same ask"), Duration::ZERO);
    assert_eq!(line(&ask(&on_time, &c, "copilot-cli", "late-kept")), "AIQ tip: Recently, you reworded the same ask");
    let late = writer(tip("never in time"), RENDER_WAIT * 4);
    let r = ask(&late, &c, "copilot-cli", "late-kept");
    assert_eq!(line(&r), "AIQ tip: Recently, you reworded the same ask", "the line does not flicker");
    assert_eq!(c.get(codes::TIP_LINE_LATE), 1);
    // Another session's line is never borrowed.
    assert!(line(&ask(&late, &c, "copilot-cli", "late-other")).starts_with("AIQ: connected"));
}

#[test]
fn channel_full_status_line_still_answers() {
    let c = Counters::default();
    let (tx, _rx) = mpsc::sync_channel::<Cmd>(0);
    let r = ask(&tx, &c, "copilot-cli", "late-full");
    assert!(line(&r).starts_with("AIQ: connected"), "{r:?}");
    assert_eq!(c.get(codes::TIP_LINE_LATE), 1);
}

#[test]
fn writer_on_time_is_passed_through_and_not_counted() {
    let c = Counters::default();
    let tx = writer(tip("AIQ: connected · prompt received just now · more: !aiq show"), Duration::ZERO);
    let r = ask(&tx, &c, "copilot-cli", "late-none");
    assert_eq!(line(&r), "AIQ: connected · prompt received just now · more: !aiq show");
    assert_eq!(c.get(codes::TIP_LINE_LATE), 0);
}

#[test]
fn other_surfaces_get_no_stand_in_line() {
    let c = Counters::default();
    let tx = writer(tip("never in time"), RENDER_WAIT * 4);
    let r = ask(&tx, &c, "vscode", "late-vscode");
    assert_eq!(r, TipLineReply::default(), "only the Copilot status line promises a line (design presence)");
}

/// Home asks "is a core running?" every 15 s. It used to ask with a full `Status`, which runs on the writer and held
/// it for up to 18 s (2026-12-17, laptop on 0.1.103: seven status-line refreshes queued 4.5 to 15 s behind one
/// `status`). The liveness check is answered by the connection thread and never queues work for the writer.
#[test]
fn a_liveness_ping_is_answered_without_the_writer() {
    let c = Counters::default();
    let (tx, rx) = mpsc::sync_channel::<Cmd>(1); // a writer that never reads: busy for good
    let t0 = Instant::now();
    let r = dispatch(Request::Ping { token: "t".into() }, &tx, &c, Instant::now());
    assert!(t0.elapsed() < RENDER_WAIT, "answered at once, not after a wait");
    match r {
        Dispatch::Reply(l) => assert!(l.contains("\"ok\":true"), "{l}"),
        other => panic!("{other:?}"),
    }
    assert!(rx.try_recv().is_err(), "nothing was queued for the writer");
}
