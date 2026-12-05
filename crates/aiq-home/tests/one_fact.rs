//! One fact, every reader (DC-171, the class control). A person reads one fact in several places: the Right now card,
//! the Tasks list, a task's page, the status line, `aiq status`. Each place has its own reader, and each reader's own
//! tests pass while two of them say different things (DC-070, DC-078, DC-171).
//!
//! Here one store is written the way a running AIQ writes it: every prompt and turn end goes through the core's own
//! `ingest`, Copilot's session log says what the agent did, and labels, analyses and another computer's rows arrive as
//! `aiq label`, `aiq analyze` and sync deliver them. Then the core's readers and AIQ home's read that store in the
//! same test, fact by fact.
//!
//! Where two readers are known to differ today, the pair is a line in `KNOWN`, with what each says. Each fact checks
//! every case against that list, so a difference nobody listed fails, and a listed one that is gone fails until its
//! line is deleted. Changing what a screen says is the owner's decision; this file only makes sure nobody is
//! surprised.
//!
//! To add a fact: seed its hard cases in one of the two days below, read every reader, and call `Fact::case` once a
//! case. Not reached from here: the analysis queue (in the `aiq` program), what the UI combines itself, and the text
//! the `aiq` commands print.
#[path = "support/seed.rs"]
mod seed;

use aiq_contracts::event::{EventBody, EventV1, PromptPayload, SCHEMA, StopPayload};
use aiq_contracts::frames::StatusReply;
use aiq_contracts::pack::PackV1;
use aiq_core::counters::Counters;
use aiq_core::live_trend::status_text;
use aiq_core::pack::BundledPack;
use aiq_core::paths::Paths;
use aiq_core::service::{LabelRequest, Service, TipLineOut};
use aiq_core::sysclock::format_rfc3339_ms;
use aiq_domain::PackSource;
use aiq_domain::clock::{Clock, Now};
use aiq_domain::funnel::Step;
use aiq_store::Store;
use seed::{DAY, MIN, NOW};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;

/// The facts this file reads through more than one reader.
const FACTS: [&str; 9] = [
    "kind known",
    "rung of its own",
    "estimate",
    "kind row",
    "milestone",
    "waiting for analysis",
    "prompts",
    "paused",
    "left out today",
];

/// Readers that answer differently today: (fact, case, what each says). See the module text.
const KNOWN: &[(&str, &str, &str)] = &[
    (
        "kind known",
        "between-the-bars",
        "The card and the list name a label's kind from 0.7. The tip rule needs 0.8, so the task's page and the tip \
         counts say AIQ wasn't sure what kind of task it was.",
    ),
    (
        "kind known",
        "question",
        "The card and the list name a question label's kind. The tip path counts that kind as not known until question \
         labels have proved right.",
    ),
    (
        "kind known",
        "job-unsure-kind-sure",
        "A code-change label under 0.7 on its job still gives a tip worded by its kind (that job's own bar is lower). \
         The card and the list name no kind.",
    ),
    (
        "rung of its own",
        "progress-check",
        "The tip path says a check on running work needs no tip, because such a task has no rung of its own. The card \
         and the status line still draw a rung for it while it is open.",
    ),
    (
        "estimate",
        "kind-with-a-task-left-out",
        "\"Could reach\" on the status line comes from the core's kinds, on the card from Home's (see kind row).",
    ),
    (
        "kind row",
        "code_change/fix_bug",
        "The core counts every analyzed task. Home leaves out a one-prompt task whose folder was set aside later, so \
         the kind has one task fewer there and no next step yet.",
    ),
    (
        "milestone",
        "code_change/fix_bug",
        "The status line named this milestone and said \"see it in AIQ Home\". Home's list no longer has it, for the \
         reason under kind row.",
    ),
    (
        "waiting for analysis",
        "every computer",
        "Another computer's finished task says \"queued\" on its page and counts as ahead of this computer's tasks. \
         Home's card counts this computer's tasks only, and this computer never analyzes the other one's.",
    ),
    (
        "prompts",
        "after-a-core-start",
        "The core tells a turn-end hook's prompt by the turn end it remembers; after a start it remembers none and \
         stores the prompt. The card counts every stored prompt; the list and the page leave that one out.",
    ),
    (
        "prompts",
        "folder-the-person-counts",
        "In a folder the person told AIQ to count, the core stores a turn-end hook's prompt. The card counts it; the \
         list and the page have no such rule and leave it out.",
    ),
    (
        "paused",
        "resume did not reach the core",
        "Home, the hooks and the status line read the pause file; the core reads its own setting and takes the file's \
         value only when it starts. Until then Home says AIQ is running and the core stores nothing.",
    ),
    (
        "paused",
        "pause did not reach the core",
        "The same two sources the other way round: Home says paused, `aiq status` says running.",
    ),
];

