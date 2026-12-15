//! The "Found for you" page's read model (thread "Explore mining sessions for skills", Imran 2026-12-11): each
//! task in the last `finds::WINDOW_DAYS` days as a session of typed prompts and the agent's recorded steps, handed
//! to `aiq_domain::finds`. Reads only what AIQ already stores: prompt text (`content`, `import_event`), the import's
//! action summaries (step order, commands, tool names) and the live turns' tool names (`turn_action`). Never reads
//! replies, never calls a model, never writes anything (a hide is written by `aiq_core::coaching::record_flag`). Shown to the person on their own computer only.
use crate::{R, TaskRow, q};
use aiq_contracts::judge::ActionSummary;
use aiq_domain::finds::{self, BriefPart, Instructions, Session, Step, TurnSteps};
use aiq_store::{JudgmentRow, Store};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

const DAY_MS: i64 = 86_400_000;

/// A session as (tool or surface, session id in lower case).
type SessionKey = (String, String);

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Found {
    pub skills: Vec<SkillOut>,
    pub lines: Vec<LineOut>,
    pub best: Vec<BestOut>,
    /// Finds the person marked "Not useful", still found today, so the page can bring each back.
    pub hidden: Vec<HiddenOut>,
    /// Tasks read, and how many had the agent's steps recorded (a skill needs them).
    pub sessions_read: u32,
    pub sessions_with_steps: u32,
    pub window_days: u32,
    /// The thresholds the page names ("seen in 4 sessions on 3 days").
    pub skill_min: u32,
    pub skill_days: u32,
    pub line_min: u32,
    pub line_days: u32,
}

/// A hidden find: its section (`finds::HIDE_SECTIONS`), key and the words the page names it by.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HiddenOut {
    pub section: &'static str,
    pub key: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StepOut {
    pub words: &'static str,
    /// The person typed it ("You: commit"), rather than the agent doing it.
    pub by_you: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SkillOut {
    /// What a hide names (`finds::SkillFind::key`); also on lines and best examples.
    pub key: String,
    pub name: String,
    pub slug: String,
    pub sessions: u32,
    pub days: u32,
    pub steps: Vec<StepOut>,
    pub usual_rung: Option<u8>,
    /// The repo its sessions ran in.
    pub repo: Option<String>,
    pub commands: Vec<String>,
    /// Newest first; the page opens them.
    pub task_ids: Vec<String>,
    pub draft: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LineOut {
    pub key: String,
    pub said: Vec<String>,
    pub times: u32,
    pub days: u32,
    pub line: String,
    /// reminder (typed again and again) or check (a check that kept failing in one repo).
    pub source: &'static str,
    /// The repo it belongs to (None: every repo) and the instructions file that repo already has.
    pub repo: Option<String>,
    pub file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BestOut {
    pub key: String,
    pub job: String,
    pub task_type: String,
    pub label: String,
    pub clean: u32,
    pub lower: u32,
    pub task_id: String,
    pub prompt: String,
    pub had: Vec<&'static str>,
}

/// The finds over `tasks` (Home's task list: typed turns only, set-aside folders out) that began on or after
/// `now_ms - WINDOW_DAYS`.
/// A turn as the finds read it, from the summary import and (v15) the live core keep.
fn steps_from(a: ActionSummary) -> TurnSteps {
    TurnSteps {
        steps: a.steps.unwrap_or_default().into_bytes(),
        commands: a.commands,
        tools: a.tools.into_keys().collect(),
        files: a.files,
    }
}

/// The instructions files a repo keeps, by the names Claude Code and Copilot read.
const REPO_FILES: [&str; 3] = ["AGENTS.md", "CLAUDE.md", ".github/copilot-instructions.md"];
/// Largest instructions file read, in bytes (a bigger one is read up to here).
const MAX_FILE: u64 = 256 * 1024;

fn read_file(path: &Path, name: &str) -> Option<Instructions> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(MAX_FILE).read_to_string(&mut text).ok()?;
    Some(Instructions {
        file: name.to_owned(),
        lines: text.lines().filter(|l| !l.trim().is_empty()).map(str::to_owned).collect(),
    })
}

/// The repo a folder belongs to: the nearest folder above it (or itself) holding `.git`; the folder itself when none.
/// None for a folder that is not a full path on this computer (another computer's, or none): AIQ never reads a file
/// relative to wherever it runs.
fn repo_root(folder: &Path) -> Option<PathBuf> {
    if !folder.is_absolute() || !folder.is_dir() {
        return None;
    }
    let root = folder.ancestors().take(8).filter(|d| !d.as_os_str().is_empty()).find(|d| d.join(".git").exists());
    Some(root.unwrap_or(folder).to_path_buf())
}

/// The instructions files the person already keeps, read only to leave out a line they already say: each session
/// folder's repo files, and the user-level files in `homes` under "". Read on this computer; never stored or sent.
fn instructions(sessions: &[Session], homes: &[PathBuf]) -> BTreeMap<String, Vec<Instructions>> {
    let mut out = BTreeMap::new();
    let user: Vec<Instructions> = homes
        .iter()
        .filter_map(|p| read_file(p, &p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()))
        .collect();
    if !user.is_empty() {
        out.insert(String::new(), user);
    }
    for f in sessions.iter().filter_map(|s| s.folder.as_deref()) {
        let key = finds::folder_key(f);
        if out.contains_key(&key) || key.is_empty() {
            continue;
        }
        let Some(root) = repo_root(Path::new(f)) else { continue };
        let mut files: Vec<Instructions> = REPO_FILES.iter().filter_map(|n| read_file(&root.join(n), n)).collect();
        if let Ok(dir) = std::fs::read_dir(root.join(".github").join("instructions")) {
            let mut names: Vec<PathBuf> =
                dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "md")).collect();
            names.sort();
            files.extend(
                names.iter().filter_map(|p| {
                    read_file(p, &format!(".github/instructions/{}", p.file_name()?.to_string_lossy()))
                }),
            );
        }
        out.insert(key, files);
    }
    out
}

