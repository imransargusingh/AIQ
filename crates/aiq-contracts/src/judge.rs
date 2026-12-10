//! `aiq.judge.v2`: what AIQ asks the person's own model for, and how strictly the answer is checked
//! (design `docs/design/rung-judge.md`; spec TR-4). Also the shape of the on-device action summary that
//! `aiq import` stores per agent turn, which the judge reads back.
use serde::Deserialize;
use std::collections::BTreeMap;

/// v2 (design coaching-from-rungs D1) adds `task_type` and `task_type_confidence`.
pub const SCHEMA: &str = "aiq.judge.v2";
/// Longest evidence item, gap or blocker kept from a model answer (TR-4).
pub const MAX_TEXT: usize = 240;
pub const MAX_EVIDENCE: usize = 5;
pub const MAX_BLOCKERS: usize = 3;

/// One model-read fact.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub value: bool,
    pub confidence: f64,
}

/// One run's answer. Unknown keys, wrong types, out-of-range numbers and empty evidence are rejected.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub job: String,
    pub job_confidence: f64,
    /// One id from `TASK_TYPES` (checked against the job by placement; `other` when unsure).
    pub task_type: String,
    pub task_type_confidence: f64,
    pub f4_goal_context_constraints: Fact,
    pub f5_reprompts_added_information: Fact,
    pub f6_output_checked: Fact,
    pub f7_written_brief: Fact,
    pub f12_step_by_step: Fact,
    pub f13_whole_outcome_handed_over: Fact,
    pub fit: Fact,
    pub current_rung: u8,
    pub current_confidence: f64,
    pub potential_rung: u8,
    pub potential_confidence: f64,
    pub ceiling_rung: u8,
    pub evidence: Vec<String>,
    pub gap: String,
    pub blockers: Vec<String>,
}

pub const JOBS: [&str; 5] = ["code_change", "write_doc", "ask_research", "run_ship", "other"];

/// The fixed task types per pack job (design coaching-from-rungs, "Pack data"): (job, id, label). The judge
/// answers one id; `other` within a job when unsure. Part of the answer contract, so the strict parse can
/// reject anything else.
///
/// Re-cut 2026-11-14 against Imran's own tasks and published role studies (research "Task Kinds against real
/// jobs"): 27 named kinds as before, 11 with the name they had, 11 reworded, 5 new (`deck`, `progress`,
/// `review` under ask_research, `plan`, `source_control`), 5 retired (`RETIRED_TASK_TYPES`).
/// 2026-11-15 (analysis j8): restart_fix folded into run_job after the accuracy check and Imran's review, so 26 named.
///
/// A label stays short: it is printed inside a tip and a milestone on the Copilot CLI status line, which cuts
/// a long line. Two tests hold the room it has (aiq-core `pack.rs` for the tip line, `tests/milestone_note.rs`
/// for the milestone); the longest label today is 35 characters.
pub const TASK_TYPES: [(&str, &str, &str); 30] = [
    ("code_change", "fix_bug", "Fixing a bug, test or build error"),
    ("code_change", "feature", "Building or adding a feature"),
    ("code_change", "tests", "Writing tests"),
    ("code_change", "refactor", "Refactoring or cleaning up"),
    ("code_change", "deps", "Upgrading or migrating"),
    ("code_change", "scaffold", "Scaffolding or prototyping"),
    ("code_change", "other", "Other coding"),
    ("write_doc", "spec", "Writing a spec or PRD"),
    ("write_doc", "design_note", "Designing an architecture or plan"),
    ("write_doc", "status", "Writing an update or announcement"),
    ("write_doc", "research", "Summarising notes or research"),
    ("write_doc", "howto", "Writing documentation or a how-to"),
    ("write_doc", "deck", "Preparing a deck or presentation"),
    ("write_doc", "other", "Other writing"),
    // Ask or research (Imran 2026-11-02, card: 9 of his first 10 real tasks were questions or research).
    ("ask_research", "how_to", "Asking how to do something"),
    ("ask_research", "explain", "Understanding code or a concept"),
    ("ask_research", "troubleshoot", "Investigating a bug or problem"),
    ("ask_research", "compare", "Comparing options"),
    ("ask_research", "find", "Looking up a fact"),
    ("ask_research", "research", "Researching a topic"),
    // "Analyze data" (Imran 2026-11-08, after a 60-task check passed 8/10 on data and non-data tasks): the
    // outcome is a number, table, chart or trend computed from data; "find" is one fact.
    ("ask_research", "analyse", "Analyzing data"),
    ("ask_research", "progress", "Checking on progress"),
    ("ask_research", "review", "Reviewing code or other work"),
    ("ask_research", "plan", "Planning or brainstorming"),
    ("ask_research", "other", "Other questions"),
    // Run or ship it (Imran 2026-11-02, card: most tasks no pack covered were restart, release or set-up work).
    ("run_ship", "release", "Releasing or publishing"),
    ("run_ship", "run_job", "Running an app, script or pipeline"),
    ("run_ship", "setup", "Setting up or connecting a tool"),
    ("run_ship", "source_control", "Committing, merging or syncing code"),
    ("run_ship", "other", "Other running or shipping"),
];

