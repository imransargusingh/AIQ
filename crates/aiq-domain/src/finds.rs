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
    /// The words the person typed most, not the line AIQ wrote (which grows as next steps join it).
    pub fn key(&self) -> String {
        key_of(self.said.first().map(String::as_str).unwrap_or(&self.line))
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
}

/// One task (a logical session) as the finds read it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Session {
    pub task_id: String,
    pub first_ms: i64,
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
    /// The skill in words, from the kind most of its sessions were and the steps they share.
    pub name: String,
    /// File-name form of the name, for the draft.
    pub slug: String,
    pub sessions: u32,
    pub days: u32,
    /// The shared steps in their usual order.
    pub steps: Vec<Step>,
    /// The kind most of its sessions were, as (job, kind), when one holds more than half.
    pub kind: Option<(String, String)>,
    /// The rung most of its analyzed sessions sit at; None when none is analyzed.
    pub usual_rung: Option<u8>,
    /// The checks and other commands its sessions ran most, for the draft (the person's own, on this computer).
    pub commands: Vec<String>,
    /// The tasks it was found in, newest first (the page links to them).
    pub task_ids: Vec<String>,
    /// A SKILL.md the person can copy. AIQ never writes it.
    pub draft: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineFind {
    /// What the person typed, their own words, most common form first.
    pub said: Vec<String>,
    pub times: u32,
    pub days: u32,
    /// The line to copy into the instructions file.
    pub line: String,
    /// Next steps after a plan ("implement it", "commit", "push"): toward Delegated. Otherwise a standing rule:
    /// toward Orchestrated (the habit "Keep an instructions file in the repo").
    pub next_steps: bool,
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

/// All three finds over the sessions given (the caller passes the window's tasks, typed turns only).
pub fn finds(sessions: &[Session], p: &RepromptParams, kind_label: impl Fn(&str, &str) -> Option<String>) -> Finds {
    let marks: Vec<Vec<Step>> = sessions.iter().map(steps_of).collect();
    Finds {
        skills: skills(sessions, &marks, &kind_label),
        lines: lines(sessions, p),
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

fn skills(
    sessions: &[Session],
    marks: &[Vec<Step>],
    kind_label: &dyn Fn(&str, &str) -> Option<String>,
) -> Vec<SkillFind> {
    struct Group {
        core: BTreeSet<Step>,
        count: BTreeMap<Step, usize>,
        members: Vec<usize>,
    }
    let sets: Vec<BTreeSet<Step>> = marks.iter().map(|m| m.iter().copied().collect()).collect();
    let mut order: Vec<usize> = (0..sessions.len()).filter(|&i| sets[i].len() >= 3).collect();
    order.sort_by(|&a, &b| sets[b].len().cmp(&sets[a].len()).then(sessions[a].first_ms.cmp(&sessions[b].first_ms)));
    let mut groups: Vec<Group> = Vec::new();
    for i in order {
        let best = groups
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
            let mut cmds: BTreeMap<String, usize> = BTreeMap::new();
            for &i in &g.members {
                let mut seen = BTreeSet::new();
                for t in &sessions[i].turns {
                    for c in &t.commands {
                        for w in command_words(c) {
                            if command_step(&w).is_some_and(|s| s != Step::Look) || crate::rung::check_rule(c).is_some()
                            {
                                seen.insert(w);
                            }
                        }
                    }
                }
                for w in seen {
                    *cmds.entry(w).or_default() += 1;
                }
            }
            let mut commands: Vec<(String, usize)> = cmds.into_iter().filter(|(_, c)| *c * 3 >= n).collect();
            commands.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let commands: Vec<String> = commands.into_iter().take(6).map(|(c, _)| c).collect();
            let mut members = g.members.clone();
            members.sort_by(|&a, &b| sessions[b].first_ms.cmp(&sessions[a].first_ms));
            let label = kind.as_ref().and_then(|(j, t)| kind_label(j, t));
            let name = skill_name(label.as_deref(), &steps);
            let slug = slug(&name);
            let draft = draft(&name, &slug, n, &steps, &commands);
            Some(SkillFind {
                name,
                slug,
                sessions: n as u32,
                days: days.len() as u32,
                steps,
                kind,
                usual_rung,
                commands,
                task_ids: members.iter().map(|&i| sessions[i].task_id.clone()).collect(),
                draft,
            })
        })
        .collect();
    out.sort_by(|a, b| b.sessions.cmp(&a.sessions).then(b.steps.len().cmp(&a.steps.len())).then(a.name.cmp(&b.name)));
    out.truncate(MAX_EACH);
    out
}

/// The skill in words: its kind when one holds most sessions, then what its steps end in.
pub fn skill_name(kind_label: Option<&str>, steps: &[Step]) -> String {
    let has = |s: Step| steps.contains(&s);
    let start = match kind_label {
        Some(k) => k.to_owned(),
        None if has(Step::Script) => "Analyzing with a script".to_owned(),
        None if has(Step::LookUp) && has(Step::Edit) => "Researching and writing it up".to_owned(),
        None if has(Step::Edit) => "Making a change".to_owned(),
        None => "Looking into something".to_owned(),
    };
    let end = if has(Step::Browser) {
        Some(", checked in the browser")
    } else if has(Step::CheckPassed) || has(Step::Check) {
        Some(", through to passing checks")
    } else if has(Step::PullRequest) {
        Some(", through to a pull request")
    } else if has(Step::Push) || has(Step::YouPush) {
        Some(", through to a push")
    } else {
        None
    };
    match end {
        Some(e) => format!("{start}{e}"),
        None => start,
    }
}

fn slug(name: &str) -> String {
    let name = name.split(',').next().unwrap_or(name);
    let s: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let parts: Vec<&str> = s.split('-').filter(|p| !p.is_empty()).take(6).collect();
    parts.join("-")
}

/// A SKILL.md from the shared steps and the commands the sessions ran. Plain, short, the person's own commands.
pub fn draft(name: &str, slug: &str, sessions: usize, steps: &[Step], commands: &[String]) -> String {
    let mut out = format!(
        "---\nname: {slug}\ndescription: Use for {}. Follows the steps used in {sessions} past sessions.\n---\n\n# {name}\n\n",
        lower_first(name)
    );
    let checks: Vec<&String> = commands.iter().filter(|c| crate::rung::check_rule(c).is_some()).collect();
    let mut lines: Vec<String> = Vec::new();
    for st in steps {
        let l = match st {
            Step::Look => "Look around first: read the relevant files and check the state of the repo.".to_owned(),
            Step::LookUp => "Look up what you need; say where each fact came from.".to_owned(),
            Step::Plan => "Write a short plan before changing anything.".to_owned(),
            Step::Edit => "Make the change.".to_owned(),
            Step::Script => "Use a script to read or count, not guesses.".to_owned(),
            Step::Build => "Build and run it.".to_owned(),
            Step::Check | Step::CheckPassed | Step::CheckFailed => {
                let with = if checks.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", checks.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(", "))
                };
                format!("Run the checks{with}. Fix what fails and run them again until they pass.")
            }
            Step::Browser => "Open it in the browser and check it works.".to_owned(),
            Step::SubAgent => "Hand separate parts to sub-agents, then combine their results.".to_owned(),
            Step::AskYou => "Ask only when a choice is really mine; otherwise decide and say why.".to_owned(),
            Step::Commit | Step::YouCommit => "Commit with a clear message.".to_owned(),
            Step::Push | Step::YouPush => "Push the branch.".to_owned(),
            Step::PullRequest => "Open a pull request.".to_owned(),
            Step::YouImplement => continue,
        };
        if !lines.contains(&l) {
            lines.push(l);
        }
    }
    for (i, l) in lines.iter().enumerate() {
        out.push_str(&format!("{}. {l}\n", i + 1));
    }
    out.push_str("\nDone when every step above is finished and the checks pass. Then tell me what changed.\n");
    out
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

// ------------------------------------------------------------------ lines for the instructions file

/// Next steps the person types after a plan, in the order the line names them.
const NEXT: [(&str, &str); 5] = [
    ("implement", "implement it"),
    ("test", "run the tests"),
    ("commit", "commit"),
    ("push", "push"),
    ("pr", "open a pull request"),
];

fn next_step_words(words: &BTreeSet<String>) -> Option<Vec<&'static str>> {
    // Words are stemmed (`text::features`), so match by their start.
    const FILLER: [&str; 9] = ["ahead", "go", "proceed", "chang", "your", "all", "it", "now", "the"];
    let mut found = Vec::new();
    for w in words {
        let key = if w.starts_with("implement") {
            "implement"
        } else if w.starts_with("test") {
            "test"
        } else if w.starts_with("commit") {
            "commit"
        } else if w.starts_with("push") {
            "push"
        } else if w == "pr" || w.starts_with("pull") {
            "pr"
        } else if FILLER.iter().any(|f| w.starts_with(f)) {
            continue;
        } else {
            return None;
        };
        found.push(key);
    }
    (!found.is_empty()).then_some(found)
}

fn lines(sessions: &[Session], p: &RepromptParams) -> Vec<LineFind> {
    struct Group {
        core: BTreeSet<String>,
        said: Vec<(i64, String)>,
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
                Some((_, g)) => g.said.push((*at, t.to_owned())),
                None => groups.push(Group { core: w, said: vec![(*at, t.to_owned())] }),
            }
        }
    }
    let mut chain_said: Vec<(i64, String)> = Vec::new();
    let mut chain_steps: BTreeSet<&str> = BTreeSet::new();
    let mut out = Vec::new();
    for g in groups {
        let days: BTreeSet<i64> = g.said.iter().map(|(at, _)| day(*at)).collect();
        if g.said.len() < LINE_MIN || days.len() < LINE_DAYS {
            continue;
        }
        if let Some(steps) = next_step_words(&g.core) {
            chain_steps.extend(steps);
            chain_said.extend(g.said);
            continue;
        }
        let said = common_forms(&g.said);
        let line = standing_rule(&said[0]);
        out.push(LineFind { said, times: g.said.len() as u32, days: days.len() as u32, line, next_steps: false });
    }
    if !chain_said.is_empty() {
        let days: BTreeSet<i64> = chain_said.iter().map(|(at, _)| day(*at)).collect();
        let named: Vec<&str> = NEXT.iter().filter(|(k, _)| chain_steps.contains(k)).map(|(_, w)| *w).collect();
        let line = if chain_steps.contains("implement") {
            format!("Once I approve a plan, {}, without waiting for me between steps.", join_and(&named))
        } else {
            format!("When the work is done and the checks pass, {} without waiting for me.", join_and(&named))
        };
        out.push(LineFind {
            said: common_forms(&chain_said),
            times: chain_said.len() as u32,
            days: days.len() as u32,
            line,
            next_steps: true,
        });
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

/// A standing rule from a reminder: the person's own words, as an instruction that holds every time.
pub fn standing_rule(said: &str) -> String {
    let s = said.trim().trim_end_matches(['.', '!', '?']);
    let mut c = s.chars();
    let s = match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect::<String>(),
        None => return String::new(),
    };
    format!("Always: {s}.")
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
        }
    }

    fn session(id: &str, day_n: i64, prompts: &[&str], turns: Vec<TurnSteps>) -> Session {
        Session {
            task_id: id.into(),
            first_ms: day_n * DAY_MS + 3_600_000,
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
        let f = finds(&sessions, &params(), label);
        assert_eq!(f.skills.len(), 1);
        let s = &f.skills[0];
        assert_eq!((s.sessions, s.days), (5, 5));
        assert_eq!(s.steps.first(), Some(&Step::Look), "looking around comes first");
        assert!(s.steps.contains(&Step::CheckPassed) && s.steps.contains(&Step::Commit));
        assert_eq!(s.task_ids[0], "t4", "newest first");
        assert_eq!(s.usual_rung, Some(1));
        assert_eq!(s.name, "Fixing a bug, test or build error, through to passing checks");
        assert!(s.draft.contains("`dotnet test`"), "the person's own check command: {}", s.draft);
        assert!(s.draft.starts_with("---\nname: fixing-a-bug\n"), "a skill file's front matter: {}", s.draft);
    }

    #[test]
    fn too_few_days_or_sessions_is_no_skill() {
        let same_day: Vec<Session> = (0..6).map(|i| dotnet_session(&format!("t{i}"), 1)).collect();
        assert!(finds(&same_day, &params(), label).skills.is_empty(), "six sessions on one day");
        let three: Vec<Session> = (0..3).map(|d| dotnet_session(&format!("t{d}"), d)).collect();
        assert!(finds(&three, &params(), label).skills.is_empty(), "three sessions");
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
        let f = finds(&v, &params(), label);
        assert_eq!(f.skills.len(), 1, "the research sessions share only 3 steps: too generic");
        assert!(f.skills[0].task_ids.iter().all(|t| t.starts_with('a')));
    }

    #[test]
    fn the_same_reminder_becomes_a_standing_rule() {
        let v: Vec<Session> = (0..5)
            .map(|d| session(&format!("t{d}"), d, &["do the thing", "Use Edge, not the browser in VS Code"], vec![]))
            .collect();
        let f = finds(&v, &params(), label);
        assert_eq!(f.lines.len(), 1);
        let l = &f.lines[0];
        assert_eq!((l.times, l.days, l.next_steps), (5, 5, false));
        assert_eq!(l.line, "Always: Use Edge, not the browser in VS Code.");
    }

    #[test]
    fn next_steps_after_a_plan_become_one_line() {
        let asks = ["go ahead and implement it", "commit your changes", "go ahead and push all commits"];
        let v: Vec<Session> = (0..15)
            .map(|i| session(&format!("t{i}"), i % 5, &["plan the change", asks[(i % 3) as usize]], vec![]))
            .collect();
        let f = finds(&v, &params(), label);
        assert_eq!(f.lines.len(), 1, "{:?}", f.lines);
        assert!(f.lines[0].next_steps);
        assert_eq!(f.lines[0].times, 15);
        assert_eq!(
            f.lines[0].line,
            "Once I approve a plan, implement it, commit and push, without waiting for me between steps."
        );
    }

    #[test]
    fn a_first_prompt_or_a_long_follow_up_is_never_a_reminder() {
        let long = "x ".repeat(120);
        let v: Vec<Session> =
            (0..6).map(|d| session(&format!("t{d}"), d, &["commit your changes", &long], vec![])).collect();
        assert!(finds(&v, &params(), label).lines.is_empty());
    }

    #[test]
    fn best_example_needs_a_clean_task_and_enough_lower_ones() {
        let mut v: Vec<Session> = (0..3).map(|d| session(&format!("low{d}"), d, &["fix it"], vec![])).collect();
        let mut good = session("good", 9, &["Fix the login bug. Done when the tests pass."], vec![]);
        good.rung = Some(3);
        good.had = vec![BriefPart::Goal, BriefPart::DoneWhen];
        v.push(good.clone());
        let f = finds(&v, &params(), label);
        assert_eq!(f.best.len(), 1);
        let b = &f.best[0];
        assert_eq!((b.clean, b.lower, b.task_id.as_str()), (1, 3, "good"));
        assert_eq!(b.had, [BriefPart::Goal, BriefPart::DoneWhen]);
        let mut corrected = good;
        corrected.corrections = Some(1);
        let v2: Vec<Session> = v[..3].iter().cloned().chain([corrected]).collect();
        assert!(finds(&v2, &params(), label).best.is_empty(), "a corrected task is not handed over whole");
        assert!(finds(&v[1..], &params(), label).best.is_empty(), "two lower tasks are too few");
    }
}
