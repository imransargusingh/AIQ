//! Tips and prompts are conserved: random histories checked against the test's own record (DC-173, the class control).
//!
//! Each tip loss found so far sat on a path no test had walked: a tip the budget refused at the hand-out that the
//! core later called "expired", a tip recorded as shown when its renderer had stopped waiting, a held tip never
//! decided again. Each has its own regression test. This test walks the paths nobody has listed: any order of what a
//! person and their tools do (prompts, turn ends, each tool's renderer asking for a tip and printing it, giving it
//! back or dying with it, answers, a pause, a new daily cap, new sessions, waits from a second to a day) and of what
//! the core does by itself (a label coming back, an idle tick, a restart), on a computer set up one way or another
//! (`Setup`: with or without the VS Code extension, Copilot CLI's tip in the chat on or off, a local day that turns
//! early in the history or late).
//!
//! The test keeps its own record of what every renderer was given: what the person saw. It checks the core against
//! that record and the stored rows:
//! - **prompts**: every prompt and turn end sent is stored, once, however often it is sent again (and none that
//!   was sent during a pause: nothing is captured then);
//! - **shown**: the tips the store calls shown are the tips a renderer printed, on the tool that printed them;
//! - **budget**: by the test's own count no tip is handed out while AIQ is paused, inside the quiet time, twice in a
//!   session, past the daily cap, while another one is being printed, after the person turned it off or snoozed it,
//!   after its wait has run out, or a second time;
//! - **refusals**: when a renderer asks after a turn's end, a tip waits for it and it gets none, the test's own count
//!   says what in the budget was in the way;
//! - **reasons**: a tip the quiet time or the cap refused never ends as "expired", and a dropped tip stays dropped;
//! - **nothing left waiting** (the end of every history): once each session's turn has ended with the budget free
//!   and its renderer printing, no tip of an open task is still held for the budget and none still waits.
//!
//! Not walked here: events that arrive late or out of order (for the live task, service.rs
//! `the_live_task_is_the_read_views_task_through_idle_ticks_and_core_restarts`), a clock or time zone that moves
//! back, and tips shown on another computer.
use aiq_contracts::card::CardV1;
use aiq_contracts::codes;
use aiq_contracts::event::{EventBody, EventV1, PromptPayload, SCHEMA, StopPayload};
use aiq_core::counters::Counters;
use aiq_core::pack::BundledPack;
use aiq_core::service::{
    HANDOVER_CONFIRM_MS, LabelRequest, MAX_DAILY_CAP, READY_TURN_MAX_MS, SETTING_COPILOT_TIP_IN_CHAT, SETTING_PAUSED,
    Service, TipLineOut, VSCODE_FALLBACK_AFTER_MS,
};
use aiq_core::sysclock::format_rfc3339_ms;
use aiq_domain::PackSource;
use aiq_domain::clock::{Clock, DAY_MS, Now, local_day};
use aiq_store::{KindLabelRow, ReadyCard, Store};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};
use tempfile::TempDir;

#[path = "support/judged.rs"]
mod judged;

const SEC: i64 = 1_000;
const MIN: i64 = 60 * SEC;
const HOUR: i64 = 60 * MIN;
const T0: i64 = 1_793_448_000_000; // 2026-10-31T12:00:00Z

const CLAUDE: &str = "claude-code";
const CLI: &str = "copilot-cli";
const VSCODE: &str = "vscode";
/// One slot is one terminal or window; a `fresh` prompt opens a new session in it.
const SLOTS: [&str; 6] = [CLAUDE, CLAUDE, CLI, CLI, VSCODE, VSCODE];

/// Three analyzed tasks of one kind ("Writing tests"): the kind whose next step is coached.
const SEEDED: [&str; 3] = [
    "write unit tests for the parser module covering empty input and bad tokens",
    "write unit tests for the config loader covering empty input and missing keys",
    "write unit tests for the parser errors covering empty input",
];
/// What the person types. The first two read like the seeded kind (a tip is decided at the prompt), the third like
/// nothing seeded (a label is asked for, and the tip is decided when it comes back), then a follow-up and a greeting.
const TEXTS: [&str; 5] = [
    "write unit tests for the lexer module covering empty input",
    "write unit tests for the token reader covering empty input and bad tokens",
    "the session cookie expires too soon after login, can you look into it",
    "also cover unicode input",
    "hi",
];
/// One ask sent four times in other words: the re-prompt tip.
const REPROMPTS: [&str; 4] = [
    "refactor the login handler to return typed errors",
    "refactor login handler so it returns typed errors",
    "login handler refactor: return typed errors please",
    "please refactor the login handler, typed errors returned",
];

/// What is in the way of a tip, by the test's own count.
const PAUSED: &str = "AIQ is paused";
const PRINTING: &str = "another tip is being printed";
const SESSION: &str = "one tip a session";
const QUIET: &str = "the quiet time";
const CAP: &str = "the daily cap";
/// The reasons a tip is held for the budget: a wait, decided again at its task's next turn end.
const BUDGET_HOLDS: [&str; 4] = ["quiet_period", "one_at_a_time", "daily_cap", "session_budget"];
/// Rounds of free turn ends the end of a history may take before no tip moves.
const DRAIN_ROUNDS: usize = 12;
/// Histories `the_histories_walk_every_road` runs.
const HISTORIES: usize = 200;
/// Counters that say the core swallowed a failure: a store error, a second tip for one session, a "printed" note
/// for a tip it did not hand out, an event it could not read. No history here may raise one.
const SWALLOWED: [&str; 6] = [
    codes::STORE_OPEN,
    codes::STORE_WRITE,
    codes::STORE_APPEND_ONLY,
    codes::DELIVERY_CONFLICT,
    codes::CARD_SHOWN_UNKNOWN,
    codes::INGEST_SHAPE,
];