/// Kinds an earlier list offered and today's does not, each folded into a neighbour. A stored task shows the
/// kind it was given until it is analyzed again (once, for a retired kind: `aiq` `list_outdated`), so its label
/// still resolves (`task_type_label`); a new answer may not name one (`task_type_offered`).
pub const RETIRED_TASK_TYPES: [(&str, &str, &str); 6] = [
    ("code_change", "build_fix", "Fixing lint and build errors"),
    ("code_change", "review", "Reviewing code or a pull request"),
    ("code_change", "explain", "Explaining or exploring code"),
    ("write_doc", "criteria", "Writing acceptance criteria"),
    ("write_doc", "notes", "Turning notes into a summary"),
    // Folded into run_job 2026-11-15 (analysis j8): the accuracy check read all 5 checked tasks as run_job, and
    // Imran, reviewing them, called the two "essentially identical".
    ("run_ship", "restart_fix", "Getting something running again"),
];

/// Every task-type id a new answer may carry (the union over jobs, `other` once).
pub fn task_type_ids() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for (_, id, _) in TASK_TYPES {
        if !v.contains(&id) {
            v.push(id);
        }
    }
    v
}

/// The label of a task type within a job, for a kind on today's list or a retired one (stored tasks carry
/// both). None when the pair was never on a list.
pub fn task_type_label(job: &str, id: &str) -> Option<&'static str> {
    TASK_TYPES.iter().chain(&RETIRED_TASK_TYPES).find(|(j, i, _)| *j == job && *i == id).map(|(_, _, l)| *l)
}

/// Whether a new answer may name this kind for this job: only a pair on today's list.
pub fn task_type_offered(job: &str, id: &str) -> bool {
    TASK_TYPES.iter().any(|(j, i, _)| *j == job && *i == id)
}

/// Whether the pair is a named kind on today's list: offered for the job, and not the job's `other`.
pub fn task_type_named(job: &str, id: &str) -> bool {
    id != "other" && task_type_offered(job, id)
}

fn fact(desc: &str) -> serde_json::Value {
    serde_json::json!({
        "type": "object", "additionalProperties": false, "description": desc,
        "properties": {"value": {"type": "boolean"}, "confidence": {"type": "number", "minimum": 0, "maximum": 1}},
        "required": ["value", "confidence"]
    })
}

