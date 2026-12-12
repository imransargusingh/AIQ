//! "Is AIQ here?" (Imran 2026-12-04, design presence): Copilot CLI's status line is never blank while AIQ runs, a
//! fresh prompt gap comes before the trend but never before a tip, and Claude Code says AIQ is here once per session
//! at its first turn end with no tip or milestone.
use aiq_contracts::event::{EventBody, EventV1, PromptPayload, SCHEMA, StopPayload};
use aiq_core::counters::Counters;
use aiq_core::pack::BundledPack;
use aiq_core::presence::{Gap, Gaps, Waiting};
use aiq_core::server::tip_line_reply;
use aiq_core::service::{Service, TipLineOut};
use aiq_core::sysclock::format_rfc3339_ms;
use aiq_domain::PackSource;
use aiq_domain::clock::{Clock, Now};
use aiq_store::Store;
use std::sync::{Arc, Mutex};
use tempfile::TempDir;

const MIN: i64 = 60_000;
const T0: i64 = 1_796_385_600_000; // 2026-12-04 12:00 UTC

#[derive(Clone)]
struct Clk(Arc<Mutex<i64>>);
impl Clock for Clk {
    fn now(&self) -> Now {
        Now { utc_ms: *self.0.lock().unwrap(), offset_min: 0 }
    }
}

struct H {
    _d: TempDir,
    clock: Clk,
    svc: Service<Clk>,
    n: u64,
}

impl H {
    fn new() -> Self {
        let d = TempDir::new().unwrap();
        let clock = Clk(Arc::new(Mutex::new(T0)));
        let svc = Service::new(
            Store::open(&d.path().join("aiq.db")).unwrap(),
            BundledPack.load().unwrap(),
            clock.clone(),
            Arc::new(Counters::default()),
        )
        .unwrap();
        let mut h = Self { _d: d, clock, svc, n: 0 };
        h.svc.set("next_rung_tips", "off").unwrap();
        h.svc.set("live_trend", "off").unwrap();
        h
    }
    fn now(&self) -> i64 {
        *self.clock.0.lock().unwrap()
    }
    fn advance(&self, ms: i64) {
        *self.clock.0.lock().unwrap() += ms;
    }
    fn ev(&mut self, surface: &str, session: &str, body: EventBody) -> EventV1 {
        self.n += 1;
        EventV1 {
            schema: SCHEMA.into(),
            event_id: format!("{:013}-{:06}", self.now(), self.n),
            surface: surface.into(),
            surface_session_id: session.into(),
            seq: None,
            ts: format_rfc3339_ms(self.now()),
            collector_version: "test".into(),
            cwd: None,
            projects: false,
            transcript: None,
            body,
        }
    }
    fn prompt(&mut self, surface: &str, session: &str) {
        let text = "fix the failing parser test and run the suite";
        let body = EventBody::Prompt(PromptPayload {
            text: Some(text.into()),
            chars: text.len() as u64,
            prompt_id: Some(format!("p{}", self.n + 1)),
            truncated: false,
        });
        let e = self.ev(surface, session, body);
        self.svc.ingest(&e, None);
    }
    fn stop(&mut self, surface: &str, session: &str) -> EventV1 {
        self.ev(surface, session, EventBody::Stop(StopPayload { stop_hook_active: false, prompt_id: None }))
    }
    fn line(&mut self, session: &str, waiting: Option<Waiting>, gaps: &Gaps) -> Option<TipLineOut> {
        let out = self.svc.tip_line("copilot-cli", Some(session));
        self.svc.with_presence(out, "copilot-cli", Some(session), waiting, gaps)
    }
}

fn gap(family: &str, last_ms: i64) -> Gaps {
    Gaps { checked_ms: last_ms, missing: [(family.to_owned(), Gap { prompts: 2, last_ms })].into() }
}

#[test]
fn the_copilot_status_line_is_never_blank_while_the_core_answers() {
    let mut h = H::new();
    let none = Gaps::default();
    assert_eq!(
        h.line("cp", None, &none),
        Some(TipLineOut::Presence("AIQ: connected · tips show here as you work · more: !aiq show".into())),
        "before any prompt: today this was no line at all"
    );
    h.prompt("copilot-cli", "cp");
    h.advance(4 * MIN);
    assert_eq!(
        h.line("cp", None, &none),
        Some(TipLineOut::Presence("AIQ: connected · prompt received 4 min ago · more: !aiq show".into()))
    );
    let w = Some(Waiting { version: "0.1.82".into(), auto: true });
    assert_eq!(
        h.line("cp", w, &none),
        Some(TipLineOut::Presence("AIQ: connected · 0.1.82 installs when you step away · more: !aiq show".into()))
    );
    h.svc.set("paused", "true").unwrap();
    assert!(matches!(h.line("cp", None, &none), Some(TipLineOut::Presence(p)) if p.starts_with("AIQ: paused")));
}