/// The roads the checks stand on. `the_histories_walk_every_road` fails when the random histories stop reaching one:
/// the property would then pass on nothing.
const HOOK_SHOWN: &str = "a turn-end hook printed a tip";
const LINE_SHOWN: &str = "the status line showed its session's tip";
const LINE_SHOWN_VSCODE: &str = "the status line showed a VS Code tip";
const LINE_LEFT_VSCODE: &str = "the status line left a VS Code tip to the extension";
const POLL_SHOWN: &str = "the VS Code poll got a tip";
const GIVEN_BACK: &str = "a tip was given back";
const DIED: &str = "a renderer took a tip and died";
const REFUSED_QUIET: &str = "a waiting tip was refused for the quiet time";
const REFUSED_CAP: &str = "a waiting tip was refused for the daily cap";
const REFUSED_PRINTING: &str = "a waiting tip was refused while another was being printed";
const REFUSED_PAUSED: &str = "a waiting tip was refused while AIQ was paused";
const HELD_THEN_SHOWN: &str = "a tip held for the budget was shown later";
const WAIT_ENDED_HELD: &str = "a waiting tip was held when its wait ended";
const LATE_HELD: &str = "a tip decided after its turn's end was held when its wait ended";
const EXPIRED: &str = "a waiting tip expired";
const ANSWER_DROPPED: &str = "a tip was dropped for the person's answer";
const FROM_LABEL: &str = "a label decided a tip";
const REPROMPT_TIP: &str = "a re-prompt tip was decided";
const RESTART_WITH_TIP: &str = "the core restarted with a tip waiting or held";
const ROADS: [&str; 19] = [
    HOOK_SHOWN,
    LINE_SHOWN,
    LINE_SHOWN_VSCODE,
    LINE_LEFT_VSCODE,
    POLL_SHOWN,
    GIVEN_BACK,
    DIED,
    REFUSED_QUIET,
    REFUSED_CAP,
    REFUSED_PRINTING,
    REFUSED_PAUSED,
    HELD_THEN_SHOWN,
    WAIT_ENDED_HELD,
    LATE_HELD,
    EXPIRED,
    ANSWER_DROPPED,
    FROM_LABEL,
    REPROMPT_TIP,
    RESTART_WITH_TIP,
];

#[derive(Clone)]
struct Clk {
    ms: Arc<Mutex<i64>>,
    offset_min: i32,
}
impl Clock for Clk {
    fn now(&self) -> Now {
        Now { utc_ms: *self.ms.lock().unwrap(), offset_min: self.offset_min }
    }
}

/// How one history's computer is set up.
#[derive(Debug, Clone, Copy)]
struct Setup {
    /// The VS Code extension runs and asks for tips. Without it, Copilot CLI's status line shows VS Code's tips.
    extension: bool,
    /// Copilot CLI prints a tip in the chat at a turn's end (the setting's default). Off: only its status line
    /// shows tips.
    chat: bool,
    /// Minutes east of UTC. At +330 the local day turns half an hour into the history.
    offset_min: i32,
}

/// What a renderer does with the tip it is handed.
#[derive(Debug, Clone, Copy)]
enum How {
    /// It prints the tip and says so.
    Prints,
    /// The core cannot pass the tip on (the renderer's wait had ended) and takes it back.
    GivesBack,
    /// It takes the tip and is never heard of again.
    Dies,
}

/// A prompt in the slot's session, or in a new session there (`fresh`: the person opened a new one).
#[derive(Debug, Clone, Copy)]
struct Ask {
    slot: usize,
    fresh: bool,
    text: usize,
}

#[derive(Debug, Clone)]
enum Op {
    Prompt(Ask),
    /// A whole short turn: the prompt, 20 seconds of work, the turn's end, and the tool's renderer asking at once
    /// (the turn-end hook; Copilot CLI's status line after its hook; the VS Code extension's poll).
    Turn(Ask, How),
    Reprompts {
        slot: usize,
    },
    /// A turn ends: one of the turns running now (`pick`), or a slot's session when none runs. Claude Code and
    /// Copilot CLI ask for a tip there (the turn-end hook).
    TurnEnd {
        pick: usize,
        how: How,
    },
    /// Copilot CLI draws its status line.
    StatusLine {
        slot: usize,
    },
    /// The VS Code extension asks for a tip.
    Poll {
        how: How,
    },
    /// The renderers that ask by themselves come round (`World::renderers`).
    Renderers {
        how: How,
    },
    /// The oldest label still asked for comes back.
    Label {
        sure: bool,
    },
    /// The person answers: a tip they saw (helpful, not helpful, snooze, off) or, in AIQ home, a tip by name (on,
    /// off).
    Answer {
        which: usize,
        answer: usize,
    },
    /// An event sent before arrives again (a hook's spooled copy).
    Again {
        which: usize,
    },
    Restart,
    /// The core's idle tick.
    Tick,
    Cap {
        cap: u32,
    },
    /// The person pauses AIQ for the next `steps` steps; the renderers come round at once.
    Pause {
        steps: u8,
    },
}

fn how() -> impl Strategy<Value = How> {
    prop_oneof![3 => Just(How::Prints), 1 => Just(How::GivesBack), 1 => Just(How::Dies)]
}

/// Mostly asks a tip can come from (the seeded kind, or one a label names).
fn text() -> impl Strategy<Value = usize> {
    prop_oneof![3 => Just(0usize), 3 => Just(1usize), 3 => Just(2usize), 1 => Just(3usize), 1 => Just(4usize)]
}

