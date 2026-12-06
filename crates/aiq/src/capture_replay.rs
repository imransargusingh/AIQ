//! Real session logs, replayed through every reader of "did a person type this turn".
//!
//! `evals/capture/recordings` holds session logs of Copilot and Claude Code, cleaned by `evals/capture/tools/capture.py`
//! so that every fixed word AIQ reads is the tool's own and every other text is a stand-in. Beside each log,
//! `recording.json` says who wrote each turn and when each of AIQ's hooks ran; the cleaning works both out from the
//! raw log, apart from the readers here.
//!
//! Each recording goes through five readers, and each must count exactly the turns a person wrote:
//! - `core`: the hook's own event conversion (`hook::to_copilot_event`, `hook::to_event`) and the live core, with the log
//!   growing as it did and the core's re-reads at the times the server makes them. A counted turn is stored as the
//!   person's words, with the mode the person chose and the client the log names;
//! - `home`: AIQ home's task pages over what the core stored, and the text each page shows;
//! - `check`: the prompt check (`aiq check`) over the tool's log and what the core stored: it may call a prompt
//!   missed only when a person wrote it and the core has nothing of its session;
//! - `import`: the history import of the whole log;
//! - `home-import`: AIQ home's task pages over what the import stored.
//!
//! `evals/capture/known.json` lists the differences that are known. One that is not listed fails, and so does a listed
//! one that is gone, so the list can only shrink by a fix and grow by a decision.
use crate::{check, hook, import};
use aiq_contracts::event::EventBody;
use aiq_core::counters::Counters;
use aiq_core::pack::BundledPack;
use aiq_core::paths::Paths;
use aiq_core::service::Service;
use aiq_core::sysclock::{format_rfc3339_ms, parse_rfc3339_ms};
use aiq_domain::PackSource;
use aiq_domain::clock::{Clock, Now};
use aiq_store::Store;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn capture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../evals/capture")
}

fn json_file(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Copilot,
    Claude,
}

impl Tool {
    fn folder(self) -> &'static str {
        match self {
            Tool::Copilot => "copilot",
            Tool::Claude => "claude",
        }
    }
    fn log(self) -> &'static str {
        match self {
            Tool::Copilot => "events.jsonl",
            Tool::Claude => "transcript.jsonl",
        }
    }
}

/// One run of a hook AIQ installs, as `recording.json` gives it.
#[derive(Clone, Debug)]
struct Hook {
    prompt: bool,
    /// The message the prompt hook ran for, as a line of the recording (1-based). None for a turn end, and for a
    /// prompt hook the log shows with no message after it.
    line: Option<usize>,
    from: i64,
    to: i64,
}

#[derive(Clone)]
struct Recording {
    /// `copilot/<name>` or `claude/<name>`.
    key: String,
    /// The session's id in the replay: the recording's folder name.
    name: String,
    tool: Tool,
    about: Value,
    lines: Vec<String>,
    records: Vec<Value>,
    /// When each line was in the file: its own stamp, and never before a line above it.
    stamps: Vec<i64>,
    yaml: Option<String>,
    hooks: Vec<Hook>,
    /// Lines of the turns a person wrote, with the mode the person chose for each.
    people: BTreeMap<usize, Option<String>>,
    /// Every line `recording.json` names as a turn.
    turns: BTreeSet<usize>,
    /// Every turn was written before AIQ stored its first prompt on that computer (`before_aiq`): no hook of AIQ's ran
    /// for it, and the prompt check looks only at the time since AIQ was connected. Only the history import reads it.
    before_aiq: bool,
}

fn stamp(r: &Value) -> Option<i64> {
    r["timestamp"].as_str().and_then(parse_rfc3339_ms)
}

/// A line of the replay's log is written no longer than this. A cut of a long session counts the records it leaves out
/// in one line with their real size, 100 MB and more. No reader takes more of a log in one read than
/// `agent_actions::MAX_READ_BYTES` (the typed-turn decision's own read is `projects::TAIL_BYTES`), so a line one byte
/// longer hides what lies before it from every such read exactly as the real one did. The history import reads the
/// whole log whatever its size.
const LONGEST_LINE: usize = aiq_core::agent_actions::MAX_READ_BYTES as usize + 1;
const _: () = assert!(aiq_core::projects::TAIL_BYTES <= aiq_core::agent_actions::MAX_READ_BYTES);

impl Recording {
    fn load(home: &Path, tool: Tool, name: &str) -> Self {
        let about = json_file(&home.join("recording.json"));
        let text = std::fs::read_to_string(home.join(tool.log())).unwrap_or_else(|e| panic!("{}: {e}", home.display()));
        let lines: Vec<String> = text.lines().filter(|l| !l.trim().is_empty()).map(str::to_owned).collect();
        let records: Vec<Value> = lines
            .iter()
            .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{}: {e}", home.display())))
            .collect();
        let first = records.iter().find_map(stamp).unwrap_or(0);
        let mut stamps = Vec::with_capacity(records.len());
        let mut last = first;
        for r in &records {
            last = stamp(r).map_or(last, |t| t.max(last));
            stamps.push(last);
        }
        let time = |v: &Value| v.as_str().and_then(parse_rfc3339_ms).expect("a hook's time in recording.json");
        let line = |v: &Value| v.as_u64().map(|n| n as usize);
        let hooks: Vec<Hook> = about["hooks"]
            .as_array()
            .expect("hooks in recording.json")
            .iter()
            .map(|h| Hook {
                prompt: h["event"] == "prompt",
                line: line(&h["line"]),
                from: time(&h["from"]),
                to: time(&h["to"]),
            })
            .collect();
        let rows = about["turns"].as_array().expect("turns in recording.json");
        let people = rows
            .iter()
            .filter(|t| t["who"] == "person")
            .map(|t| (line(&t["line"]).expect("a turn's line"), t["mode"].as_str().map(str::to_owned)))
            .collect();
        let turns = rows.iter().filter_map(|t| line(&t["line"])).collect();
        let before_aiq = about["before_aiq"].as_bool() == Some(true);
        assert!(!before_aiq || hooks.is_empty(), "{name}: a hook of AIQ's ran before AIQ stored its first prompt");
        Self {
            key: format!("{}/{name}", tool.folder()),
            name: name.to_owned(),
            tool,
            about,
            lines,
            records,
            stamps,
            yaml: std::fs::read_to_string(home.join("workspace.yaml")).ok(),
            hooks,
            people,
            turns,
            before_aiq,
        }
    }

    fn record(&self, line: usize) -> &Value {
        &self.records[line - 1]
    }

    /// The surface AIQ's hook names: Copilot's by its client, as `recording.json` says.
    fn surface(&self) -> &str {
        self.about["surface"].as_str().expect("surface in recording.json")
    }

