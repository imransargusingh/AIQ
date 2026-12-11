//! Next-rung tips end to end in the core (design coaching-from-rungs, test plan "Integration (core)"):
//! a live first prompt that looks like a coachable kind of task gets one pack-written card at that turn's end,
//! under the existing budget, the person's answers and AIQ's own self-check.
use aiq_contracts::event::{EventBody, EventV1, PromptPayload, SCHEMA, StopPayload};
use aiq_core::counters::Counters;
use aiq_core::pack::BundledPack;
use aiq_core::service::{Service, TipLineOut};
use aiq_core::sysclock::format_rfc3339_ms;
use aiq_domain::PackSource;
use aiq_domain::clock::{Clock, Now};
use aiq_store::{CheckRow, CheckRunRow, JudgmentRow, Store, TypeGuessRow};
use std::sync::{Arc, Mutex};
use tempfile::TempDir;

#[path = "support/judged.rs"]
mod judged;
use judged::judgment;

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;
const T0: i64 = 1_793_448_000_000;

#[derive(Clone)]
struct Clk(Arc<Mutex<i64>>);
impl Clock for Clk {
    fn now(&self) -> Now {
        Now { utc_ms: *self.0.lock().unwrap(), offset_min: 0 }
    }
}

struct H {
    _d: TempDir,
    path: std::path::PathBuf,
    clock: Clk,
    svc: Service<Clk>,
    n: u64,
}

const PAST: [&str; 3] = [
    "write unit tests for the parser module covering empty input and bad tokens",
    "write unit tests for the config loader covering empty input and missing keys",
    "write unit tests for the parser errors covering empty input",
];
const NEW: &str = "write unit tests for the lexer module covering empty input";

impl H {
    fn new() -> Self {
        let d = TempDir::new().unwrap();
        let path = d.path().join("aiq.db");
        let clock = Clk(Arc::new(Mutex::new(T0)));
        let svc = Service::new(
            Store::open(&path).unwrap(),
            BundledPack.load().unwrap(),
            clock.clone(),
            Arc::new(Counters::default()),
        )
        .unwrap();
        Self { _d: d, path, clock, svc, n: 0 }
    }
    fn advance(&self, ms: i64) {
        *self.clock.0.lock().unwrap() += ms;
    }
    fn now(&self) -> i64 {
        *self.clock.0.lock().unwrap()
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
    /// A prompt; returns its event id (a live task's id when it is the task's first prompt).
    fn prompt(&mut self, surface: &str, session: &str, text: &str) -> String {
        self.advance(MIN);
        let body = EventBody::Prompt(PromptPayload {
            text: Some(text.into()),
            chars: text.len() as u64,
            prompt_id: Some(format!("p{}", self.n + 1)),
            truncated: false,
        });
        let e = self.ev(surface, session, body);
        self.svc.ingest(&e, None);
        e.event_id
    }
    /// Copilot CLI: agentStop is an ingest; the status line then delivers.
    fn cp_turn_end(&mut self, session: &str) -> Option<TipLineOut> {
        let body = EventBody::Stop(StopPayload { stop_hook_active: false, prompt_id: None });
        let e = self.ev("copilot-cli", session, body);
        self.svc.ingest(&e, None);
        self.svc.tip_line("copilot-cli", Some(session))
    }
    fn judge(&self, task_id: &str, task_type: &str) {
        let s = Store::open(&self.path).unwrap();
        s.insert_judgment(&judgment(task_id, task_type)).unwrap();
    }
    /// Three judged past "Writing tests" tasks, each its own task (2 h apart), then 2 h of quiet.
    fn seed(&mut self) -> Vec<String> {
        let mut ids = vec![];
        for (i, t) in PAST.iter().enumerate() {
            let id = self.prompt("copilot-cli", &format!("old{i}"), t);
            self.judge(&id, "tests");
            ids.push(id);
            self.advance(2 * HOUR);
        }
        ids
    }
    fn decisions(&mut self) -> Vec<(String, String, u64)> {
        self.svc.status().decisions
    }
    /// The core stops and starts again on the same store (an update, a sign-out): what it knew in memory is gone.
    fn restart(&mut self) {
        self.svc = Service::new(
            Store::open(&self.path).unwrap(),
            BundledPack.load().unwrap(),
            self.clock.clone(),
            Arc::new(Counters::default()),
        )
        .unwrap();
    }
    /// Tasks the tip side started, in order: each has a row on the tip path under its first prompt's id.
    fn live_tasks(&self) -> Vec<String> {
        let mut ids: Vec<String> = vec![];
        for s in Store::open(&self.path).unwrap().tip_steps_since(0).unwrap() {
            if !ids.contains(&s.task_id) {
                ids.push(s.task_id);
            }
        }
        ids
    }
}

fn full(t: Option<TipLineOut>) -> Option<aiq_contracts::card::CardV1> {
    match t {
        Some(TipLineOut::Full(c)) => Some(c),
        _ => None,
    }
}

#[test]
fn copilot_first_prompt_of_a_coachable_kind_gets_one_pack_tip_at_turn_end() {
    let mut h = H::new();
    let past = h.seed();
    h.prompt("copilot-cli", "new", NEW);
    // Mid-turn: nothing shows while the agent works.
    assert!(h.svc.tip_line("copilot-cli", Some("new")).is_none());
    let card = full(h.cp_turn_end("new")).expect("next-rung card at the first turn end");
    assert_eq!(card.opportunity_id, "next_rung");
    assert_eq!(card.tip_id, "next_rung.written_brief", "pack order among the type's moves");
    assert!(card.noticed.starts_with("this looks like writing tests."), "{}", card.noticed);
    assert!(card.starter.is_some());
    // card_text_never_contains_model_text: no judge gap, no evidence, no prompt words beyond the label.
    let all = format!("{} {} {}", card.noticed, card.why, card.try_this);
    assert!(!all.contains("Give it a brief") && !all.contains("parser") && !all.contains("lexer"));
    assert!(!aiq_domain::rung::RUNG_NAMES.iter().any(|r| all.contains(r)));
    // show_evidence_has_no_prompt_text: the evidence is the judged tasks' time, tool and kind.
    let show = h.svc.show(&card.card_id, "cli");
    assert!(show.evidence.is_empty());
    assert_eq!(show.leaned_on.len(), 3);
    assert!(show.leaned_on.iter().all(|l| l.task_type == "Writing tests" && l.tool == "copilot-cli"));
    let json = serde_json::to_string(&show).unwrap();
    for p in PAST {
        assert!(!json.contains(p), "show leaks a neighbour's prompt");
    }
    // One guess row per new task that had enough judged neighbours: the third seeded task (two then) and
    // the new one.
    let guesses = Store::open(&h.path).unwrap().type_guesses().unwrap();
    assert_eq!(guesses.len(), 2);
    assert_eq!(guesses[0].task_id, past[2]);
    assert!(guesses.iter().all(|g| (g.job.as_str(), g.task_type.as_str()) == ("code_change", "tests")));
    // A second prompt in the same task never raises another next-rung card.
    h.prompt("copilot-cli", "new", "also cover unicode input");
    assert!(h.decisions().iter().filter(|(_, r, _)| r == "ok").map(|(_, _, n)| n).sum::<u64>() <= 1);
}

#[test]
fn claude_code_gets_the_card_at_stop_and_an_unlike_prompt_gets_nothing() {
    let mut h = H::new();
    h.seed();
    h.prompt("claude-code", "cc", "deploy the staging cluster with the new helm chart");
    let stop = EventBody::Stop(StopPayload { stop_hook_active: false, prompt_id: None });
    let e = h.ev("claude-code", "cc", stop);
    assert!(h.svc.take_card(&e, None, true).is_none(), "no match: no guess, no card");
    h.advance(2 * HOUR);
    h.prompt("claude-code", "cc2", NEW);
    let stop = EventBody::Stop(StopPayload { stop_hook_active: false, prompt_id: None });
    let e = h.ev("claude-code", "cc2", stop);
    let c = h.svc.take_card(&e, None, true).expect("card at Stop");
    assert_eq!(c.opportunity_id, "next_rung");
}

#[test]
fn off_snooze_and_quiet_period_hold_the_tip() {
    let mut h = H::new();
    h.seed();
    h.prompt("copilot-cli", "a", NEW);
    let c = full(h.cp_turn_end("a")).unwrap();
    // Within the quiet period a new task's tip is held.
    h.advance(20 * MIN);
    h.prompt("copilot-cli", "b", NEW);
    assert!(h.decisions().iter().any(|(_, r, _)| r == "quiet_period"), "{:?}", h.decisions());
    // "Don't show this again" stops that tip, and the kind's next move is coached instead (review T, 2026-12-02:
    // it used to silence every later task of the kind).
    h.svc.tip_feedback(Some(&c.card_id), None, "off", "cli").unwrap();
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "d", NEW);
    let next = full(h.cp_turn_end("d")).expect("the next move's tip");
    assert_ne!(next.tip_id, c.tip_id);
    // Every move of the kind turned off: nothing is left to coach.
    for m in code_moves() {
        h.svc.tip_feedback(None, Some(&format!("next_rung.{m}")), "off", "home").unwrap();
    }
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "d2", NEW);
    assert!(full(h.cp_turn_end("d2")).is_none(), "{:?}", h.decisions());
    for m in code_moves().iter().filter(|m| *m != "written_brief") {
        h.svc.tip_feedback(None, Some(&format!("next_rung.{m}")), "on", "home").unwrap();
    }
    // Turned back on: shows again.
    h.svc.tip_feedback(None, Some("next_rung.written_brief"), "on", "home").unwrap();
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "e", NEW);
    let e = full(h.cp_turn_end("e")).unwrap_or_else(|| panic!("{:?}", h.decisions()));
    assert_eq!(e.tip_id, "next_rung.written_brief");
    // Snooze: 7 days on every surface, and the next move is coached meanwhile.
    h.svc.tip_feedback(None, Some("next_rung.written_brief"), "snooze", "vscode").unwrap();
    h.advance(73 * HOUR);
    h.prompt("copilot-cli", "f", NEW);
    let f = full(h.cp_turn_end("f")).expect("the next move while one is snoozed");
    assert_ne!(f.tip_id, "next_rung.written_brief");
    // Past the snooze: the snoozed tip is the kind's move again.
    h.advance(5 * 24 * HOUR);
    h.prompt("copilot-cli", "g", NEW);
    assert_eq!(full(h.cp_turn_end("g")).map(|c| c.tip_id).as_deref(), Some("next_rung.written_brief"));
}

