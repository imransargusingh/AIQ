//! "Found for you" (thread "Explore mining sessions for skills", Imran 2026-12-11, "Go ahead and implement it"):
//! things a person repeats across whole sessions that could be saved once and reused. Three finds, each read from
//! what AIQ already stores (the person's typed prompts, the agent's actions per turn, the task's analysis), never
//! from a model and never from replies:
//!
//! - **Skill**: a way of working repeated across sessions. Each task (a logical session) becomes its ordered steps
//!   (look around, edit, run checks, commit, push, browser, sub-agents, the person's next-step asks). Tasks whose step
//!   sets overlap are grouped; a group seen `SKILL_MIN` times on `SKILL_DAYS` days with `SKILL_STEPS` shared steps
//!   is offered as a skill, with a draft the person can copy. Measured on Imran's store 2026-12-11: 27 groups covering
//!   240 of 766 tasks (scripts in /mnt/project-files/session-mining/).
//! - **Instructions-file line**: the same short follow-up typed again and again ("commit your changes", "use Edge,
//!   not the VS Code browser"). Measured: 4 groups, 27 prompts.
//! - **Own best example**: a kind of task the person has handed over whole at least once (Delegated or higher, one or
//!   two prompts, no correction) while most of that kind stayed lower. Measured: 18 kinds.
//!
//! Everything here is on the person's own computer and for them only. AIQ never writes the person's files: the page
//! offers text to copy. Pure: no I/O, no clock.
use aiq_contracts::pack::RepromptParams;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Days of history the page reads.
pub const WINDOW_DAYS: i64 = 60;
/// A skill needs this many sessions with the same steps ...
pub const SKILL_MIN: usize = 4;
/// ... on this many different days ...
pub const SKILL_DAYS: usize = 3;
/// ... sharing this many steps. Fewer is too generic to be worth saving ("look around, then edit").
pub const SKILL_STEPS: usize = 4;
/// Two sessions belong to one way of working when this share of their steps is the same (Jaccard).
// simplify: greedy single pass, biggest step sets first. Ceiling: groups depend on order a little and two close
// ways of working can split. Upgrade trigger: a person reports two cards for what they see as one skill.
pub const SKILL_OVERLAP: f64 = 0.45;
/// A step is part of a skill when this share of its sessions took it.
pub const SKILL_COMMON: f64 = 0.6;
/// A line for the instructions file needs the same follow-up this many times ...
pub const LINE_MIN: usize = 5;
/// ... on this many different days.
pub const LINE_DAYS: usize = 3;
/// Follow-ups count as the same when this share of their words is the same.
pub const LINE_OVERLAP: f64 = 0.6;
/// A follow-up longer than this is a new request, not a reminder.
pub const LINE_MAX_CHARS: usize = 200;
/// Own best example: the kind needs this many lower tasks for the example to be worth showing.
pub const BEST_LOWER_MIN: usize = 3;
/// Most cards of each find on the page.
pub const MAX_EACH: usize = 5;
/// A skill needs this many kinds of specific material (`Specifics::kinds`). One kind alone (a folder, a command) is
/// what any session there would have.
pub const SKILL_SPECIFIC: usize = 2;
/// A sentence of the first prompt counts as an ask when written again in this many sessions ...
pub const ASK_MIN: usize = 3;
/// ... and a follow-up counts as a reminder when typed in this many sessions of the skill.
pub const REMINDER_MIN: usize = 2;
/// A check becomes a line for the repo's instructions file when it failed in this many sessions there ...
pub const FAIL_LINE_MIN: usize = 3;
/// ... and in this share (or more) of the sessions there that ran it.
pub const FAIL_LINE_SHARE: f64 = 0.3;
/// Most items of each kind in a draft.
const MAX_ITEMS: usize = 5;

/// "Not useful" on a find (Imran 2026-12-12: a way to discard a suggestion). Stored as a `guidance_flag` row with
/// this job, the find's section as its task type and its key as its move, so a hide and its undo are append-only
/// facts that sync to the person's other computers like "This doesn't fit". No pack job is named "found".
pub const HIDE_JOB: &str = "found";
/// The sections a hide names: a skill, an instructions-file line, a best example.
pub const HIDE_SECTIONS: [&str; 3] = ["skill", "line", "best"];
/// A key's longest form, in characters (a hidden find is matched by its key).
pub const KEY_MAX: usize = 200;

fn key_of(s: &str) -> String {
    s.trim().to_lowercase().chars().take(KEY_MAX).collect()
}

impl SkillFind {
    /// Stays the same while the skill's kind and shared steps do (its name says both). assume: a skill whose
    /// name changes is a different suggestion and shows again; confirm by a hide surviving a week of new sessions;
    /// if false, a hidden skill comes back after its steps shift.
    pub fn key(&self) -> String {
        key_of(&self.name)
    }
}

impl LineFind {
    /// The words the person typed most, not the line AIQ wrote; a check line by its repo and command.
    pub fn key(&self) -> String {
        match (self.source, self.said.first()) {
            (LineSource::Reminder, Some(said)) => key_of(said),
            _ => key_of(&format!(
                "check:{}:{}",
                self.repo.as_deref().unwrap_or(""),
                self.command.as_deref().unwrap_or(&self.line)
            )),
        }
    }
}

impl BestFind {
    /// One best example per kind of task.
    pub fn key(&self) -> String {
        key_of(&format!("{}/{}", self.job, self.task_type))
    }
}
/// Day length, for "different days".
const DAY_MS: i64 = 86_400_000;

/// One step of a session, as the page names it. Order matters only for the outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Step {
    Look,
    LookUp,
    Plan,
    Edit,
    Script,
    Build,
    Check,
    CheckFailed,
    CheckPassed,
    Browser,
    SubAgent,
    AskYou,
    Commit,
    Push,
    PullRequest,
    YouImplement,
    YouCommit,
    YouPush,
}

impl Step {
    /// The step in plain words.
    pub fn words(self) -> &'static str {
        match self {
            Step::Look => "Look around the code",
            Step::LookUp => "Look things up",
            Step::Plan => "Plan the steps",
            Step::Edit => "Make the change",
            Step::Script => "Run a script",
            Step::Build => "Build and run",
            Step::Check => "Run the checks",
            Step::CheckFailed => "Fix what failed",
            Step::CheckPassed => "Checks pass",
            Step::Browser => "Check it in the browser",
            Step::SubAgent => "Hand parts to sub-agents",
            Step::AskYou => "Ask you a question",
            Step::Commit => "Commit",
            Step::Push => "Push",
            Step::PullRequest => "Open a pull request",
            Step::YouImplement => "You: \"implement it\"",
            Step::YouCommit => "You: \"commit\"",
            Step::YouPush => "You: \"push\"",
        }
    }

    /// A step the person typed, not one the agent took.
    pub fn by_you(self) -> bool {
        matches!(self, Step::YouImplement | Step::YouCommit | Step::YouPush)
    }
}

/// What the agent did in one turn, as AIQ stored it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TurnSteps {
    /// Step letters in order (`rung::step`); empty when not kept.
    pub steps: Vec<u8>,
    /// Commands run, in order (as the tool logged them; on this computer only).
    pub commands: Vec<String>,
    /// Tool names called.
    pub tools: Vec<String>,
    /// Files the agent edited or read by name (as the tool logged them; on this computer only).
    pub files: Vec<String>,
}

/// One task (a logical session) as the finds read it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Session {
    pub task_id: String,
    pub first_ms: i64,
    /// The folder the session ran in, as the tool gave it; None when not recorded.
    pub folder: Option<String>,
    /// (job, kind) when analyzed with a kind.
    pub kind: Option<(String, String)>,
    /// Current rung when analyzed and sure (not uncertain, keeps its rung).
    pub rung: Option<u8>,
    /// The person's typed prompts, in order, with their times.
    pub prompts: Vec<(i64, String)>,
    /// The agent's turns, in order. Empty when no turn was recorded.
    pub turns: Vec<TurnSteps>,
    /// Re-prompts that corrected the agent, when the analysis counted them.
    pub corrections: Option<u32>,
    /// Parts of a good brief the analysis saw in the request.
    pub had: Vec<BriefPart>,
}