    /// The words a turn's own record holds: Copilot's `content`; Claude Code's content, or its text parts.
    fn own_text(&self, line: usize) -> Option<String> {
        let r = self.record(line);
        match self.tool {
            Tool::Copilot => r["data"]["content"].as_str().map(str::to_owned),
            Tool::Claude => match &r["message"]["content"] {
                Value::String(s) => Some(s.clone()),
                Value::Array(parts) => {
                    Some(parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"))
                }
                _ => None,
            },
        }
    }

    /// The line written to the replay's log: the recording's line, as long as the real one was, up to `LONGEST_LINE`.
    fn written(&self, i: usize) -> String {
        let want = (self.records[i]["bytes"].as_u64().unwrap_or(0) as usize).min(LONGEST_LINE);
        let mut line = self.lines[i].clone();
        line.push_str(&" ".repeat(want.saturating_sub(line.len())));
        line.push('\n');
        line
    }

    fn folder(&self) -> Option<&str> {
        match self.tool {
            Tool::Copilot => self.records.iter().find_map(|r| r["data"]["context"]["cwd"].as_str()),
            Tool::Claude => self.records.iter().find_map(|r| r["cwd"].as_str()),
        }
    }

    /// The first line among `lines` stamped `ts` that `used` does not hold yet.
    fn line_at(&self, lines: &BTreeSet<usize>, ts: i64, used: &BTreeSet<usize>) -> Option<usize> {
        lines.iter().copied().find(|l| !used.contains(l) && stamp(self.record(*l)) == Some(ts))
    }
}

/// Every recording in the repository, by tool and name.
fn recordings() -> Vec<Recording> {
    let mut out = vec![];
    for tool in [Tool::Copilot, Tool::Claude] {
        let top = capture_dir().join("recordings").join(tool.folder());
        let mut names: Vec<String> = std::fs::read_dir(&top)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|d| d.path().is_dir())
            .map(|d| d.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        out.extend(names.iter().map(|n| Recording::load(&top.join(n), tool, n)));
    }
    assert!(!out.is_empty(), "no recording under evals/capture/recordings");
    out
}

/// What the tool's prompt hook was sent for one of its runs. None: the log has no message for the run and no copy of
/// what the hook got, so the run cannot be replayed.
fn hook_text(rec: &Recording, h: &Hook) -> Option<String> {
    match rec.tool {
        Tool::Copilot => {
            // The log's own copy of what the hook was sent, where it keeps one.
            let logged = rec.records.iter().find(|r| {
                r["type"] == "hook.start"
                    && r["data"]["hookType"] == "userPromptSubmitted"
                    && r.get("agentId").is_none_or(Value::is_null)
                    && stamp(r) == Some(h.from)
            });
            if let Some(text) = logged.and_then(|r| r["data"]["input"]["prompt"].as_str()) {
                return Some(text.to_owned());
            }
            let d = &rec.record(h.line?)["data"];
            let typed = d["content"].as_str().unwrap_or("");
            let sent = d["transformedContent"].as_str().unwrap_or("");
            // assume: Copilot's prompt hook gets the text the model gets (DC-162, measured on stored prompts: autopilot's
            // nudge, the /fleet and plan-mode wrappers, the app's context blocks), and for a plain typed message that is
            // the typed text. Confirm: a log that keeps the hook's input (`data.input.prompt`, used above when there).
            // If false: the replay sends the core another text than the tool did for plain messages, and a rule that
            // reads the hook's text (TOOL, WRAP, FAST's length) is replayed on the wrong text.
            let tools_own = typed.trim().is_empty()
                || aiq_domain::text::mode_of(sent).is_some()
                || sent.starts_with(aiq_domain::text::APP_OPENING)
                || aiq_domain::automated::written_by_tool(sent);
            Some(if tools_own && !sent.is_empty() { sent } else { typed }.to_owned())
        }
        Tool::Claude => {
            let text = rec.own_text(h.line?)?;
            // Claude Code's prompt hook gets a slash command as typed; its transcript keeps it in tags
            // (`aiq_domain::text::slash_command`, measured 2026-12-04).
            Some(match aiq_domain::text::slash_command(&text) {
                Some((name, args)) if text.trim_start().starts_with("<command-name>/") => {
                    format!("/{name} {args}").trim().to_owned()
                }
                _ => text,
            })
        }
    }
}

/// When a hook's event reaches the core, and how late the tool writes its log.
#[derive(Clone, Copy)]
struct Timing {
    name: &'static str,
    /// The hook stamped its event at the end of its run, not the start.
    late: bool,
    /// Every record is in the file this long after its own stamp.
    lag_ms: i64,
}

/// `hook first`: AIQ's hook ran at the start of the time the hooks took, and the log is written at once.
/// `hook last`: it ran at the end. `slow log`: as `hook first`, with every record written 2 s after its stamp
/// (measured 2026-11-09: a turn's record was not in the file when the core first read it, though stamped before the
/// hook; how late a tool writes was not measured, so 2 s is a choice).
const TIMINGS: [Timing; 3] = [
    Timing { name: "hook first", late: false, lag_ms: 0 },
    Timing { name: "hook last", late: true, lag_ms: 0 },
    Timing { name: "slow log", late: false, lag_ms: 2_000 },
];

#[derive(Clone)]
struct SharedClock(Arc<Mutex<Now>>);

impl Clock for SharedClock {
    fn now(&self) -> Now {
        *self.0.lock().unwrap()
    }
}

/// How often each road through the live decision was walked, over every recording and timing.
type Roads = BTreeMap<&'static str, u32>;

/// One recording replayed through the live core.
struct Live<'a> {
    rec: &'a Recording,
    timing: Timing,
    svc: Service<SharedClock>,
    clock: SharedClock,
    counters: Arc<Counters>,
    log: std::fs::File,
    log_path: PathBuf,
    /// Lines of the recording written to the log so far.
    written: usize,
    /// When the server last re-read held prompts, and when its loop last came round (`server::writer_loop`).
    rechecked: i64,
    top: i64,
    /// The text each replayed prompt hook sent, by event id.
    sent: BTreeMap<String, String>,
    roads: Roads,
    dir: tempfile::TempDir,
}

fn pack() -> aiq_contracts::pack::PackV1 {
    BundledPack.load().expect("the bundled pack")
}