/// Review T (2026-12-02, tip loss): a tip held at the first prompt because the quiet time had not passed was gone for
/// the whole task, even when a turn ended after the quiet time (measured: held at minute 26, turn ends at minute 46,
/// no tip). A held tip stays eligible while its task is open and is decided again at each turn end.
#[test]
fn a_tip_held_for_the_quiet_time_shows_at_a_later_turn_end_of_its_task() {
    let mut h = H::new();
    h.seed();
    h.prompt("copilot-cli", "a", NEW);
    full(h.cp_turn_end("a")).expect("first tip starts the quiet time");
    h.advance(20 * MIN);
    h.prompt("copilot-cli", "b", NEW);
    assert!(h.decisions().iter().any(|(o, r, _)| o == "hold" && r == "quiet_period"), "{:?}", h.decisions());
    // Its first turn ends inside the quiet time: still held, and nothing new is recorded.
    assert!(full(h.cp_turn_end("b")).is_none());
    let holds = |h: &mut H| h.decisions().iter().filter(|(o, _, _)| o == "hold").map(|(_, _, n)| n).sum::<u64>();
    assert_eq!(holds(&mut h), 1);
    // A later turn of the same task ends after the quiet time: the held tip shows.
    h.advance(15 * MIN);
    h.prompt("copilot-cli", "b", "also cover unicode input");
    let c = full(h.cp_turn_end("b")).unwrap_or_else(|| panic!("held tip lost: {:?}", h.decisions()));
    assert_eq!(c.opportunity_id, "next_rung");
    assert_eq!(holds(&mut h), 0, "the card's state is shown now: {:?}", h.decisions());
    let n = h.svc.status().core_counters.iter().find(|(k, _)| k == aiq_contracts::codes::CARD_REDECIDED).map(|x| x.1);
    assert_eq!(n, Some(1));
    // A tip held for its own reasons is never decided again: one a session already shown holds the next task's tip.
    h.advance(31 * MIN + 30 * MIN);
    h.prompt("copilot-cli", "b", NEW);
    assert!(full(h.cp_turn_end("b")).is_none(), "one tip a session");
}

/// A run's opening: a first tip elsewhere starts the quiet time, then the run's first prompt, whose tip is held for
/// it. Returns the run's task id and how many live tasks there are so far.
fn a_run_with_a_held_tip(h: &mut H) -> (String, usize) {
    h.seed();
    h.prompt("copilot-cli", "a", NEW);
    full(h.cp_turn_end("a")).expect("first tip starts the quiet time");
    h.advance(20 * MIN);
    let task = h.prompt("copilot-cli", "run", NEW);
    assert!(h.decisions().iter().any(|(o, r, _)| o == "hold" && r == "quiet_period"), "{:?}", h.decisions());
    (task, h.live_tasks().len())
}

/// The run's last turn end and the follow-up after it: the held tip shows, and the follow-up is the run's task still.
fn the_run_ends_and_the_person_follows_up(h: &mut H, task: &str, live_tasks: usize) {
    let c = full(h.cp_turn_end("run")).unwrap_or_else(|| panic!("held tip lost: {:?}", h.decisions()));
    assert_eq!(c.opportunity_id, "next_rung");
    h.advance(5 * MIN);
    h.prompt("copilot-cli", "run", "now also cover unicode input");
    assert_eq!(h.svc.engine().task_id("copilot-cli", "run"), Some(task), "the follow-up joins the run's task");
    assert_eq!(h.live_tasks().len(), live_tasks, "no second tip path for a task the Tasks list does not have");
}

/// DC-073, second instance (2026-12-05, tip loss). On one computer 13 of 30 follow-ups after a long agent run were
/// started as a new task by the tip side, which the Tasks list kept in the run's task (2026-11-15 to 12-04). The
/// run had several turn ends; the core forgot its task 30 minutes after the first, so the last one decided nothing:
/// a tip held for the task was never decided again, and the follow-up got a tip path of its own.
#[test]
fn a_held_tip_shows_at_a_turn_end_that_comes_hours_after_the_one_before() {
    let mut h = H::new();
    let (task, live) = a_run_with_a_held_tip(&mut h);
    assert!(full(h.cp_turn_end("run")).is_none(), "a first turn end, inside the quiet time");
    h.advance(45 * MIN);
    h.svc.prune(); // the core's idle tick
    h.advance(5 * HOUR);
    the_run_ends_and_the_person_follows_up(&mut h, &task, live);
}

/// The same loss by a second road: the core restarts (an update) while the agent has worked over 30 minutes on the
/// run's prompt. The core at start replayed only sessions active in the last 30 minutes, so it did not know the run.
#[test]
fn a_core_restart_during_a_long_run_keeps_the_task_and_its_held_tip() {
    let mut h = H::new();
    let (task, live) = a_run_with_a_held_tip(&mut h);
    h.advance(35 * MIN);
    h.restart();
    assert_eq!(h.svc.engine().task_id("copilot-cli", "run"), Some(task.as_str()), "the core knows the run again");
    h.advance(3 * HOUR);
    the_run_ends_and_the_person_follows_up(&mut h, &task, live);
}

/// DC-206: a VS Code chat is its own task, as on every other surface. One stream for all of VS Code put 18 of 63
/// tasks on one computer across two or more chats (13 across two or more folders); 244 of 267 prompts had their turn
/// end in their own chat. A restart keeps each chat's task.
#[test]
fn a_new_vs_code_chat_is_a_new_task_and_a_restart_keeps_both() {
    let mut h = H::new();
    h.seed();
    let first = h.prompt("vscode", "v1", NEW);
    h.advance(20 * MIN);
    let second = h.prompt("vscode", "v2", "also cover unicode input");
    assert_ne!(first, second, "another chat, another task");
    assert_eq!(h.svc.engine().task_id("vscode", "v1"), Some(first.as_str()));
    assert_eq!(h.svc.engine().task_id("vscode", "v2"), Some(second.as_str()));
    h.advance(25 * MIN);
    h.restart();
    assert_eq!(h.svc.engine().task_id("vscode", "v1"), Some(first.as_str()), "the first chat's task after a restart");
    assert_eq!(h.svc.engine().task_id("vscode", "v2"), Some(second.as_str()), "the second chat's task after a restart");
}

/// Review T (2026-12-02): in Claude Code a label that came back after a short first turn left the tip waiting; it
/// printed at the end of a later, unrelated task in the same session, whose own tip was held as "another tip was
/// already waiting". A new task now expires the earlier task's waiting tip, and decides its own.
#[test]
fn a_new_task_expires_the_earlier_tasks_waiting_tip_and_gets_its_own() {
    let mut h = H::new();
    h.seed();
    h.prompt("claude-code", "cc", NEW);
    let first = Store::open(&h.path).unwrap().ready_card("claude-code", "cc").unwrap().expect("first task's tip waits");
    // No turn end reached the hook; 40 minutes later a new task starts in the same session.
    h.advance(40 * MIN);
    h.prompt("claude-code", "cc", "write unit tests for the tokenizer module covering empty input");
    assert!(h.decisions().iter().any(|(o, r, _)| o == "drop" && r == "expired"), "{:?}", h.decisions());
    let stop = EventBody::Stop(StopPayload { stop_hook_active: false, prompt_id: None });
    let e = h.ev("claude-code", "cc", stop);
    let c = h.svc.take_card(&e, None, true).unwrap_or_else(|| panic!("own tip: {:?}", h.decisions()));
    assert_ne!(c.card_id, first.card_id, "the new task's own tip, not the earlier task's");
    assert!(h.decisions().iter().all(|(_, r, _)| r != "one_at_a_time"), "{:?}", h.decisions());
}