/// One fact, checked case by case against `KNOWN`.
struct Fact {
    name: &'static str,
    cases: Vec<String>,
}

impl Fact {
    fn new(name: &'static str) -> Self {
        assert!(FACTS.contains(&name), "{name} is not in FACTS");
        Self { name, cases: vec![] }
    }

    /// `same`: every reader agrees on this case. `said`: what each said, for the failure text.
    fn case(&mut self, case: &str, same: bool, said: impl std::fmt::Debug) {
        let known = KNOWN.iter().find(|k| k.0 == self.name && k.1 == case);
        match (same, known) {
            (true, None) | (false, Some(_)) => {}
            (false, None) => panic!("{}, {case}: the readers differ and KNOWN does not list it: {said:?}", self.name),
            (true, Some(k)) => {
                panic!("{}, {case}: the readers agree now ({said:?}). Delete its line from KNOWN: {}", self.name, k.2)
            }
        }
        self.cases.push(case.to_owned());
    }

    /// Every listed difference of this fact was looked at: a line whose case is gone from the seed fails here.
    fn done(self) {
        for k in KNOWN.iter().filter(|k| k.0 == self.name) {
            assert!(self.cases.iter().any(|c| c == k.1), "KNOWN lists {}, {}: no such case is checked", k.0, k.1);
        }
    }
}

#[test]
fn every_known_difference_names_a_fact_this_file_checks() {
    for k in KNOWN {
        assert!(FACTS.contains(&k.0), "KNOWN names {}, {}: no such fact", k.0, k.1);
    }
}

const CLI: &str = "copilot-cli";
const APP: &str = r"c:\users\you\source\repos\app";
const NIGHTLY: &str = r"c:\users\you\source\repos\nightly-report";
const NOTES: &str = r"c:\users\you\source\repos\notes";
const HOUR: i64 = 60 * MIN;

/// The clock the test moves and the core reads.
#[derive(Clone)]
struct SharedClock(Arc<Mutex<Now>>);
impl Clock for SharedClock {
    fn now(&self) -> Now {
        *self.0.lock().unwrap()
    }
}

/// One computer: its AIQ folder, Copilot's folder, the running core and the label requests the core made.
struct World {
    paths: Paths,
    pack: PackV1,
    clock: SharedClock,
    svc: Option<Service<SharedClock>>,
    asked: Arc<Mutex<Vec<LabelRequest>>>,
    copilot: TempDir,
    _dir: TempDir,
    n: u64,
}

impl World {
    /// A computer with AIQ installed and analysis turned on.
    fn starting_at(utc_ms: i64) -> Self {
        let dir = TempDir::new().unwrap();
        let paths = Paths::at(dir.path());
        paths.ensure_dirs().unwrap();
        let mut w = Self {
            paths,
            pack: BundledPack.load().unwrap(),
            clock: SharedClock(Arc::new(Mutex::new(Now { utc_ms, offset_min: 0 }))),
            svc: None,
            asked: Arc::default(),
            copilot: TempDir::new().unwrap(),
            _dir: dir,
            n: 0,
        };
        w.start_core();
        w.svc().set("judge", "auto").unwrap();
        w
    }