#[test]
fn a_fresh_gap_comes_before_the_trend_and_renders_orange_never_yellow() {
    let mut h = H::new();
    h.prompt("copilot-cli", "cp");
    let g = gap("copilot-cli", h.now() - 30 * MIN);
    let out = h.line("cp", None, &g);
    let Some(TipLineOut::Gap(text)) = out.clone() else { panic!("{out:?}") };
    assert!(text.contains("Copilot didn't arrive") && text.ends_with("!aiq show"), "{text}");
    let r = tip_line_reply(out, false, None);
    assert!(r.line.as_deref().unwrap().starts_with("\u{1b}[38;5;208m"), "orange: {:?}", r.line);
    assert_eq!(r.presence.as_deref(), Some(text.as_str()));
    assert!(r.card.is_none() && r.waiting_card_id.is_none(), "never counted as a tip");
    // Claude Code's gap is not said on Copilot's line.
    assert!(matches!(h.line("cp", None, &gap("claude-code", h.now())), Some(TipLineOut::Presence(_))));
}

#[test]
fn a_tip_milestone_or_notice_is_never_replaced() {
    let mut h = H::new();
    for kept in [TipLineOut::Waiting("c1".into()), TipLineOut::Milestone("m".into()), TipLineOut::Notice("n".into())] {
        let g = gap("copilot-cli", h.now());
        assert_eq!(h.svc.with_presence(Some(kept.clone()), "copilot-cli", Some("cp"), None, &g), Some(kept));
    }
}

#[test]
fn other_surfaces_get_nothing_new() {
    let mut h = H::new();
    assert_eq!(h.svc.with_presence(None, "vscode", Some("v"), None, &Gaps::default()), None);
    assert_eq!(h.svc.with_presence(None, "claude-code", Some("c"), None, &Gaps::default()), None);
}

#[test]
fn claude_code_says_aiq_is_here_once_per_session_and_again_if_it_never_printed() {
    let mut h = H::new();
    let none = Gaps::default();
    h.prompt("claude-code", "cc");
    let e = h.stop("claude-code", "cc");
    let n = h.svc.greet_note(&e, None, &none).expect("first turn end");
    assert_eq!(n.text, "AIQ: connected for this session · tips show here when there's a next step · more: aiq show");
    assert!(!n.attention);
    assert!(h.svc.greet_note(&e, None, &none).is_none(), "once per session");
    h.svc.unclaim_note(&n);
    assert!(h.svc.greet_note(&e, None, &none).is_some(), "the hook's wait ran out: said at the next turn end");
    let other = h.stop("claude-code", "cc2");
    let g = gap("claude-code", h.now());
    let n2 = h.svc.greet_note(&other, None, &g).expect("new session");
    assert!(
        n2.attention && n2.text.contains("Claude Code didn't arrive") && n2.text.ends_with("aiq show"),
        "{}",
        n2.text
    );
}

#[test]
fn claude_code_line_is_not_said_for_copilot_while_paused_or_mid_stop_hook() {
    let mut h = H::new();
    let none = Gaps::default();
    let cp = h.stop("copilot-cli", "cp");
    assert!(h.svc.greet_note(&cp, None, &none).is_none());
    let mut active = h.stop("claude-code", "cc");
    active.body = EventBody::Stop(StopPayload { stop_hook_active: true, prompt_id: None });
    assert!(h.svc.greet_note(&active, None, &none).is_none());
    h.svc.set("paused", "true").unwrap();
    let e = h.stop("claude-code", "cc");
    assert!(h.svc.greet_note(&e, None, &none).is_none());
}

/// main 7d5ed16, linux CI, 2026-12-12: a session's first turn end printed nothing, and the hook logged `no-card`, the
/// same word as "nothing to say". The core had taken the request after the hook's 30 ms wait, so it held the line
/// back for the next turn end, by design. The reply now says `late`, so the hook logs a slow core as such, and the
/// line still comes at the next turn end.
#[test]
fn a_turn_end_taken_after_the_hooks_wait_says_late_and_keeps_the_line_for_the_next() {
    let mut h = H::new();
    let d = TempDir::new().unwrap();
    let paths = aiq_core::paths::Paths::at(d.path());
    h.prompt("claude-code", "cc");
    let e = h.stop("claude-code", "cc");
    let ask = |h: &mut H, received: std::time::Instant| {
        let (tx, rx) = std::sync::mpsc::channel();
        aiq_core::server::answer_take_card(&mut h.svc, &paths, &e, None, received, 30, tx);
        rx.recv().unwrap()
    };
    let late = ask(&mut h, std::time::Instant::now() - std::time::Duration::from_millis(200));
    assert!(late.late && late.card.is_none() && late.note.is_none(), "{late:?}");
    let next = ask(&mut h, std::time::Instant::now());
    assert!(!next.late, "{next:?}");
    assert!(next.note.as_deref().is_some_and(|n| n.starts_with("AIQ: connected for this session")), "{next:?}");
}