impl<'a> Live<'a> {
    fn new(rec: &'a Recording, timing: Timing) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let start =
            rec.stamps.first().copied().unwrap_or(0).min(rec.hooks.first().map_or(i64::MAX, |h| h.from)) - 1_000;
        let clock = SharedClock(Arc::new(Mutex::new(Now { utc_ms: start, offset_min: 0 })));
        let counters = Arc::new(Counters::default());
        let store = Store::open(&dir.path().join("aiq.db")).unwrap();
        let mut svc = Service::new(store, pack(), clock.clone(), counters.clone()).unwrap();
        let log_path = match rec.tool {
            Tool::Copilot => {
                let home = dir.path().join("copilot");
                let session = home.join("session-state").join(&rec.name);
                std::fs::create_dir_all(&session).unwrap();
                if let Some(yaml) = &rec.yaml {
                    std::fs::write(session.join("workspace.yaml"), yaml).unwrap();
                }
                svc.set_copilot_home(home);
                session.join("events.jsonl")
            }
            Tool::Claude => {
                let project = dir.path().join("claude").join("projects").join("C--work-folder-1");
                std::fs::create_dir_all(&project).unwrap();
                project.join(format!("{}.jsonl", rec.name))
            }
        };
        // Copilot makes the session's file when the session starts; Claude Code's transcript is there once its first
        // record is.
        let log = std::fs::OpenOptions::new().create(true).append(true).open(&log_path).unwrap();
        Self {
            rec,
            timing,
            svc,
            clock,
            counters,
            log,
            log_path,
            written: 0,
            rechecked: start,
            top: start,
            sent: BTreeMap::new(),
            roads: Roads::new(),
            dir,
        }
    }

    fn now(&self) -> i64 {
        self.clock.now().utc_ms
    }

    fn road(&mut self, name: &'static str) {
        *self.roads.entry(name).or_default() += 1;
    }

    fn held(&self) -> usize {
        self.svc.held_frames().count()
    }

    /// Move the clock (never back) and write every record the tool had written by then.
    fn set(&mut self, ms: i64) {
        let ms = ms.max(self.now());
        self.clock.0.lock().unwrap().utc_ms = ms;
        while self.written < self.rec.lines.len() && self.rec.stamps[self.written] + self.timing.lag_ms <= ms {
            self.log.write_all(self.rec.written(self.written).as_bytes()).unwrap();
            self.written += 1;
        }
        self.log.flush().unwrap();
    }

    /// The top of the server's loop (`server::writer_loop`): a prompt waiting for its record is re-read once the wait
    /// `Service::held_wait` names has passed since the last re-read.
    fn loop_top(&mut self) {
        let now = self.now();
        if let Some(w) = self.svc.held_wait()
            && now - self.rechecked >= w.as_millis() as i64
        {
            let before = self.held();
            let oldest = self.svc.held_frames().filter_map(|e| parse_rfc3339_ms(&e.ts)).min();
            self.svc.recheck_held();
            self.rechecked = now;
            if self.held() < before {
                // Ten seconds: `service::TURN_WAIT_MS`, after which a prompt with no record counts as the person's.
                let waited_out = oldest.is_some_and(|t| now - t >= 10_000);
                self.road(if waited_out {
                    "a prompt decided after the 10 s wait"
                } else {
                    "a prompt decided at a re-read"
                });
            }
        }
        self.top = now;
    }

    /// Let time pass to `to`: the server's loop comes round after each wait while a prompt is held.
    fn pass(&mut self, to: i64) {
        while let Some(w) = self.svc.held_wait() {
            let next = self.top + w.as_millis() as i64;
            if next > to {
                break;
            }
            self.set(next);
            self.loop_top();
        }
        self.set(to);
    }

    /// One hook run: the event AIQ's hook builds from the tool's payload, sent the way the hook sends it and handled
    /// the way the server handles that frame.
    fn send(&mut self, n: usize, h: &Hook) {
        let rec = self.rec;
        let at = if self.timing.late { h.to } else { h.from };
        self.pass(at);
        let name = if h.prompt { "prompt" } else { "stop" };
        let text = if h.prompt { hook_text(rec, h) } else { None };
        if h.prompt && text.is_none() {
            return self.road("a prompt hook with no message and no copy of its text: not replayed");
        }
        let built = match rec.tool {
            Tool::Copilot => {
                let mut v = json!({ "sessionId": rec.name, "timestamp": at, "cwd": rec.folder() });
                if let Some(t) = &text {
                    v["prompt"] = json!(t);
                }
                hook::to_copilot_event(&v, if h.prompt { "userPromptSubmitted" } else { "agentStop" }, rec.surface())
            }
            Tool::Claude => {
                let event = if h.prompt { "UserPromptSubmit" } else { "Stop" };
                let turn = if h.prompt { h.line } else { self.last_prompt_line(at) };
                let mut v = json!({
                    "session_id": rec.name,
                    "hook_event_name": event,
                    "cwd": rec.folder(),
                    "transcript_path": self.log_path.to_string_lossy(),
                    "stop_hook_active": false,
                });
                if let Some(id) = turn.and_then(|l| rec.record(l)["promptId"].as_str()) {
                    v["prompt_id"] = json!(id);
                }
                if let Some(t) = &text {
                    v["prompt"] = json!(t);
                }
                hook::to_event(&v, event)
            }
        };
        let mut ev = built.unwrap_or_else(|| panic!("{}: the hook built no event from its {name} payload", rec.key));
        // The hook stamps its own clock and a new id on each event: here, the recording's time and the run's number.
        ev.event_id = format!("hook-{n}");
        ev.ts = format_rfc3339_ms(at);
        if let Some(t) = text {
            self.sent.insert(ev.event_id.clone(), t);
        }
        let before = self.held();
        match &ev.body {
            EventBody::Prompt(_) => self.svc.ingest(&ev, None),
            EventBody::Stop(_) if rec.tool == Tool::Copilot && !hook::copilot_cli_stop(&ev) => {
                self.road("a turn end that prints no tip (VS Code)");
                self.svc.ingest(&ev, None);
            }
            EventBody::Stop(_) => {
                self.road("a turn end that asks for a tip");
                let _ = self.svc.take_card(&ev, None, true);
                self.svc.after_stop(&ev, None);
            }
        }
        match (&ev.body, self.held().cmp(&before)) {
            (EventBody::Prompt(_), std::cmp::Ordering::Greater) => self.road("a prompt held for its record"),
            (EventBody::Prompt(_), _) => self.road("a prompt decided when it came"),
            (EventBody::Stop(_), std::cmp::Ordering::Less) => self.road("a prompt decided at its turn's end"),
            _ => {}
        }
        self.loop_top();
    }

    /// The line of the last prompt hook that ran at or before `at`.
    fn last_prompt_line(&self, at: i64) -> Option<usize> {
        let late = self.timing.late;
        self.rec
            .hooks
            .iter()
            .filter(|h| h.prompt && (if late { h.to } else { h.from }) <= at)
            .filter_map(|h| h.line)
            .next_back()
    }