/// The JSON Schema the provider is asked to answer to (Claude Code `--json-schema`; in the prompt for Copilot).
pub fn response_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "job": {"type": "string", "enum": JOBS},
            "job_confidence": {"type": "number", "minimum": 0, "maximum": 1},
            "task_type": {"type": "string", "enum": task_type_ids()},
            "task_type_confidence": {"type": "number", "minimum": 0, "maximum": 1},
            "f4_goal_context_constraints": fact("The request stated a goal, context and constraints"),
            "f5_reprompts_added_information": fact("Every re-prompt added new information (true if there were no re-prompts)"),
            "f6_output_checked": fact("The output was reviewed or checked before use (diff read, tests run, sources checked, the person says they checked)"),
            "f7_written_brief": fact("A written spec, brief, template or instructions file was given to the agent"),
            "f12_step_by_step": fact("The person drove the agent one small instruction per turn, steering each result"),
            "f13_whole_outcome_handed_over": fact("A whole outcome was handed to the agent with done criteria, rather than one piece or step"),
            "fit": fact("This kind of task is well specified, checkable and repeatable enough to hand an agent more of it"),
            "current_rung": {"type": "integer", "minimum": 1, "maximum": 5},
            "current_confidence": {"type": "number", "minimum": 0, "maximum": 1},
            "potential_rung": {"type": "integer", "minimum": 1, "maximum": 5},
            "potential_confidence": {"type": "number", "minimum": 0, "maximum": 1},
            "ceiling_rung": {"type": "integer", "minimum": 1, "maximum": 5},
            "evidence": {"type": "array", "minItems": 1, "maxItems": MAX_EVIDENCE, "items": {"type": "string"}},
            "gap": {"type": "string"},
            "blockers": {"type": "array", "maxItems": MAX_BLOCKERS, "items": {"type": "string"}}
        },
        "required": ["job", "job_confidence", "task_type", "task_type_confidence", "f4_goal_context_constraints", "f5_reprompts_added_information",
            "f6_output_checked", "f7_written_brief", "f12_step_by_step", "f13_whole_outcome_handed_over", "fit",
            "current_rung", "current_confidence", "potential_rung", "potential_confidence", "ceiling_rung",
            "evidence", "gap", "blockers"]
    })
}

/// Why a model call failed, as one word from a fixed list. Logs (judge.log, label.log) and the diagnostics file
/// carry only this word, never the tool's output or the model's answer: both can quote the task's words, and
/// the README promises "Logs never contain prompt text" (review finding X, DC-110).
pub const WHY_CODES: &[&str] = &[
    "none",
    "not_sealed",
    "model_unavailable",
    "rate_limited",
    "quota",
    "signed_out",
    "sign_in_expired",
    "network",
    "bad_option",
    "local_folder",
    "no_answer",
    "not_json",
    "shape",
    "answer_check",
    "other",
];

/// The [`WHY_CODES`] word for a failed call's detail. A word from the list maps to itself, so old and new log
/// lines read the same way.
pub fn why_code(detail: &str) -> &'static str {
    let d = detail.trim();
    if let Some(c) = WHY_CODES.iter().find(|c| **c == d) {
        return c;
    }
    let t = d.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    if t.is_empty() {
        "none"
    } else if has(&["not sealed"]) {
        "not_sealed"
    } else if t.starts_with("scratch folder:") || t.starts_with("work folder:") {
        "local_folder"
    } else if t.starts_with("no answer in") || t.starts_with("no structured_output") {
        "no_answer"
    } else if t.starts_with("answer is not one json object") {
        "not_json"
    } else if t.starts_with("shape:") {
        "shape"
    } else if ["job:", "task_type:", "evidence:"].iter().any(|p| t.starts_with(p))
        || has(&["out of 0..1", "out of 1..5"])
    {
        "answer_check"
    } else if has(&["--model flag is not available"])
        || (t.contains("model") && has(&["not available", "not supported", "unknown model", "model not found"]))
    {
        "model_unavailable"
    } else if has(&["rate limit", "ratelimit", "too many requests", " 429"]) {
        "rate_limited"
    } else if has(&["quota", "premium request", "usage limit", "limit reached", "billing"]) {
        "quota"
    } else if has(&["could not be refreshed", "session expired", "token expired", "token has expired", "login expired"])
    {
        // The tool was signed in once and its sign-in ran out, which the person fixes by signing in again in that
        // tool's own command line. Told apart from "signed_out" so a log shows which of the two it was (DC-199).
        "sign_in_expired"
    } else if has(&["not logged in", "/login", "to authenticate", "authentication", "invalid api key", "unauthorized"])
    {
        "signed_out"
    } else if has(&[
        "network",
        "econnreset",
        "enotfound",
        "etimedout",
        "econnrefused",
        "connection",
        "proxy",
        "certificate",
    ]) {
        "network"
    } else if has(&["unknown option", "unexpected argument", "unrecognized"]) {
        "bad_option"
    } else {
        "other"
    }
}