/// Regression (Imran, 2026-11-15): there is no same-tip repeat rule. On 11-13 five ready tips were dropped as
/// "same tip shown in the last 72 hours"; the same tip now shows again once the quiet period has passed, and only
/// the daily cap, one a session and the quiet period hold it.
#[test]
fn the_same_tip_shows_again_after_the_quiet_period() {
    let mut h = H::new();
    h.seed();
    h.prompt("copilot-cli", "a", NEW);
    let first = full(h.cp_turn_end("a")).expect("first tip");
    h.advance(31 * MIN);
    h.prompt("copilot-cli", "b", NEW);
    let again = full(h.cp_turn_end("b")).expect("same tip again, 31 minutes later");
    assert_eq!(again.tip_id, first.tip_id);
    assert!(h.decisions().iter().all(|(_, r, _)| r != "cooldown"), "{:?}", h.decisions());
    // The daily cap still holds the same tip.
    h.svc.set("daily_cap", "2").unwrap();
    h.advance(31 * MIN);
    h.prompt("copilot-cli", "c", NEW);
    assert!(full(h.cp_turn_end("c")).is_none());
    assert!(h.decisions().iter().any(|(o, r, _)| o == "hold" && r == "daily_cap"), "{:?}", h.decisions());
}

/// Every move a code task can be coached on (the pack's code and any-job moves).
fn code_moves() -> Vec<String> {
    let pack = BundledPack.load().unwrap();
    pack.moves.iter().filter(|m| m.job == "code_change" || m.job == "any").map(|m| m.move_id.clone()).collect()
}

/// Review T (2026-12-02): "This doesn't fit" on one tip used to silence the whole kind. The flagged move is never
/// coached, and the kind's next move is, so the person keeps getting tips.
#[test]
fn flagged_type_and_setting_off_raise_no_card() {
    let mut h = H::new();
    h.seed();
    h.svc.guidance_flag("code_change", "tests", "written_brief", "flag", Some("not_useful"), None).unwrap();
    h.prompt("copilot-cli", "a", NEW);
    let c = full(h.cp_turn_end("a")).expect("the kind's next move is coached");
    assert_ne!(c.tip_id, "next_rung.written_brief", "flagged move is never coached");
    h.advance(2 * HOUR);
    assert!(h.svc.guidance_flag("code_change", "tests", "nope", "flag", Some("other"), None).is_err());
    assert!(
        h.svc.guidance_flag("code_change", "spec", "brief", "flag", Some("other"), None).is_err(),
        "not a code type"
    );
    h.svc.guidance_flag("code_change", "tests", "written_brief", "undo", None, None).unwrap();
    h.svc.set("next_rung_tips", "off").unwrap();
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "b", NEW);
    assert!(full(h.cp_turn_end("b")).is_none());
    assert_eq!(Store::open(&h.path).unwrap().type_guesses().unwrap().len(), 2, "off: no guess made");
    assert!(h.svc.set("next_rung_tips", "sometimes").is_err());
    h.svc.set("next_rung_tips", "auto").unwrap();
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "c", NEW);
    assert!(full(h.cp_turn_end("c")).is_some(), "undo restores the move");
}

#[test]
fn self_check_holds_tips_at_seven_of_ten_keeps_guessing_and_on_brings_them_back() {
    let mut h = H::new();
    h.seed();
    {
        let s = Store::open(&h.path).unwrap();
        // With the third seeded task's right guess: ten checked guesses, 7 right, 3 judged "fix_bug".
        for i in 0..9 {
            let id = format!("g{i}");
            s.insert_judgment(&judgment(&id, if i < 6 { "tests" } else { "fix_bug" })).unwrap();
            s.insert_type_guess(&TypeGuessRow {
                guess_id: id.clone(),
                task_id: id,
                surface: "copilot-cli".into(),
                job: "code_change".into(),
                task_type: "tests".into(),
                similarity: 0.6,
                neighbours: vec![],
                utc_ms: 1,
                method: "words".into(),
            })
            .unwrap();
        }
    }
    let task = h.prompt("copilot-cli", "a", NEW);
    assert!(full(h.cp_turn_end("a")).is_none());
    // Held, but still guessed and stored, so the check keeps scoring and can turn tips back on (DC-036).
    let g = Store::open(&h.path).unwrap().type_guesses().unwrap();
    assert!(g.iter().any(|g| g.task_id == task && g.method == "words"), "the word guess is still made");
    let st = h.svc.status().coach.unwrap();
    assert_eq!((st.checked, st.right, st.tips_on), (10, 7, false));
    h.svc.set("next_rung_tips", "on").unwrap();
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "b", NEW);
    assert!(full(h.cp_turn_end("b")).is_some());
}

/// One accuracy-check run over ten code_change "tests" judgments; the reader agrees on `agree` of them.
fn check_run(path: &std::path::Path, run: &str, started: i64, agree: usize) {
    let s = Store::open(path).unwrap();
    let ids: Vec<String> = (0..10).map(|i| format!("{run}-c{i}")).collect();
    s.insert_check_run(&CheckRunRow {
        run_id: run.into(),
        seed: 1,
        requested: 10,
        sample: ids.iter().map(|id| format!("j-{id}")).collect(),
        started_utc_ms: started,
        check_version: "c1".into(),
        scope: None,
        started_by: None,
    })
    .unwrap();
    for (i, id) in ids.iter().enumerate() {
        s.insert_judgment(&judgment(id, "tests")).unwrap();
        let (job, ty) = if i < agree { ("code_change", "tests") } else { ("ask_research", "explain") };
        s.insert_check(&CheckRow {
            check_id: format!("k-{id}"),
            run_id: run.into(),
            judgment_id: format!("j-{id}"),
            task_id: id.clone(),
            grader_provider: "copilot-cli".into(),
            grader_model: Some("reader".into()),
            outcome: "ok".into(),
            answer: Some(format!(
                r#"{{"job":"{job}","task_type":"{ty}","current_rung":3,"f4_goal_context_constraints":null,
                "f5_reprompts_added_information":null,"f6_output_checked":null,"f7_written_brief":null,
                "f12_step_by_step":null,"f13_whole_outcome_handed_over":null}}"#
            )),
            latency_ms: 1,
            cost_usd: None,
            checked_utc_ms: started,
        })
        .unwrap();
    }
}

/// Design K6b: the accuracy check under 8 of 10 for a job holds its tips (recorded as accuracy_paused), the
/// person can keep them showing, and a later check that clears the bar brings them back by itself.
#[test]
fn accuracy_check_pauses_a_job_keep_on_overrides_and_a_later_check_resumes() {
    let mut h = H::new();
    h.seed();
    check_run(&h.path, "r1", T0, 7);
    h.prompt("copilot-cli", "a", NEW);
    assert!(full(h.cp_turn_end("a")).is_none(), "7 of 10: paused");
    assert!(h.decisions().iter().any(|(o, r, _)| o == "drop" && r == "accuracy_paused"), "{:?}", h.decisions());
    let st = h.svc.status().coach.unwrap();
    let job = st.accuracy_paused.iter().find(|p| p.scope == "code_change").unwrap();
    assert_eq!((job.agreed, job.checked, job.kept_on, job.label.as_str()), (7, 10, false, "Code a change"));
    assert!(st.accuracy_paused.iter().any(|p| p.scope == "code_change/tests"), "the kind is under the bar too");
    assert!(st.tips_on, "the self-check is a separate rule and stays on");

    // Keep showing: both the job and the kind, for this evidence.
    assert!(h.svc.set("keep_on.run_ship", "on").is_err(), "not paused, nothing to keep on");
    assert!(h.svc.set("keep_on.code_change", "maybe").is_err());
    assert!(h.svc.set("keep_on.Bad/Scope/x", "on").is_err());
    h.svc.set("keep_on.code_change", "on").unwrap();
    h.svc.set("keep_on.code_change/tests", "on").unwrap();
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "b", NEW);
    assert!(full(h.cp_turn_end("b")).is_some(), "{:?}", h.decisions());
    assert!(h.svc.status().coach.unwrap().accuracy_paused.iter().all(|p| p.kept_on));

    // A newer check, still under the bar: new evidence, so AIQ decides again and pauses.
    check_run(&h.path, "r2", T0 + HOUR, 6);
    h.advance(80 * HOUR);
    h.prompt("copilot-cli", "c", NEW);
    assert!(full(h.cp_turn_end("c")).is_none(), "{:?}", h.decisions());
    assert!(h.svc.status().coach.unwrap().accuracy_paused.iter().any(|p| !p.kept_on));

    // A later check that clears the bar: tips come back with no action from the person.
    check_run(&h.path, "r3", T0 + 2 * HOUR, 9);
    h.advance(80 * HOUR);
    h.prompt("copilot-cli", "d", NEW);
    assert!(full(h.cp_turn_end("d")).is_some(), "{:?}", h.decisions());
    assert!(h.svc.status().coach.unwrap().accuracy_paused.is_empty());
}