    /// The core starts (or starts again): what it kept in memory is gone, the store stays.
    fn start_core(&mut self) {
        drop(self.svc.take());
        let store = Store::open(&self.paths.db()).unwrap();
        let mut svc =
            Service::new(store, self.pack.clone(), self.clock.clone(), Arc::new(Counters::default())).unwrap();
        svc.set_copilot_home(self.copilot.path().to_owned());
        let asked = self.asked.clone();
        svc.set_label_requester(Box::new(move |r| asked.lock().unwrap().push(r)));
        self.svc = Some(svc);
    }

    fn svc(&mut self) -> &mut Service<SharedClock> {
        self.svc.as_mut().unwrap()
    }

    fn now(&self) -> Now {
        self.clock.now()
    }

    fn wait(&mut self, ms: i64) {
        self.clock.0.lock().unwrap().utc_ms += ms;
    }

    fn until(&mut self, utc_ms: i64) {
        let now = self.now().utc_ms;
        assert!(utc_ms >= now, "the seed's clock only moves forward");
        self.wait(utc_ms - now);
    }

    fn event(&mut self, session: &str, folder: &str, body: EventBody) -> EventV1 {
        self.n += 1;
        let ms = self.now().utc_ms as u64;
        EventV1 {
            schema: SCHEMA.into(),
            event_id: format!("{:08x}-{:04x}-7000-8000-{:012x}", ms >> 16, ms & 0xffff, self.n),
            surface: CLI.into(),
            surface_session_id: session.into(),
            seq: None,
            ts: format_rfc3339_ms(ms as i64),
            collector_version: "test".into(),
            cwd: Some(folder.into()),
            projects: false,
            transcript: None,
            body,
        }
    }

    /// A prompt reaches the core from Copilot CLI's hook. Returns its event id (a task's id when it starts one).
    fn says(&mut self, session: &str, folder: &str, text: &str) -> String {
        let body = EventBody::Prompt(PromptPayload {
            text: Some(text.into()),
            chars: text.len() as u64,
            prompt_id: None,
            truncated: false,
        });
        let e = self.event(session, folder, body);
        self.svc().ingest(&e, None);
        e.event_id
    }

    /// The agent's turn ends, as Copilot CLI's hook reports it: the hook takes a tip if one is ready and prints it,
    /// then the core reads what the agent did.
    fn turn_ends(&mut self, session: &str, folder: &str) {
        let e = self.event(session, folder, EventBody::Stop(StopPayload { stop_hook_active: false, prompt_id: None }));
        if let Some(card) = self.svc().take_card(&e, None, true) {
            self.svc().card_shown(&card.card_id, CLI, session);
        }
        self.svc().after_stop(&e, None);
    }

    /// Copilot's own session log for a turn the person typed and in which the agent edited a file. The core reads it
    /// when the prompt arrives (who wrote the turn) and at the turn's end (what the agent did).
    fn agent_edits(&self, session: &str, prompt: &str) {
        use std::io::Write;
        let log = self.copilot.path().join("session-state").join(session).join("events.jsonl");
        std::fs::create_dir_all(log.parent().unwrap()).unwrap();
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap();
        let patch = "*** Begin Patch\n*** Update File: src/export.rs\n*** End Patch";
        let at = format_rfc3339_ms(self.now().utc_ms);
        for line in [
            serde_json::json!({"type":"user.message","timestamp":at,"data":{"content":prompt,"delivery":"idle"}}),
            serde_json::json!({"type":"tool.execution_start","data":{"toolName":"apply_patch","arguments":patch}}),
        ] {
            writeln!(f, "{line}").unwrap();
        }
    }

    /// A task of one prompt and one turn in which the agent edited a file. Returns the task's id.
    fn task(&mut self, session: &str, folder: &str, prompt: &str) -> String {
        self.agent_edits(session, prompt);
        let id = self.says(session, folder, prompt);
        self.wait(2 * MIN);
        self.turn_ends(session, folder);
        id
    }