/// A log's cause for a failed call: the cause word, then the call's shape (`exit=1 out=0 err=152`, DC-161) when the
/// text is already in that form. Anything else, such as a line written before DC-110 that held the tool's words,
/// comes back as its cause word alone, so only a word from [`WHY_CODES`], an exit code and byte counts ever leave.
pub fn cause_and_shape(text: &str) -> String {
    let mut w = text.split_whitespace();
    let (Some(word), rest) = (w.next(), w.collect::<Vec<_>>()) else { return why_code(text).to_owned() };
    let shaped = rest.len() == 3
        && rest[0].strip_prefix("exit=").is_some_and(|e| {
            !e.is_empty()
                && (e == "timeout" || e == "none" || e.trim_start_matches('-').chars().all(|c| c.is_ascii_digit()))
        })
        && [("out=", rest[1]), ("err=", rest[2])]
            .iter()
            .all(|(k, v)| v.strip_prefix(k).is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())));
    match WHY_CODES.iter().find(|c| **c == word) {
        Some(c) if shaped => format!("{c} {}", rest.join(" ")),
        _ => why_code(text).to_owned(),
    }
}

/// Cap a model-written string to `max` bytes on a char boundary, with newlines and control characters
/// flattened to spaces (plain text only, TR-5).
pub fn plain(s: &str, max: usize) -> String {
    let flat: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let t = flat.trim();
    if t.len() <= max {
        return t.to_owned();
    }
    let mut i = max;
    while !t.is_char_boundary(i) {
        i -= 1;
    }
    format!("{}…", t[..i].trim_end())
}

/// Parse and check one answer. Any failure means the run is discarded (TR-4).
pub fn parse_response(v: serde_json::Value) -> Result<Response, String> {
    let mut r: Response = serde_json::from_value(v).map_err(|e| format!("shape: {e}"))?;
    if !JOBS.contains(&r.job.as_str()) {
        return Err(format!("job: {}", r.job));
    }
    let unit = |name: &str, x: f64| {
        if (0.0..=1.0).contains(&x) { Ok(()) } else { Err(format!("{name}: {x} out of 0..1")) }
    };
    if !task_type_ids().contains(&r.task_type.as_str()) {
        return Err(format!("task_type: {}", r.task_type));
    }
    unit("job_confidence", r.job_confidence)?;
    unit("task_type_confidence", r.task_type_confidence)?;
    unit("current_confidence", r.current_confidence)?;
    unit("potential_confidence", r.potential_confidence)?;
    for (n, f) in [
        ("f4", r.f4_goal_context_constraints),
        ("f5", r.f5_reprompts_added_information),
        ("f6", r.f6_output_checked),
        ("f7", r.f7_written_brief),
        ("f12", r.f12_step_by_step),
        ("f13", r.f13_whole_outcome_handed_over),
        ("fit", r.fit),
    ] {
        unit(n, f.confidence)?;
    }
    for (n, x) in
        [("current_rung", r.current_rung), ("potential_rung", r.potential_rung), ("ceiling_rung", r.ceiling_rung)]
    {
        if !(1..=5).contains(&x) {
            return Err(format!("{n}: {x} out of 1..5"));
        }
    }
    r.evidence = r.evidence.iter().map(|e| plain(e, MAX_TEXT)).filter(|e| !e.is_empty()).take(MAX_EVIDENCE).collect();
    if r.evidence.is_empty() {
        return Err("evidence: empty".into());
    }
    r.gap = plain(&r.gap, MAX_TEXT);
    r.blockers = r.blockers.iter().map(|e| plain(e, MAX_TEXT)).filter(|e| !e.is_empty()).take(MAX_BLOCKERS).collect();
    Ok(r)
}

/// The JSON object a text answer consists of (Copilot prints text). Only whitespace and one Markdown code
/// fence may surround it; anything else (prose before or after) is rejected, never searched (review S5).
pub fn extract_object(text: &str) -> Option<serde_json::Value> {
    let mut t = text.trim();
    if let Some(rest) = t.strip_prefix("```") {
        let rest = rest.strip_prefix("json").unwrap_or(rest);
        t = rest.strip_suffix("```")?.trim();
    }
    serde_json::from_str::<serde_json::Value>(t).ok().filter(serde_json::Value::is_object)
}