    fn run(mut self) -> (Readers, Roads) {
        let rec = self.rec;
        let headless = rec.tool == Tool::Claude && hook::claude_headless(rec.about["client"].as_str());
        if headless {
            self.road("a headless session: the hook sends nothing");
        } else {
            let late = self.timing.late;
            let mut order: Vec<(usize, &Hook)> = rec.hooks.iter().enumerate().collect();
            order.sort_by_key(|(n, h)| (if late { h.to } else { h.from }, *n));
            for (n, h) in order {
                self.send(n, h);
            }
        }
        // To the end of the log and past every wait the core keeps (10 s, re-read every 5 s).
        let end = rec.stamps.last().copied().unwrap_or(0).max(self.now()) + self.timing.lag_ms + 30_000;
        self.pass(end);
        assert_eq!(self.written, rec.lines.len(), "{}: the whole log was written", rec.key);
        if self.counters.get(aiq_contracts::codes::INGEST_MID_TURN) > 0 {
            self.road("a message sent into a running turn, read from the log");
        }
        let readers = self.readers();
        (readers, self.roads)
    }

    /// What the core stored, what AIQ home's pages show of it, and what the prompt check makes of the session.
    fn readers(&mut self) -> Readers {
        let rec = self.rec;
        let store = self.svc.store();
        let mut core = Counted::default();
        let mut line_of: BTreeMap<String, usize> = BTreeMap::new();
        let rows: Vec<(String, i64, Option<String>, Option<String>)> = {
            let mut st = store
                .raw()
                .prepare(
                    "SELECT e.event_id, e.ts_utc_ms, t.text, json_extract(e.payload_meta, '$.mode')
                     FROM event e LEFT JOIN content t ON t.event_id = e.event_id
                     WHERE e.kind = 'prompt' ORDER BY e.ts_utc_ms, e.event_id",
                )
                .unwrap();
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        let mut log_words = false;
        for (id, ts, text, mode) in rows {
            // A hook's prompt is its run's message; a prompt the core read from the log carries the record's own time.
            let line = match id.strip_prefix("hook-").and_then(|n| n.parse::<usize>().ok()) {
                Some(n) => rec.hooks[n].line,
                None => rec.line_at(&rec.turns, ts, &core.lines),
            };
            let Some(line) = line else {
                core.faults.insert((0, "a stored prompt stands for no message in the log".into()));
                continue;
            };
            core.lines.insert(line);
            line_of.insert(id.clone(), line);
            if rec.people.contains_key(&line) {
                // Stored as the person's words themselves, never the tool's wrapper around them (DC-162, DC-168).
                core.check_text(rec, line, text.as_deref());
                core.check_mode(rec, line, mode.as_deref());
                log_words |= self.sent.get(&id).is_some_and(|sent| Some(sent.trim()) != text.as_deref().map(str::trim));
            }
        }
        if let Some(want) = rec.about["client"].as_str().filter(|_| rec.tool == Tool::Copilot && !core.lines.is_empty())
        {
            let have: Option<String> = store
                .raw()
                .query_row("SELECT client FROM surface_session WHERE surface_session_id = ?1", [&rec.name], |r| {
                    r.get(0)
                })
                .unwrap();
            if have.as_deref() != Some(want) {
                core.faults.insert((0, "the session is stored under another client than its log names".into()));
            }
        }
        let home = home_pages(rec, self.dir.path(), self.clock.now(), &line_of);
        let check = self.prompt_check();
        if log_words {
            self.road("the person's words stored from the log, not the hook's text");
        }
        Readers::from([("core", core), ("home", home), ("check", check)])
    }

    /// The prompt check (`check::missed`) over the tool's whole log and the sessions the core has: the lines it calls
    /// missed. It reads the log through the history import's reader and compares whole sessions.
    fn prompt_check(&mut self) -> Counted {
        let rec = self.rec;
        let sources = import::discover(&self.dir.path().join("claude"), &self.dir.path().join("copilot"));
        assert_eq!(sources.len(), 1, "{}: the prompt check finds the one session", rec.key);
        let parsed = import::read(&sources[0], &HashSet::new()).unwrap();
        let live = self.svc.store().live_session_ids().unwrap();
        let (nothing, pack) = (HashSet::new(), pack());
        let window = HashMap::from([(parsed.tool, (i64::MIN, i64::MAX))]);
        let compare = check::Compare {
            live: &live,
            set_aside: &nothing,
            include: &nothing,
            window: &window,
            paused: &[],
            params: &pack.automated,
        };
        let mut out = Counted::default();
        if check::missed(std::slice::from_ref(&parsed), &compare).values().any(|m| m.prompts > 0) {
            self.road("a session the prompt check calls missed");
            for e in parsed.events.iter().filter(|e| e.kind == "prompt") {
                if let Some(line) = e.ts_utc_ms.and_then(|ts| rec.line_at(&rec.turns, ts, &out.lines)) {
                    out.lines.insert(line);
                } else {
                    out.faults.insert((0, "a prompt called missed stands for no message in the log".into()));
                }
            }
        }
        out
    }
}

/// AIQ home's task pages over the store in `dir`: every prompt a page lists, by its line of the recording, and the
/// text the page shows for it. `line_of`: the stored prompts' keys.
fn home_pages(rec: &Recording, dir: &Path, now: Now, line_of: &BTreeMap<String, usize>) -> Counted {
    let (paths, pack) = (Paths::at(dir), pack());
    let snapshot = aiq_home::snapshot(&paths, &pack, now);
    assert_eq!(snapshot.status.error, None, "{}: AIQ home reads the store", rec.key);
    let mut out = Counted::default();
    for task in &snapshot.tasks {
        let page = aiq_home::task_detail(&paths, &pack, now, &task.task_id)
            .unwrap_or_else(|| panic!("{}: AIQ home has no page for a task it lists", rec.key));
        assert_eq!(
            page.prompts.len(),
            task.members.len(),
            "{}: a task's page shows every prompt its row counts",
            rec.key
        );
        for p in &page.prompts {
            let Some(line) = line_of.get(&p.event_id).copied() else {
                out.faults.insert((0, "AIQ home shows a prompt that stands for no message in the log".into()));
                continue;
            };
            out.lines.insert(line);
            if rec.people.contains_key(&line) {
                out.check_text(rec, line, p.text.as_deref());
            }
        }
    }
    out
}

/// What one reader counts in one recording.
#[derive(Default, Debug)]
struct Counted {
    /// Lines of the recording counted as a person's prompt (the prompt check: called missed).
    lines: BTreeSet<usize>,
    /// What else is wrong, by line (0: the whole session): a text that is not the person's words, a lost mode.
    faults: BTreeSet<(usize, String)>,
}

impl Counted {
    /// A counted turn of the person's reads as the words its own record holds, never the tool's wrapper around them.
    fn check_text(&mut self, rec: &Recording, line: usize, text: Option<&str>) {
        let own = rec.own_text(line).unwrap_or_default();
        let want = aiq_domain::automated::person_words(&own).map(|w| w.trim().to_owned()).unwrap_or_default();
        let have = text.unwrap_or("").trim();
        // A very long prompt is cut when stored (`MAX_PROMPT_BYTES`): the part kept must still be the person's.
        let cut = have.len() >= aiq_contracts::event::MAX_PROMPT_BYTES / 2 && want.starts_with(have);
        if have != want && !cut {
            self.faults.insert((line, "another text than the person's words".into()));
        }
    }