/// A part of a good brief, as the analysis saw it (F4 goal and limits, F13 done criteria, F7 written spec).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BriefPart {
    Goal,
    DoneWhen,
    Spec,
}

impl BriefPart {
    pub fn words(self) -> &'static str {
        match self {
            BriefPart::Goal => "A clear goal and limits",
            BriefPart::DoneWhen => "\"Done when …\" with checks",
            BriefPart::Spec => "A written spec or brief",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkillFind {
    /// The skill in words: the kind most of its sessions were, and the repo they ran in.
    pub name: String,
    /// File-name form of the name, for the draft.
    pub slug: String,
    pub sessions: u32,
    pub days: u32,
    /// The shared steps in their usual order.
    pub steps: Vec<Step>,
    /// The kind most of its sessions were, as (job, kind), when one holds more than half.
    pub kind: Option<(String, String)>,
    /// The repo folder all its sessions ran in (a skill never mixes repos); None when not recorded.
    pub folder: Option<String>,
    /// The folder's last part, as the person named it ("AIQ").
    pub repo: Option<String>,
    /// The rung most of its analyzed sessions sit at; None when none is analyzed.
    pub usual_rung: Option<u8>,
    /// The commands its sessions ran most (the person's own, on this computer).
    pub commands: Vec<String>,
    /// What these sessions have that no other way of working would: the draft is written from it alone.
    pub specifics: Specifics,
    /// The tasks it was found in, newest first (the page links to them).
    pub task_ids: Vec<String>,
    /// A SKILL.md the person can copy. AIQ never writes it.
    pub draft: String,
}

/// One specific thing, with how many of the group's sessions had it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub text: String,
    pub sessions: u32,
}

/// The specific material of one way of working (Imran 2026-12-15: a draft of generic steps "any agent already does"
/// is not worth saving). Measured on his store that day: split by repo, 23 of 26 groups had two kinds or more.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Specifics {
    /// Folders of the files the agent edited, relative to the repo.
    pub places: Vec<Seen>,
    /// Commands run in a third or more of the sessions that kept command text.
    pub commands: Vec<Seen>,
    /// Commands that failed in two or more sessions.
    pub failing: Vec<Seen>,
    /// Short follow-ups the person typed in two or more sessions (their own words).
    pub reminders: Vec<Seen>,
    /// A sentence of the first prompt the person wrote again in three or more sessions (their own words).
    pub asks: Vec<Seen>,
    /// Next steps the person asked for at the end ("commit", "push"), and in how many sessions.
    pub then: Vec<&'static str>,
    pub then_sessions: u32,
    /// Sessions that kept command text, and file names: the "of n" for commands and places.
    pub with_commands: u32,
    pub with_files: u32,
}

impl Specifics {
    /// How many kinds of specific material there are (places, commands, failing checks, reminders, asks).
    pub fn kinds(&self) -> usize {
        [&self.places, &self.commands, &self.failing, &self.reminders, &self.asks]
            .iter()
            .filter(|v| !v.is_empty())
            .count()
    }
}

/// Where a line for the instructions file comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineSource {
    /// The same short follow-up the person typed again and again.
    Reminder,
    /// A check that kept failing in one repo.
    Check,
}