    /// The label the core asked for comes back: `aiq label` stores it and tells the core.
    fn label(&mut self, task_id: &str, job: &str, job_confidence: f64, kind: &str, kind_confidence: f64) {
        let asked = self.asked.lock().unwrap().iter().find(|r| r.task_id == task_id).cloned();
        let r = asked.expect("the core asked for this task's label");
        let at = self.now().utc_ms;
        Store::open(&self.paths.db())
            .unwrap()
            .insert_kind_label(&aiq_store::KindLabelRow {
                label_id: format!("lbl-{task_id}"),
                task_id: task_id.into(),
                surface: r.surface,
                surface_session_id: r.session,
                provider: CLI.into(),
                model: None,
                outcome: "ok".into(),
                job: Some(job.into()),
                job_confidence: Some(job_confidence),
                task_type: Some(kind.into()),
                task_type_confidence: Some(kind_confidence),
                requested_utc_ms: r.requested_ms,
                started_utc_ms: r.requested_ms,
                latency_ms: at - r.requested_ms,
                tokens_in: None,
                tokens_out: None,
                cost_usd: None,
                utc_ms: at,
            })
            .unwrap();
        self.svc().on_kind_label(task_id).unwrap();
    }

    /// `aiq analyze` stores its analysis of a finished task: this kind, at this rung, with a next step.
    fn analysis(&mut self, task_id: &str, job: &str, kind: &str, rung: u8) {
        let mut j = seed::coach_row(task_id, job, kind, rung, "judged", 0);
        j.judged_utc_ms = self.now().utc_ms;
        Store::open(&self.paths.db()).unwrap().insert_judgment(&j).unwrap();
    }

    /// An app runs in `folder`: eleven sessions a minute apart, each opened with the same prompt. AIQ sets the folder
    /// aside at the eleventh.
    fn app_runs(&mut self, folder: &str, name: &str) {
        let prompt = "You are the nightly report agent. Read the run log in ./logs, list the failed steps with their \
                      error lines, and write the summary to ./out/report.md in the house format. Do not ask questions.";
        for i in 0..11 {
            self.says(&format!("{name}{i}"), folder, prompt);
            self.wait(MIN);
        }
        let aside = self.svc().set_aside_folders();
        assert!(aside.iter().any(|(f, _)| f == folder), "{aside:?}");
    }

    fn status(&mut self) -> StatusReply {
        self.svc().status()
    }

    fn home(&self) -> aiq_home::Snapshot {
        let s = aiq_home::snapshot(&self.paths, &self.pack, self.now());
        assert_eq!(s.status.error, None);
        s
    }

    fn page(&self, task_id: &str) -> aiq_home::TaskDetail {
        aiq_home::task_detail(&self.paths, &self.pack, self.now(), task_id).expect("the task has a page")
    }

    fn status_line(&mut self, session: &str) -> Option<TipLineOut> {
        self.svc().tip_line(CLI, Some(session))
    }
}