/// DC-094 (Imran's laptop, 11-15): a check of "Looking up a fact" read 30 tasks and agreed on 14; the j9 rewording
/// then re-analyzed 25 of them, and the pause rested on the 5 not yet redone, all disagreeing ("only 0 of 5"). An
/// analysis waiting to be redone because its kind may change is neither counted nor sampled; a reading of today's
/// analysis still pauses.
#[test]
fn readings_of_analyses_waiting_to_be_redone_do_not_pause_a_kind() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("aiq.db");
    let s = Store::open(&path).unwrap();
    let run = |s: &Store, run: &str, started: i64, version: &str| {
        s.insert_check_run(&CheckRunRow {
            run_id: run.into(),
            seed: 1,
            requested: 5,
            sample: vec![],
            started_utc_ms: started,
            check_version: "c2".into(),
            scope: Some("kind:ask_research/find".into()),
            started_by: None,
        })
        .unwrap();
        for i in 0..5 {
            let task = format!("{run}-t{i}");
            let j =
                JudgmentRow { job: "ask_research".into(), judge_version: version.into(), ..judgment(&task, "find") };
            s.insert_judgment(&j).unwrap();
            s.insert_check(&CheckRow {
                check_id: format!("k-{task}"),
                run_id: run.into(),
                judgment_id: j.judgment_id.clone(),
                task_id: task.clone(),
                grader_provider: "copilot-cli".into(),
                grader_model: None,
                outcome: "ok".into(),
                answer: Some(
                    r#"{"job":"ask_research","task_type":"progress","current_rung":2,"f4_goal_context_constraints":null,
                    "f5_reprompts_added_information":null,"f6_output_checked":null,"f7_written_brief":null,
                    "f12_step_by_step":null,"f13_whole_outcome_handed_over":null}"#
                        .into(),
                ),
                latency_ms: 1,
                cost_usd: None,
                checked_utc_ms: started,
            })
            .unwrap();
        }
    };
    let find_paused = |s: &Store| {
        aiq_domain::check::verdicts(&aiq_core::coaching::readings(s).unwrap())
            .iter()
            .any(|v| v.paused && v.scope.key() == "ask_research/find")
    };
    // j8 named find before the j9 rewording: those analyses wait to be redone, so 0 of 5 says nothing.
    run(&s, "old", T0, "j8");
    assert!(!find_paused(&s), "a check of analyses about to be redone must not pause the kind");
    // The same disagreement on today's analyses is evidence: the kind pauses.
    run(&s, "new", T0 + HOUR, aiq_domain::rung::JUDGE_VERSION);
    assert!(find_paused(&s), "0 of 5 on today's wording pauses");
}

/// "Always on" ignores the accuracy pause, as it ignores the self-check.
#[test]
fn always_on_ignores_the_accuracy_pause() {
    let mut h = H::new();
    h.seed();
    check_run(&h.path, "r1", T0, 5);
    h.svc.set("next_rung_tips", "on").unwrap();
    h.prompt("copilot-cli", "a", NEW);
    assert!(full(h.cp_turn_end("a")).is_some(), "{:?}", h.decisions());
}

/// Coaching-loop US-1: the first-prompt decision within 2 s p95 with 5,000 judgments (measured here, printed).
#[test]
fn guess_and_decision_fit_the_budget_with_5000_judgments() {
    let mut h = H::new();
    h.seed();
    {
        let mut s = Store::open(&h.path).unwrap();
        for i in 0..5_000 {
            let id = format!("bulk{i:05}");
            let text = format!("{} variant {i}", PAST[i % 3]);
            s.insert_event(
                &aiq_store::NewEvent {
                    event_id: &id,
                    surface: "copilot-cli",
                    session: &format!("bulk{i}"),
                    kind: "prompt",
                    ts_utc_ms: T0 + i as i64,
                    prompt_id: None,
                    trace_id: None,
                    collector_version: "t",
                    prompt_chars: Some(text.len() as i64),
                    payload_meta: "{}",
                    text: Some(&text),
                    client: None,
                },
                T0,
            )
            .unwrap();
            s.insert_judgment(&judgment(&id, "tests")).unwrap();
        }
    }
    let mut ms = vec![];
    for i in 0..20 {
        h.advance(40 * MIN); // a new task each time; the cache stays warm (it rebuilds hourly or on change)
        let t = std::time::Instant::now();
        h.prompt("copilot-cli", &format!("p{i}"), NEW);
        ms.push(t.elapsed().as_millis() as u64);
    }
    ms.sort();
    let p95 = ms[ms.len() * 95 / 100 - 1];
    let first = ms.iter().max().copied().unwrap();
    let warm = ms[0];
    let cache_ms = h.svc.status().coach.map_or(0, |c| c.cache_ms);
    println!(
        "MEASURED first-prompt ingest + next-rung decision with 5,003 judgments: warm {warm} ms, p95 {p95} ms, max {first} ms (hourly cache rebuild {cache_ms} ms)"
    );
    assert!(p95 <= 2_000, "p95 {p95} ms");
}

// ------------------------------------------------------------------ kind labels (design kind-label)

/// A first prompt the word guess cannot name (no overlap with the seeded "Writing tests" prompts).
const UNLIKE: &str = "the session cookie expires too soon after login, can you look into it";

type Asked = Arc<Mutex<Vec<aiq_core::service::LabelRequest>>>;

/// Wire a recording labeller and turn background judging on.
fn with_labeller(h: &mut H) -> Asked {
    let asked: Asked = Arc::default();
    let a = asked.clone();
    h.svc.set_label_requester(Box::new(move |r| a.lock().unwrap().push(r)));
    h.svc.set("judge", "auto").unwrap();
    asked
}

/// What `aiq label` stores: one answered label call.
fn store_label(h: &H, task: &str, session: &str, task_type: &str, conf: f64) {
    store_label_of(h, task, session, "code_change", task_type, conf)
}

fn store_label_of(h: &H, task: &str, session: &str, job: &str, task_type: &str, conf: f64) {
    Store::open(&h.path)
        .unwrap()
        .insert_kind_label(&aiq_store::KindLabelRow {
            label_id: format!("l-{task}-{conf}"),
            task_id: task.into(),
            surface: "copilot-cli".into(),
            surface_session_id: session.into(),
            provider: "copilot-cli".into(),
            model: Some("small".into()),
            outcome: "ok".into(),
            job: Some(job.into()),
            // One confidence for both: a test's "unsure" label is unsure of its job, which is what stops a tip now.
            job_confidence: Some(conf),
            task_type: Some(task_type.into()),
            task_type_confidence: Some(conf),
            requested_utc_ms: h.now(),
            started_utc_ms: h.now(),
            latency_ms: 6_000,
            tokens_in: Some(900),
            tokens_out: Some(30),
            cost_usd: None,
            utc_ms: h.now(),
        })
        .unwrap();
}

#[test]
fn no_word_match_asks_for_a_label_and_the_label_decides_the_tip_before_the_turn_ends() {
    let mut h = H::new();
    h.seed();
    let asked = with_labeller(&mut h);
    let task = h.prompt("copilot-cli", "s", UNLIKE);
    {
        let a = asked.lock().unwrap();
        assert_eq!(a.len(), 1, "one request for the new task");
        assert_eq!(
            (a[0].task_id.as_str(), a[0].surface.as_str(), a[0].session.as_str()),
            (task.as_str(), "copilot-cli", "s")
        );
    }
    assert!(Store::open(&h.path).unwrap().type_guesses().unwrap().iter().all(|g| g.task_id != task));
    // The label comes back mid-turn (a judge-sized call is ~11 s; turns run 18 s and up).
    h.advance(10_000);
    store_label(&h, &task, "s", "tests", 0.9);
    h.svc.on_kind_label(&task).unwrap();
    let card = full(h.cp_turn_end("s")).expect("a next-step tip from the label");
    assert_eq!(card.tip_id, "next_rung.written_brief");
    assert!(card.noticed.starts_with("this looks like writing tests."));
    let g: Vec<_> =
        Store::open(&h.path).unwrap().type_guesses().unwrap().into_iter().filter(|g| g.task_id == task).collect();
    assert_eq!(g.len(), 1);
    assert_eq!(
        (g[0].method.as_str(), g[0].similarity, g[0].neighbours.len()),
        ("label", 0.9, 0),
        "the score is the job confidence: labels coach by job"
    );
    // A repeated notice decides nothing again.
    h.svc.on_kind_label(&task).unwrap();
    assert_eq!(Store::open(&h.path).unwrap().type_guesses().unwrap().iter().filter(|g| g.task_id == task).count(), 1);
    // A later prompt of the same task asks for nothing.
    h.prompt("copilot-cli", "s", "also check the remember-me cookie");
    assert_eq!(asked.lock().unwrap().len(), 1);
}