impl LineSource {
    pub fn as_str(self) -> &'static str {
        match self {
            LineSource::Reminder => "reminder",
            LineSource::Check => "check",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineFind {
    /// What the person typed, their own words, most common form first (empty for a check line).
    pub said: Vec<String>,
    pub times: u32,
    pub days: u32,
    /// The line to copy into the instructions file.
    pub line: String,
    pub source: LineSource,
    /// The repo it belongs to, when two thirds or more of it happened there; None: every repo (the user-level file).
    pub repo: Option<String>,
    pub folder: Option<String>,
    /// The instructions file that repo already has ("AGENTS.md"), when it has one.
    pub file: Option<String>,
    /// For a check line: the command.
    pub command: Option<String>,
}

/// An instructions file the person already keeps, as AIQ read it: its name and lines.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Instructions {
    pub file: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BestFind {
    pub job: String,
    pub task_type: String,
    /// Tasks of the kind handed over whole: Delegated or higher, one or two prompts, no correction.
    pub clean: u32,
    /// Tasks of the kind at Assisted or Directed.
    pub lower: u32,
    /// The newest clean task, and its first prompt (the person's own words; the page shows it on request).
    pub task_id: String,
    pub prompt: String,
    pub had: Vec<BriefPart>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Finds {
    pub skills: Vec<SkillFind>,
    pub lines: Vec<LineFind>,
    pub best: Vec<BestFind>,
    /// Sessions read, and how many had the agent's steps recorded (a skill needs them).
    pub sessions_read: u32,
    pub sessions_with_steps: u32,
    pub window_days: u32,
}

/// All three finds over the sessions given (the caller passes the window's tasks, typed turns only). `known`: the
/// instructions files the person keeps, by `folder_key` of each session folder ("" for the user-level ones); a line one
/// of them already says is not offered.
pub fn finds(
    sessions: &[Session],
    p: &RepromptParams,
    kind_label: impl Fn(&str, &str) -> Option<String>,
    known: &BTreeMap<String, Vec<Instructions>>,
) -> Finds {
    let marks: Vec<Vec<Step>> = sessions.iter().map(steps_of).collect();
    Finds {
        skills: skills(sessions, &marks, &kind_label, p),
        lines: lines(sessions, p, known),
        best: best(sessions),
        sessions_read: sessions.len() as u32,
        sessions_with_steps: sessions
            .iter()
            .filter(|s| s.turns.iter().any(|t| !t.steps.is_empty() || !t.tools.is_empty()))
            .count() as u32,
        window_days: WINDOW_DAYS as u32,
    }
}

// ------------------------------------------------------------------ steps

/// The program a command runs and its first plain word after it, lowercase: `git commit`, `dotnet test`, `python`.
/// Assignments are read on their right side; paths and `.exe` are dropped.
pub fn command_words(cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    for seg in cmd.split(['\n', ';', '|']).flat_map(|s| s.split("&&")) {
        let mut t: Vec<&str> = seg.split_whitespace().collect();
        if let Some(f) = t.first()
            && (f.starts_with('$') || f.contains('='))
        {
            t = if t.get(1) == Some(&"=") { t[2..].to_vec() } else { t[1..].to_vec() };
        }
        let Some(first) = t.first() else { continue };
        let prog = first.trim_matches(|c| matches!(c, '&' | '\'' | '"' | '(' | ')'));
        let prog = prog.rsplit(['/', '\\']).next().unwrap_or(prog).to_ascii_lowercase();
        let prog = ["exe", "cmd", "bat", "ps1"]
            .iter()
            .find_map(|e| prog.strip_suffix(&format!(".{e}")))
            .map(str::to_owned)
            .unwrap_or(prog);
        if prog.is_empty() || !prog.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            continue;
        }
        let sub = t[1..].iter().find(|x| !x.starts_with('-')).copied().unwrap_or("");
        if !sub.is_empty() && sub.len() <= 14 && sub.chars().all(|c| c.is_ascii_lowercase()) {
            out.push(format!("{prog} {sub}"));
        } else {
            out.push(prog);
        }
    }
    out
}

fn command_step(words: &str) -> Option<Step> {
    let (prog, sub) = words.split_once(' ').unwrap_or((words, ""));
    match (prog, sub) {
        ("git", "commit") => Some(Step::Commit),
        ("git", "push") => Some(Step::Push),
        ("gh", "pr") => Some(Step::PullRequest),
        ("git", "status" | "log" | "diff" | "branch" | "remote" | "fetch" | "show") => Some(Step::Look),
        (_, "build" | "run" | "start" | "dev" | "serve") => Some(Step::Build),
        ("python" | "python3" | "py" | "node" | "uv" | "sqlite3", _) => Some(Step::Script),
        (
            "ls" | "dir" | "cat" | "type" | "grep" | "rg" | "find" | "get-content" | "get-childitem" | "select-string",
            _,
        ) => Some(Step::Look),
        _ => None,
    }
}

fn tool_step(name: &str) -> Option<Step> {
    let n = name.to_ascii_lowercase();
    if n.contains("browser") || n.contains("playwright") || n.contains("chrome") {
        Some(Step::Browser)
    } else if n.contains("web") || n.contains("fetch") {
        Some(Step::LookUp)
    } else if n.contains("ask_user") || n.contains("askuser") || n.contains("ask_human") {
        Some(Step::AskYou)
    } else if n.contains("plan") || n.contains("todo") {
        Some(Step::Plan)
    } else {
        None
    }
}

fn you_step(prompt: &str) -> Option<Step> {
    let p = prompt.to_lowercase();
    let has = |w: &str| p.split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
    if has("implement") || p.contains("go ahead") {
        Some(Step::YouImplement)
    } else if has("commit") {
        Some(Step::YouCommit)
    } else if has("push") {
        Some(Step::YouPush)
    } else {
        None
    }
}

/// A session's steps in order: each typed follow-up's ask, then the agent's turn after it.
pub fn steps_of(s: &Session) -> Vec<Step> {
    use crate::rung::step as l;
    let mut out = Vec::new();
    for (i, t) in s.turns.iter().enumerate() {
        if i > 0
            && let Some((_, p)) = s.prompts.get(i)
            && p.chars().count() <= LINE_MAX_CHARS
            && let Some(y) = you_step(p)
        {
            out.push(y);
        }
        let mut cmds = t.commands.iter();
        let push_cmd = |out: &mut Vec<Step>, c: &str| {
            for w in command_words(c) {
                if let Some(st) = command_step(&w) {
                    out.push(st);
                }
            }
        };
        for &ch in &t.steps {
            match ch {
                l::EDIT => out.push(Step::Edit),
                l::SUBAGENT => out.push(Step::SubAgent),
                l::OTHER => out.push(Step::Look),
                l::CHECK | l::PASSED | l::FAILED => {
                    cmds.next();
                    out.push(Step::Check);
                    if ch == l::FAILED {
                        out.push(Step::CheckFailed);
                    } else if ch == l::PASSED {
                        out.push(Step::CheckPassed);
                    }
                }
                l::COMMAND => {
                    if let Some(c) = cmds.next() {
                        push_cmd(&mut out, c);
                    }
                }
                _ => {}
            }
        }
        if t.steps.is_empty() {
            for c in cmds {
                push_cmd(&mut out, c);
            }
            for name in &t.tools {
                if crate::rung::is_edit_tool(name) {
                    out.push(Step::Edit);
                } else if matches!(name.as_str(), "Task" | "Agent") {
                    out.push(Step::SubAgent);
                }
            }
        }
        for name in &t.tools {
            if let Some(st) = tool_step(name) {
                out.push(st);
            }
        }
    }
    out
}

// ------------------------------------------------------------------ skills

fn jaccard<T: Ord>(a: &BTreeSet<T>, b: &BTreeSet<T>) -> f64 {
    let i = a.intersection(b).count();
    let u = a.union(b).count();
    if u == 0 { 0.0 } else { i as f64 / u as f64 }
}

fn day(ms: i64) -> i64 {
    ms.div_euclid(DAY_MS)
}

/// A folder as a key: lower case, `/` separators, no trailing separator. Two spellings of one folder match.
pub fn folder_key(folder: &str) -> String {
    let k = folder.trim().replace('\\', "/").to_ascii_lowercase();
    let t = k.trim_end_matches('/');
    if t.is_empty() { k } else { t.to_owned() }
}

/// A folder's last part, as the person named it ("C:\repos\AIQ" -> "AIQ").
pub fn repo_name(folder: &str) -> Option<String> {
    folder.trim().trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().filter(|s| !s.is_empty()).map(str::to_owned)
}

/// Programs whose commands only look around or keep the repo's books: every session runs them, so they say nothing
/// about this way of working.
const PLAIN: [&str; 40] = [
    "git",
    "gh",
    "cd",
    "ls",
    "dir",
    "cat",
    "type",
    "echo",
    "grep",
    "rg",
    "find",
    "head",
    "tail",
    "pwd",
    "which",
    "where",
    "mkdir",
    "cp",
    "mv",
    "rm",
    "del",
    "sleep",
    "clear",
    "cls",
    "wc",
    "sort",
    "get-content",
    "get-childitem",
    "select-string",
    "set-location",
    "write-host",
    "write-output",
    "test-path",
    "copy-item",
    "remove-item",
    "start-sleep",
    "out-null",
    "select-object",
    "where-object",
    "measure-object",
];

/// The commands a shell line runs, each as its program and the plain words after it, up to the first quoted or
/// computed argument: `cargo test -p aiq-domain`, `npm run lint`. Looking around and git are left out (`PLAIN`),
/// and so is a program alone or with only an inline script (`python -c`).
pub fn command_forms(cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    for seg in cmd.split(['\n', ';', '|']).flat_map(|s| s.split("&&")) {
        let mut t: Vec<&str> = seg.split_whitespace().collect();
        if let Some(f) = t.first()
            && (f.starts_with('$') || f.contains('='))
        {
            t = if t.get(1) == Some(&"=") { t[2..].to_vec() } else { t[1..].to_vec() };
        }
        let Some(first) = t.first() else { continue };
        let prog = first.trim_matches(|c| matches!(c, '&' | '\'' | '"' | '(' | ')'));
        let prog = prog.rsplit(['/', '\\']).next().unwrap_or(prog).to_ascii_lowercase();
        let prog = ["exe", "cmd", "bat", "ps1"]
            .iter()
            .find_map(|e| prog.strip_suffix(&format!(".{e}")))
            .map(str::to_owned)
            .unwrap_or(prog);
        if prog.is_empty() || !prog.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            continue;
        }
        if PLAIN.contains(&prog.as_str()) {
            continue;
        }
        let mut words = vec![prog];
        for x in &t[1..] {
            if words.len() >= 6
                || x.len() > 60
                || x.contains(['"', '\'', '$', '(', ')', '{', '}', '<', '>', '`', '*'])
                || x.starts_with('@')
            {
                break;
            }
            words.push((*x).to_owned());
        }
        let last = words.last().map(|w| w.to_ascii_lowercase()).unwrap_or_default();
        if words.len() < 2 || matches!(last.as_str(), "-c" | "-e" | "-command" | "-m") {
            continue;
        }
        out.push(words.join(" "));
    }
    out
}

/// A file's folder relative to the session's folder, `/`-separated; None for a file at the root or outside it.
fn place_of(file: &str, folder: Option<&str>) -> Option<String> {
    let f = file.trim().replace('\\', "/");
    let rel = match folder.map(folder_key) {
        Some(root) if f.to_ascii_lowercase().starts_with(&format!("{root}/")) => f[root.len() + 1..].to_owned(),
        _ if f.starts_with('/') || f.get(1..2) == Some(":") => return None,
        _ => f.trim_start_matches("./").to_owned(),
    };
    rel.rsplit_once('/').map(|(d, _)| d.to_owned()).filter(|d| !d.is_empty())
}

/// What a session ran, failed and edited: command forms (each once), the forms of commands that failed, folders of
/// edited files. The step letters say which command was a check and how it ended (`rung::step`).
struct Ran {
    commands: BTreeSet<String>,
    failed: BTreeSet<String>,
    places: BTreeSet<String>,
    kept_commands: bool,
    kept_files: bool,
}

fn ran(s: &Session) -> Ran {
    use crate::rung::step as l;
    let mut r = Ran {
        commands: BTreeSet::new(),
        failed: BTreeSet::new(),
        places: BTreeSet::new(),
        kept_commands: false,
        kept_files: false,
    };
    for t in &s.turns {
        r.kept_commands |= !t.commands.is_empty();
        r.kept_files |= !t.files.is_empty();
        for c in &t.commands {
            r.commands.extend(command_forms(c));
        }
        let mut cmds = t.commands.iter();
        for &ch in &t.steps {
            if matches!(ch, l::CHECK | l::PASSED | l::FAILED | l::COMMAND) {
                let c = cmds.next();
                if ch == l::FAILED
                    && let Some(c) = c
                {
                    r.failed.extend(command_forms(c));
                }
            }
        }
        // The reader keeps every file a tool named (read or edited): both say where the work is.
        for f in &t.files {
            if let Some(p) = place_of(f, s.folder.as_deref()) {
                r.places.insert(p);
            }
        }
    }
    r
}

/// Short texts grouped by their words (`overlap` share the same), each group's sessions and its most common form.
fn said_again<'a>(
    items: impl Iterator<Item = (usize, &'a str)>,
    p: &RepromptParams,
    overlap: f64,
) -> Vec<(BTreeSet<usize>, String, BTreeSet<String>)> {
    struct G {
        core: BTreeSet<String>,
        sessions: BTreeSet<usize>,
        said: Vec<(i64, String)>,
    }
    let mut groups: Vec<G> = Vec::new();
    for (i, t) in items {
        let w = crate::text::features(t, p).words;
        if w.is_empty() {
            continue;
        }
        let best = groups
            .iter_mut()
            .map(|g| (jaccard(&w, &g.core), g))
            .filter(|(j, _)| *j >= overlap)
            .max_by(|a, b| a.0.total_cmp(&b.0));
        match best {
            Some((_, g)) => {
                g.sessions.insert(i);
                g.said.push((0, t.to_owned()));
            }
            None => groups.push(G { core: w, sessions: BTreeSet::from([i]), said: vec![(0, t.to_owned())] }),
        }
    }
    groups
        .into_iter()
        .map(|g| {
            let form = common_forms(&g.said).into_iter().next().unwrap_or_default();
            (g.sessions, form, g.core)
        })
        .collect()
}

fn top(mut v: Vec<Seen>) -> Vec<Seen> {
    v.sort_by(|a, b| b.sessions.cmp(&a.sessions).then(a.text.cmp(&b.text)));
    v.truncate(MAX_ITEMS);
    v
}

/// The specific material of the sessions `members` (indexes into `sessions`).
fn specifics(sessions: &[Session], marks: &[Vec<Step>], members: &[usize], p: &RepromptParams) -> Specifics {
    let n = members.len();
    let runs: Vec<Ran> = members.iter().map(|&i| ran(&sessions[i])).collect();
    let with_commands = runs.iter().filter(|r| r.kept_commands).count();
    let with_files = runs.iter().filter(|r| r.kept_files).count();
    let count = |pick: &dyn Fn(&Ran) -> &BTreeSet<String>| {
        let mut c: BTreeMap<&str, usize> = BTreeMap::new();
        for r in &runs {
            for x in pick(r) {
                *c.entry(x.as_str()).or_default() += 1;
            }
        }
        c
    };
    let seen = |c: BTreeMap<&str, usize>, of: usize, min: usize| {
        top(c
            .into_iter()
            .filter(|(_, k)| *k >= min && *k * 3 >= of)
            .map(|(t, k)| Seen { text: t.to_owned(), sessions: k as u32 })
            .collect())
    };
    let commands = seen(count(&|r| &r.commands), with_commands, 2);
    let failing = seen(count(&|r| &r.failed), 0, 2);
    let places = seen(count(&|r| &r.places), with_files, 2);
    // Follow-ups typed again in this way of working: not a next step ("commit"), which `then` carries.
    let follow = members.iter().enumerate().flat_map(|(k, &i)| {
        sessions[i].prompts.iter().skip(1).map(move |(_, t)| (k, t.trim())).filter(|(_, t)| {
            !t.is_empty() && t.chars().count() <= LINE_MAX_CHARS && !t.contains('\n') && you_step(t).is_none()
        })
    });
    let reminders = top(said_again(follow, p, 0.5)
        .into_iter()
        // Three words or more: "looks good" and "try again" steer nothing an agent could do unasked.
        .filter(|(s, _, w)| s.len() >= REMINDER_MIN && (3..=12).contains(&w.len()))
        .map(|(s, t, _)| Seen { text: t, sessions: s.len() as u32 })
        .collect());
    // A sentence of the request written again: what the person asks for every time.
    let sentences = members.iter().enumerate().flat_map(|(k, &i)| {
        sessions[i]
            .prompts
            .first()
            .into_iter()
            .flat_map(|(_, t)| t.split(['.', '!', '?', '\n']))
            .map(str::trim)
            .filter(|x| (3..=25).contains(&x.split_whitespace().count()))
            .map(move |x| (k, x))
    });
    let need = ASK_MIN.max(n.div_ceil(4));
    let asks = top(said_again(sentences, p, 0.6)
        .into_iter()
        .filter(|(s, _, w)| s.len() >= need && w.len() >= 2)
        .map(|(s, t, _)| Seen { text: t, sessions: s.len() as u32 })
        .collect());
    let has = |i: usize, st: Step| marks[i].contains(&st);
    let mut then = Vec::new();
    for (st, w) in [(Step::YouCommit, "commit"), (Step::YouPush, "push")] {
        if members.iter().filter(|&&i| has(i, st)).count() * 3 >= n {
            then.push(w);
        }
    }
    let then_sessions = members.iter().filter(|&&i| has(i, Step::YouCommit) || has(i, Step::YouPush)).count() as u32;
    Specifics {
        places,
        commands,
        failing,
        reminders,
        asks,
        then_sessions: if then.is_empty() { 0 } else { then_sessions },
        then,
        with_commands: with_commands as u32,
        with_files: with_files as u32,
    }
}

fn skills(
    sessions: &[Session],
    marks: &[Vec<Step>],
    kind_label: &dyn Fn(&str, &str) -> Option<String>,
    p: &RepromptParams,
) -> Vec<SkillFind> {
    struct Group {
        core: BTreeSet<Step>,
        count: BTreeMap<Step, usize>,
        members: Vec<usize>,
    }
    let sets: Vec<BTreeSet<Step>> = marks.iter().map(|m| m.iter().copied().collect()).collect();
    // One repo at a time: a skill is saved in a repo, and what makes it worth saving (its commands, folders,
    // checks) belongs to that repo. Mixed, 72 sessions from several repos shared only generic steps (Imran 2026-12-15).
    let mut by_folder: BTreeMap<Option<String>, Vec<usize>> = BTreeMap::new();
    for i in (0..sessions.len()).filter(|&i| sets[i].len() >= 3) {
        by_folder.entry(sessions[i].folder.as_deref().map(folder_key)).or_default().push(i);
    }
    let mut groups: Vec<Group> = Vec::new();
    for (_, mut order) in by_folder {
        order.sort_by(|&a, &b| sets[b].len().cmp(&sets[a].len()).then(sessions[a].first_ms.cmp(&sessions[b].first_ms)));
        let from = groups.len();
        for i in order {
            let best = groups[from..]
                .iter_mut()
                .map(|g| (jaccard(&sets[i], &g.core), g))
                .filter(|(j, _)| *j >= SKILL_OVERLAP)
                .max_by(|a, b| a.0.total_cmp(&b.0));
            match best {
                Some((_, g)) => {
                    g.members.push(i);
                    for s in &sets[i] {
                        *g.count.entry(*s).or_default() += 1;
                    }
                    let n = g.members.len() as f64;
                    let core: BTreeSet<Step> =
                        g.count.iter().filter(|(_, c)| **c as f64 >= 0.5 * n).map(|(s, _)| *s).collect();
                    if !core.is_empty() {
                        g.core = core;
                    }
                }
                None => groups.push(Group {
                    core: sets[i].clone(),
                    count: sets[i].iter().map(|s| (*s, 1)).collect(),
                    members: vec![i],
                }),
            }
        }
    }
    let mut out: Vec<SkillFind> = groups
        .into_iter()
        .filter_map(|g| {
            let n = g.members.len();
            let days: BTreeSet<i64> = g.members.iter().map(|&i| day(sessions[i].first_ms)).collect();
            let shared: Vec<Step> =
                g.count.iter().filter(|(_, c)| **c as f64 >= SKILL_COMMON * n as f64).map(|(s, _)| *s).collect();
            if n < SKILL_MIN || days.len() < SKILL_DAYS || shared.len() < SKILL_STEPS {
                return None;
            }
            let specifics = specifics(sessions, marks, &g.members, p);
            if specifics.kinds() < SKILL_SPECIFIC {
                return None;
            }
            // Usual order: the median of each step's first place in its sessions (0 = first, 1 = last).
            let mut place: HashMap<Step, Vec<f64>> = HashMap::new();
            for &i in &g.members {
                let m = &marks[i];
                let last = m.len().saturating_sub(1).max(1) as f64;
                let mut seen = BTreeSet::new();
                for (k, s) in m.iter().enumerate() {
                    if seen.insert(*s) {
                        place.entry(*s).or_default().push(k as f64 / last);
                    }
                }
            }
            let median = |v: &Vec<f64>| {
                let mut v = v.clone();
                v.sort_by(f64::total_cmp);
                v[v.len() / 2]
            };
            let mut steps = shared;
            steps.sort_by(|a, b| median(&place[a]).total_cmp(&median(&place[b])).then(a.cmp(b)));
            let mut kinds: BTreeMap<&(String, String), usize> = BTreeMap::new();
            for &i in &g.members {
                if let Some(k) = &sessions[i].kind {
                    *kinds.entry(k).or_default() += 1;
                }
            }
            let kind = kinds.iter().max_by_key(|(_, c)| **c).filter(|(_, c)| **c * 2 > n).map(|(k, _)| (*k).clone());
            let mut rungs: BTreeMap<u8, usize> = BTreeMap::new();
            for &i in &g.members {
                if let Some(r) = sessions[i].rung {
                    *rungs.entry(r).or_default() += 1;
                }
            }
            let usual_rung = rungs.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|(r, _)| *r);
            let mut members = g.members.clone();
            members.sort_by(|&a, &b| sessions[b].first_ms.cmp(&sessions[a].first_ms));
            let folder = sessions[members[0]].folder.clone();
            let repo = folder.as_deref().and_then(repo_name);
            let label = kind.as_ref().and_then(|(j, t)| kind_label(j, t));
            let name = skill_name(label.as_deref(), &steps, repo.as_deref());
            let slug = slug(&name);
            let draft = draft(&name, &slug, repo.as_deref(), n, &specifics);
            Some(SkillFind {
                name,
                slug,
                sessions: n as u32,
                days: days.len() as u32,
                steps,
                kind,
                folder,
                repo,
                usual_rung,
                commands: specifics.commands.iter().map(|c| c.text.clone()).collect(),
                specifics,
                task_ids: members.iter().map(|&i| sessions[i].task_id.clone()).collect(),
                draft,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.sessions.cmp(&a.sessions).then(b.specifics.kinds().cmp(&a.specifics.kinds())).then(a.name.cmp(&b.name))
    });
    out.truncate(MAX_EACH);
    out
}

/// The skill in words: its kind when one holds most sessions (else what its steps do), and its repo.
pub fn skill_name(kind_label: Option<&str>, steps: &[Step], repo: Option<&str>) -> String {
    let has = |s: Step| steps.contains(&s);
    let start = match kind_label {
        Some(k) => k.to_owned(),
        None if has(Step::Script) => "Analyzing with a script".to_owned(),
        None if has(Step::LookUp) && has(Step::Edit) => "Researching and writing it up".to_owned(),
        None if has(Step::Edit) => "Making a change".to_owned(),
        None => "Looking into something".to_owned(),
    };
    match repo {
        Some(r) => format!("{start} in {r}"),
        None => start,
    }
}

fn slug(name: &str) -> String {
    let s: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let mut out = String::new();
    for p in s.split('-').filter(|p| !p.is_empty() && *p != "or") {
        if out.len() + p.len() + 1 > 64 {
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out.push_str(p);
    }
    out
}

fn of(k: u32, n: u32) -> String {
    format!("{k} of {n}")
}

/// A SKILL.md written only from what these sessions have in particular: where the work is, the commands they ran,
/// the checks that failed, what the person asked for each time or had to say again, and how they end. Each line says
/// how many sessions it comes from. No generic step: an agent already looks around and makes the change.
pub fn draft(name: &str, slug: &str, repo: Option<&str>, sessions: usize, sp: &Specifics) -> String {
    let n = sessions as u32;
    let mut from = Vec::new();
    if !sp.commands.is_empty() {
        from.push("the commands they ran");
    }
    if !sp.failing.is_empty() {
        from.push("the checks that failed");
    }
    if !sp.places.is_empty() {
        from.push("where the changes went");
    }
    if !sp.asks.is_empty() {
        from.push("what you asked for each time");
    }
    if !sp.reminders.is_empty() {
        from.push("what you had to say again");
    }
    let what = lower_first(name.strip_suffix(&format!(" in {}", repo.unwrap_or("\u{0}"))).unwrap_or(name));
    let where_ = repo.map(|r| format!(" in the {r} repo")).unwrap_or_default();
    let there = if repo.is_some() { " there" } else { "" };
    let mut out = format!(
        "---\nname: {slug}\ndescription: Use when {what}{where_}. Drawn from {n} of your sessions{there}: {}.\n---\n\n# {name}\n",
        join_and(&from)
    );
    let section = |out: &mut String, title: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            out.push_str(&format!("\n## {title}\n"));
            for l in lines {
                out.push_str(&format!("- {l}\n"));
            }
        }
    };
    section(
        &mut out,
        "What I ask for every time",
        sp.asks.iter().map(|a| format!("{} ({} sessions)", end_stop(&a.text), of(a.sessions, n))).collect(),
    );
    section(
        &mut out,
        "Where the work usually is",
        sp.places.iter().map(|p| format!("{} ({} sessions)", p.text, of(p.sessions, sp.with_files))).collect(),
    );
    section(
        &mut out,
        "Commands these sessions ran",
        sp.commands.iter().map(|c| format!("`{}` ({} sessions)", c.text, of(c.sessions, sp.with_commands))).collect(),
    );
    let mut watch: Vec<String> = sp
        .failing
        .iter()
        .map(|f| {
            format!(
                "`{}` failed in {} sessions. Run it after each change, not only at the end.",
                f.text,
                of(f.sessions, sp.with_commands.max(f.sessions))
            )
        })
        .collect();
    watch.extend(
        sp.reminders.iter().map(|r| {
            format!("I had to say \"{}\" in {} sessions. Do it without being told.", r.text, of(r.sessions, n))
        }),
    );
    section(&mut out, "Watch out for", watch);
    let checks: Vec<String> = sp
        .commands
        .iter()
        .filter(|c| crate::rung::check_rule(&c.text).is_some())
        .map(|c| format!("`{}`", c.text))
        .collect();
    let mut done = Vec::new();
    if !checks.is_empty() {
        done.push(format!(
            "{} {}.",
            join_and(&checks.iter().map(String::as_str).collect::<Vec<_>>()),
            if checks.len() == 1 { "passes" } else { "pass" }
        ));
    }
    if !sp.then.is_empty() {
        done.push(format!("Then {} (I asked for that in {} sessions).", join_and(&sp.then), of(sp.then_sessions, n)));
    }
    if !done.is_empty() {
        out.push_str(&format!("\n## Done when\n{}\n", done.join(" ")));
    }
    out
}

fn end_stop(s: &str) -> String {
    let t = s.trim().trim_end_matches(['.', '!', '?', ',', ';', ':']);
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect::<String>() + ".",
        None => String::new(),
    }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

// ------------------------------------------------------------------ lines for the instructions file

/// Next steps the person types after a plan. They belong to a skill's "Done when", not to a line of their own.
fn next_step_words(words: &BTreeSet<String>) -> bool {
    // Words are stemmed (`text::features`), so match by their start.
    const FILLER: [&str; 9] = ["ahead", "go", "proceed", "chang", "your", "all", "it", "now", "the"];
    const NEXT: [&str; 5] = ["implement", "test", "commit", "push", "pull"];
    let mut found = false;
    for w in words {
        if NEXT.iter().any(|n| w.starts_with(n)) || w == "pr" {
            found = true;
        } else if !FILLER.iter().any(|f| w.starts_with(f)) {
            return false;
        }
    }
    found
}

/// An instructions file already says it: one of its lines holds all the words, or most of them.
fn already_said(words: &BTreeSet<String>, files: &[&Instructions], p: &RepromptParams) -> bool {
    files.iter().flat_map(|f| &f.lines).any(|l| {
        let w = crate::text::features(l, p).words;
        words.is_subset(&w) || jaccard(words, &w) >= 0.5
    })
}

/// The files that apply in a folder: the repo's own, then the person's user-level ones ("").
fn files_for<'a>(known: &'a BTreeMap<String, Vec<Instructions>>, folder: Option<&str>) -> Vec<&'a Instructions> {
    let mut v: Vec<&Instructions> = folder.map(folder_key).and_then(|k| known.get(&k)).into_iter().flatten().collect();
    v.extend(known.get("").into_iter().flatten());
    v
}