fn ask() -> impl Strategy<Value = Ask> {
    (0usize..6, proptest::bool::weighted(0.3), text()).prop_map(|(slot, fresh, text)| Ask { slot, fresh, text })
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        6 => ask().prop_map(Op::Prompt),
        6 => (ask(), how()).prop_map(|(ask, how)| Op::Turn(ask, how)),
        1 => (0usize..6).prop_map(|slot| Op::Reprompts { slot }),
        6 => (0usize..12, how()).prop_map(|(pick, how)| Op::TurnEnd { pick, how }),
        2 => (2usize..4).prop_map(|slot| Op::StatusLine { slot }),
        2 => how().prop_map(|how| Op::Poll { how }),
        4 => how().prop_map(|how| Op::Renderers { how }),
        4 => proptest::bool::weighted(0.75).prop_map(|sure| Op::Label { sure }),
        2 => (0usize..8, 0usize..6).prop_map(|(which, answer)| Op::Answer { which, answer }),
        1 => (0usize..64).prop_map(|which| Op::Again { which }),
        1 => Just(Op::Restart),
        1 => Just(Op::Tick),
        2 => (0usize..4).prop_map(|i| Op::Cap { cap: [0, 1, 2, 5][i] }),
        1 => (1u8..4).prop_map(|steps| Op::Pause { steps }),
    ]
}

/// How long until the next step: mostly seconds and minutes, as on a busy day with several agents at work, where the
/// budget's rules meet; sometimes past the quiet time and the idle gap (31 minutes), a long run (2 hours), the
/// longest wait of a tip (5 hours), a day.
fn wait() -> impl Strategy<Value = i64> {
    prop_oneof![
        3 => Just(SEC),
        3 => Just(6 * SEC),
        6 => Just(MIN),
        5 => Just(10 * MIN),
        2 => Just(31 * MIN),
        1 => Just(2 * HOUR),
        1 => Just(5 * HOUR),
        1 => Just(25 * HOUR),
    ]
}

fn setup() -> impl Strategy<Value = Setup> {
    let offset = prop_oneof![2 => Just(0), 1 => Just(330), 1 => Just(-480)];
    (proptest::bool::weighted(0.7), proptest::bool::weighted(0.7), offset)
        .prop_map(|(extension, chat, offset_min)| Setup { extension, chat, offset_min })
}

/// A waiting tip the quiet time or the cap refused at an ask.
struct KeptBack {
    /// The tip as it waited then: its decision's time names the wait it was in.
    waiting: ReadyCard,
    why: &'static str,
    at: i64,
}

/// A tip a renderer printed: the test's record of what the person saw.
struct Show {
    card_id: String,
    tip_id: String,
    at: i64,
    tool: &'static str,
    session: String,
}