#[test]
fn a_word_match_needs_no_label_and_labels_stay_off_without_judging_or_when_turned_off() {
    let mut h = H::new();
    h.seed();
    let asked = with_labeller(&mut h);
    h.prompt("copilot-cli", "w", NEW);
    assert!(asked.lock().unwrap().is_empty(), "the word guess named it: no model call");
    h.svc.set("judge", "off").unwrap();
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "x", UNLIKE);
    h.svc.set("judge", "auto").unwrap();
    h.svc.set("kind_label", "off").unwrap();
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "y", UNLIKE);
    assert!(asked.lock().unwrap().is_empty(), "judging off, or labels off: nothing is sent");
    assert!(!h.svc.status().coach.unwrap().labels.unwrap().enabled);
    h.svc.set("kind_label", "auto").unwrap();
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "z", UNLIKE);
    assert_eq!(asked.lock().unwrap().len(), 1);
    assert!(h.svc.set("kind_label_daily", "5").is_err(), "there is no daily label limit to set");
}

/// A label sure of the job but not the kind: the job's own row picks the habit, worded by the job (design
/// kind-label, "Coach by job"). Before, both had to reach 0.8 (laptop 2026-11-10: 11 of 15 new tasks stopped there).
fn store_label_two(h: &H, task: &str, session: &str, job_conf: f64, task_type: &str, kind_conf: f64) {
    Store::open(&h.path)
        .unwrap()
        .insert_kind_label(&aiq_store::KindLabelRow {
            label_id: format!("l2-{task}"),
            task_id: task.into(),
            surface: "copilot-cli".into(),
            surface_session_id: session.into(),
            provider: "copilot-cli".into(),
            model: Some("small".into()),
            outcome: "ok".into(),
            job: Some("code_change".into()),
            job_confidence: Some(job_conf),
            task_type: Some(task_type.into()),
            task_type_confidence: Some(kind_conf),
            requested_utc_ms: h.now(),
            started_utc_ms: h.now(),
            latency_ms: 6_000,
            tokens_in: None,
            tokens_out: None,
            cost_usd: None,
            utc_ms: h.now(),
        })
        .unwrap();
}

#[test]
fn a_sure_job_with_an_unsure_kind_still_gives_the_jobs_tip() {
    let mut h = H::new();
    h.seed();
    with_labeller(&mut h);
    let t = h.prompt("copilot-cli", "s", UNLIKE);
    // Shaped like the laptop's "generat the fix" (2026-11-08): code_change 0.78, fix_bug 0.74, no checked labels yet,
    // so the measured start bar (0.5) decides.
    store_label_two(&h, &t, "s", 0.78, "fix_bug", 0.74);
    h.svc.on_kind_label(&t).unwrap();
    let card = full(h.cp_turn_end("s")).expect("a tip from the job's row");
    assert_eq!(card.tip_id, "next_rung.written_brief");
    assert!(card.noticed.starts_with("this looks like changing code."), "{}", card.noticed);
    let g = Store::open(&h.path).unwrap().type_guesses().unwrap();
    let g = g.iter().find(|g| g.task_id == t).expect("the label's guess is stored");
    assert_eq!((g.job.as_str(), g.task_type.as_str()), ("code_change", "any"));
    // Unsure of the job: no tip, as before.
    h.advance(80 * HOUR);
    let t = h.prompt("copilot-cli", "u", UNLIKE);
    store_label_two(&h, &t, "u", 0.45, "fix_bug", 0.95);
    h.svc.on_kind_label(&t).unwrap();
    assert!(full(h.cp_turn_end("u")).is_none());
    assert_eq!(last_step(&h, &t), "label_unsure");
}

/// Review T (2026-12-02): a flag on one kind silenced every kind of the job coached through the job's row. A flag
/// stays on its own kind: another kind still gets the move, and a task of the flagged kind gets the next move.
#[test]
fn a_flag_stays_on_its_own_kind_when_the_jobs_row_coaches() {
    let mut h = H::new();
    h.seed();
    with_labeller(&mut h);
    // Flagged on "Writing tests": a "fix_bug" task (too few of its own, so the job's row) still gets it.
    h.svc.guidance_flag("code_change", "tests", "written_brief", "flag", Some("not_useful"), None).unwrap();
    let t = h.prompt("copilot-cli", "s", UNLIKE);
    store_label_two(&h, &t, "s", 0.95, "fix_bug", 0.95);
    h.svc.on_kind_label(&t).unwrap();
    let card = full(h.cp_turn_end("s")).expect("the job's tip on another kind");
    assert_eq!(card.tip_id, "next_rung.written_brief");
    // Flagged on "fix_bug" itself: that kind's next task skips the move and gets the next one.
    h.svc.guidance_flag("code_change", "fix_bug", "written_brief", "flag", Some("not_useful"), None).unwrap();
    h.advance(80 * HOUR);
    let t = h.prompt("copilot-cli", "u", UNLIKE);
    store_label_two(&h, &t, "u", 0.95, "fix_bug", 0.95);
    h.svc.on_kind_label(&t).unwrap();
    let card = full(h.cp_turn_end("u")).unwrap_or_else(|| panic!("next move: {}", last_step(&h, &t)));
    assert_ne!(card.tip_id, "next_rung.written_brief");
}

#[test]
fn an_unsure_label_or_one_for_a_task_the_session_left_raises_nothing() {
    let mut h = H::new();
    h.seed();
    with_labeller(&mut h);
    let t1 = h.prompt("copilot-cli", "s", UNLIKE);
    store_label(&h, &t1, "s", "tests", 0.45);
    h.svc.on_kind_label(&t1).unwrap();
    assert!(full(h.cp_turn_end("s")).is_none(), "below the bar: no guess, no tip");
    assert!(Store::open(&h.path).unwrap().type_guesses().unwrap().iter().all(|g| g.task_id != t1));
    // A new task in another session, whose session then moves on before the label is back.
    h.advance(2 * HOUR);
    let t2 = h.prompt("copilot-cli", "m", UNLIKE);
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "m", "something else entirely now");
    store_label(&h, &t2, "m", "tests", 0.95);
    h.svc.on_kind_label(&t2).unwrap();
    assert!(Store::open(&h.path).unwrap().type_guesses().unwrap().iter().all(|g| g.task_id != t2));
}

#[test]
fn a_label_tip_is_held_by_the_accuracy_pause_like_a_word_tip() {
    let mut h = H::new();
    h.seed();
    with_labeller(&mut h);
    check_run(&h.path, "r1", T0, 7);
    let t = h.prompt("copilot-cli", "s", UNLIKE);
    store_label(&h, &t, "s", "tests", 0.9);
    h.svc.on_kind_label(&t).unwrap();
    assert!(full(h.cp_turn_end("s")).is_none());
    assert!(h.decisions().iter().any(|(o, r, _)| o == "drop" && r == "accuracy_paused"), "{:?}", h.decisions());
}

#[test]
fn a_sure_question_label_stores_no_guess_until_questions_earn_label_tips() {
    let mut h = H::new();
    h.seed();
    let _asked = with_labeller(&mut h);
    let t = h.prompt("copilot-cli", "a", UNLIKE);
    store_label_of(&h, &t, "a", "ask_research", "troubleshoot", 0.95);
    h.svc.on_kind_label(&t).unwrap();
    assert_eq!(last_step(&h, &t), "label_not_coached");
    assert!(Store::open(&h.path).unwrap().type_guesses().unwrap().iter().all(|g| g.task_id != t));
    let l = h.svc.status().coach.unwrap().labels.unwrap();
    assert_eq!((l.checked, l.right), (0, 0), "an unearned question label never counts against label tips");
}