/// The first instructions file the repo itself keeps (not a user-level one).
fn repo_file(known: &BTreeMap<String, Vec<Instructions>>, folder: Option<&str>) -> Option<String> {
    known.get(&folder_key(folder?))?.first().map(|f| f.file.clone())
}

/// The repo most of these happened in, when two thirds or more did: (folder, its name).
fn main_repo<'a>(folders: impl Iterator<Item = Option<&'a str>>) -> Option<String> {
    let mut c: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut n = 0;
    for f in folders {
        n += 1;
        if let Some(f) = f {
            c.entry(folder_key(f)).or_insert((0, f.to_owned())).0 += 1;
        }
    }
    c.into_values().max_by_key(|(k, _)| *k).filter(|(k, _)| *k * 3 >= n * 2).map(|(_, f)| f)
}

fn lines(sessions: &[Session], p: &RepromptParams, known: &BTreeMap<String, Vec<Instructions>>) -> Vec<LineFind> {
    struct Group<'a> {
        core: BTreeSet<String>,
        said: Vec<(i64, String)>,
        folders: Vec<Option<&'a str>>,
    }
    let mut groups: Vec<Group> = Vec::new();
    for s in sessions {
        for (at, text) in s.prompts.iter().skip(1) {
            let t = text.trim();
            if t.is_empty() || t.chars().count() > LINE_MAX_CHARS || t.contains('\n') {
                continue;
            }
            let w = crate::text::features(t, p).words;
            if w.is_empty() || w.len() > 8 {
                continue;
            }
            let best = groups
                .iter_mut()
                .map(|g| (jaccard(&w, &g.core), g))
                .filter(|(j, _)| *j >= LINE_OVERLAP)
                .max_by(|a, b| a.0.total_cmp(&b.0));
            match best {
                Some((_, g)) => {
                    g.said.push((*at, t.to_owned()));
                    g.folders.push(s.folder.as_deref());
                }
                None => {
                    groups.push(Group { core: w, said: vec![(*at, t.to_owned())], folders: vec![s.folder.as_deref()] })
                }
            }
        }
    }
    let mut out = Vec::new();
    for g in groups {
        let days: BTreeSet<i64> = g.said.iter().map(|(at, _)| day(*at)).collect();
        // "commit", "push", "implement it": a skill's last step (`Specifics::then`), not a standing rule.
        if g.said.len() < LINE_MIN || days.len() < LINE_DAYS || next_step_words(&g.core) {
            continue;
        }
        let folder = main_repo(g.folders.iter().copied());
        let files = files_for(known, folder.as_deref());
        if already_said(&g.core, &files, p) {
            continue;
        }
        let said = common_forms(&g.said);
        let line = standing_rule(&said[0]);
        out.push(LineFind {
            said,
            times: g.said.len() as u32,
            days: days.len() as u32,
            line,
            source: LineSource::Reminder,
            repo: folder.as_deref().and_then(repo_name),
            file: repo_file(known, folder.as_deref()),
            folder,
            command: None,
        });
    }
    // A check that keeps failing in one repo: run it sooner. Read per repo, over every session there.
    type Runs<'a> = (String, Vec<(&'a Session, Ran)>);
    let mut by_folder: BTreeMap<String, Runs> = BTreeMap::new();
    for s in sessions {
        if let Some(f) = s.folder.as_deref() {
            by_folder.entry(folder_key(f)).or_insert_with(|| (f.to_owned(), vec![])).1.push((s, ran(s)));
        }
    }
    for (_, (folder, runs)) in by_folder {
        let mut c: BTreeMap<&str, (usize, usize, BTreeSet<i64>)> = BTreeMap::new();
        for (s, r) in &runs {
            for x in &r.commands {
                let e = c.entry(x.as_str()).or_default();
                e.0 += 1;
                if r.failed.contains(x) {
                    e.1 += 1;
                    e.2.insert(day(s.first_ms));
                }
            }
        }
        let files = files_for(known, Some(&folder));
        for (cmd, (ran_in, failed, days)) in c {
            if failed < FAIL_LINE_MIN || (failed as f64) < FAIL_LINE_SHARE * ran_in as f64 {
                continue;
            }
            if crate::rung::check_rule(cmd).is_none() {
                continue;
            }
            let lc = cmd.to_ascii_lowercase();
            if files.iter().flat_map(|f| &f.lines).any(|l| l.to_ascii_lowercase().contains(&lc)) {
                continue;
            }
            out.push(LineFind {
                said: vec![],
                times: failed as u32,
                days: days.len() as u32,
                line: format!(
                    "Run `{cmd}` after each change, not only at the end. It failed in {} sessions here that ran it.",
                    of(failed as u32, ran_in as u32)
                ),
                source: LineSource::Check,
                repo: repo_name(&folder),
                file: repo_file(known, Some(&folder)),
                command: Some(cmd.to_owned()),
                folder: Some(folder.clone()),
            });
        }
    }
    out.sort_by(|a, b| b.times.cmp(&a.times).then(a.line.cmp(&b.line)));
    out.truncate(MAX_EACH);
    out
}