/// The user-level instructions files Claude Code and Copilot read.
pub fn user_instruction_files() -> Vec<PathBuf> {
    vec![
        aiq_core::tools::claude_config_dir().join("CLAUDE.md"),
        aiq_core::tools::copilot_home().join("copilot-instructions.md"),
    ]
}

pub fn found(
    store: &Store,
    tasks: &[&TaskRow],
    judgments: &HashMap<String, JudgmentRow>,
    pack: &aiq_contracts::pack::PackV1,
    now_ms: i64,
    homes: &[PathBuf],
) -> R<Found> {
    let start = now_ms - finds::WINDOW_DAYS * DAY_MS;
    let tasks: Vec<&TaskRow> = tasks.iter().copied().filter(|t| t.first_ms >= start).collect();
    let c = store.raw();
    // Prompt text: live prompts by event id, imported ones by their key.
    let mut text: HashMap<String, String> = HashMap::new();
    let mut st = q(c.prepare(
        "SELECT e.event_id, t.text FROM event e JOIN content t ON t.event_id = e.event_id
         WHERE e.kind = 'prompt' AND e.ts_utc_ms >= ?1",
    ))?;
    for r in q(st.query_map([start - DAY_MS], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))))? {
        let (id, t) = q(r)?;
        text.insert(id, t);
    }
    // Imported turn ends by session: (time, actions). A live session's imported copy gives its turns' steps too.
    let mut stops: HashMap<SessionKey, Vec<(i64, Option<String>)>> = HashMap::new();
    if store.has_table("import_event").map_err(|e| e.to_string())? {
        let mut st = q(c.prepare(
            "SELECT tool, source_session_id, seq, kind, ts_utc_ms, text, actions FROM import_event
             WHERE ts_utc_ms IS NOT NULL AND ts_utc_ms >= ?1 ORDER BY ts_utc_ms, seq",
        ))?;
        for r in q(st.query_map([start - DAY_MS], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        }))? {
            let (tool, sid, seq, kind, ts, t, actions) = q(r)?;
            if kind == "prompt" {
                if let Some(t) = t {
                    text.insert(format!("import:{tool}:{sid}:{seq}"), t);
                }
            } else {
                stops.entry((tool, sid.to_lowercase())).or_default().push((ts, actions));
            }
        }
    }
    // Live turn ends with what the agent did (tool names only).
    // A live turn: its full summary when kept (v15), else its tool names only.
    let mut live: HashMap<SessionKey, Vec<(i64, TurnSteps)>> = HashMap::new();
    for a in store.turn_actions_since(start - DAY_MS).map_err(|e| e.to_string())? {
        if a.outcome != "recorded" {
            continue;
        }
        let turn = match a.actions.as_deref().and_then(ActionSummary::parse) {
            Some(full) => steps_from(full),
            None => TurnSteps {
                tools: a
                    .tools
                    .as_deref()
                    .and_then(|t| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(t).ok())
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default(),
                ..TurnSteps::default()
            },
        };
        live.entry((a.surface, a.surface_session_id.to_lowercase())).or_default().push((a.ts_utc_ms, turn));
    }
    for v in live.values_mut() {
        v.sort_by_key(|(ts, _)| *ts);
    }

    let mut sessions = Vec::with_capacity(tasks.len());
    for t in &tasks {
        let key = (t.tool.clone(), t.session.to_lowercase());
        let mut prompts = Vec::new();
        for (id, at) in &t.members {
            let Some(raw) = text.get(id) else { continue };
            let Some(words) = aiq_domain::automated::person_words(raw) else { continue };
            if !words.trim().is_empty() {
                prompts.push((*at, words.into_owned()));
            }
        }
        // Each prompt's turn: the first turn end after it and before the next prompt.
        let mut turns = Vec::new();
        for (k, (at, _)) in prompts.iter().enumerate() {
            let next = prompts.get(k + 1).map_or(i64::MAX, |(n, _)| *n);
            let imported = stops
                .get(&key)
                .and_then(|v| v.iter().find(|(ts, _)| *ts >= *at && *ts < next))
                .and_then(|(_, a)| a.as_deref().and_then(ActionSummary::parse));
            let turn = match imported {
                Some(a) => steps_from(a),
                None => live
                    .get(&key)
                    .and_then(|v| v.iter().find(|(ts, _)| *ts >= *at && *ts < next))
                    .map(|(_, t)| t.clone())
                    .unwrap_or_default(),
            };
            turns.push(turn);
        }
        let j = judgments.get(&t.task_id);
        let sure = t.judgment.as_ref().is_some_and(|j| j.state != "uncertain" && j.no_rung.is_none());
        let (kind, corrections, had) = match j {
            Some(j) => {
                let read = aiq_contracts::judge::parse_read(&j.read);
                let f = aiq_domain::rung::facts_from_json(&j.facts, read.reprompts.unwrap_or(0), &j.job);
                let mut had = Vec::new();
                for (m, part) in [(f.f4, BriefPart::Goal), (f.f13, BriefPart::DoneWhen), (f.f7, BriefPart::Spec)] {
                    if m.value == Some(true) {
                        had.push(part);
                    }
                }
                (j.task_type.clone().map(|tt| (j.job.clone(), tt)), read.corrections, had)
            }
            None => (None, None, vec![]),
        };
        sessions.push(Session {
            task_id: t.task_id.clone(),
            first_ms: t.first_ms,
            folder: t.folder.clone(),
            kind,
            rung: if sure { t.rung } else { None },
            prompts,
            turns,
            corrections,
            had,
        });
    }
    let label = |j: &str, tt: &str| aiq_contracts::judge::task_type_label(j, tt).map(str::to_owned);
    let known = instructions(&sessions, homes);
    let f = finds::finds(&sessions, &pack.reprompt, label, &known);
    let step = |s: &Step| StepOut { words: s.words(), by_you: s.by_you() };
    // "Not useful": the newest hide-or-undo per find wins, the same rule as "This doesn't fit".
    let flags = aiq_core::coaching::flags(store).map_err(|e| e.to_string())?;
    let off: std::collections::BTreeSet<(String, String)> = aiq_domain::coach::flagged_now(&flags)
        .into_iter()
        .filter(|(job, _, _)| job == finds::HIDE_JOB)
        .map(|(_, section, key)| (section, key))
        .collect();
    let mut hidden = Vec::new();
    let mut keep = |section: &'static str, key: &str, title: &str| {
        let on = !off.contains(&(section.to_owned(), key.to_owned()));
        if !on {
            hidden.push(HiddenOut { section, key: key.to_owned(), title: title.to_owned() });
        }
        on
    };
    let skills: Vec<_> = f.skills.into_iter().filter(|s| keep("skill", &s.key(), &s.name)).collect();
    let lines: Vec<_> = f.lines.into_iter().filter(|l| keep("line", &l.key(), &l.line)).collect();
    let best: Vec<_> = f
        .best
        .into_iter()
        .filter(|b| {
            let title = label(&b.job, &b.task_type).unwrap_or_else(|| b.task_type.clone());
            keep("best", &b.key(), &format!("Best example: {title}"))
        })
        .collect();
    Ok(Found {
        hidden,
        skills: skills
            .into_iter()
            .map(|s| SkillOut {
                key: s.key(),
                name: s.name,
                slug: s.slug,
                sessions: s.sessions,
                days: s.days,
                steps: s.steps.iter().map(step).collect(),
                usual_rung: s.usual_rung,
                repo: s.repo,
                commands: s.commands,
                task_ids: s.task_ids,
                draft: s.draft,
            })
            .collect(),
        lines: lines
            .into_iter()
            .map(|l| LineOut {
                key: l.key(),
                said: l.said,
                times: l.times,
                days: l.days,
                line: l.line,
                source: l.source.as_str(),
                repo: l.repo,
                file: l.file,
            })
            .collect(),
        best: best
            .into_iter()
            .map(|b| BestOut {
                key: b.key(),
                label: label(&b.job, &b.task_type).unwrap_or_else(|| b.task_type.clone()),
                job: b.job,
                task_type: b.task_type,
                clean: b.clean,
                lower: b.lower,
                task_id: b.task_id,
                prompt: b.prompt,
                had: b.had.iter().map(|h| h.words()).collect(),
            })
            .collect(),
        sessions_read: f.sessions_read,
        sessions_with_steps: f.sessions_with_steps,
        window_days: f.window_days,
        skill_min: finds::SKILL_MIN as u32,
        skill_days: finds::SKILL_DAYS as u32,
        line_min: finds::LINE_MIN as u32,
        line_days: finds::LINE_DAYS as u32,
    })
}