/// A progress check ("how's it going?") gets no tip by design, so it is recorded as needing none, never as a lost
/// tip, and the dry-day note doesn't count it (laptop 2026-12-01: 16 of 61 tasks were these).
#[test]
fn a_sure_progress_check_label_needs_no_tip_and_leaves_the_counts() {
    let mut h = H::new();
    h.seed();
    let _asked = with_labeller(&mut h);
    let t = h.prompt("copilot-cli", "a", UNLIKE);
    store_label_of(&h, &t, "a", "ask_research", "progress", 0.95);
    h.svc.on_kind_label(&t).unwrap();
    assert_eq!(last_step(&h, &t), "progress_check");
    assert!(full(h.cp_turn_end("a")).is_none());
    let now = Now { utc_ms: h.now(), offset_min: 0 };
    let f = aiq_core::funnel::tip_funnels(&Store::open(&h.path).unwrap(), now).unwrap().today;
    assert_eq!(f.no_tip_needed, 1, "{f:?}");
    assert!(f.lost.iter().all(|x| x.task_id != t), "not a lost tip");
    assert!(f.no_tip.iter().all(|c| c.code != "progress_check"));
}

#[test]
fn labels_have_their_own_self_check_hold_tips_below_eight_in_ten_and_keep_being_checked() {
    let mut h = H::new();
    h.seed();
    let asked = with_labeller(&mut h);
    {
        let s = Store::open(&h.path).unwrap();
        for i in 0..10 {
            let id = format!("lg{i}");
            // Labels are checked on their job: the three misses were another job.
            let mut j = judgment(&id, "tests");
            if i >= 7 {
                (j.job, j.task_type) = ("write_doc".into(), Some("spec".into()));
            }
            s.insert_judgment(&j).unwrap();
            s.insert_type_guess(&TypeGuessRow {
                guess_id: id.clone(),
                task_id: id,
                surface: "copilot-cli".into(),
                job: "code_change".into(),
                task_type: "tests".into(),
                similarity: 0.9,
                neighbours: vec![],
                utc_ms: 1,
                method: "label".into(),
            })
            .unwrap();
        }
    }
    let task = h.prompt("copilot-cli", "a", UNLIKE);
    // Labels 7 of 10: AIQ still asks, so the check keeps measuring and can recover (it never could before).
    assert_eq!(asked.lock().unwrap().len(), 1, "still asks for a label");
    h.advance(10_000);
    store_label(&h, &task, "a", "tests", 0.9);
    h.svc.on_kind_label(&task).unwrap();
    let got = h.cp_turn_end("a");
    assert!(got.is_none(), "no tip from a label while the check holds: {got:?}");
    let g = Store::open(&h.path).unwrap().type_guesses().unwrap();
    assert!(g.iter().any(|g| g.task_id == task && g.method == "label"), "the label is stored, to be checked");
    let st = h.svc.status().coach.unwrap();
    let l = st.labels.unwrap();
    assert_eq!((l.checked, l.right), (10, 7));
    assert_eq!((st.checked, st.right), (1, 1), "word guesses keep their own count");
    assert!(st.tips_on, "word guesses still coach");
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "b", NEW);
    assert!(full(h.cp_turn_end("b")).is_some());
    // Ten newer right labels: the newest twenty are 17 of 20, so label tips come back on their own.
    {
        let s = Store::open(&h.path).unwrap();
        for i in 0..10 {
            let id = format!("lr{i}");
            s.insert_judgment(&judgment(&id, "tests")).unwrap();
            s.insert_type_guess(&TypeGuessRow {
                guess_id: id.clone(),
                task_id: id,
                surface: "copilot-cli".into(),
                job: "code_change".into(),
                task_type: "tests".into(),
                similarity: 0.9,
                neighbours: vec![],
                utc_ms: h.now(),
                method: "label".into(),
            })
            .unwrap();
        }
    }
    h.advance(31 * MIN); // past the quiet period after "b"'s tip
    let task = h.prompt("copilot-cli", "c", UNLIKE);
    h.advance(10_000);
    store_label(&h, &task, "c", "tests", 0.9);
    h.svc.on_kind_label(&task).unwrap();
    assert!(full(h.cp_turn_end("c")).is_some(), "label tips are back once the newest checks pass");
}

// ------------------------------------------------------------------ second label try (design kind-label)

/// A later prompt full enough for a second try, and unlike the seeded "Writing tests" prompts.
const FULLER: &str =
    "the session cookie expires too soon after login, find the cause in the auth middleware and fix it";

#[test]
fn a_hi_then_a_real_ask_labels_the_real_ask_once_and_the_tip_shows() {
    let mut h = H::new();
    h.seed();
    let asked = with_labeller(&mut h);
    let task = h.prompt("copilot-cli", "s", "hi");
    assert_eq!(asked.lock().unwrap().len(), 1);
    assert_eq!(asked.lock().unwrap()[0].prompt_id, None, "the first label reads the first prompt");
    h.advance(10_000);
    store_label(&h, &task, "s", "tests", 0.4);
    h.svc.on_kind_label(&task).unwrap();
    assert_eq!(last_step(&h, &task), "label_unsure");
    assert!(full(h.cp_turn_end("s")).is_none(), "no tip from an unsure label (the seed's milestone note may show)");
    // A short reply is not worth a label.
    h.prompt("copilot-cli", "s", "ok go ahead");
    assert_eq!(asked.lock().unwrap().len(), 1);
    // The real ask, same task (minutes later): labelled instead, under the same task id.
    let later = h.prompt("copilot-cli", "s", FULLER);
    {
        let a = asked.lock().unwrap();
        assert_eq!(a.len(), 2, "one second try");
        assert_eq!((a[1].task_id.as_str(), a[1].prompt_id.as_deref()), (task.as_str(), Some(later.as_str())));
    }
    assert_eq!(last_step(&h, &task), "label_retry", "a second label that never came back is counted");
    h.advance(10_000);
    store_label(&h, &task, "s", "tests", 0.9);
    h.svc.on_kind_label(&task).unwrap();
    assert_eq!(last_step(&h, &task), "decided");
    let card = full(h.cp_turn_end("s")).expect("a next-step tip from the second label");
    assert_eq!(card.tip_id, "next_rung.written_brief");
    // No double tip: a repeated notice and more prompts of the task decide and ask nothing again.
    h.svc.on_kind_label(&task).unwrap();
    h.prompt("copilot-cli", "s", "also cover the remember me cookie and the logout path please");
    h.svc.on_kind_label(&task).unwrap();
    assert_eq!(asked.lock().unwrap().len(), 2);
    let g = Store::open(&h.path).unwrap().type_guesses().unwrap();
    assert_eq!(g.iter().filter(|g| g.task_id == task).count(), 1, "one decision per task");
    assert!(h.cp_turn_end("s").is_none(), "no second tip in the task");
    assert_eq!(h.decisions(), vec![("shown".to_owned(), "ok".to_owned(), 1)], "one card, shown once");
}

#[test]
fn a_real_ask_sent_before_the_first_label_is_back_is_labelled_when_it_comes_back_unsure() {
    let mut h = H::new();
    h.seed();
    let asked = with_labeller(&mut h);
    let task = h.prompt("copilot-cli", "s", "hi");
    let later = h.prompt("copilot-cli", "s", FULLER);
    assert_eq!(asked.lock().unwrap().len(), 1, "nothing to retry yet: the first label is still out");
    store_label(&h, &task, "s", "tests", 0.4);
    h.svc.on_kind_label(&task).unwrap();
    {
        let a = asked.lock().unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[1].prompt_id.as_deref(), Some(later.as_str()));
    }
    assert_eq!(last_step(&h, &task), "label_retry");
    h.advance(10_000);
    store_label(&h, &task, "s", "tests", 0.85);
    h.svc.on_kind_label(&task).unwrap();
    assert!(full(h.cp_turn_end("s")).is_some());
}

#[test]
fn the_second_try_is_the_last_and_a_sure_first_label_never_retries() {
    let mut h = H::new();
    h.seed();
    let asked = with_labeller(&mut h);
    // Second label unsure too: the task ends there and asks no third time.
    let t = h.prompt("copilot-cli", "a", "hi");
    store_label(&h, &t, "a", "tests", 0.4);
    h.svc.on_kind_label(&t).unwrap();
    h.prompt("copilot-cli", "a", FULLER);
    h.advance(10_000);
    store_label(&h, &t, "a", "tests", 0.45);
    h.svc.on_kind_label(&t).unwrap();
    assert_eq!(last_step(&h, &t), "label_unsure");
    h.prompt("copilot-cli", "a", "the remember me cookie also expires early, look at the token refresh code");
    assert_eq!(asked.lock().unwrap().len(), 2);
    // A failed second label is counted as failed, not as the first label's "not sure".
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "b", "hi");
    store_label(&h, &t, "b", "tests", 0.4);
    h.svc.on_kind_label(&t).unwrap();
    h.prompt("copilot-cli", "b", FULLER);
    h.advance(10_000);
    store_failed_label(&h, &t, "b");
    h.svc.on_kind_label(&t).unwrap();
    assert_eq!(last_step(&h, &t), "label_failed");
    // The funnel's task list says what the failed call ran into, from the stored label row.
    let f = h.svc.status().tip_funnel.unwrap();
    let lost = f.week.lost.iter().find(|l| l.task_id == t).expect("listed");
    assert_eq!(lost.detail, "the label call to Copilot CLI took too long");
    // A question label is sure: no second try.
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "c", UNLIKE);
    store_label_of(&h, &t, "c", "ask_research", "troubleshoot", 0.99);
    h.svc.on_kind_label(&t).unwrap();
    h.prompt("copilot-cli", "c", FULLER);
    assert_eq!(asked.lock().unwrap().len(), 5);
    assert_eq!(last_step(&h, &t), "label_not_coached");
    // Labels turned off between the two prompts: nothing is sent.
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "d", "hi");
    store_label(&h, &t, "d", "tests", 0.4);
    h.svc.on_kind_label(&t).unwrap();
    h.svc.set("kind_label", "off").unwrap();
    h.prompt("copilot-cli", "d", FULLER);
    assert_eq!(asked.lock().unwrap().len(), 6);
    assert_eq!(last_step(&h, &t), "label_unsure");
}