/// The forms the person used, most common first (case and end punctuation ignored), at most three.
fn common_forms(said: &[(i64, String)]) -> Vec<String> {
    let mut c: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for (_, s) in said {
        let k = s.to_lowercase().trim_end_matches(['.', '!', '?']).split_whitespace().collect::<Vec<_>>().join(" ");
        let e = c.entry(k).or_insert((0, s.clone()));
        e.0 += 1;
    }
    let mut v: Vec<(usize, String)> = c.into_values().collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    v.into_iter().take(3).map(|(_, s)| s).collect()
}

/// A standing rule from a reminder: the person's own words, as a sentence (the file is read every time already).
pub fn standing_rule(said: &str) -> String {
    let s = said.trim().trim_end_matches(['.', '!', '?']);
    let mut c = s.chars();
    let s = match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect::<String>(),
        None => return String::new(),
    };
    format!("{s}.")
}

fn join_and(v: &[&str]) -> String {
    match v.len() {
        0 => String::new(),
        1 => v[0].to_owned(),
        _ => format!("{} and {}", v[..v.len() - 1].join(", "), v[v.len() - 1]),
    }
}

// ------------------------------------------------------------------ own best example

fn best(sessions: &[Session]) -> Vec<BestFind> {
    let mut by: BTreeMap<&(String, String), (Vec<&Session>, usize)> = BTreeMap::new();
    for s in sessions {
        let (Some(k), Some(r)) = (&s.kind, s.rung) else { continue };
        if k.1 == "other" {
            continue;
        }
        let e = by.entry(k).or_default();
        if r >= 3 && s.prompts.len() <= 2 && s.corrections == Some(0) {
            e.0.push(s);
        } else if r <= 2 {
            e.1 += 1;
        }
    }
    let mut out: Vec<BestFind> = by
        .into_iter()
        .filter(|(_, (clean, lower))| !clean.is_empty() && *lower >= BEST_LOWER_MIN)
        .filter_map(|(k, (clean, lower))| {
            let ex = clean.iter().max_by_key(|s| s.first_ms)?;
            Some(BestFind {
                job: k.0.clone(),
                task_type: k.1.clone(),
                clean: clean.len() as u32,
                lower: lower as u32,
                task_id: ex.task_id.clone(),
                prompt: ex.prompts.first().map(|(_, p)| p.clone()).unwrap_or_default(),
                had: ex.had.clone(),
            })
        })
        .collect();
    out.sort_by(|a, b| b.lower.cmp(&a.lower).then(b.clean.cmp(&a.clean)).then(a.task_type.cmp(&b.task_type)));
    out.truncate(MAX_EACH);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> RepromptParams {
        crate::reprompt::tests::params()
    }

    fn turn(steps: &str, commands: &[&str], tools: &[&str]) -> TurnSteps {
        TurnSteps {
            steps: steps.bytes().collect(),
            commands: commands.iter().map(|s| s.to_string()).collect(),
            tools: tools.iter().map(|s| s.to_string()).collect(),
            files: vec![],
        }
    }

    fn session(id: &str, day_n: i64, prompts: &[&str], turns: Vec<TurnSteps>) -> Session {
        Session {
            task_id: id.into(),
            first_ms: day_n * DAY_MS + 3_600_000,
            folder: Some("C:\\repos\\shop-api".into()),
            kind: Some(("code_change".into(), "fix_bug".into())),
            rung: Some(1),
            prompts: prompts
                .iter()
                .enumerate()
                .map(|(i, p)| (day_n * DAY_MS + 3_600_000 + i as i64 * 60_000, p.to_string()))
                .collect(),
            turns,
            corrections: Some(0),
            had: vec![],
        }
    }

    fn dotnet_session(id: &str, d: i64) -> Session {
        session(
            id,
            d,
            &["fix the failing login", "commit your changes"],
            vec![
                turn("rrxefep", &["git status", "dotnet test", "dotnet test"], &["Read", "Edit", "Bash"]),
                turn("x", &["git commit -m fix"], &["Bash"]),
            ],
        )
    }

    fn none() -> BTreeMap<String, Vec<Instructions>> {
        BTreeMap::new()
    }

    fn label(j: &str, t: &str) -> Option<String> {
        aiq_contracts::judge::task_type_label(j, t).map(str::to_owned)
    }

    #[test]
    fn command_words_keep_program_and_plain_subcommand() {
        assert_eq!(command_words("git commit -m \"x\" && git push"), ["git commit", "git push"]);
        assert_eq!(command_words("C:\\tools\\dotnet.exe test --no-build"), ["dotnet test"]);
        assert_eq!(command_words("$r = Get-Content a.txt | Select-Object -First 3"), ["get-content", "select-object"]);
        assert_eq!(command_words("python -I x.py"), ["python"], "a file name is not a plain subcommand");
    }

    #[test]
    fn steps_keep_the_turn_order_and_the_persons_asks() {
        let s = dotnet_session("a", 1);
        assert_eq!(
            steps_of(&s),
            [
                Step::Look,
                Step::Look,
                Step::Look,
                Step::Edit,
                Step::Check,
                Step::CheckFailed,
                Step::Edit,
                Step::Check,
                Step::CheckPassed,
                Step::YouCommit,
                Step::Commit
            ]
        );
    }

    #[test]
    fn a_way_of_working_repeated_on_enough_days_is_a_skill_with_a_draft() {
        let sessions: Vec<Session> = (0..5).map(|d| dotnet_session(&format!("t{d}"), d)).collect();
        let f = finds(&sessions, &params(), label, &none());
        assert_eq!(f.skills.len(), 1);
        let s = &f.skills[0];
        assert_eq!((s.sessions, s.days), (5, 5));
        assert_eq!(s.steps.first(), Some(&Step::Look), "looking around comes first");
        assert!(s.steps.contains(&Step::CheckPassed) && s.steps.contains(&Step::Commit));
        assert_eq!(s.task_ids[0], "t4", "newest first");
        assert_eq!(s.usual_rung, Some(1));
        assert_eq!(s.name, "Fixing a bug, test or build error in shop-api");
        assert_eq!(s.repo.as_deref(), Some("shop-api"));
        assert!(s.draft.contains("`dotnet test` (5 of 5 sessions)"), "the person's own check command: {}", s.draft);
        assert!(s.draft.contains("`dotnet test` failed in 5 of 5 sessions"), "{}", s.draft);
        assert!(s.draft.contains("Then commit (I asked for that in 5 of 5 sessions)."), "{}", s.draft);
        assert!(
            s.draft.starts_with("---\nname: fixing-a-bug-test-build-error-in-shop-api\n"),
            "a skill file's front matter: {}",
            s.draft
        );
    }

    // Imran 2026-12-15: the draft "Building or adding a feature, through to passing checks" (72 sessions) was four
    // generic steps any agent already takes. Steps alone are no skill: these sessions share five steps and nothing
    // else (no command, check, folder, ask or reminder), which the old code offered as a skill.
    #[test]
    fn steps_alone_are_no_skill() {
        let v: Vec<Session> = (0..6)
            .map(|d| {
                session(
                    &format!("t{d}"),
                    d,
                    &["add the export button"],
                    vec![turn("", &[], &["Read", "Edit", "Task", "TodoWrite", "WebFetch"])],
                )
            })
            .collect();
        assert_eq!(steps_of(&v[0]).len(), 4, "edit, sub-agent, plan, look up: {:?}", steps_of(&v[0]));
        let f = finds(&v, &params(), label, &none());
        assert!(f.skills.is_empty(), "{:?}", f.skills);
    }

    #[test]
    fn a_skill_never_mixes_repos() {
        let v: Vec<Session> = (0..6)
            .map(|d| {
                let mut s = dotnet_session(&format!("t{d}"), d);
                s.folder = Some(if d % 2 == 0 { "C:\\repos\\a" } else { "C:\\repos\\b" }.into());
                s
            })
            .collect();
        assert!(finds(&v, &params(), label, &none()).skills.is_empty(), "three sessions in each repo is too few");
    }

    #[test]
    fn the_draft_says_only_what_these_sessions_have() {
        let v: Vec<Session> = (0..6)
            .map(|d| {
                let mut t = turn(
                    "rrxepxe",
                    &["git status", "npm run lint", "python scripts/seed.py --small", "npx vitest run"],
                    &["Read", "Edit", "Bash"],
                );
                t.files = vec![
                    "C:\\repos\\shop-api\\src\\pages\\Cart.tsx".into(),
                    "src/pages/Cart.test.tsx".into(),
                    "C:\\Users\\me\\AppData\\Local\\Temp\\x.txt".into(),
                ];
                let first = format!(
                    "{}. Keep the old prices working.",
                    [
                        "Add a discount field",
                        "Show tax per line",
                        "Sort by price",
                        "Fix the coupon box",
                        "Rename the cart title",
                        "Split the summary card"
                    ][d as usize]
                );
                let follow = if d < 3 { "use the design tokens, not raw colours" } else { "looks good" };
                session(
                    &format!("t{d}"),
                    d,
                    &[&first, follow, "push"],
                    vec![t, turn("x", &["git push"], &["Bash"]), turn("", &[], &[])],
                )
            })
            .collect();
        let f = finds(&v, &params(), label, &none());
        assert_eq!(f.skills.len(), 1, "{:?}", f.skills);
        let d = &f.skills[0].draft;
        for generic in ["Make the change", "Look around first", "Hand separate parts", "Run the checks"] {
            assert!(!d.contains(generic), "no generic step: {generic}\n{d}");
        }
        assert!(d.contains("## What I ask for every time\n- Keep the old prices working. (6 of 6 sessions)"), "{d}");
        assert!(
            d.contains("## Where the work usually is\n- src/pages (6 of 6 sessions)"),
            "relative, temp left out: {d}"
        );
        assert!(d.contains("`npm run lint` (6 of 6 sessions)"), "{d}");
        assert!(d.contains("`python scripts/seed.py --small` (6 of 6 sessions)"), "{d}");
        assert!(!d.contains("git status"), "looking around is no specific command: {d}");
        assert!(d.contains("I had to say \"use the design tokens, not raw colours\" in 3 of 6 sessions."), "{d}");
        assert!(!d.contains("looks good"), "said in 3 too, but an approval steers nothing: {d}");
        assert!(d.contains("## Done when\n`npm run lint` and `npx vitest run` pass. Then push (I asked for that in 6 of 6 sessions)."), "{d}");
    }

    #[test]
    fn command_forms_keep_the_specific_words_and_leave_out_looking_around() {
        assert_eq!(command_forms("cd app && npm run lint -- --fix"), ["npm run lint -- --fix"]);
        assert_eq!(command_forms("git status; cargo test -p aiq-domain"), ["cargo test -p aiq-domain"]);
        assert_eq!(command_forms("python -c \"print(1)\""), Vec::<String>::new(), "an inline script says nothing");
        assert_eq!(command_forms("dotnet"), Vec::<String>::new(), "a program alone says nothing");
        assert_eq!(command_forms("C:\\tools\\dotnet.exe test --no-build"), ["dotnet test --no-build"]);
        assert_eq!(command_forms("$r = pytest -q tests/unit"), ["pytest -q tests/unit"]);
    }

    #[test]
    fn too_few_days_or_sessions_is_no_skill() {
        let same_day: Vec<Session> = (0..6).map(|i| dotnet_session(&format!("t{i}"), 1)).collect();
        assert!(finds(&same_day, &params(), label, &none()).skills.is_empty(), "six sessions on one day");
        let three: Vec<Session> = (0..3).map(|d| dotnet_session(&format!("t{d}"), d)).collect();
        assert!(finds(&three, &params(), label, &none()).skills.is_empty(), "three sessions");
    }

    #[test]
    fn different_ways_of_working_do_not_merge() {
        let mut v: Vec<Session> = (0..4).map(|d| dotnet_session(&format!("a{d}"), d)).collect();
        v.extend((0..4).map(|d| {
            session(
                &format!("b{d}"),
                d,
                &["research the options"],
                vec![turn("", &[], &["WebFetch", "WebSearch", "Write", "TodoWrite"])],
            )
        }));
        let f = finds(&v, &params(), label, &none());
        assert_eq!(f.skills.len(), 1, "the research sessions share only 3 steps: too generic");
        assert!(f.skills[0].task_ids.iter().all(|t| t.starts_with('a')));
    }

    #[test]
    fn the_same_reminder_becomes_a_standing_rule() {
        let v: Vec<Session> = (0..5)
            .map(|d| session(&format!("t{d}"), d, &["do the thing", "Use Edge, not the browser in VS Code"], vec![]))
            .collect();
        let f = finds(&v, &params(), label, &none());
        assert_eq!(f.lines.len(), 1);
        let l = &f.lines[0];
        assert_eq!((l.times, l.days, l.source), (5, 5, LineSource::Reminder));
        assert_eq!(l.line, "Use Edge, not the browser in VS Code.");
        assert_eq!((l.repo.as_deref(), l.file.as_deref()), (Some("shop-api"), None), "no file there yet");
        let mut known = none();
        known.insert(
            folder_key("c:/repos/shop-api/"),
            vec![Instructions { file: "AGENTS.md".into(), lines: vec!["Run the tests first.".into()] }],
        );
        let f = finds(&v, &params(), label, &known);
        assert_eq!(f.lines[0].file.as_deref(), Some("AGENTS.md"), "the repo's own file");
        known.get_mut("c:/repos/shop-api").unwrap()[0].lines.push("- Use Edge, never the VS Code browser.".into());
        assert!(finds(&v, &params(), label, &known).lines.is_empty(), "the file already says it");
        let mut user = none();
        user.insert(
            String::new(),
            vec![Instructions { file: "CLAUDE.md".into(), lines: vec!["use edge not the vs code browser".into()] }],
        );
        assert!(finds(&v, &params(), label, &user).lines.is_empty(), "the user-level file already says it");
    }

    // Imran 2026-12-15: the lines were low value. "Implement it, commit and push" is how a skill ends, not a rule: the
    // old code offered it as a line of its own.
    #[test]
    fn next_steps_after_a_plan_are_no_line() {
        let asks = ["go ahead and implement it", "commit your changes", "go ahead and push all commits"];
        let v: Vec<Session> = (0..15)
            .map(|i| session(&format!("t{i}"), i % 5, &["plan the change", asks[(i % 3) as usize]], vec![]))
            .collect();
        let f = finds(&v, &params(), label, &none());
        assert!(f.lines.is_empty(), "{:?}", f.lines);
    }

    #[test]
    fn a_check_that_keeps_failing_in_a_repo_is_a_line() {
        let v: Vec<Session> = (0..6)
            .map(|d| {
                let steps = if d < 4 { "xfep" } else { "xp" };
                session(
                    &format!("t{d}"),
                    d,
                    &["fix it"],
                    vec![turn(
                        steps,
                        &["git status", "cargo clippy --workspace", "cargo clippy --workspace"],
                        &["Bash"],
                    )],
                )
            })
            .collect();
        let f = finds(&v, &params(), label, &none());
        let l = f.lines.iter().find(|l| l.source == LineSource::Check).expect("a check line");
        assert_eq!(l.command.as_deref(), Some("cargo clippy --workspace"));
        assert_eq!(
            l.line,
            "Run `cargo clippy --workspace` after each change, not only at the end. It failed in 4 of 6 sessions here that ran it."
        );
        assert_eq!((l.times, l.repo.as_deref()), (4, Some("shop-api")));
        let mut known = none();
        known.insert(
            folder_key("C:\\repos\\shop-api"),
            vec![Instructions {
                file: "CLAUDE.md".into(),
                lines: vec!["Always run `cargo clippy --workspace`.".into()],
            }],
        );
        assert!(finds(&v, &params(), label, &known).lines.is_empty(), "the file already names the check");
        let fewer: Vec<Session> = v[2..].to_vec();
        assert!(finds(&fewer, &params(), label, &none()).lines.is_empty(), "failed in 2: too few");
    }

    #[test]
    fn a_first_prompt_or_a_long_follow_up_is_never_a_reminder() {
        let long = "x ".repeat(120);
        let v: Vec<Session> =
            (0..6).map(|d| session(&format!("t{d}"), d, &["commit your changes", &long], vec![])).collect();
        assert!(finds(&v, &params(), label, &none()).lines.is_empty());
    }

    #[test]
    fn best_example_needs_a_clean_task_and_enough_lower_ones() {
        let mut v: Vec<Session> = (0..3).map(|d| session(&format!("low{d}"), d, &["fix it"], vec![])).collect();
        let mut good = session("good", 9, &["Fix the login bug. Done when the tests pass."], vec![]);
        good.rung = Some(3);
        good.had = vec![BriefPart::Goal, BriefPart::DoneWhen];
        v.push(good.clone());
        let f = finds(&v, &params(), label, &none());
        assert_eq!(f.best.len(), 1);
        let b = &f.best[0];
        assert_eq!((b.clean, b.lower, b.task_id.as_str()), (1, 3, "good"));
        assert_eq!(b.had, [BriefPart::Goal, BriefPart::DoneWhen]);
        let mut corrected = good;
        corrected.corrections = Some(1);
        let v2: Vec<Session> = v[..3].iter().cloned().chain([corrected]).collect();
        assert!(finds(&v2, &params(), label, &none()).best.is_empty(), "a corrected task is not handed over whole");
        assert!(finds(&v[1..], &params(), label, &none()).best.is_empty(), "two lower tasks are too few");
    }
}