    /// A counted turn keeps the mode the person chose for it (plan mode, `/fleet`, `/goal`).
    fn check_mode(&mut self, rec: &Recording, line: usize, mode: Option<&str>) {
        let chose = rec.people[&line].as_deref();
        if mode != chose {
            self.faults.insert((
                line,
                format!("mode {}, the person chose {}", mode.unwrap_or("none"), chose.unwrap_or("none")),
            ));
        }
    }
}

type Readers = BTreeMap<&'static str, Counted>;

/// The whole log through the history import, and AIQ home's task pages over what it stored.
fn history(rec: &Recording, roads: &mut Roads) -> Readers {
    let dir = tempfile::tempdir().unwrap();
    let (claude_home, copilot_home) = (dir.path().join("claude"), dir.path().join("copilot"));
    let whole: String = (0..rec.lines.len()).map(|i| rec.written(i)).collect();
    match rec.tool {
        Tool::Copilot => {
            let session = copilot_home.join("session-state").join(&rec.name);
            std::fs::create_dir_all(&session).unwrap();
            std::fs::write(session.join("events.jsonl"), whole).unwrap();
            if let Some(yaml) = &rec.yaml {
                std::fs::write(session.join("workspace.yaml"), yaml).unwrap();
            }
        }
        Tool::Claude => {
            let project = claude_home.join("projects").join("C--work-folder-1");
            std::fs::create_dir_all(&project).unwrap();
            std::fs::write(project.join(format!("{}.jsonl", rec.name)), whole).unwrap();
        }
    }
    let sources = import::discover(&claude_home, &copilot_home);
    assert_eq!(sources.len(), 1, "{}: the import finds the one session", rec.key);
    let parsed = import::read(&sources[0], &HashSet::new()).unwrap();
    let mut store = Store::open(&dir.path().join("aiq.db")).unwrap();
    let pack = pack();
    import::run(&mut store, &sources, &HashSet::new(), &pack.automated, false, 0).unwrap();
    let (outcome, client): (String, Option<String>) = store
        .raw()
        .query_row("SELECT outcome, client FROM import_session WHERE source_session_id = ?1", [&rec.name], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap_or_else(|_| ("nothing typed".into(), None));
    let mut imported = Counted::default();
    let mut line_of: BTreeMap<String, usize> = BTreeMap::new();
    if outcome == "imported" {
        let rows: Vec<(i64, Option<i64>, Option<String>)> = {
            let mut st = store
                .raw()
                .prepare(
                    "SELECT seq, ts_utc_ms, text FROM import_event
                     WHERE source_session_id = ?1 AND kind = 'prompt' ORDER BY seq",
                )
                .unwrap();
            st.query_map([&rec.name], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect()
        };
        assert_eq!(rows.len() as u32, parsed.human_turns(), "{}: every prompt read was stored", rec.key);
        for (seq, ts, text) in rows {
            let Some(line) = ts.and_then(|ts| rec.line_at(&rec.turns, ts, &imported.lines)) else {
                imported.faults.insert((0, "an imported prompt stands for no message in the log".into()));
                continue;
            };
            imported.lines.insert(line);
            line_of.insert(format!("import:{}:{}:{seq}", parsed.tool, rec.name), line);
            if rec.people.contains_key(&line) {
                // The import keeps a record's text as the tool wrote it; every reader takes the person's words out of
                // it the one way (`person_words`). The mode is read from the log again (`ImportedEvent::mode`): a
                // stored event is numbered by its place in what the reader gave (`Store::put_import_session`).
                let words = text.as_deref().and_then(aiq_domain::automated::person_words);
                imported.check_text(rec, line, words.as_deref());
                imported.check_mode(rec, line, parsed.events[seq as usize].mode.map(aiq_domain::text::Mode::as_str));
            }
        }
        if let Some(want) = rec.about["client"].as_str().filter(|_| rec.tool == Tool::Copilot)
            && client.as_deref() != Some(want)
        {
            imported.faults.insert((0, "the session is stored under another client than its log names".into()));
        }
        *roads.entry("a session the import kept").or_default() += 1;
    } else {
        *roads.entry("a session the import set aside whole, or found nothing typed in").or_default() += 1;
    }
    let now = Now { utc_ms: rec.stamps.last().copied().unwrap_or(0) + 60_000, offset_min: 0 };
    let home = home_pages(rec, dir.path(), now, &line_of);
    Readers::from([("import", imported), ("home-import", home)])
}

/// One difference between a reader and the recording: (recording, reader, timing or "", what, line).
type Difference = (String, String, String, String, usize);

/// Where `counted` is not `want`, the lines the reader should count.
fn differences(
    rec: &Recording,
    reader: &str,
    when: &str,
    counted: &Counted,
    want: &BTreeSet<usize>,
) -> Vec<Difference> {
    let row = |what: &str, line: usize| (rec.key.clone(), reader.to_owned(), when.to_owned(), what.to_owned(), line);
    let (less, more) = match reader {
        "check" => ("missed, and not called missed", "called missed"),
        _ => ("left out", "counted"),
    };
    let mut out: Vec<Difference> = want.difference(&counted.lines).map(|l| row(less, *l)).collect();
    out.extend(counted.lines.difference(want).map(|l| row(more, *l)));
    out.extend(counted.faults.iter().map(|(l, what)| row(what, *l)));
    out
}

/// What each reader should count: the turns a person wrote. The prompt check should call missed only what a person
/// wrote in a session the core has nothing of.
fn wanted(rec: &Recording, reader: &str, readers: &Readers) -> BTreeSet<usize> {
    if reader == "check" && !readers["core"].lines.is_empty() {
        return BTreeSet::new();
    }
    rec.people.keys().copied().collect()
}

/// Every recording through every reader: the differences found, and the roads walked. A recording of turns written
/// before AIQ stored anything goes through the history readers only.
fn replay(recordings: &[Recording]) -> (BTreeSet<Difference>, Roads) {
    let mut found = BTreeSet::new();
    let mut roads = Roads::new();
    for rec in recordings {
        for timing in TIMINGS.into_iter().filter(|_| !rec.before_aiq) {
            let (readers, walked) = Live::new(rec, timing).run();
            for (name, n) in walked {
                *roads.entry(name).or_default() += n;
            }
            for (reader, counted) in &readers {
                found.extend(differences(rec, reader, timing.name, counted, &wanted(rec, reader, &readers)));
            }
        }
        let readers = history(rec, &mut roads);
        for (reader, counted) in &readers {
            found.extend(differences(rec, reader, "", counted, &wanted(rec, reader, &readers)));
        }
    }
    (found, roads)
}

/// The differences `known.json` lists, one row per line. A row with no `when` holds at every timing. Each row says
/// why, and names the open promise of the register that carries it, so a known difference is never only a line here.
fn known() -> BTreeSet<Difference> {
    let file = json_file(&capture_dir().join("known.json"));
    let register = capture_dir().join("../../docs/lessons/defect-classes.md");
    let register = std::fs::read_to_string(&register).unwrap_or_else(|e| panic!("{}: {e}", register.display()));
    let open: BTreeSet<&str> =
        register.lines().filter_map(|l| l.strip_prefix("| P-")).filter_map(|l| l.split(' ').next()).collect();
    assert!(open.contains("6"), "the register's Open promises table was read: {open:?}");
    let mut out = BTreeSet::new();
    for row in file["differences"].as_array().expect("differences in known.json") {
        let s =
            |k: &str| row[k].as_str().unwrap_or_else(|| panic!("known.json: a difference with no `{k}`")).to_owned();
        assert!(!s("why").trim().is_empty(), "known.json: every difference says why");
        assert!(
            s("promise").strip_prefix("P-").is_some_and(|n| open.contains(n)),
            "known.json: {} is no row of the register's Open promises table ({} {})",
            s("promise"),
            s("recording"),
            s("reader")
        );
        let live = matches!(s("reader").as_str(), "core" | "home" | "check");
        let whens: Vec<String> = match row["when"].as_str() {
            Some(w) => vec![w.to_owned()],
            None if live => TIMINGS.iter().map(|t| t.name.to_owned()).collect(),
            None => vec![String::new()],
        };
        for line in row["lines"].as_array().expect("lines in a known.json difference") {
            for when in &whens {
                let fresh = out.insert((
                    s("recording"),
                    s("reader"),
                    when.clone(),
                    s("today"),
                    line.as_u64().unwrap() as usize,
                ));
                assert!(fresh, "known.json lists one difference twice: {} {} line {line}", s("recording"), s("reader"));
            }
        }
    }
    out
}

fn show(rows: &[&Difference]) -> String {
    rows.iter()
        .map(|(rec, reader, when, what, line)| {
            let when = if when.is_empty() { String::new() } else { format!(" ({when})") };
            format!("  {rec}  {reader}{when}  line {line}: {what}\n")
        })
        .collect()
}

#[test]
fn every_reader_counts_the_turns_a_person_wrote_in_every_recording() {
    let (found, _) = replay(&recordings());
    let known = known();
    let new: Vec<_> = found.difference(&known).collect();
    let gone: Vec<_> = known.difference(&found).collect();
    assert!(
        new.is_empty() && gone.is_empty(),
        "A reader and a recording differ on who wrote a turn (evals/capture/README.md says how to read this).\n\
         Not listed in evals/capture/known.json:\n{}Listed there, and no longer true (delete the line):\n{}",
        show(&new),
        show(&gone)
    );
}

/// The roads through the live decision this test stands on. A replay that never walks one checks nothing about it
/// (the lesson of `tip_conservation`: count each state, and fail when one is never reached). The prompt check's own road,
/// a session it calls missed, is walked by `the_prompt_check_calls_missed_exactly_the_persons_turns_when_no_hook_ran`:
/// with every hook run, no recording loses a session.
const ROADS: [&str; 12] = [
    "a prompt decided when it came",
    "a prompt held for its record",
    "a prompt decided at a re-read",
    "a prompt decided after the 10 s wait",
    "a prompt decided at its turn's end",
    "a turn end that asks for a tip",
    "a turn end that prints no tip (VS Code)",
    "a message sent into a running turn, read from the log",
    "the person's words stored from the log, not the hook's text",
    "a headless session: the hook sends nothing",
    "a session the import kept",
    "a session the import set aside whole, or found nothing typed in",
];

/// Every recording replayed as if no hook of AIQ's had run (AIQ stopped, or blocked): the core keeps nothing of the
/// session, and the prompt check calls missed exactly the turns a person wrote in it, never a turn the live core would
/// leave out (DC-192: it read the history by the import's own rules, and called a desktop-app session missed whose
/// every turn the core had left out). A session the automated-session rule sets aside whole is never called missed.
#[test]
fn the_prompt_check_calls_missed_exactly_the_persons_turns_when_no_hook_ran() {
    let pack = pack();
    let (mut walked, mut problems) = (0, vec![]);
    for rec in recordings().into_iter().filter(|r| !r.before_aiq) {
        let mut off = rec.clone();
        off.hooks.clear();
        let (readers, _) = Live::new(&off, TIMINGS[0]).run();
        assert!(readers["core"].lines.is_empty(), "{}: with no hook run the core stores nothing", rec.key);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(rec.tool.log());
        std::fs::write(&path, (0..rec.lines.len()).map(|i| rec.written(i)).collect::<String>()).unwrap();
        let parsed = match rec.tool {
            Tool::Claude => import::read_claude(&path, &rec.name, 0, "C--work-folder-1", &HashSet::new()),
            Tool::Copilot => import::read_copilot(&path, &rec.name, 0),
        }
        .unwrap();
        let aside =
            !import::automated(&[parsed.rule_input(&pack.automated)], &HashSet::new(), &pack.automated)[0].is_empty();
        let want: BTreeSet<usize> = if aside { BTreeSet::new() } else { rec.people.keys().copied().collect() };
        walked += usize::from(!want.is_empty());
        let check = &readers["check"];
        if check.lines != want || !check.faults.is_empty() {
            problems.push(format!(
                "  {}: called missed {:?}, a person wrote {want:?}; {:?}",
                rec.key, check.lines, check.faults
            ));
        }
    }
    assert!(problems.is_empty(), "the prompt check and the turns a person wrote differ:\n{}", problems.join("\n"));
    assert!(walked > 0, "no recording has a session the prompt check calls missed");
}

#[test]
fn the_replay_walks_every_road_through_the_live_decision() {
    let (_, roads) = replay(&recordings());
    let never: Vec<&str> = ROADS.iter().copied().filter(|r| roads.get(r).copied().unwrap_or(0) == 0).collect();
    assert!(never.is_empty(), "no recording walks: {never:?}\nwalked: {roads:#?}");
}

// ---- What the recordings must hold: every way a turn is decided, and every field the readers name ----

/// `fields.json`'s list of the answers the cleaning can give to "who wrote this turn" (`reasons`). A recording holds
/// an answer when one of its turns carries it; a rule that no recording's turn stands on is replayed by nothing.
#[test]
fn some_recording_holds_every_way_a_turn_is_a_persons_or_a_tools() {
    let fields = json_file(&capture_dir().join("fields.json"));
    let recordings = recordings();
    let mut never = vec![];
    for tool in [Tool::Copilot, Tool::Claude] {
        let held: BTreeSet<(&str, &str)> = recordings
            .iter()
            .filter(|r| r.tool == tool)
            .flat_map(|r| r.about["turns"].as_array().expect("turns in recording.json"))
            .filter_map(|t| Some((t["who"].as_str()?, t["why"].as_str()?)))
            .collect();
        for who in ["person", "tool"] {
            let whys = fields["reasons"][tool.folder()][who].as_array().expect("reasons in fields.json");
            for why in whys.iter().map(|w| w.as_str().expect("a reason is a word")) {
                if !held.contains(&(who, why)) {
                    never.push(format!("{}: a turn that is a {who}'s because of `{why}`", tool.folder()));
                }
            }
        }
    }
    assert!(never.is_empty(), "no recording under evals/capture/recordings holds:\n  {}", never.join("\n  "));
}

/// The cleaning writes the tools' own fixed wording from `fields.json`; the readers compare with the constants in
/// the code. When one moves without the other, a recording keeps an opening no reader knows, or loses one a reader
/// reads, and the replay goes on passing on the old shape.
#[test]
fn the_wording_the_cleaning_keeps_is_the_wording_the_readers_know() {
    use aiq_domain::{automated, text};
    let fields = json_file(&capture_dir().join("fields.json"));
    let openings = &fields["openings"];
    assert_eq!(openings["tool"], json!(automated::TOOL_OPENINGS), "openings.tool");
    assert_eq!(openings["session_message"], json!(automated::MESSAGE_FROM_SESSION), "openings.session_message");
    assert_eq!(openings["envelopes"], json!(automated::ENVELOPE_OPENINGS), "openings.envelopes");
    let wrappers: Vec<[&str; 2]> = text::MODE_WRAPPERS.iter().map(|(open, line, _)| [*open, *line]).collect();
    assert_eq!(openings["modes"], json!(wrappers), "openings.modes");
    assert_eq!(openings["app"], json!(text::APP_OPENING), "openings.app");
    assert_eq!(fields["hook_text_min_chars"], json!(aiq_core::copilot_log::HOOK_TEXT_MIN_CHARS), "hook_text_min_chars");
    let events: BTreeSet<&str> =
        fields["hook_events"].as_object().expect("hook_events").keys().map(String::as_str).collect();
    assert_eq!(
        events,
        BTreeSet::from(crate::install_copilot::EVENTS),
        "hook_events: the hooks AIQ installs in Copilot"
    );
    let modes: BTreeSet<&str> = fields["modes"].as_array().expect("modes").iter().filter_map(Value::as_str).collect();
    assert_eq!(modes, [text::Mode::Plan, text::Mode::Fleet, text::Mode::Goal].map(text::Mode::as_str).into(), "modes");
    // A word that ends a goal gives no mode, and any other condition does (`text::mode_of`).
    assert_eq!(text::mode_of("/goal the build passes"), Some(text::Mode::Goal));
    for end in fields["goal_ends"].as_array().expect("goal_ends").iter().filter_map(Value::as_str) {
        assert_eq!(text::mode_of(&format!("/goal {end}")), None, "goal_ends: `/goal {end}` ends a goal");
    }
    let clients: Vec<&str> =
        fields["client_names"].as_array().expect("client_names").iter().filter_map(Value::as_str).collect();
    assert!(clients.contains(&aiq_core::copilot_log::APP_CLIENT), "client_names holds the Copilot app's name");
}

/// The string literals in a Rust file's own code: none from a comment, and none from its first test module on (a
/// `#[cfg(test)]` line with a `mod … {` line after it).
fn literals(src: &str) -> Vec<String> {
    let src = src.replace("\r\n", "\n");
    let lines: Vec<&str> = src.lines().collect();
    let tests = (1..lines.len()).find(|i| {
        let t = lines[*i].trim();
        lines[i - 1].trim() == "#[cfg(test)]"
            && t.ends_with('{')
            && (t.starts_with("mod ") || t.starts_with("pub(crate) mod "))
    });
    let s: Vec<char> = lines[..tests.unwrap_or(lines.len())].join("\n").chars().collect();
    let at = |i: usize| s.get(i).copied();
    let find = |from: usize, c: char| s[from.min(s.len())..].iter().position(|x| *x == c).unwrap_or(s.len());
    let (mut out, mut i) = (vec![], 0);
    while i < s.len() {
        match s[i] {
            '/' if at(i + 1) == Some('/') => i += find(i, '\n'),
            // A character such as `'"'` or `'\''`; a lifetime is its tick alone.
            '\'' if at(i + 1) == Some('\\') => i += 3 + find(i + 3, '\'') + 1,
            '\'' if at(i + 2) == Some('\'') => i += 3,
            '"' => {
                let hashes = s[..i].iter().rev().take_while(|c| **c == '#').count();
                let raw = i > hashes && s[i - hashes - 1] == 'r';
                let mut text = String::new();
                i += 1;
                while let Some(c) = at(i) {
                    match c {
                        '"' if !raw || (1..=hashes).all(|n| at(i + n) == Some('#')) => break,
                        '\\' if !raw => {
                            i += 1;
                            text.push(at(i).filter(|c| matches!(c, '"' | '\\' | '\'')).unwrap_or(' '));
                        }
                        c => text.push(c),
                    }
                    i += 1;
                }
                i += 1;
                out.push(text);
            }
            _ => i += 1,
        }
    }
    out
}

/// A field's name, or a word a reader compares a value with: it starts with a letter, holds letters, digits and
/// `_ . - /` only, and is two characters or longer. A byte filter's quotes (`"\"user.message\""`) and a YAML key's
/// colon (`client_name:`) are not part of the word.
fn word_of(literal: &str) -> Option<&str> {
    let w = literal.trim_matches('"').trim_end_matches(':');
    let like = w.len() >= 2
        && w.starts_with(|c: char| c.is_ascii_alphabetic())
        && w.chars().all(|c| c.is_ascii_alphanumeric() || "_.-/".contains(c));
    like.then_some(w)
}

fn words(v: &Value) -> impl Iterator<Item = String> + '_ {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned)
}

/// The names in a tool's declared paths (`data.context.cwd`: `data`, `context`, `cwd`).
fn declared_names(fields: &Value, tool: &str, read_only: bool) -> BTreeSet<String> {
    let rows = fields[tool].as_array().unwrap_or_else(|| panic!("fields.json: no list for {tool}"));
    rows.iter()
        .filter(|row| !read_only || row["use"] == "read")
        .flat_map(|row| row["path"].as_str().expect("a field's path").split('.'))
        .map(|name| name.trim_end_matches("[]").to_owned())
        .collect()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// A recording keeps a field only when `fields.json` declares it, so a field that a reader starts to read and nobody
/// declares is blank in every recording: the reader's new rule would be replayed on nothing (the class this test
/// file closes). The readers of a tool's log are the files `fields.json` lists under `readers`. In their own code:
/// - every name and word they write is declared for their tool (a field's name, one of its words, a client name, a
///   tool call's argument), or is listed beside the file as AIQ's own word;
/// - a word listed as AIQ's own is still there;
/// - every field declared as read is named by a reader of its tool.
///
/// And no other file under `crates/` names one of the fields that only a tool's log has (a name with a capital
/// inside or an underscore, such as `turnOrigin`), unless `readers.elsewhere` lists it: a new reader goes on the
/// list, where its words are checked.
/// Not seen: a name is checked alone, not its place (`origin.kind` and `message.kind` are both `kind`); a file's
/// code after a test module in its middle; a reader that names no such field.
#[test]
fn every_field_a_log_reader_names_is_declared_for_the_recordings() {
    let fields = json_file(&capture_dir().join("fields.json"));
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let named_in = |file: &Path| -> BTreeSet<String> {
        let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        literals(&text).iter().filter_map(|l| word_of(l)).map(str::to_owned).collect()
    };
    let shared: BTreeSet<String> =
        fields["not_log_fields"].as_object().expect("not_log_fields").keys().cloned().collect();
    let mut problems = vec![];
    let mut readers: BTreeSet<PathBuf> = BTreeSet::new();
    let mut named_for: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for reader in fields["readers"]["files"].as_array().expect("readers.files in fields.json") {
        let file = reader["file"].as_str().expect("a reader's file");
        let path = crates.join(file.strip_prefix("crates/").expect("a reader is a file under crates/"));
        let named = named_in(&path);
        let own: BTreeSet<String> = words(&reader["own"]).collect();
        let mut declared = shared.clone();
        for tool in words(&reader["tools"]) {
            declared.extend(declared_names(&fields, &tool, false));
            declared.extend(fields[&tool].as_array().unwrap().iter().flat_map(|row| words(&row["words"])));
            if tool == "copilot" {
                declared.extend(words(&fields["client_names"]));
                declared.extend(words(&fields["workspace_keys"]));
            }
            named_for.entry(tool).or_default().extend(named.iter().cloned());
        }
        for w in named.iter().filter(|w| !declared.contains(*w) && !own.contains(*w)) {
            problems.push(format!(
                "{file} names `{w}`. If it is a field or a word of the tool's log, declare it in fields.json so that \
                 recordings keep it; if it is AIQ's own word, add it to this file's `own` list under `readers`."
            ));
        }
        for w in own.iter().filter(|w| !named.contains(*w)) {
            problems
                .push(format!("{file} no longer names `{w}`: delete it from the file's `own` list under `readers`."));
        }
        for w in own.intersection(&declared) {
            problems
                .push(format!("{file}: `{w}` is declared for the tool's log and listed as AIQ's own word. Keep one."));
        }
        readers.insert(path.canonicalize().unwrap_or_else(|e| panic!("{file}: {e}")));
    }
    assert!(readers.len() >= 4, "fields.json lists the readers of a tool's log: {readers:?}");
    for tool in ["copilot", "claude"] {
        let named = named_for.get(tool).unwrap_or_else(|| panic!("no reader of {tool}'s log is listed"));
        for field in declared_names(&fields, tool, true).iter().filter(|f| !named.contains(*f)) {
            problems.push(format!(
                "fields.json says AIQ reads `{field}` of {tool}'s log, and no reader of that log names it. Give the field \
                 the use it has (`replay`, `label`), or delete it."
            ));
        }
    }
    // The fields that only a tool's log has, and the files outside the list that name one.
    let only_a_logs: BTreeSet<String> = ["copilot", "claude"]
        .iter()
        .flat_map(|tool| declared_names(&fields, tool, false))
        .filter(|n| n.contains('_') || n.chars().skip(1).any(|c| c.is_ascii_uppercase()))
        .collect();
    let elsewhere = fields["readers"]["elsewhere"].as_object().expect("readers.elsewhere in fields.json");
    let mut files = vec![];
    rust_files(&crates, &mut files);
    assert!(files.len() > 50, "the walk found the crates ({} files)", files.len());
    let this = crates.join("aiq/src/capture_replay.rs").canonicalize().unwrap();
    let mut seen_elsewhere: BTreeSet<(String, String)> = BTreeSet::new();
    for path in files.iter().filter(|p| p.components().any(|c| c.as_os_str() == "src")) {
        let full = path.canonicalize().unwrap();
        if readers.contains(&full) || full == this {
            continue;
        }
        let file = format!("crates/{}", path.strip_prefix(&crates).unwrap().to_string_lossy().replace('\\', "/"));
        let listed: BTreeSet<String> =
            words(&elsewhere.get(&file).map_or(Value::Null, |e| e["names"].clone())).collect();
        for w in named_in(path).intersection(&only_a_logs) {
            seen_elsewhere.insert((file.clone(), w.clone()));
            if !listed.contains(w) {
                problems.push(format!(
                    "{file} names `{w}`, a field of a tool's log, and is not one of the readers fields.json lists. Add \
                     the file to `readers.files`, or, when the name is another input's, to `readers.elsewhere`."
                ));
            }
        }
    }
    for (file, entry) in elsewhere {
        for w in words(&entry["names"]).filter(|w| !seen_elsewhere.contains(&(file.clone(), w.clone()))) {
            problems.push(format!("{file} no longer names `{w}`: delete it from `readers.elsewhere`."));
        }
    }
    assert!(
        problems.is_empty(),
        "evals/capture/fields.json and the readers of a tool's log differ:\n  {}",
        problems.join("\n  ")
    );
}

#[test]
fn the_source_reader_finds_strings_and_skips_comments_characters_and_tests() {
    let src = "// a \"comment\"\nfn f<'a>(x: &'a str) -> bool {\n    let q = ['\"', '\\'', 'x'];\n    let raw = r#\"{\"k\": 1}\"#;\n    \
               x == \"one\" && b\"\\\"two\\\"\" == y // \"three\"\n}\n#[cfg(test)]\nmod tests {\n    const T: &str = \"four\";\n}\n";
    assert_eq!(literals(src), ["{\"k\": 1}", "one", "\"two\""]);
    assert_eq!(word_of("\"user.message\""), Some("user.message"));
    assert_eq!(word_of("client_name:"), Some("client_name"));
    assert_eq!([word_of("a"), word_of("two words"), word_of("{}"), word_of("--dry-run")], [None; 4]);
}