// ------------------------------------------------------------------ tip funnel (design tip-funnel)

/// The latest tip-path step of a task.
fn last_step(h: &H, task: &str) -> String {
    let steps = Store::open(&h.path).unwrap().tip_steps_since(0).unwrap();
    steps.into_iter().rev().find(|s| s.task_id == task).map(|s| s.step).unwrap_or_else(|| "none".into())
}

/// One label call that failed, as `aiq label` stores it.
fn store_failed_label(h: &H, task: &str, session: &str) {
    Store::open(&h.path)
        .unwrap()
        .insert_kind_label(&aiq_store::KindLabelRow {
            label_id: format!("l-{task}-fail"),
            task_id: task.into(),
            surface: "copilot-cli".into(),
            surface_session_id: session.into(),
            provider: "copilot-cli".into(),
            model: None,
            outcome: "timeout".into(),
            job: None,
            job_confidence: None,
            task_type: None,
            task_type_confidence: None,
            requested_utc_ms: h.now(),
            started_utc_ms: h.now(),
            latency_ms: 30_000,
            tokens_in: None,
            tokens_out: None,
            cost_usd: None,
            utc_ms: h.now(),
        })
        .unwrap();
}

#[test]
fn every_new_task_ends_its_tip_path_at_a_counted_step() {
    let mut h = H::new();
    let past = h.seed();
    assert_eq!(last_step(&h, &past[0]), "no_match", "nothing judged yet, no labeller");
    let t = h.prompt("copilot-cli", "a", NEW);
    assert_eq!(last_step(&h, &t), "decided");
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "b", UNLIKE);
    assert_eq!(last_step(&h, &t), "no_match");
    // One flag no longer holds the kind: its next move is decided (review T, 2026-12-02).
    h.svc.guidance_flag("code_change", "tests", "written_brief", "flag", Some("not_useful"), None).unwrap();
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "c", NEW);
    assert_eq!(last_step(&h, &t), "decided");
    // Every move of the kind flagged: a known kind held on purpose, by its state.
    let code: Vec<String> = code_moves();
    for m in &code {
        h.svc.guidance_flag("code_change", "tests", m, "flag", Some("not_useful"), None).unwrap();
    }
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "c2", NEW);
    assert_eq!(last_step(&h, &t), "kind_flagged");
    for m in &code {
        h.svc.guidance_flag("code_change", "tests", m, "undo", None, None).unwrap();
    }
    // Tips turned off.
    h.svc.set("next_rung_tips", "off").unwrap();
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "d", NEW);
    assert_eq!(last_step(&h, &t), "tips_off");
    h.svc.set("next_rung_tips", "auto").unwrap();
    // Labels: asked, then failed, unsure, late, or decided.
    with_labeller(&mut h);
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "e", UNLIKE);
    assert_eq!(last_step(&h, &t), "label_asked", "a label that never comes back stays here");
    store_failed_label(&h, &t, "e");
    h.svc.on_kind_label(&t).unwrap();
    assert_eq!(last_step(&h, &t), "label_failed");
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "f", UNLIKE);
    store_label(&h, &t, "f", "tests", 0.45);
    h.svc.on_kind_label(&t).unwrap();
    assert_eq!(last_step(&h, &t), "label_unsure");
    // A sure label of a job labels never coach from (a question) is named apart from "not sure".
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "f2", UNLIKE);
    store_label_of(&h, &t, "f2", "ask_research", "troubleshoot", 0.99);
    h.svc.on_kind_label(&t).unwrap();
    assert_eq!(last_step(&h, &t), "label_not_coached");
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "g", UNLIKE);
    h.advance(2 * HOUR);
    h.prompt("copilot-cli", "g", "something else entirely now");
    store_label(&h, &t, "g", "tests", 0.95);
    h.svc.on_kind_label(&t).unwrap();
    assert_eq!(last_step(&h, &t), "label_late");
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "h", UNLIKE);
    store_label(&h, &t, "h", "tests", 0.9);
    h.svc.on_kind_label(&t).unwrap();
    assert_eq!(last_step(&h, &t), "decided");
    // A kind none of the person's tasks has been analyzed as yet: the job's own row decides (coach by job).
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "i", UNLIKE);
    store_label(&h, &t, "i", "fix_bug", 0.9);
    h.svc.on_kind_label(&t).unwrap();
    assert_eq!(last_step(&h, &t), "decided");
    // A job none of the person's tasks has been analyzed as yet.
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "j", UNLIKE);
    store_label_of(&h, &t, "j", "write_doc", "spec", 0.9);
    h.svc.on_kind_label(&t).unwrap();
    assert!(last_step(&h, &t).starts_with("kind_"), "{}", last_step(&h, &t));
    // Every row's step is one the funnel knows.
    let steps = Store::open(&h.path).unwrap().tip_steps_since(0).unwrap();
    assert!(steps.iter().all(|s| aiq_domain::funnel::Step::parse(&s.step).is_some()));
}

#[test]
fn held_self_checks_are_counted_as_their_own_steps() {
    let mut h = H::new();
    h.seed();
    {
        let s = Store::open(&h.path).unwrap();
        for i in 0..10 {
            for method in ["words", "label"] {
                let id = format!("{method}{i}");
                // Labels are checked on their job: the three misses were another job.
                let mut j = judgment(&id, "tests");
                if i >= 7 {
                    (j.job, j.task_type) = ("write_doc".into(), Some("spec".into()));
                }
                s.insert_judgment(&j).unwrap();
                s.insert_type_guess(&TypeGuessRow {
                    guess_id: id.clone(),
                    task_id: id,
                    surface: "copilot-cli".into(),
                    job: "code_change".into(),
                    task_type: "tests".into(),
                    similarity: 0.9,
                    neighbours: vec![],
                    utc_ms: 1,
                    method: method.into(),
                })
                .unwrap();
            }
        }
    }
    // Words held and no labeller: the task ends at guess_held.
    let t = h.prompt("copilot-cli", "a", NEW);
    assert_eq!(last_step(&h, &t), "guess_held");
    // Labels held too: the label is asked for, stored, and the tip held.
    with_labeller(&mut h);
    h.advance(2 * HOUR);
    let t = h.prompt("copilot-cli", "b", UNLIKE);
    store_label(&h, &t, "b", "tests", 0.9);
    h.svc.on_kind_label(&t).unwrap();
    assert_eq!(last_step(&h, &t), "label_held");
}

#[test]
fn status_carries_the_funnel_and_a_dry_working_day_warns() {
    let mut h = H::new();
    h.seed();
    // Three tasks nothing can name, on one day; then the next day.
    for s in ["x", "y", "z"] {
        h.advance(HOUR);
        h.prompt("copilot-cli", s, UNLIKE);
    }
    let f = h.svc.status().tip_funnel.expect("funnel");
    assert!(f.today.tasks >= 3 || f.week.tasks >= 6, "{f:?}");
    assert!(f.week.no_tip.iter().any(|c| c.code == "no_match"));
    // The no-tip list shows how each task began, from the stored first prompt.
    let first_word = UNLIKE.split_whitespace().next().unwrap();
    let newest: Vec<_> = f.week.lost.iter().take(3).collect();
    assert!(newest.iter().all(|t| t.opening.starts_with(first_word) && t.opening.ends_with('…')), "{newest:?}");
    h.advance(24 * HOUR);
    let f = h.svc.status().tip_funnel.unwrap();
    assert_eq!(f.droughts.len(), 1, "{f:?}");
    assert_eq!(f.droughts[0].main_reason.as_ref().unwrap().code, "no_match");
    // A shown tip on a day clears that day.
    let mut h = H::new();
    h.seed();
    h.prompt("copilot-cli", "a", NEW);
    assert!(full(h.cp_turn_end("a")).is_some());
    h.advance(24 * HOUR);
    let f = h.svc.status().tip_funnel.unwrap();
    assert!(f.droughts.iter().all(|d| d.day != aiq_domain::funnel::iso_date(T0 / 86_400_000)), "{f:?}");
    assert_eq!(f.week.shown.iter().map(|c| c.count).sum::<u32>(), 1);
    // The shown tip is this task's next-step tip: the store links it to the task (signal), so Home's Shown bar
    // counts it under Tip ready rather than as another tip.
    assert_eq!((f.week.tip_found, f.week.tip_shown, f.week.other_shown), (1, 1, 0), "{f:?}");
}