struct World {
    _dir: TempDir,
    path: std::path::PathBuf,
    setup: Setup,
    clock: Clk,
    svc: Service<Clk>,
    /// The core's counters, kept across its restarts.
    counters: Arc<Counters>,
    /// How often each of `ROADS` was walked.
    walked: BTreeMap<&'static str, u32>,
    /// Labels the core asked for, in order, and how many have come back.
    asked: Arc<Mutex<Vec<LabelRequest>>>,
    labelled: usize,
    events: u64,
    generation: [u32; 6],
    /// Every session used, with its tool, and those whose turn runs now (their last event is a prompt).
    sessions: Vec<(&'static str, String)>,
    running: Vec<(&'static str, String)>,
    quiet_ms: i64,
    expiry_ms: i64,
    snooze_ms: i64,
    // The test's own record.
    /// Every event sent, once each.
    sent: Vec<EventV1>,
    shows: Vec<Show>,
    /// When each tip was taken by a renderer that then died: it counts as being printed for a while.
    printing: Vec<i64>,
    /// The person's last off, on or snooze per tip, with its time.
    answers: HashMap<String, (i64, &'static str)>,
    cap: u32,
    /// AIQ is paused for this many more steps.
    paused: Option<u8>,
    /// When the VS Code extension last asked, as the core remembers it (not across a restart).
    extension_asked: Option<i64>,
    /// Tips the quiet time or the cap refused at an ask.
    kept_back: HashMap<String, KeptBack>,
    /// Every turn end sent: tool, session, time.
    stops: Vec<(&'static str, String, i64)>,
    /// What each step did to the tips, for the message of a failing history.
    log: Vec<String>,
    // The stored rows at the last check.
    /// Each tip's state: outcome, reason, shown.
    states: BTreeMap<String, (String, String, bool)>,
    /// The waiting tips.
    waiting: HashMap<String, ReadyCard>,
    /// Each tip's name.
    tips: BTreeMap<String, String>,
    /// Tips that were held for the budget at some check.
    once_held: BTreeSet<String>,
}

fn prompt_body(text: &str) -> EventBody {
    EventBody::Prompt(PromptPayload {
        text: Some(text.into()),
        chars: text.len() as u64,
        prompt_id: None,
        truncated: false,
    })
}

impl World {
    fn new(setup: Setup) -> Self {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("aiq.db");
        let clock = Clk { ms: Arc::new(Mutex::new(T0)), offset_min: setup.offset_min };
        let pack = BundledPack.load().unwrap();
        let (quiet_ms, expiry_ms) = (pack.trigger.quiet_min as i64 * MIN, pack.trigger.ready_expiry_min as i64 * MIN);
        let snooze_ms = pack.coach.snooze_days as i64 * DAY_MS;
        let counters = Arc::new(Counters::default());
        let svc = Service::new(Store::open(&path).unwrap(), pack, clock.clone(), counters.clone()).unwrap();
        let mut w = Self {
            _dir: dir,
            path,
            setup,
            clock,
            svc,
            counters,
            walked: BTreeMap::new(),
            asked: Arc::default(),
            labelled: 0,
            events: 0,
            generation: [0; 6],
            sessions: vec![],
            running: vec![],
            quiet_ms,
            expiry_ms,
            snooze_ms,
            sent: vec![],
            shows: vec![],
            printing: vec![],
            answers: HashMap::new(),
            cap: 0,
            paused: None,
            extension_asked: None,
            kept_back: HashMap::new(),
            stops: vec![],
            log: vec![],
            states: BTreeMap::new(),
            waiting: HashMap::new(),
            tips: BTreeMap::new(),
            once_held: BTreeSet::new(),
        };
        for (i, text) in SEEDED.iter().enumerate() {
            w.advance(MIN);
            let id = w.prompt(CLI, &format!("old{i}"), text);
            w.svc.store().insert_judgment(&judged::judgment(&id, "tests")).unwrap();
            w.advance(2 * HOUR);
        }
        w.wire_labeller();
        w.svc.set("judge", "auto").unwrap();
        if !setup.chat {
            w.svc.set(SETTING_COPILOT_TIP_IN_CHAT, "off").unwrap();
        }
        w.cap = w.svc.daily_cap();
        w
    }

    fn wire_labeller(&mut self) {
        let asked = self.asked.clone();
        self.svc.set_label_requester(Box::new(move |r| asked.lock().unwrap().push(r)));
    }

    fn now(&self) -> i64 {
        *self.clock.ms.lock().unwrap()
    }

    fn advance(&self, ms: i64) {
        *self.clock.ms.lock().unwrap() += ms;
    }

    fn day(&self, utc_ms: i64) -> i64 {
        local_day(utc_ms, self.setup.offset_min)
    }

    fn walk(&mut self, road: &'static str) {
        *self.walked.entry(road).or_insert(0) += 1;
    }

    /// The slot's session now.
    fn session(&self, slot: usize) -> String {
        format!("s{slot}.{}", self.generation[slot])
    }

    /// A new event, noted as sent. Nothing is captured while AIQ is paused: an event sent then is no part of the
    /// record, as it is no part of the store.
    fn event(&mut self, tool: &'static str, session: &str, body: EventBody) -> EventV1 {
        self.events += 1;
        if !self.sessions.iter().any(|(t, s)| *t == tool && s == session) {
            self.sessions.push((tool, session.to_owned()));
        }
        if self.paused.is_none() {
            self.running.retain(|(t, s)| !(*t == tool && s == session));
            match &body {
                EventBody::Prompt(_) => self.running.push((tool, session.to_owned())),
                EventBody::Stop(_) => self.stops.push((tool, session.to_owned(), self.now())),
            }
        }
        let e = EventV1 {
            schema: SCHEMA.into(),
            event_id: format!("{:013}-{:06}", self.now(), self.events),
            surface: tool.into(),
            surface_session_id: session.into(),
            seq: None,
            ts: format_rfc3339_ms(self.now()),
            collector_version: "test".into(),
            cwd: None,
            projects: false,
            transcript: None,
            body,
        };
        if self.paused.is_none() {
            self.sent.push(e.clone());
        }
        e
    }

    /// A prompt; returns its event id.
    fn prompt(&mut self, tool: &'static str, session: &str, text: &str) -> String {
        let e = self.event(tool, session, prompt_body(text));
        self.svc.ingest(&e, None);
        e.event_id
    }

    fn step(&mut self, wait: i64, op: &Op) -> Result<(), String> {
        self.advance(wait);
        if let Some(left) = self.paused {
            self.paused = left.checked_sub(1);
            if self.paused.is_none() {
                self.svc.set(SETTING_PAUSED, "false").unwrap();
            }
        }
        match *op {
            Op::Prompt(Ask { slot, fresh, text }) => {
                self.generation[slot] += u32::from(fresh);
                self.prompt(SLOTS[slot], &self.session(slot), TEXTS[text]);
            }
            Op::Turn(Ask { slot, fresh, text }, how) => {
                self.generation[slot] += u32::from(fresh);
                let (tool, session) = (SLOTS[slot], self.session(slot));
                self.prompt(tool, &session, TEXTS[text]);
                self.advance(20 * SEC);
                self.turn_end(tool, &session, how)?;
                match tool {
                    // The extension asks where it runs; a Copilot CLI status line draws after it.
                    VSCODE => {
                        self.poll(how)?;
                        self.status_line(&self.session(2 + slot % 2))?
                    }
                    CLI => self.status_line(&session)?,
                    _ => {}
                }
            }
            Op::Reprompts { slot } => {
                for text in REPROMPTS {
                    self.advance(MIN);
                    self.prompt(SLOTS[slot], &self.session(slot), text);
                }
            }
            Op::TurnEnd { pick, how } => {
                // Now and then a session with no turn running gets a turn end too (a second one, or one with no prompt).
                let (tool, session) = match self.running.get(pick % self.running.len().max(1)) {
                    Some(turn) if pick < 10 => turn.clone(),
                    _ => (SLOTS[pick % 6], self.session(pick % 6)),
                };
                self.turn_end(tool, &session, how)?
            }
            Op::StatusLine { slot } => self.status_line(&self.session(slot))?,
            Op::Poll { how } => self.poll(how)?,
            Op::Renderers { how } => self.renderers(how)?,
            Op::Label { sure } => self.label(sure),
            Op::Answer { which, answer } => self.answer(which, answer),
            Op::Again { which } => {
                let e = self.sent[which % self.sent.len()].clone();
                self.svc.ingest(&e, None);
            }
            Op::Restart => {
                if self.states.values().any(|(outcome, reason, shown)| {
                    !shown && (outcome == "show_ready" || BUDGET_HOLDS.contains(&reason.as_str()))
                }) {
                    self.walk(RESTART_WITH_TIP);
                }
                self.svc = Service::new(
                    Store::open(&self.path).unwrap(),
                    BundledPack.load().unwrap(),
                    self.clock.clone(),
                    self.counters.clone(),
                )
                .unwrap();
                self.wire_labeller();
                // What the core held in memory is gone: the tips being printed, and when the extension asked.
                self.printing.clear();
                self.extension_asked = None;
            }
            Op::Tick => {
                self.svc.prune();
                self.svc.expire_stale().unwrap();
            }
            Op::Cap { cap } => self.set_cap(cap),
            Op::Pause { steps } => {
                self.svc.set(SETTING_PAUSED, "true").unwrap();
                self.paused = Some(steps);
                self.renderers(How::Prints)? // they keep asking, and get nothing
            }
        }
        self.check(format!("+{}s {op:?}", wait / SEC))
    }

    /// The renderers that ask by themselves come round: the extension, then both Copilot CLI status lines.
    fn renderers(&mut self, how: How) -> Result<(), String> {
        self.poll(how)?;
        self.status_line(&self.session(2))?;
        self.status_line(&self.session(3))
    }

    fn set_cap(&mut self, cap: u32) {
        self.svc.set("daily_cap", &cap.to_string()).unwrap();
        self.cap = cap;
        // The core reads the cap in force when a wait is closed, so a refusal under another cap proves nothing.
        self.kept_back.retain(|_, k| k.why != CAP);
    }

    /// The agent finishes a turn. Claude Code's and Copilot CLI's turn-end hook asks for the session's tip; no hook
    /// waits on a VS Code turn end (the extension polls). With the tip in the chat turned off, Copilot CLI's hook
    /// gets none: its status line shows the tip.
    fn turn_end(&mut self, tool: &'static str, session: &str, how: How) -> Result<(), String> {
        let e = self.event(tool, session, EventBody::Stop(StopPayload { stop_hook_active: false, prompt_id: None }));
        if tool == VSCODE {
            self.svc.ingest(&e, None);
            return Ok(());
        }
        let in_chat = tool != CLI || self.setup.chat;
        match self.svc.take_card(&e, None, true) {
            Some(card) if in_chat => self.handed(card, tool, session, how),
            Some(card) => Err(format!("tip {} went to Copilot CLI's chat, which is turned off", card.card_id)),
            None if !in_chat => Ok(()),
            None => match self.svc.store().ready_card(tool, session).unwrap() {
                Some(w) if self.in_the_way(tool, session, &w).is_none() => Err(unexplained(tool, &w)),
                _ => Ok(()),
            },
        }
    }

    /// Copilot CLI draws its status line: the session's own waiting tip after its turn's end, or a VS Code one when
    /// the extension has not asked for a while. A tip the line draws is shown; the core records it at once.
    fn status_line(&mut self, session: &str) -> Result<(), String> {
        loop {
            let dropped = self.dropped_for_an_answer();
            // The tips this draw can take, as they wait before it: VS Code's, and the session's own.
            let mut before = self.svc.store().ready_cards_on(VSCODE).unwrap();
            before.extend(self.svc.store().ready_card(CLI, session).unwrap());
            if let Some(TipLineOut::Full(card)) = self.svc.tip_line(CLI, Some(session)) {
                return match self.shows.iter().find(|s| s.card_id == card.card_id) {
                    // Drawn again where it was shown: the line keeps a tip for a while.
                    Some(s) if s.tool == CLI && s.session == session => Ok(()),
                    Some(s) => {
                        Err(format!("tip {} shown on {} was drawn on another status line", card.card_id, s.tool))
                    }
                    None => {
                        let Some(waiting) = before.into_iter().find(|w| w.card_id == card.card_id) else {
                            return Err(format!(
                                "the status line drew tip {}, which did not wait for it",
                                card.card_id
                            ));
                        };
                        if waiting.surface == VSCODE && self.extension_asks() {
                            return Err(format!(
                                "the status line drew VS Code's tip {} though the extension asks for tips",
                                card.card_id
                            ));
                        }
                        if self.running.iter().any(|(t, s)| *t == CLI && s == session) {
                            return Err(format!("the status line drew tip {} while its agent worked", card.card_id));
                        }
                        self.may_show(&card, &waiting, CLI, session)?;
                        self.shown(&card, CLI, session);
                        self.walk(if waiting.surface == CLI { LINE_SHOWN } else { LINE_SHOWN_VSCODE });
                        Ok(())
                    }
                };
            }
            if self.shows.iter().any(|s| s.tool == CLI && s.session == session) {
                return Ok(()); // the session's one tip was shown: the line is past it
            }
            if self.svc.store().last_event_kind(CLI, session).unwrap().as_deref() != Some("stop") {
                return Ok(()); // mid-turn: nothing is shown while the agent works
            }
            let waiting = match self.svc.store().ready_card(CLI, session).unwrap() {
                Some(w) => Some(w),
                None if self.extension_asks() => {
                    // The extension asks for VS Code's tips: the line leaves them to it.
                    if self.vscode_waiting().is_some() && self.budget(CLI, session).is_none() {
                        self.walk(LINE_LEFT_VSCODE);
                    }
                    None
                }
                None => self.vscode_waiting(),
            };
            let Some(w) = waiting else { return Ok(()) };
            if self.in_the_way(CLI, session, &w).is_some() {
                return Ok(());
            }
            // A tip dropped in this draw for the person's answer made room for the next one: the line draws again.
            if self.dropped_for_an_answer() == dropped {
                return Err(unexplained(CLI, &w));
            }
        }
    }

    /// The VS Code extension asks, where it runs: the oldest waiting VS Code tip whose turn has ended.
    fn poll(&mut self, how: How) -> Result<(), String> {
        if !self.setup.extension {
            return Ok(());
        }
        loop {
            self.extension_asked = Some(self.now());
            let dropped = self.dropped_for_an_answer();
            if let Some((card, session)) = self.svc.offer_card_any(VSCODE) {
                return self.handed(card, VSCODE, &session, how);
            }
            let Some(w) = self.vscode_waiting() else { return Ok(()) };
            if self.in_the_way(VSCODE, &w.session, &w).is_some() {
                return Ok(());
            }
            // As on the status line: the extension's next poll.
            if self.dropped_for_an_answer() == dropped {
                return Err(unexplained(VSCODE, &w));
            }
        }
    }

    fn extension_asks(&self) -> bool {
        self.extension_asked.is_some_and(|at| self.now() - at < VSCODE_FALLBACK_AFTER_MS)
    }

    /// The oldest waiting VS Code tip whose turn has ended.
    fn vscode_waiting(&self) -> Option<ReadyCard> {
        let store = self.svc.store();
        store
            .ready_cards_on(VSCODE)
            .unwrap()
            .into_iter()
            .find(|c| store.last_event_kind(VSCODE, &c.session).unwrap().as_deref() == Some("stop"))
    }

    /// Tips dropped because the person had turned them off or snoozed them.
    fn dropped_for_an_answer(&self) -> usize {
        let rows = self.svc.store().card_funnel_since(0).unwrap();
        rows.iter().filter(|r| r.outcome == "drop" && matches!(r.reason.as_str(), "tip_off" | "snoozed")).count()
    }

    /// A renderer was handed a tip: its session's waiting one, and the budget and the person's answers must allow it
    /// by the test's own count.
    fn handed(&mut self, card: CardV1, tool: &'static str, session: &str, how: How) -> Result<(), String> {
        let waiting = self.svc.store().ready_card(tool, session).unwrap().filter(|w| w.card_id == card.card_id);
        let Some(waiting) = waiting else {
            return Err(format!("tip {} was handed to {tool} and is not its session's waiting tip", card.card_id));
        };
        self.may_show(&card, &waiting, tool, session)?;
        match how {
            How::Prints => {
                self.svc.card_shown(&card.card_id, tool, session);
                self.shown(&card, tool, session);
                self.walk(if tool == VSCODE { POLL_SHOWN } else { HOOK_SHOWN });
            }
            How::GivesBack => {
                self.svc.hand_back(&card.card_id);
                let ready = self.svc.store().ready_card(tool, session).unwrap().map(|r| r.card_id);
                if ready.as_deref() != Some(card.card_id.as_str()) {
                    return Err(format!("tip {} was given back and is not waiting again", card.card_id));
                }
                self.walk(GIVEN_BACK);
            }
            How::Dies => {
                self.printing.push(self.now());
                self.walk(DIED);
            }
        }
        Ok(())
    }

    fn shown(&mut self, card: &CardV1, tool: &'static str, session: &str) {
        self.shows.push(Show {
            card_id: card.card_id.clone(),
            tip_id: card.tip_id.clone(),
            at: self.now(),
            tool,
            session: session.to_owned(),
        });
    }

    /// `waiting`: the tip as it waited (for the status line a VS Code tip may wait in another tool's session).
    fn may_show(&self, card: &CardV1, waiting: &ReadyCard, tool: &str, session: &str) -> Result<(), String> {
        if self.shows.iter().any(|s| s.card_id == card.card_id) {
            return Err(format!("tip {} was handed out after it had been shown", card.card_id));
        }
        if let Some(why) = self.budget(tool, session) {
            return Err(format!("tip {} was handed to {tool} past the budget: {why}", card.card_id));
        }
        if self.running.iter().any(|(t, s)| *t == waiting.surface && *s == waiting.session) {
            return Err(format!("tip {} was handed to {tool} while its turn was still running", card.card_id));
        }
        if self.stale(waiting) {
            return Err(format!("tip {} was handed to {tool} after its wait had run out", card.card_id));
        }
        match self.answers.get(&card.tip_id) {
            Some((_, "off")) => {
                Err(format!("tip {} ({}) was handed out though it is turned off", card.card_id, card.tip_id))
            }
            Some((at, "snooze")) if self.now() < at + self.snooze_ms => {
                Err(format!("tip {} ({}) was handed out though it is snoozed", card.card_id, card.tip_id))
            }
            _ => Ok(()),
        }
    }

    /// The first turn end of the tip's session since it was decided, by the events sent.
    fn ended_since(&self, waiting: &ReadyCard) -> Option<i64> {
        let since = |(tool, session, at): &(&str, String, i64)| {
            (*tool == waiting.surface && *session == waiting.session && *at >= waiting.decided_utc_ms).then_some(*at)
        };
        self.stops.iter().filter_map(since).min()
    }

    /// The tip's wait has run out by the test's count: its turn ended longer ago than a tip waits, or, with no turn
    /// end since and its session's turn over (a label that came back late), it was decided longer ago than such a tip
    /// waits. A tip whose turn is still running never runs out (DC-189).
    fn stale(&self, waiting: &ReadyCard) -> bool {
        let now = self.now();
        match self.ended_since(waiting) {
            Some(ended) => now - ended > self.expiry_ms,
            None => {
                let running = self.running.iter().any(|(t, s)| *t == waiting.surface && *s == waiting.session);
                !running && now - waiting.decided_utc_ms > READY_TURN_MAX_MS
            }
        }
    }

    /// What in the tip budget is in the way of a tip for this session now, by what the renderers printed.
    fn budget(&self, tool: &str, session: &str) -> Option<&'static str> {
        let now = self.now();
        let today = self.shows.iter().filter(|s| self.day(s.at) >= self.day(now)).count();
        if self.paused.is_some() {
            Some(PAUSED)
        } else if self.printing.iter().any(|at| now - at < HANDOVER_CONFIRM_MS) {
            Some(PRINTING)
        } else if self.shows.iter().any(|s| s.tool == tool && s.session == session) {
            Some(SESSION)
        } else if self.shows.iter().any(|s| now - s.at < self.quiet_ms) {
            Some(QUIET)
        } else if today as u32 >= self.cap {
            Some(CAP)
        } else {
            None
        }
    }

    /// A renderer asked and got none while `waiting` was there for it: what was in the way. The quiet time and the
    /// cap are remembered against the tip, for the wait it is in.
    fn in_the_way(&mut self, tool: &str, session: &str, waiting: &ReadyCard) -> Option<&'static str> {
        let why = self.budget(tool, session)?;
        if why == QUIET || why == CAP {
            let kept = KeptBack { waiting: waiting.clone(), why, at: self.now() };
            self.kept_back.insert(waiting.card_id.clone(), kept);
        }
        match why {
            QUIET => self.walk(REFUSED_QUIET),
            CAP => self.walk(REFUSED_CAP),
            PRINTING => self.walk(REFUSED_PRINTING),
            PAUSED => self.walk(REFUSED_PAUSED),
            _ => {}
        }
        Some(why)
    }

    /// The oldest label the core still waits for comes back, sure of the kind or not.
    fn label(&mut self, sure: bool) {
        let Some(req) = self.asked.lock().unwrap().get(self.labelled).cloned() else { return };
        self.labelled += 1;
        let confidence = Some(if sure { 0.9 } else { 0.4 });
        let row = KindLabelRow {
            label_id: format!("label-{}", self.labelled),
            task_id: req.task_id.clone(),
            surface: req.surface,
            surface_session_id: req.session,
            provider: CLI.into(),
            model: Some("small".into()),
            outcome: "ok".into(),
            job: Some("code_change".into()),
            job_confidence: confidence,
            task_type: Some("tests".into()),
            task_type_confidence: confidence,
            requested_utc_ms: req.requested_ms,
            started_utc_ms: req.requested_ms,
            latency_ms: self.now() - req.requested_ms,
            tokens_in: Some(900),
            tokens_out: Some(30),
            cost_usd: None,
            utc_ms: self.now(),
        };
        let tips = self.svc.store().card_funnel_since(0).unwrap().len();
        self.svc.store().insert_kind_label(&row).unwrap();
        self.svc.on_kind_label(&req.task_id).unwrap();
        if self.svc.store().card_funnel_since(0).unwrap().len() > tips {
            self.walk(FROM_LABEL);
        }
    }

    fn answer(&mut self, which: usize, answer: usize) {
        let now = self.now();
        if answer < 4 {
            // On a tip the person saw.
            if self.shows.is_empty() {
                return;
            }
            let s = &self.shows[which % self.shows.len()];
            let a = ["helpful", "not_helpful", "snooze", "off"][answer];
            self.svc.tip_feedback(Some(&s.card_id), None, a, s.tool).unwrap();
            if a == "snooze" || a == "off" {
                self.answers.insert(s.tip_id.clone(), (now, a));
            }
        } else {
            // In AIQ home, by the tip's name.
            let names: BTreeSet<&String> = self.tips.values().collect();
            let Some(tip) = names.iter().nth(which % names.len().max(1)).map(|t| (*t).clone()) else { return };
            let a = if answer == 4 { "on" } else { "off" };
            self.svc.tip_feedback(None, Some(&tip), a, "home").unwrap();
            self.answers.insert(tip, (now, a));
        }
    }

    /// The stored rows against the test's record, after every step (`what`: the step, for the log).
    fn check(&mut self, what: String) -> Result<(), String> {
        if let Some(code) = SWALLOWED.iter().find(|code| self.counters.get(code) > 0) {
            return Err(format!("the core counted {code}: a failure it swallowed"));
        }
        let mut walked = vec![];
        let store = self.svc.store();
        let stored: HashMap<String, u64> = store.events_by_kind().unwrap().into_iter().collect();
        let prompts = self.sent.iter().filter(|e| matches!(e.body, EventBody::Prompt(_))).count() as u64;
        for (kind, sent) in [("prompt", prompts), ("stop", self.sent.len() as u64 - prompts)] {
            let got = stored.get(kind).copied().unwrap_or(0);
            if got != sent {
                return Err(format!("{sent} {kind} events were sent and {got} are stored"));
            }
        }
        let delivered = store.deliveries_since(0).unwrap().len();
        if delivered != self.shows.len() {
            return Err(format!(
                "renderers printed {} tips and the store holds {delivered} as shown",
                self.shows.len()
            ));
        }
        let waiting: HashMap<String, ReadyCard> = [CLAUDE, CLI, VSCODE]
            .iter()
            .flat_map(|tool| store.ready_cards_on(tool).unwrap())
            .map(|c| (c.card_id.clone(), c))
            .collect();
        let mut states = BTreeMap::new();
        for r in store.card_funnel_since(0).unwrap() {
            let state = (r.outcome.as_str(), r.reason.as_str());
            match (self.shows.iter().find(|s| s.card_id == r.card_id), r.shown_on.as_deref()) {
                (None, None) => {}
                (Some(s), Some(on)) if on == s.tool && state == ("show_ready", "ok") => {}
                (printed, on) => {
                    return Err(format!(
                        "tip {}: the store says shown on {on:?} in state {state:?}; a renderer printed it on {:?}",
                        r.card_id,
                        printed.map(|s| s.tool)
                    ));
                }
            }
            if let Some((outcome, reason, _)) = self.states.get(&r.card_id)
                && outcome == "drop"
                && (outcome.as_str(), reason.as_str()) != state
            {
                return Err(format!("tip {} was dropped ({reason}) and is now {state:?}", r.card_id));
            }
            if state == ("drop", "expired")
                && let Some(kept) = self.kept_back.get(&r.card_id)
                && self.waiting.get(&r.card_id).is_some_and(|w| w.decided_utc_ms == kept.waiting.decided_utc_ms)
                && self.in_its_wait(kept)
            {
                return Err(format!("tip {} was refused for {} and then dropped as expired", r.card_id, kept.why));
            }
            if !self.tips.contains_key(&r.card_id) {
                let json = store.card(&r.card_id).unwrap().expect("a decided tip has its card").card_json;
                let card: CardV1 = serde_json::from_str(&json).unwrap();
                if card.opportunity_id == "reprompt" {
                    walked.push(REPROMPT_TIP);
                }
                self.tips.insert(r.card_id.clone(), card.tip_id);
            }
            let shown = r.shown_on.is_some();
            let was = self.states.get(&r.card_id).map(|(outcome, _, was_shown)| (outcome.as_str(), *was_shown));
            if state.0 == "hold" && BUDGET_HOLDS.contains(&state.1) {
                self.once_held.insert(r.card_id.clone());
            }
            match was {
                Some((_, false)) if shown && self.once_held.contains(&r.card_id) => walked.push(HELD_THEN_SHOWN),
                Some(("show_ready", false)) if state.0 == "hold" => {
                    walked.push(WAIT_ENDED_HELD);
                    if self.waiting.get(&r.card_id).is_some_and(|w| self.ended_since(w).is_none()) {
                        walked.push(LATE_HELD);
                    }
                }
                Some(("show_ready", false)) if state == ("drop", "expired") => walked.push(EXPIRED),
                Some((was, _)) if was != "drop" && matches!(state, ("drop", "tip_off" | "snoozed")) => {
                    walked.push(ANSWER_DROPPED)
                }
                _ => {}
            }
            states.insert(r.card_id, (r.outcome, r.reason, shown));
        }
        if let Some(s) = self.shows.iter().find(|s| !states.contains_key(&s.card_id)) {
            return Err(format!("tip {} was printed and the store has no decision for it", s.card_id));
        }
        let moved: Vec<String> = states
            .iter()
            .filter(|(id, state)| self.states.get(*id) != Some(state))
            .map(|(id, (outcome, reason, shown))| {
                format!("{} {outcome}/{reason}{}", &id[id.len() - 6..], if *shown { " shown" } else { "" })
            })
            .collect();
        self.log.push(format!("{what}: {}", moved.join(", ")));
        self.states = states;
        self.waiting = waiting;
        walked.into_iter().for_each(|road| self.walk(road));
        Ok(())
    }

    /// The refusal fell in the tip's wait as the core counts it: from the first turn end of the tip's session after
    /// its decision, or from the decision when no turn end followed.
    fn in_its_wait(&self, kept: &KeptBack) -> bool {
        self.ended_since(&kept.waiting).is_none_or(|ended| kept.at >= ended)
    }

    /// The end of every history: each session's turn ends with the budget free and its renderer printing, round after
    /// round until no tip moves. Then no tip of a task the live side still holds open may be held for the budget in a
    /// session that has shown none, and none may still wait.
    fn drain(&mut self) -> Result<(), String> {
        if self.paused.take().is_some() {
            self.svc.set(SETTING_PAUSED, "false").unwrap();
        }
        self.set_cap(MAX_DAILY_CAP);
        let sessions = self.sessions.clone();
        for round in 0.. {
            let before = self.states.clone();
            for (tool, session) in &sessions {
                self.advance(self.quiet_ms + MIN);
                self.turn_end(tool, session, How::Prints)?;
                match *tool {
                    VSCODE if self.setup.extension => self.poll(How::Prints)?,
                    // No extension: the Copilot CLI status lines are what shows VS Code's tips.
                    VSCODE => {
                        for (_, line) in sessions.iter().filter(|(t, _)| *t == CLI) {
                            self.status_line(line)?;
                        }
                    }
                    CLI => self.status_line(session)?,
                    _ => {}
                }
                self.check(format!("the end, round {round}, {tool} {session}"))?;
            }
            // The first round ends every turn: it can move no tip and still let the next round move one.
            if round > 0 && self.states == before {
                break;
            }
            if round == DRAIN_ROUNDS {
                return Err(format!("tips still move after {DRAIN_ROUNDS} rounds of free turn ends"));
            }
        }
        for (tool, session) in &sessions {
            if self.shows.iter().any(|s| s.tool == *tool && s.session == *session) {
                continue; // one tip a session: this session's is used
            }
            let Some(task) = self.svc.engine().task_id(tool, session).map(str::to_owned) else { continue };
            if let Some(held) = self.svc.store().held_card(tool, &task).unwrap()
                && BUDGET_HOLDS.contains(&held.reason_code.as_str())
            {
                return Err(format!(
                    "tip {} of the open task in {tool} {session} is still held ({}) after a free turn end",
                    held.card_id, held.reason_code
                ));
            }
        }
        match self.waiting.keys().next() {
            Some(card) => Err(format!("tip {card} still waits after every session's free turn end")),
            None => Ok(()),
        }
    }
}

fn unexplained(tool: &str, waiting: &ReadyCard) -> String {
    format!(
        "{tool} asked after a turn's end, tip {} waited for it and nothing was in the way by the test's count, yet it \
         got none",
        waiting.card_id
    )
}

/// A computer and what happens on it: each step is a wait, then one thing.
type History = (Setup, Vec<(i64, Op)>);

fn history() -> impl Strategy<Value = History> {
    (setup(), proptest::collection::vec((wait(), op()), 1..60))
}

/// One history, checked after every step and at its end. A failure carries what each step did to the tips.
fn run((setup, steps): &History) -> Result<World, String> {
    let mut w = World::new(*setup);
    for (i, (wait, op)) in steps.iter().enumerate() {
        w.step(*wait, op).map_err(|e| format!("step {i} ({op:?}): {e}\n{}", w.log.join("\n")))?;
    }
    w.drain().map_err(|e| format!("at the end: {e}\n{}", w.log.join("\n")))?;
    Ok(w)
}

/// Random histories each run: 64, or `PROPTEST_CASES` for a longer search (3,000 take about six minutes).
fn cases() -> u32 {
    std::env::var("PROPTEST_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(64)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: cases(), .. ProptestConfig::default() })]
    /// DC-173, the class control. See the file's head for what is checked after every step and at the end.
    #[test]
    fn tips_and_prompts_are_conserved_in_any_history(history in history()) {
        run(&history).map_err(TestCaseError::fail)?;
    }
}

/// The property above passes on nothing if its histories stop reaching the states it checks (a changed rule, a
/// changed fixture, a generator that drifted). A fixed set of the same random histories must walk every road.
#[test]
fn the_histories_walk_every_road() {
    use proptest::strategy::ValueTree;
    let mut runner = proptest::test_runner::TestRunner::deterministic();
    let mut walked: BTreeMap<&str, u32> = BTreeMap::new();
    for _ in 0..HISTORIES {
        let history = history().new_tree(&mut runner).unwrap().current();
        let w = run(&history).unwrap_or_else(|e| panic!("{e}\n{history:?}"));
        for (road, n) in &w.walked {
            *walked.entry(road).or_insert(0) += n;
        }
    }
    for road in ROADS {
        println!("{:>5}  {road}", walked.get(road).copied().unwrap_or(0));
    }
    let missed: Vec<&str> = ROADS.into_iter().filter(|road| !walked.contains_key(road)).collect();
    assert!(missed.is_empty(), "{HISTORIES} histories never reached: {missed:?}");
}