/// One fact as `aiq judge` stores it in `judgment.facts` (id -> {value, confidence, source, disputed}).
/// F3's value is who ran the checks (`agent` / `person` / `nobody`), every other value a bool or null.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StoredFact {
    pub value: Option<bool>,
    pub checker: Option<String>,
    pub confidence: f64,
    pub log: bool,
    pub disputed: bool,
}

/// Read a stored `facts` JSON object. Anything unreadable is an empty map (every fact unknown).
pub fn parse_stored_facts(json: &str) -> BTreeMap<String, StoredFact> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let Some(o) = v.as_object() else { return BTreeMap::new() };
    o.iter()
        .map(|(k, e)| {
            (
                k.clone(),
                StoredFact {
                    value: e["value"].as_bool(),
                    checker: e["value"].as_str().map(str::to_owned),
                    confidence: e["confidence"].as_f64().unwrap_or(0.0),
                    log: e["source"].as_str() == Some("log"),
                    disputed: e["disputed"].as_bool().unwrap_or(false),
                },
            )
        })
        .collect()
}

/// The coaching-relevant part of a judgment's `read` record. `reprompts` and `corrections` are None on
/// judgments written before they were recorded (judge j1): unknown, never guessed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ReadRecord {
    pub prompts: u32,
    pub reprompts: Option<u32>,
    pub corrections: Option<u32>,
}

pub fn parse_read(json: &str) -> ReadRecord {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let n = |k: &str| v.get(k).and_then(serde_json::Value::as_u64).map(|x| x as u32);
    ReadRecord { prompts: n("prompts").unwrap_or(0), reprompts: n("reprompts"), corrections: n("corrections") }
}

/// What the agent did in one turn, as `aiq import` summarises it on device (tool names and counts, files
/// touched, commands run, sub-agents started). Never contains the agent's reply text.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ActionSummary {
    #[serde(default)]
    pub tools: BTreeMap<String, u32>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub commands: Vec<String>,
    #[serde(default)]
    pub subagents: u32,
    /// The turn's steps in order, one letter each (`aiq_domain::rung::step`). None in summaries written before
    /// steps were kept: the order is then unknown.
    #[serde(default)]
    pub steps: Option<String>,
}