// Review 2026-12-04, "nothing follows a tip from its start to its end" (DC-173). Each test here was red before its fix.

/// "Don't show again" on a tip while the same tip waits for another task: the waiting tip was decided again from the
/// answers the core had read earlier, and showed once more.
#[test]
fn a_tip_turned_off_while_it_is_held_for_another_task_is_dropped_not_shown() {
    let mut h = H::new();
    h.seed();
    h.prompt("copilot-cli", "a", NEW);
    let shown = full(h.cp_turn_end("a")).expect("the first task's tip: the quiet time starts");
    h.advance(20 * MIN);
    h.prompt("copilot-cli", "b", NEW); // the same tip for a second task, held by the quiet time
    h.svc.tip_feedback(Some(&shown.card_id), None, "off", "cli").unwrap();
    h.advance(15 * MIN); // the quiet time is over
    h.prompt("copilot-cli", "b", "also cover unicode input");
    assert!(full(h.cp_turn_end("b")).is_none(), "a tip the person turned off is not shown again");
    assert!(h.decisions().contains(&("drop".into(), "tip_off".into(), 1)), "{:?}", h.decisions());
}

/// The same answer given while the tip is ready and its turn has not ended yet: it is dropped at hand-over.
#[test]
fn a_tip_turned_off_while_it_is_ready_for_another_task_is_dropped_not_shown() {
    let mut h = H::new();
    h.seed();
    h.prompt("copilot-cli", "a", NEW);
    let shown = full(h.cp_turn_end("a")).expect("the first task's tip");
    h.advance(31 * MIN); // past the quiet time
    h.prompt("copilot-cli", "b", NEW); // the same tip, ready for the second task
    assert!(h.decisions().contains(&("show_ready".into(), "ok".into(), 1)), "{:?}", h.decisions());
    h.svc.tip_feedback(Some(&shown.card_id), None, "off", "cli").unwrap();
    assert!(full(h.cp_turn_end("b")).is_none(), "a tip the person turned off is not shown again");
    assert!(h.decisions().contains(&("drop".into(), "tip_off".into(), 1)), "{:?}", h.decisions());
}

/// A new task in the session ends the wait of the earlier task's tip. When the quiet time is what kept that tip back
/// at its turn's end, the record says so, as it does when the wait runs out by the clock.
#[test]
fn a_waiting_tip_the_quiet_time_kept_back_is_recorded_as_held_for_it_when_a_new_task_starts() {
    let mut h = H::new();
    h.seed();
    h.prompt("claude-code", "cc", NEW); // this task's tip is ready
    h.prompt("copilot-cli", "a", NEW);
    full(h.cp_turn_end("a")).expect("another tool's tip shows: the quiet time starts");
    let stop = h.ev("claude-code", "cc", EventBody::Stop(StopPayload { stop_hook_active: false, prompt_id: None }));
    assert!(h.svc.take_card(&stop, None, true).is_none(), "the turn ended inside the quiet time");
    h.advance(31 * MIN);
    h.prompt("claude-code", "cc", "write unit tests for the tokenizer module covering empty input");
    assert!(h.decisions().contains(&("hold".into(), "quiet_period".into(), 1)), "{:?}", h.decisions());
    assert!(h.decisions().iter().all(|(_, r, _)| r != "expired"), "{:?}", h.decisions());
}

/// DC-206: a tip held for a VS Code chat's task is decided at that chat's turn end, though another chat started in
/// between (no tip waits on a turn end that comes in another chat).
#[test]
fn a_tip_held_for_a_vscode_chat_is_decided_at_its_own_turn_end_when_another_chat_started() {
    let mut h = H::new();
    h.seed();
    h.prompt("copilot-cli", "a", NEW);
    full(h.cp_turn_end("a")).expect("another task's tip: the quiet time starts");
    h.advance(20 * MIN);
    h.prompt("vscode", "v1", NEW); // held by the quiet time
    assert!(h.decisions().contains(&("hold".into(), "quiet_period".into(), 1)), "{:?}", h.decisions());
    h.advance(15 * MIN); // the quiet time is over
    h.prompt("vscode", "v2", "what does this regex match"); // another chat
    let stop = h.ev("vscode", "v1", EventBody::Stop(StopPayload { stop_hook_active: false, prompt_id: None }));
    h.svc.ingest(&stop, None);
    assert!(h.svc.offer_card_any("vscode").is_some(), "the held tip is offered at its own chat's turn end");
}

/// Found by the random histories (tests/tip_conservation.rs), 2026-12-05. A label that comes back after its turn has
/// ended decides the tip then, and the status line can take it from that moment with no further turn end. When
/// another tool's quiet time refused it there, the end of its wait read "expired": the rule that names what kept a
/// tip back looked only at the time after a turn's end, and no turn end followed the decision. The tip is held for
/// the quiet time now, so when its task goes on, the next turn end shows it.
#[test]
fn a_tip_decided_after_its_turn_ended_and_refused_for_the_quiet_time_is_held_not_expired() {
    let mut h = H::new();
    h.seed();
    with_labeller(&mut h);
    let task = h.prompt("copilot-cli", "s", UNLIKE);
    assert!(full(h.cp_turn_end("s")).is_none(), "a short turn: it ends before the label is back");
    h.prompt("claude-code", "cc", NEW); // another tool's task: its tip is ready
    store_label(&h, &task, "s", "tests", 0.9);
    h.svc.on_kind_label(&task).unwrap(); // the label is back: this task's tip is ready too, its turn over
    let stop = h.ev("claude-code", "cc", EventBody::Stop(StopPayload { stop_hook_active: false, prompt_id: None }));
    let shown = h.svc.take_card(&stop, None, true).expect("the other tool's tip shows: the quiet time starts");
    h.svc.card_shown(&shown.card_id, "claude-code", "cc");
    assert!(full(h.svc.tip_line("copilot-cli", Some("s"))).is_none(), "the status line asks inside the quiet time");
    // The task goes on with a long turn, past four hours after the decision. A running turn keeps its task's tip
    // waiting for its end (DC-189), so the wait is not over and nothing is recorded against the tip.
    h.advance(10 * MIN);
    h.prompt("copilot-cli", "s", "also check the remember-me cookie");
    h.advance(4 * HOUR);
    h.svc.expire_stale().unwrap();
    assert!(h.decisions().contains(&("show_ready".into(), "ok".into(), 1)), "{:?}", h.decisions());
    assert!(h.decisions().iter().all(|(_, r, _)| r != "expired"), "{:?}", h.decisions());
    let card = full(h.cp_turn_end("s")).expect("the held tip shows at the task's next turn end");
    assert_eq!(card.tip_id, "next_rung.written_brief");
}

/// The same late-label tip with no new turn after it: its wait runs four hours from the decision, and what kept it
/// back there (the quiet time) is what the record says, never "expired".
#[test]
fn a_late_label_tip_left_waiting_past_its_wait_is_held_for_the_quiet_time() {
    let mut h = H::new();
    h.seed();
    with_labeller(&mut h);
    let task = h.prompt("copilot-cli", "s", UNLIKE);
    assert!(full(h.cp_turn_end("s")).is_none(), "a short turn: it ends before the label is back");
    h.prompt("claude-code", "cc", NEW);
    store_label(&h, &task, "s", "tests", 0.9);
    h.svc.on_kind_label(&task).unwrap();
    let stop = h.ev("claude-code", "cc", EventBody::Stop(StopPayload { stop_hook_active: false, prompt_id: None }));
    let shown = h.svc.take_card(&stop, None, true).expect("the other tool's tip shows: the quiet time starts");
    h.svc.card_shown(&shown.card_id, "claude-code", "cc");
    assert!(full(h.svc.tip_line("copilot-cli", Some("s"))).is_none(), "the status line asks inside the quiet time");
    h.advance(4 * HOUR + MIN);
    h.svc.expire_stale().unwrap();
    assert!(h.decisions().contains(&("hold".into(), "quiet_period".into(), 1)), "{:?}", h.decisions());
    assert!(h.decisions().iter().all(|(_, r, _)| r != "expired"), "{:?}", h.decisions());
}