/// A working day, read at `NOW`. Before it: four specs and three bug fixes, each analyzed (one fix was in a folder an
/// app later ran in, so AIQ set that folder aside), then a small task that still waits for its analysis. Another
/// computer's finished task arrived by sync. Today: six open tasks, one per label case.
struct Day {
    w: World,
    /// Today's open tasks: (case, which is also the session, task id).
    open: Vec<(&'static str, String)>,
    /// The small task, and what the status line said at its turn end (the first after the third fix was analyzed).
    after_fixes: (String, Option<TipLineOut>),
    other_computers_task: String,
}

/// Today's open tasks: (case, first prompt, the label's job, its confidence, the label's kind, its confidence).
const LABELS: [(&str, &str, &str, f64, &str, f64); 6] = [
    (
        "sure",
        "Write the PRD for CSV download from the billing page. Context: finance wants one file per month; keep the \
         column order; done when the acceptance list is agreed.",
        "write_doc",
        0.9,
        "spec",
        0.85,
    ),
    ("between-the-bars", "put together the PRD for bulk invites", "write_doc", 0.75, "spec", 0.75),
    ("question", "Which port does the dev proxy listen on?", "ask_research", 0.9, "find", 0.9),
    ("job-unsure-kind-sure", "generat the fix for the flaky retry test", "code_change", 0.6, "fix_bug", 0.9),
    ("progress-check", "is the migration still running?", "ask_research", 0.9, "progress", 0.9),
    (
        "kind-with-a-task-left-out",
        "the importer drops the last row of every file; find out why and fix it",
        "code_change",
        0.9,
        "fix_bug",
        0.9,
    ),
];

fn a_working_day() -> Day {
    let mut w = World::starting_at(NOW - 10 * DAY);
    for (i, what) in ["the export page", "sharing a report", "the onboarding flow", "tip history"].iter().enumerate() {
        w.until(NOW - 9 * DAY + i as i64 * DAY);
        let id = w.task(&format!("spec{i}"), APP, &format!("draft the spec for {what}"));
        w.wait(40 * MIN);
        w.analysis(&id, "write_doc", "spec", 2);
    }
    let fixes = [(APP, "login fails on Safari"), (APP, "crash on empty input"), (NIGHTLY, "the report job times out")];
    for (i, (folder, what)) in fixes.iter().enumerate() {
        w.until(NOW - 5 * DAY + i as i64 * HOUR);
        let id = w.task(&format!("fix{i}"), folder, &format!("why does this happen: {what}; fix it"));
        w.wait(40 * MIN);
        w.analysis(&id, "code_change", "fix_bug", 2);
    }
    w.until(NOW - 5 * DAY + 4 * HOUR);
    let id = w.task("after-fixes", APP, "rename the helper module");
    let after_fixes = (id, w.status_line("after-fixes"));
    w.until(NOW - 2 * DAY);
    w.app_runs(NIGHTLY, "nightly");
    w.until(NOW - DAY);
    let other_computers_task = a_task_from_another_computer(&w);
    w.until(NOW - 25 * MIN);
    let mut open = vec![];
    for (case, prompt, job, job_confidence, kind, kind_confidence) in LABELS {
        w.agent_edits(case, prompt);
        let id = w.says(case, APP, prompt);
        w.wait(2_000);
        w.label(&id, job, job_confidence, kind, kind_confidence);
        w.wait(2 * MIN);
        w.turn_ends(case, APP);
        w.wait(MIN);
        open.push((case, id));
    }
    w.until(NOW);
    Day { w, open, after_fixes, other_computers_task }
}

/// Another computer finishes a task, and its rows arrive in `here`'s store by a real change file. Returns the task.
fn a_task_from_another_computer(here: &World) -> String {
    let mut other = World::starting_at(here.now().utc_ms - HOUR);
    let task = other.task("on-the-other-computer", APP, "tidy the changelog");
    let mut text = String::new();
    Store::open(&other.paths.db())
        .unwrap()
        .sync_export(
            100_000,
            |seg| {
                text = seg.to_jsonl("test");
                Ok(())
            },
            other.now().utc_ms,
        )
        .unwrap()
        .expect("the other computer has rows to send");
    let seg = aiq_store::sync::Segment::from_jsonl(&text).unwrap();
    let applied = Store::open(&here.paths.db()).unwrap().sync_apply(&seg, here.now().utc_ms).unwrap();
    assert!(matches!(applied, aiq_store::sync::Applied::Done { .. }));
    task
}

/// What a turn-end hook sends as a prompt, a few seconds after each turn.
const HOOK_TEXT: &str = "This turn changed files without running the tests. Run the test suite now, read every failure, \
                         fix what the change broke, and say which checks passed before you finish the turn.";

/// A day with a turn-end hook, read at `NOW`: three open tasks, each one typed prompt and then the hook's. One just
/// after the core started again, one in a plain folder, one in a folder the person told AIQ to count (an app's runs
/// had set it aside). Returns the tasks as (case, which is also the session, task id).
fn a_day_with_a_turn_end_hook() -> (World, Vec<(&'static str, String)>) {
    let mut w = World::starting_at(NOW - 3 * DAY);
    w.app_runs(NOTES, "notes");
    assert!(w.svc().include_folder(NOTES).unwrap(), "the person counts the folder the app's runs set aside");
    w.until(NOW - 20 * MIN);
    let mut open = vec![];
    for (case, folder) in [("after-a-core-start", APP), ("plain-folder", APP), ("folder-the-person-counts", NOTES)] {
        let id = w.says(case, folder, "add a changelog entry for the fix");
        w.wait(MIN);
        w.turn_ends(case, folder);
        if case == "after-a-core-start" {
            w.start_core();
        }
        w.wait(5_000);
        w.says(case, folder, HOOK_TEXT);
        w.wait(MIN);
        w.turn_ends(case, folder);
        w.wait(MIN);
        open.push((case, id));
    }
    w.until(NOW);
    (w, open)
}

/// The Right now card and the Tasks list name an open task's kind from its label through one rule, with no exception.
/// Whether the kind counts as known is the tip path's word, on the task's page and in the tip counts.
#[test]
fn an_open_tasks_kind_reads_alike_on_the_card_the_list_and_the_tip_path() {
    let Day { mut w, open, .. } = a_working_day();
    let home = w.home();
    let mut fact = Fact::new("kind known");
    let (mut named, mut known) = (vec![], 0);
    for (case, id) in &open {
        let card = home.live.iter().find(|l| &l.task_id == id).expect("on the Right now card");
        let row = home.tasks.iter().find(|t| &t.task_id == id).expect("in the Tasks list");
        let so_far = row.so_far.as_ref();
        assert_eq!(
            (card.trend.job.as_deref(), card.kind),
            (so_far.map(|s| s.job.as_str()), so_far.and_then(|s| s.kind)),
            "{case}: the card and the list"
        );
        let step = w.page(id).tips.step.as_deref().and_then(Step::parse).expect("the page says where its tip went");
        fact.case(case, card.kind.is_some() == step.kind_known(), (card.kind, step.as_str()));
        named.push(card.kind);
        // A check on running work needs no tip and is counted apart from the tasks whose kind is known.
        known += u32::from(step.kind_known() && step != Step::ProgressCheck);
    }
    fact.done();
    assert_eq!(
        named,
        [
            Some("Writing a spec or PRD"),
            Some("Writing a spec or PRD"),
            Some("Looking up a fact"),
            None,
            Some("Checking on progress"),
            Some("Fixing a bug, test or build error"),
        ]
    );
    let counts = w.status().tip_funnel.expect("the core counts where tips went").today;
    assert_eq!((counts.tasks, counts.kind_known, counts.no_tip_needed), (5, known, 1), "`aiq status` counts the same");
}

/// The status line's "heading for … · could reach … · turn n" is the card's estimate in words, and a task the tip
/// path says has no rung of its own shows none.
#[test]
fn an_open_tasks_estimate_reads_alike_on_the_card_and_the_status_line() {
    let Day { mut w, open, .. } = a_working_day();
    let home = w.home();
    let (mut estimate, mut rung) = (Fact::new("estimate"), Fact::new("rung of its own"));
    let mut on_card = vec![];
    for (case, id) in &open {
        let card = home.live.iter().find(|l| &l.task_id == id).expect("on the Right now card");
        let no_rung = w.page(id).tips.step.as_deref() == Some(Step::ProgressCheck.as_str());
        rung.case(case, card.trend.rung.is_some() != no_rung, (card.trend.rung, no_rung));
        let from_card = status_text(&card.trend, card.trend.could).expect("the card has an estimate");
        match w.status_line(case) {
            Some(TipLineOut::Trend(line)) => {
                estimate.case(case, line == from_card, (&line, &from_card));
                if *case == "kind-with-a-task-left-out" {
                    // What differs: the line adds the rung the core's row says this kind could reach.
                    assert_eq!(Some(line), status_text(&card.trend, Some(3)));
                }
            }
            // The tip this task got stays on its line until the next prompt: no estimate to compare.
            Some(TipLineOut::Full(_)) if *case == "sure" => {}
            other => panic!("{case}: {other:?}"),
        }
        on_card.push((card.trend.rung, card.trend.could));
    }
    estimate.done();
    rung.done();
    // The full brief heads for Delegated; a one-line prompt for Assisted. Specs could reach Delegated (four analyzed).
    let assisted = (Some(1), None);
    assert_eq!(on_card, [(Some(3), None), (Some(1), Some(3)), assisted, assisted, assisted, assisted]);
}

/// The core coaches from its own list of analyzed tasks (tips, "could reach", the milestone note); Home shows the
/// kinds and milestones of its Tasks list.
#[test]
fn the_core_and_home_coach_from_one_set_of_analyzed_tasks() {
    let Day { mut w, after_fixes, .. } = a_working_day();
    let home = w.home();
    let cache = w.svc().coach_cache().unwrap();
    let of_core: BTreeMap<String, (u32, &str, Option<u8>)> = cache
        .rows
        .iter()
        .map(|r| (format!("{}/{}", r.job, r.task_type), (r.tasks, r.state.as_str(), r.potential)))
        .collect();
    let of_home: BTreeMap<String, (u32, &str, Option<u8>)> = home
        .coaching
        .kinds
        .iter()
        .map(|k| (format!("{}/{}", k.job, k.task_type), (k.tasks, k.state, k.potential)))
        .collect();
    assert_eq!(of_core["write_doc/spec"], (4, "coach", Some(3)), "four specs at Directed: next step Delegated");
    let mut rows = Fact::new("kind row");
    for kind in of_core.keys().chain(of_home.keys()).collect::<std::collections::BTreeSet<_>>() {
        rows.case(kind, of_core.get(kind) == of_home.get(kind), (of_core.get(kind), of_home.get(kind)));
    }
    rows.done();
    let mut milestones = Fact::new("milestone");
    let listed = |job: &str, kind: &str, how: &str, rung: u8| {
        home.coaching
            .milestones
            .iter()
            .any(|m| (m.job.as_str(), m.task_type.as_str(), m.kind, m.rung) == (job, kind, how, rung))
    };
    assert_eq!(cache.milestones.len(), 2, "{:?}", cache.milestones);
    for m in &cache.milestones {
        let on_home = listed(&m.job, &m.task_type, m.kind.as_str(), m.rung);
        milestones.case(&format!("{}/{}", m.job, m.task_type), on_home, (m.label, m.rung, on_home));
    }
    milestones.done();
    let said = "AIQ milestone: Fixing a bug, test or build error reached Directed · see it in AIQ Home";
    assert_eq!(after_fixes.1, Some(TipLineOut::Milestone(said.into())), "the one the status line named");
}

/// "Tips today", the daily limit and where today's tips went: `aiq status` and AIQ home.
#[test]
fn tips_today_and_the_daily_limit_read_alike_in_status_and_home() {
    let Day { mut w, .. } = a_working_day();
    let (status, home) = (w.status(), w.home());
    let counts = status.tip_funnel.clone().expect("the core counts where tips went");
    let shown: u32 = counts.today.shown.iter().map(|c| c.count).sum();
    let midnight = w.now().local_midnight_utc_ms();
    let listed = home.tips.iter().filter(|t| t.delivered_ms >= midnight).count() as u32;
    // One tip was shown (the sure spec's); the two fixes' tips were held by the quiet time after it.
    assert_eq!((status.cards_today, home.home.tips_today, shown, listed), (1, 1, 1, 1));
    assert_eq!(home.tip_funnel, counts);
    assert_eq!((status.daily_cap, home.settings.daily_cap), (5, 5));
    w.svc().set("daily_cap", "15").unwrap();
    assert_eq!((w.status().daily_cap, w.home().settings.daily_cap), (15, 15));
}

/// How many finished tasks wait for analysis: Home's card and the tasks' own pages.
#[test]
fn a_task_waits_for_analysis_on_its_page_when_homes_card_counts_it() {
    let Day { w, after_fixes, other_computers_task, .. } = a_working_day();
    let home = w.home();
    let waiting: Vec<(&str, bool, u32)> = home
        .tasks
        .iter()
        .map(|t| (t, w.page(&t.task_id).analysis))
        .filter(|(_, a)| a.state == "queued")
        .map(|(t, a)| (t.task_id.as_str(), t.computer.is_none(), a.ahead))
        .collect();
    // Newest first. The 1 is the other computer's task, counted as ahead of this computer's (see KNOWN).
    assert_eq!(waiting, [(other_computers_task.as_str(), false, 0), (after_fixes.0.as_str(), true, 1)]);
    let on_card = home.home.analysis.waiting as usize;
    let here = waiting.iter().filter(|(_, here, _)| *here).count();
    let mut fact = Fact::new("waiting for analysis");
    fact.case("this computer", here == on_card, (here, on_card));
    fact.case("every computer", waiting.len() == on_card, (waiting.len(), on_card));
    fact.done();
}

/// How many prompts an open task has: the Right now card, the Tasks list and the task's page.
#[test]
fn an_open_tasks_prompts_are_counted_alike_on_the_card_the_list_and_its_page() {
    let (w, open) = a_day_with_a_turn_end_hook();
    let home = w.home();
    let mut fact = Fact::new("prompts");
    let mut counted = vec![];
    for (case, id) in &open {
        let card = home.live.iter().find(|l| &l.task_id == id).expect("on the Right now card");
        let row = home.tasks.iter().find(|t| &t.task_id == id).expect("in the Tasks list");
        assert_eq!(w.page(id).prompts.len(), row.prompts as usize, "{case}: the list and the page");
        fact.case(case, card.trend.prompts == row.prompts, (card.trend.prompts, row.prompts));
        counted.push((card.trend.prompts, row.prompts));
    }
    fact.done();
    assert_eq!(counted, [(2, 1), (1, 1), (2, 1)]);
}

/// Prompts left out as automated today: `aiq status` and AIQ home.
#[test]
fn prompts_left_out_today_read_alike_in_status_and_home() {
    let (mut w, _) = a_day_with_a_turn_end_hook();
    let (status, home) = (w.status(), w.home());
    let mut fact = Fact::new("left out today");
    fact.case("a turn-end hook's prompt", status.aside == home.aside, (&status.aside, &home.aside));
    fact.done();
    let said: Vec<(&str, &str, u32)> =
        home.aside.iter().map(|a| (a.surface.as_str(), a.reason.as_str(), a.left_out_today)).collect();
    assert_eq!(said, [(CLI, "not-typed", 1)], "the plain folder's hook prompt; the other two were stored");
}

/// Paused: the core's own setting (`aiq status`, what it stores) and the pause file (AIQ home, the hooks).
#[test]
fn paused_reads_alike_in_the_core_and_home() {
    let mut w = World::starting_at(NOW - HOUR);
    let no_core_listens = Duration::from_millis(50);
    let read = |w: &mut World| (w.status().paused, w.home().status.paused);
    let prompts = |w: &mut World| w.status().events_by_kind.iter().find(|(k, _)| k == "prompt").map_or(0, |(_, n)| *n);
    let mut fact = Fact::new("paused");
    let mut case = |w: &mut World, name: &str, expect: (bool, bool)| {
        let said = read(w);
        assert_eq!(said, expect, "{name}: (the core, Home)");
        fact.case(name, said.0 == said.1, said);
    };
    case(&mut w, "running", (false, false));
    // `aiq pause` writes the file and asks the core; here the ask is the core's own `set`, as the server calls it.
    aiq_core::control::set_paused(&w.paths, true, no_core_listens).unwrap();
    w.svc().set("paused", "true").unwrap();
    case(&mut w, "paused", (true, true));
    // `aiq resume` removes the file, and its ask never arrives.
    aiq_core::control::set_paused(&w.paths, false, no_core_listens).unwrap();
    case(&mut w, "resume did not reach the core", (true, false));
    w.says("s1", APP, "add a changelog entry for the fix");
    assert_eq!(prompts(&mut w), 0, "the core stores nothing while Home says AIQ is running");
    w.svc().set("paused", "false").unwrap();
    case(&mut w, "running again", (false, false));
    aiq_core::control::set_paused(&w.paths, true, no_core_listens).unwrap();
    case(&mut w, "pause did not reach the core", (false, true));
    fact.done();
}