impl ActionSummary {
    pub fn parse(json: &str) -> Option<Self> {
        serde_json::from_str(json).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cause_keeps_its_shape_and_nothing_else() {
        assert_eq!(cause_and_shape("bad_option exit=1 out=0 err=152"), "bad_option exit=1 out=0 err=152");
        assert_eq!(cause_and_shape("other exit=-1073741515 out=0 err=0"), "other exit=-1073741515 out=0 err=0");
        assert_eq!(cause_and_shape("none exit=timeout out=0 err=0"), "none exit=timeout out=0 err=0");
        assert_eq!(cause_and_shape("network"), "network", "an older line without a shape");
        // A line that held the tool's words keeps only its cause word, whatever follows.
        assert_eq!(cause_and_shape("error: unknown option '--fix the login bug'"), "bad_option");
        assert_eq!(cause_and_shape("other exit=1 out=0 err=9 secret"), "other");
        assert_eq!(cause_and_shape("other exit=1 out=my prompt err=9"), "other");
        assert_eq!(cause_and_shape(""), "none");
    }

    #[test]
    fn why_code_names_the_cause_and_never_returns_the_text() {
        for (detail, code) in [
            ("", "none"),
            ("not sealed: an MCP server was loaded (fix the login page for acme)", "not_sealed"),
            ("Error: Model \"sonnet\" from --model flag is not available.", "model_unavailable"),
            ("exit 1: 429 Too Many Requests", "rate_limited"),
            ("You have used all premium requests this month", "quota"),
            ("Not logged in · Please run /login", "signed_out"),
            // Claude Code's words on the laptop, 2026-12-10, while an open window in the Claude app still worked.
            ("Failed to authenticate: OAuth session expired and could not be refreshed", "sign_in_expired"),
            ("API Error: 401 OAuth token has expired. Please run /login", "sign_in_expired"),
            ("request failed: ECONNRESET", "network"),
            ("error: unknown option '--x'", "bad_option"),
            ("scratch folder: access denied", "local_folder"),
            ("no answer in Copilot's output (12 bytes): refactor the billing page", "no_answer"),
            ("answer is not one JSON object: I renamed the payroll table", "not_json"),
            ("shape: invalid type: string \"move the invoice code\", expected f64", "shape"),
            ("evidence: empty", "answer_check"),
            ("exit 1: rewrite the onboarding flow for Dana", "other"),
        ] {
            assert_eq!(why_code(detail), code, "{detail}");
        }
        for c in WHY_CODES {
            assert_eq!(why_code(c), *c, "a code maps to itself");
        }
    }

    pub fn good() -> serde_json::Value {
        let f = serde_json::json!({"value": true, "confidence": 0.9});
        serde_json::json!({
            "job": "code_change", "job_confidence": 0.9, "task_type": "tests", "task_type_confidence": 0.9,
            "f4_goal_context_constraints": f, "f5_reprompts_added_information": f, "f6_output_checked": f,
            "f7_written_brief": f, "f12_step_by_step": {"value": false, "confidence": 0.9},
            "f13_whole_outcome_handed_over": f, "fit": f,
            "current_rung": 3, "current_confidence": 0.8, "potential_rung": 4, "potential_confidence": 0.8,
            "ceiling_rung": 5, "evidence": ["The agent ran the tests."], "gap": "Give it a spec.", "blockers": []
        })
    }

    #[test]
    fn a_good_answer_parses() {
        let r = parse_response(good()).unwrap();
        assert_eq!(r.current_rung, 3);
        assert_eq!(r.evidence.len(), 1);
    }

    #[test]
    fn schema_rejects_extra_keys_bad_enums_ranges_and_empty_evidence() {
        let mut v = good();
        v["rate_me"] = serde_json::json!("Factory");
        assert!(parse_response(v).is_err(), "extra key");
        let mut v = good();
        v["job"] = serde_json::json!("everything");
        assert!(parse_response(v).is_err(), "job enum");
        let mut v = good();
        v["current_rung"] = serde_json::json!(6);
        assert!(parse_response(v).is_err(), "rung range");
        let mut v = good();
        v["f6_output_checked"]["confidence"] = serde_json::json!(1.5);
        assert!(parse_response(v).is_err(), "confidence range");
        let mut v = good();
        v["evidence"] = serde_json::json!(["  "]);
        assert!(parse_response(v).is_err(), "empty evidence");
        let mut v = good();
        v["f4_goal_context_constraints"] = serde_json::json!({"value": "yes", "confidence": 1});
        assert!(parse_response(v).is_err(), "fact type");
        let mut v = good();
        v.as_object_mut().unwrap().remove("gap");
        assert!(parse_response(v).is_err(), "missing key");
    }

    #[test]
    fn judge_v2_rejects_unknown_task_type() {
        let mut v = good();
        v["task_type"] = serde_json::json!("rate_me_factory");
        assert!(parse_response(v).is_err());
        let mut v = good();
        v.as_object_mut().unwrap().remove("task_type");
        assert!(parse_response(v).is_err(), "required in v2");
        let mut v = good();
        v["task_type_confidence"] = serde_json::json!(2.0);
        assert!(parse_response(v).is_err());
        assert_eq!(task_type_label("write_doc", "spec"), Some("Writing a spec or PRD"));
        assert_eq!(task_type_label("write_doc", "tests"), None, "type must belong to the job");
        assert_eq!(task_type_ids().iter().filter(|i| **i == "other").count(), 1);
    }

    #[test]
    fn the_list_has_26_named_kinds_and_a_retired_kind_keeps_its_label_but_is_not_offered() {
        assert_eq!(
            TASK_TYPES.iter().filter(|(_, id, _)| *id != "other").count(),
            26,
            "j8 folded restart_fix into run_job"
        );
        for (job, id) in [
            ("write_doc", "deck"),
            ("ask_research", "progress"),
            ("ask_research", "review"),
            ("ask_research", "plan"),
            ("run_ship", "source_control"),
        ] {
            assert!(task_type_offered(job, id), "{job} {id}");
            assert!(parse_response(with_kind(job, id)).is_ok(), "{job} {id}");
        }
        for (job, id, label) in RETIRED_TASK_TYPES {
            assert!(!task_type_offered(job, id), "{job} {id}");
            assert_eq!(task_type_label(job, id), Some(label), "a stored task keeps its kind's name");
        }
        // An id no job offers any more is refused at the parse; one that moved jobs is refused at placement.
        for id in ["build_fix", "criteria", "notes"] {
            assert!(!task_type_ids().contains(&id), "{id}");
            assert!(parse_response(with_kind("code_change", id)).is_err(), "{id}");
        }
        assert!(task_type_ids().contains(&"review") && !task_type_offered("code_change", "review"));
        // A named kind is one today's list offers for the job, and never `other`.
        assert!(task_type_named("ask_research", "review") && task_type_named("code_change", "fix_bug"));
        for (job, id) in
            [("code_change", "other"), ("code_change", "review"), ("write_doc", "notes"), ("unclassified", "fix_bug")]
        {
            assert!(!task_type_named(job, id), "{job} {id}");
        }
        // No (job, id) pair is on both lists, and none twice.
        let mut seen = std::collections::HashSet::new();
        for (job, id, _) in TASK_TYPES.iter().chain(&RETIRED_TASK_TYPES) {
            assert!(seen.insert((job, id)), "{job} {id} listed twice");
        }
    }

    fn with_kind(job: &str, id: &str) -> serde_json::Value {
        let mut v = good();
        v["job"] = serde_json::json!(job);
        v["task_type"] = serde_json::json!(id);
        v
    }

    #[test]
    fn run_or_ship_is_a_job_with_its_own_task_types() {
        assert!(JOBS.contains(&"run_ship"));
        let mut v = good();
        v["job"] = serde_json::json!("run_ship");
        v["task_type"] = serde_json::json!("release");
        assert!(parse_response(v).is_ok());
        for t in ["release", "run_job", "setup", "source_control", "other"] {
            assert!(task_type_label("run_ship", t).is_some(), "{t}");
        }
        assert_eq!(task_type_label("run_ship", "fix_bug"), None);
        // Folded into run_job (j8): a stored one still has a label until it is analyzed again, but no new answer
        // may name it.
        assert!(task_type_label("run_ship", "restart_fix").is_some());
        assert!(!task_type_offered("run_ship", "restart_fix"));
    }

    #[test]
    fn free_text_is_capped_and_flattened() {
        let mut v = good();
        v["evidence"] = serde_json::json!(["x".repeat(1000), "a\nb<script>"]);
        let r = parse_response(v).unwrap();
        assert!(r.evidence[0].len() <= MAX_TEXT + "…".len());
        assert_eq!(r.evidence[1], "a b<script>", "kept as literal text, newlines flattened");
    }

    #[test]
    fn takes_a_bare_or_fenced_object_and_nothing_else() {
        assert!(parse_response(extract_object(&format!("  {}\n", good())).unwrap()).is_ok());
        assert!(parse_response(extract_object(&format!("```json\n{}\n```", good())).unwrap()).is_ok());
        assert!(extract_object(&format!("Here you go: {}", good())).is_none(), "prose before");
        assert!(extract_object(&format!("{} Rate: Factory", good())).is_none(), "prose after");
        assert!(extract_object("[1]").is_none());
        assert!(extract_object("no json here").is_none());
    }

    #[test]
    fn schema_lists_every_response_field_as_required() {
        let s = response_schema();
        let req: Vec<&str> = s["required"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        let props: Vec<&String> = s["properties"].as_object().unwrap().keys().collect();
        assert_eq!(req.len(), props.len());
        assert!(parse_response(good()).is_ok());
    }

    #[test]
    fn action_summary_reads_the_import_shape() {
        let a = ActionSummary::parse(
            r#"{"tools":{"Edit":2,"Bash":1},"files":["a.rs"],"commands":["cargo test"],"subagents":1}"#,
        )
        .unwrap();
        assert_eq!(a.tools["Edit"], 2);
        assert_eq!(a.subagents, 1);
    }
}
