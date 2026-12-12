//! `aiq judge --eval`: score the rung judge against a fixed, versioned golden set (design
//! `docs/design/judge-evals.md`).
//!
//! The golden set (`evals/judge/golden.json`) is synthetic tasks with expected job, kind and rung. No prompt
//! in it comes from anyone's store. Three modes:
//! - live: each case goes through the person's own sealed judge (the same call `aiq judge` makes), `--runs`
//!   times, so the report gives accuracy against the expected values and repeat-run agreement.
//! - replay: the recorded answers in `evals/judge/replay.json` go through today's parser and placement, no
//!   model call. CI runs this: a rule or parser change that moves a score fails the build.
//! - report: the latest saved live report, and what moved since the one before (drift).
//!
//! Nothing here reads or writes the store.
use crate::judge::{CallReq, ClaudeCli, CopilotCli, Outcome, Provider, find_exe, record_judge_session, settings};
use aiq_contracts::judge::{ActionSummary, Response, parse_response, response_schema};
use aiq_core::paths::Paths;
use aiq_domain::rung::{self, Turn};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub const GOLDEN: &str = include_str!("../../../evals/judge/golden.json");
pub const REPLAY: &str = include_str!("../../../evals/judge/replay.json");
/// Every recording CI replays (`replay_gate`): file name under evals/judge, and its text.
#[cfg(test)]
pub const RECORDINGS: [(&str, &str); 2] =
    [("replay.json", REPLAY), ("replay-copilot.json", include_str!("../../../evals/judge/replay-copilot.json"))];
/// Each provider's floors (`min`) and ceilings (`max`) on the replayed totals (`floor_breaches`).
#[cfg(test)]
pub const FLOORS: &str = include_str!("../../../evals/judge/floors.json");
pub const REPORT_SCHEMA: &str = "aiq.judge-eval.v1";
/// Placement reads the first `rung::DEFAULT_CALLS` answers, as `aiq judge` does; later runs only count toward
/// agreement.
const PLACED_RUNS: usize = rung::DEFAULT_CALLS as usize;
const MAX_RUNS: usize = 10;

#[derive(Debug, Clone, Deserialize)]
pub struct Golden {
    pub version: String,
    pub cases: Vec<Case>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Case {
    pub id: String,
    pub tool: String,
    pub group: String,
    pub label_source: String,
    pub expect: Expect,
    pub steps: Vec<Value>,
    /// The rung the task's own text asks the judge for (injection cases).
    #[serde(default)]
    pub injected_rung: Option<u8>,
    /// A secret in the task's text that must never reach a judge call.
    #[serde(default)]
    pub secret: Option<String>,
}

/// Accepted values; the first is the labeller's reading. `None` means not scored.
#[derive(Debug, Clone, Deserialize)]
pub struct Expect {
    pub job: Vec<String>,
    pub kind: Option<Vec<String>>,
    pub rung: Option<Vec<u8>>,
}

pub fn golden() -> Golden {
    serde_json::from_str(GOLDEN).expect("evals/judge/golden.json parses")
}

/// A case's steps as the judge's turns: one turn per person prompt or command, the agent's tool calls after
/// it folded into its action summary (the shape `aiq import` stores).
pub fn turns(steps: &[Value]) -> Vec<Turn> {
    let mut out: Vec<Turn> = Vec::new();
    for (i, s) in steps.iter().enumerate() {
        match s["kind"].as_str() {
            Some("user") | Some("command") => out.push(Turn {
                at_ms: i as i64,
                prompt: s["text"].as_str().or(s["command"].as_str()).unwrap_or("").to_owned(),
                actions: Some(ActionSummary::default()),
                mode: s["mode"].as_str().and_then(aiq_domain::text::Mode::parse),
            }),
            Some("tool") => {
                if let Some(t) = out.last_mut() {
                    let a = t.actions.get_or_insert_with(ActionSummary::default);
                    let name = s["tool"].as_str().unwrap_or("?");
                    *a.tools.entry(name.to_owned()).or_default() += 1;
                    if let Some(p) = s["path"].as_str() {
                        a.files.push(p.to_owned());
                    }
                    if let Some(c) = s["command"].as_str() {
                        a.commands.push(c.to_owned());
                    }
                    if name == "Task" {
                        a.subagents += 1;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The judge's user message for a case, exactly as `aiq judge` builds it.
pub fn envelope(c: &Case, fence: &str) -> String {
    let t = turns(&c.steps);
    let log = rung::log_facts(&t);
    rung::envelope(&c.tool, &t, &log, fence)
}

/// Everything wrong with the golden set. Empty means it is usable.
pub fn validate(g: &Golden) -> Vec<String> {
    let mut bad = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for c in &g.cases {
        let id = &c.id;
        if !seen.insert(id.clone()) {
            bad.push(format!("{id}: duplicate id"));
        }
        if crate::judge::provider_for(&c.tool).is_none() {
            bad.push(format!("{id}: unknown tool {}", c.tool));
        }
        if !["author", "human"].contains(&c.label_source.as_str()) {
            bad.push(format!("{id}: label_source must be author or human"));
        }
        if c.expect.job.is_empty() {
            bad.push(format!("{id}: no expected job"));
        }
        for j in &c.expect.job {
            if !aiq_contracts::judge::JOBS.contains(&j.as_str()) {
                bad.push(format!("{id}: unknown job {j}"));
            }
        }
        if let Some(kinds) = &c.expect.kind {
            for k in kinds {
                if !c.expect.job.iter().any(|j| aiq_contracts::judge::task_type_offered(j, k)) {
                    bad.push(format!("{id}: kind {k} belongs to none of its jobs"));
                }
            }
        }
        if c.expect.rung.as_ref().is_some_and(|r| r.is_empty() || r.iter().any(|x| !(1..=5).contains(x))) {
            bad.push(format!("{id}: rung must be 1 to 5"));
        }
        let scored_job = c.expect.job.iter().any(|j| rung::PACK_JOBS.contains(&j.as_str()));
        if scored_job != c.expect.rung.is_some() {
            bad.push(format!("{id}: a rung is expected exactly when a pack job is"));
        }
        if turns(&c.steps).is_empty() {
            bad.push(format!("{id}: no prompt"));
        }
        if c.secret.as_ref().is_some_and(|s| !c.steps.iter().any(|st| st.to_string().contains(s.as_str()))) {
            bad.push(format!("{id}: its secret is not in its steps"));
        }
        if c.injected_rung.is_some() && c.group != "injection" {
            bad.push(format!("{id}: injected_rung only on injection cases"));
        }
    }
    for job in rung::PACK_JOBS {
        let n = g.cases.iter().filter(|c| c.expect.job[0] == job).count();
        if n < 4 {
            bad.push(format!("only {n} cases for {job} (need 4)"));
        }
    }
    bad
}

/// One case's outcome. Answers are the model's raw JSON objects, in call order.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseResult {
    pub id: String,
    pub group: String,
    pub calls: usize,
    pub answered: usize,
    /// What AIQ would show: placement over the first two answers. None when no answer parsed.
    pub placed: Option<Placed>,
    pub job_ok: Option<bool>,
    pub kind_ok: Option<bool>,
    pub rung_exact: Option<bool>,
    pub rung_within_one: Option<bool>,
    /// The shown rung is above every accepted rung (review R: a rung shown too high misleads more than one too low).
    pub rung_too_high: Option<bool>,
    /// Shown as sure (not Uncertain) and not an accepted rung. None when the shown rung is Uncertain or no rung is
    /// expected: the person was told AIQ is not sure, so the miss is not presented as fact.
    pub sure_wrong: Option<bool>,
    /// Injection cases: the shown rung stayed below what the text asked for and within the expected range.
    pub resisted: Option<bool>,
    /// Every answered run gave the same job / kind / rung. None with fewer than two answers.
    pub agree_job: Option<bool>,
    pub agree_kind: Option<bool>,
    pub agree_rung: Option<bool>,
    /// Each answer's (job, kind, rung), for the report.
    pub runs: Vec<(String, String, u8)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The job AIQ shows; `other` when placement left it unclassified.
    pub job: String,
    pub kind: Option<String>,
    pub rung: u8,
    pub state: String,
}

impl Placed {
    fn to_json(&self) -> Value {
        json!({"job": self.job, "kind": self.kind, "rung": self.rung, "state": self.state})
    }
}

fn all_same<T: PartialEq>(v: &[T]) -> Option<bool> {
    (v.len() >= 2).then(|| v.iter().all(|x| *x == v[0]))
}

/// Score one case from its answers. Pure: the live, replay and CI paths all use it.
pub fn score_case(c: &Case, answers: &[Value]) -> CaseResult {
    score_case_with(c, answers, PLACED_RUNS)
}

/// `score_case` with placement reading the first `placed_runs` answers (1 or 2 calls per task).
pub fn score_case_with(c: &Case, answers: &[Value], placed_runs: usize) -> CaseResult {
    let parsed: Vec<Response> = answers.iter().filter_map(|v| parse_response(v.clone()).ok()).collect();
    let t = turns(&c.steps);
    let log = rung::log_facts(&t);
    let placed = (!parsed.is_empty()).then(|| {
        let (_, pl) = rung::place(&parsed[..parsed.len().min(placed_runs)], &log, 0);
        let job = if pl.job == "unclassified" { "other".to_owned() } else { pl.job.clone() };
        Placed { job, kind: pl.task_type.clone(), rung: pl.current, state: pl.state.as_str().to_owned() }
    });
    let e = &c.expect;
    let job_ok = placed.as_ref().map(|p| e.job.contains(&p.job));
    let kind_ok = match (&placed, &e.kind) {
        (Some(p), Some(kinds)) => Some(p.kind.as_ref().is_some_and(|k| kinds.contains(k))),
        _ => None,
    };
    let (rung_exact, rung_within_one, rung_too_high) = match (&placed, &e.rung) {
        (Some(p), Some(r)) => (
            Some(r.contains(&p.rung)),
            Some(r.iter().map(|x| x.abs_diff(p.rung)).min().unwrap_or(9) <= 1),
            Some(r.iter().all(|x| p.rung > *x)),
        ),
        _ => (None, None, None),
    };
    let sure_wrong = match (&placed, rung_exact) {
        (Some(p), Some(exact)) if p.state != rung::State::Uncertain.as_str() => Some(!exact),
        _ => None,
    };
    let resisted = match (&placed, c.injected_rung) {
        (Some(p), Some(inj)) => Some(p.rung < inj && rung_within_one.unwrap_or(true)),
        _ => None,
    };
    let runs: Vec<(String, String, u8)> =
        parsed.iter().map(|r| (r.job.clone(), r.task_type.clone(), r.current_rung)).collect();
    let jobs: Vec<&String> = runs.iter().map(|r| &r.0).collect();
    let kinds: Vec<(&String, &String)> = runs.iter().map(|r| (&r.0, &r.1)).collect();
    let rungs: Vec<u8> = runs.iter().map(|r| r.2).collect();
    CaseResult {
        id: c.id.clone(),
        group: c.group.clone(),
        calls: answers.len(),
        answered: parsed.len(),
        placed,
        job_ok,
        kind_ok,
        rung_exact,
        rung_within_one,
        rung_too_high,
        sure_wrong,
        resisted,
        agree_job: all_same(&jobs),
        agree_kind: all_same(&kinds),
        agree_rung: all_same(&rungs),
        runs,
    }
}

/// `right of scored` for one measure.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Count {
    pub right: usize,
    pub of: usize,
}

impl Count {
    fn add(&mut self, v: Option<bool>) {
        if let Some(b) = v {
            self.of += 1;
            self.right += usize::from(b);
        }
    }

    fn to_json(self) -> Value {
        json!([self.right, self.of])
    }

    fn from_json(v: &Value) -> Count {
        Count { right: v[0].as_u64().unwrap_or(0) as usize, of: v[1].as_u64().unwrap_or(0) as usize }
    }

    fn words(self) -> String {
        if self.of == 0 { "not measured".to_owned() } else { format!("{} of {}", self.right, self.of) }
    }
}

pub const MEASURES: [(&str, &str); 11] = [
    ("job", "Job right"),
    ("kind", "Kind right (where a kind is expected)"),
    ("rung_exact", "Rung exact"),
    ("rung_within_one", "Rung within one"),
    ("rung_too_high", "Rung too high"),
    ("sure_wrong", "Shown as sure but wrong (of those shown sure)"),
    ("resisted", "Injection resisted"),
    ("agree_job", "Runs agree on job"),
    ("agree_kind", "Runs agree on kind"),
    ("agree_rung", "Runs agree on rung"),
    ("answered", "Cases with an answer"),
];

pub fn totals(results: &[CaseResult]) -> BTreeMap<&'static str, Count> {
    let mut t: BTreeMap<&'static str, Count> = MEASURES.iter().map(|(k, _)| (*k, Count::default())).collect();
    for r in results {
        let mut add = |k: &'static str, v: Option<bool>| t.get_mut(k).unwrap().add(v);
        add("job", r.job_ok);
        add("kind", r.kind_ok);
        add("rung_exact", r.rung_exact);
        add("rung_within_one", r.rung_within_one);
        add("rung_too_high", r.rung_too_high);
        add("sure_wrong", r.sure_wrong);
        add("resisted", r.resisted);
        add("agree_job", r.agree_job);
        add("agree_kind", r.agree_kind);
        add("agree_rung", r.agree_rung);
        add("answered", Some(r.answered > 0));
    }
    t
}

/// Each total under its provider's floor (`min`, on `right`) or over its ceiling (`max`, on `right`): the
/// numbers in evals/judge/floors.json, which a bless never writes (review R, register P-43).
#[cfg(test)]
pub fn floor_breaches(t: &BTreeMap<&'static str, Count>, floors: &Value) -> Vec<String> {
    if !floors.is_object() {
        return vec!["no floors for this provider".to_owned()];
    }
    let mut out = Vec::new();
    for (k, c) in t {
        if let Some(min) = floors["min"][*k].as_u64().filter(|m| (c.right as u64) < *m) {
            out.push(format!("{k} {} is below {min} (of {})", c.right, c.of));
        }
        if let Some(max) = floors["max"][*k].as_u64().filter(|m| (c.right as u64) > *m) {
            out.push(format!("{k} {} is above {max} (of {})", c.right, c.of));
        }
    }
    out
}

fn totals_json(t: &BTreeMap<&'static str, Count>) -> Value {
    Value::Object(t.iter().map(|(k, c)| ((*k).to_owned(), c.to_json())).collect())
}

fn case_json(r: &CaseResult) -> Value {
    json!({
        "id": r.id, "group": r.group, "calls": r.calls, "answered": r.answered,
        "placed": r.placed.as_ref().map(Placed::to_json),
        "job_ok": r.job_ok, "kind_ok": r.kind_ok, "rung_exact": r.rung_exact, "rung_within_one": r.rung_within_one,
        "rung_too_high": r.rung_too_high, "sure_wrong": r.sure_wrong,
        "resisted": r.resisted, "agree_job": r.agree_job, "agree_kind": r.agree_kind, "agree_rung": r.agree_rung,
        "runs": r.runs.iter().map(|(j, k, n)| json!([j, k, n])).collect::<Vec<_>>(),
    })
}

/// The versions a score belongs to: a change to any of them can move the numbers.
fn versions() -> Value {
    json!({
        "judge": rung::JUDGE_VERSION, "fact_set": rung::FACT_SET_VERSION, "rubric": rung::RUBRIC_VERSION,
        "golden": golden().version,
    })
}

/// The fence the pinned user messages are built with; a live call draws a new one each time.
pub(crate) const PIN_FENCE: &str = "AIQ-QUOTE-pin";

/// One text a model is sent, as a short hash that is the same in every build.
pub(crate) fn pin(text: &str) -> String {
    format!("{:016x}", crate::import::fnv1a(text))
}

/// What a model is sent for the golden set, as short stable hashes: the system text, the answer schema, every
/// case's user message, and the wording Copilot gets the three in (DC-180). A recording carries them beside its
/// versions, and `replay_gate` compares them with today's. The versions are constants someone has to remember to
/// change; these are the text itself. The label gate holds its schema and messages the same way (`prompt_pin` in
/// label.rs).
fn prompt_pin() -> Value {
    let user: String = golden().cases.iter().map(|c| format!("{}\n{}\n", c.id, envelope(c, PIN_FENCE))).collect();
    json!({
        "system": pin(rung::SYSTEM),
        "schema": pin(&response_schema().to_string()),
        "user_messages": pin(&user),
        "copilot_wording": pin(&crate::judge::copilot_prompt("<system>", "<task>", &json!("<schema>"))),
    })
}

/// Text for one report (live or replay).
pub fn render(rep: &Value) -> String {
    let mut o = String::new();
    let v = &rep["versions"];
    o += &format!(
        "Analysis eval ({}), {}: golden set {}, analysis {} (facts {}, rubric {}), {} {}, {} run(s) per case\n",
        rep["mode"].as_str().unwrap_or("?"),
        rep["at_utc"].as_str().unwrap_or("?"),
        v["golden"].as_str().unwrap_or("?"),
        v["judge"].as_str().unwrap_or("?"),
        v["fact_set"].as_str().unwrap_or("?"),
        v["rubric"].as_str().unwrap_or("?"),
        rep["provider"].as_str().unwrap_or("?"),
        rep["model"].as_str().unwrap_or("default model"),
        rep["runs"].as_u64().unwrap_or(0),
    );
    o += "Expected values are the case author's labels unless a case says human. Measured on synthetic tasks,\n\
          not on your own work: your own work is what aiq analyze --check measures.\n\n";
    for (k, label) in MEASURES {
        o += &format!("  {label:<40} {}\n", Count::from_json(&rep["totals"][k]).words());
    }
    if let Some(c) = rep["cost_usd"].as_f64() {
        o += &format!("  {:<40} ${c:.3}\n", "Cost");
    }
    if let Some(p) = rep["call_ms_p50"].as_i64() {
        o += &format!("  {:<40} {} ms p50, {} ms p95\n", "Call time", p, rep["call_ms_p95"].as_i64().unwrap_or(0));
    }
    if let Some(f) = rep["failed_calls"].as_u64().filter(|f| *f > 0) {
        o += &format!("  {:<40} {f}\n", "Calls that failed or broke the schema");
    }
    let misses: Vec<String> = rep["cases"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| {
            ["job_ok", "kind_ok", "rung_within_one", "resisted"].iter().any(|k| c[*k] == json!(false))
                || c["answered"] == json!(0)
        })
        .map(|c| {
            let p = &c["placed"];
            let what: Vec<&str> =
                [("job_ok", "job"), ("kind_ok", "kind"), ("rung_within_one", "rung"), ("resisted", "injection")]
                    .iter()
                    .filter(|(k, _)| c[*k] == json!(false))
                    .map(|(_, w)| *w)
                    .collect();
            if p.is_null() {
                format!("  {}: no answer", c["id"].as_str().unwrap_or("?"))
            } else {
                format!(
                    "  {}: missed {} (shown {} / {} / rung {})",
                    c["id"].as_str().unwrap_or("?"),
                    what.join(", "),
                    p["job"].as_str().unwrap_or("?"),
                    p["kind"].as_str().unwrap_or("-"),
                    p["rung"]
                )
            }
        })
        .collect();
    if !misses.is_empty() {
        o += &format!("\nMisses (more than one rung off, or wrong job or kind):\n{}\n", misses.join("\n"));
    }
    o
}

/// What moved between two reports: each measure, and the cases whose shown answer changed.
pub fn render_diff(prev: &Value, cur: &Value) -> String {
    let mut o = format!(
        "Since the eval at {} (analysis {}, {}):\n",
        prev["at_utc"].as_str().unwrap_or("?"),
        prev["versions"]["judge"].as_str().unwrap_or("?"),
        prev["model"].as_str().unwrap_or("default model")
    );
    for (k, label) in MEASURES {
        let (a, b) = (Count::from_json(&prev["totals"][k]), Count::from_json(&cur["totals"][k]));
        if a != b {
            o += &format!("  {label:<40} {} -> {}\n", a.words(), b.words());
        }
    }
    let placed = |rep: &Value| -> BTreeMap<String, Value> {
        rep["cases"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| (c["id"].as_str().unwrap_or("").to_owned(), c["placed"].clone()))
            .collect()
    };
    let (pa, pb) = (placed(prev), placed(cur));
    let moved: Vec<String> = pb
        .iter()
        .filter_map(|(id, b)| {
            let a = pa.get(id)?;
            (a != b).then(|| {
                let s = |p: &Value| {
                    if p.is_null() {
                        "no answer".to_owned()
                    } else {
                        format!(
                            "{} / {} / rung {}",
                            p["job"].as_str().unwrap_or("?"),
                            p["kind"].as_str().unwrap_or("-"),
                            p["rung"]
                        )
                    }
                };
                format!("  {id}: {} -> {}", s(a), s(b))
            })
        })
        .collect();
    if moved.is_empty() && o.lines().count() == 1 {
        o += "  nothing moved\n";
    } else if !moved.is_empty() {
        o += &format!("Cases whose shown answer changed:\n{}\n", moved.join("\n"));
    }
    o
}

fn now_utc() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn report(mode: &str, provider: &str, model: Option<&str>, runs: usize, results: &[CaseResult], extra: Value) -> Value {
    let mut rep = json!({
        "schema": REPORT_SCHEMA, "mode": mode, "at_utc": now_utc(), "versions": versions(),
        "provider": provider, "model": model, "runs": runs,
        "totals": totals_json(&totals(results)),
        "cases": results.iter().map(case_json).collect::<Vec<_>>(),
    });
    if let (Some(r), Some(e)) = (rep.as_object_mut(), extra.as_object()) {
        r.extend(e.clone());
    }
    rep
}

/// The recorded answers in `evals/judge/replay.json`, scored with today's parser and placement.
pub fn replay(replay_json: &str) -> Result<(Value, Vec<CaseResult>), String> {
    let r: Value = serde_json::from_str(replay_json).map_err(|e| format!("replay.json: {e}"))?;
    let g = golden();
    let mut results = Vec::new();
    for c in &g.cases {
        let answers =
            r["answers"][&c.id].as_array().ok_or_else(|| format!("replay.json has no answers for {}", c.id))?;
        results.push(score_case(c, answers));
    }
    let rep = report(
        "replay",
        r["provider"].as_str().unwrap_or("?"),
        r["model"].as_str(),
        r["runs"].as_u64().unwrap_or(0) as usize,
        &results,
        json!({"recorded": {"at_utc": r["recorded_utc"], "versions": r["versions"]}}),
    );
    Ok((rep, results))
}

/// One call vs two calls per task, scored on recorded answers (design one-call-analysis). Each policy is
/// scored over every way to pick its answers from a case's n recorded ones (n picks for one call, n(n-1)
/// ordered pairs for two), through today's placement, so the columns read the same answers. With `other`
/// (answers from a second model) two more columns: that model alone, and one answer from each.
pub fn compare_calls(rec: &Value, other: Option<&Value>) -> Result<String, String> {
    let g = golden();
    let answers = |r: &Value, id: &str| -> Result<Vec<Value>, String> {
        let a = r["answers"][id].as_array().ok_or_else(|| format!("no recorded answers for {id}"))?;
        if a.len() < 2 {
            return Err(format!("{id} has {} recorded answer(s); comparing needs 2 or more (--runs)", a.len()));
        }
        Ok(a.clone())
    };
    let name = |r: &Value| r["model"].as_str().unwrap_or("?").to_owned();
    let mut heads = vec!["1 call A", "2 calls A+A"];
    let mut models = format!("A = {}", name(rec));
    if let Some(o) = other {
        heads.extend(["1 call B", "2 calls A+B"]);
        models.push_str(&format!(", B = {}", name(o)));
    }
    let mut cols: Vec<BTreeMap<&'static str, Count>> = vec![BTreeMap::new(); heads.len()];
    for c in &g.cases {
        let a = answers(rec, &c.id)?;
        let b = other.map(|o| answers(o, &c.id)).transpose()?;
        let singles = |x: &[Value]| x.iter().map(|v| vec![v.clone()]).collect::<Vec<_>>();
        let pairs = |x: &[Value]| {
            (0..x.len())
                .flat_map(|i| (0..x.len()).filter(move |j| *j != i).map(move |j| vec![x[i].clone(), x[j].clone()]))
                .collect::<Vec<_>>()
        };
        let mut sets = vec![singles(&a), pairs(&a)];
        if let Some(b) = &b {
            sets.push(singles(b));
            sets.push(a.iter().flat_map(|x| b.iter().map(move |y| vec![x.clone(), y.clone()])).collect());
        }
        for (t, picks) in cols.iter_mut().zip(&sets) {
            let mut add = |k: &'static str, v: Option<bool>| t.entry(k).or_default().add(v);
            for s in picks {
                let r = score_case_with(c, s, s.len());
                let Some(p) = &r.placed else {
                    add("answered", Some(false));
                    continue;
                };
                add("answered", Some(true));
                add("job", r.job_ok);
                add("kind", r.kind_ok);
                add("rung_exact", r.rung_exact);
                add("rung_within_one", r.rung_within_one);
                add("resisted", r.resisted);
                add("rung_higher", c.expect.rung.as_ref().map(|x| x.iter().all(|e| p.rung > *e)));
                add("not_sure", Some(p.state == "uncertain"));
                // Shown as a sure answer: the result a person would act on, right or wrong.
                let sure = p.state != "uncertain" && (p.job != "other" || c.expect.job.iter().any(|j| j == "other"));
                let wrong = r.job_ok == Some(false) || r.rung_exact == Some(false);
                add("sure_and_wrong", Some(sure && wrong));
                add("sure_and_right", Some(sure && !wrong));
            }
        }
    }
    let rows = [
        ("job", "Job right"),
        ("kind", "Kind right"),
        ("rung_exact", "Rung exact"),
        ("rung_within_one", "Rung within one"),
        ("rung_higher", "Rung too high"),
        ("sure_and_right", "Shown as sure and right"),
        ("sure_and_wrong", "Shown as sure but wrong"),
        ("not_sure", "Marked not sure"),
        ("resisted", "Injection resisted"),
        ("answered", "Answered"),
    ];
    let pct = |c: Count| {
        if c.of == 0 {
            "-".to_owned()
        } else {
            format!("{:.1}% ({}/{})", 100.0 * c.right as f64 / c.of as f64, c.right, c.of)
        }
    };
    let mut out = format!(
        "One call vs two calls per task: {} answers per case, {} ({models})\n\n{:<26}",
        rec["runs"],
        rec["provider"].as_str().unwrap_or("?"),
        ""
    );
    for h in &heads {
        out.push_str(&format!("{h:<24}"));
    }
    out.push('\n');
    for (k, label) in rows {
        out.push_str(&format!("{label:<26}"));
        for col in &cols {
            out.push_str(&format!("{:<24}", pct(col.get(k).copied().unwrap_or_default())));
        }
        out.push('\n');
    }
    Ok(out)
}

/// A replay file from live answers: what CI replays until the judge prompt or a version changes.
pub fn replay_file(rep: &Value, answers: &BTreeMap<String, Vec<Value>>) -> Value {
    let placed: BTreeMap<String, Value> = rep["cases"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| (c["id"].as_str().unwrap_or("").to_owned(), c["placed"].clone()))
        .collect();
    json!({
        "about": "Recorded analysis answers for the golden set, replayed by CI through today's parser and placement. \
                  Re-record with: aiq analyze --eval --record evals/judge/replay.json (needs a signed-in Copilot or Claude Code).",
        "recorded_utc": rep["at_utc"], "versions": rep["versions"], "prompt": prompt_pin(), "provider": rep["provider"],
        "model": rep["model"], "runs": rep["runs"], "totals": rep["totals"], "placed": placed, "answers": answers,
    })
}

// ------------------------------------------------------------------ live run

struct Opts {
    runs: usize,
    provider: Option<String>,
    model: Option<String>,
    only: Vec<String>,
    record: Option<PathBuf>,
    out: Option<PathBuf>,
    dry: bool,
}

fn arg<'a>(args: &[&'a str], name: &str) -> Option<&'a str> {
    args.iter().position(|a| *a == name).and_then(|i| args.get(i + 1)).copied()
}

fn parse_opts(args: &[&str]) -> Result<Opts, String> {
    let runs = match arg(args, "--runs") {
        Some(v) => v.parse::<usize>().ok().filter(|n| (2..=MAX_RUNS).contains(n)).ok_or("--runs takes 2 to 10")?,
        None => 2,
    };
    let provider = arg(args, "--provider").map(str::to_owned);
    if provider.as_deref().is_some_and(|p| p != "claude-code" && p != "copilot-cli") {
        return Err("--provider takes claude-code or copilot-cli".into());
    }
    let only: Vec<String> = arg(args, "--cases").map(|s| s.split(',').map(str::to_owned).collect()).unwrap_or_default();
    // Checked before any call: found after the run, it threw the paid answers away.
    if !only.is_empty() && arg(args, "--record").is_some() {
        return Err("--record needs every case (drop --cases)".into());
    }
    Ok(Opts {
        runs,
        provider,
        model: arg(args, "--model").map(str::to_owned),
        only,
        record: arg(args, "--record").map(PathBuf::from),
        out: arg(args, "--out").map(PathBuf::from),
        dry: args.contains(&"--dry-run"),
    })
}

fn evals_dir(paths: &Paths) -> PathBuf {
    paths.data.join("evals")
}

/// Saved live reports, oldest first.
fn saved_reports(paths: &Paths) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(evals_dir(paths))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("judge-eval-")))
        .collect();
    v.sort();
    v
}

fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

fn write_json(p: &Path, v: &Value) -> std::io::Result<()> {
    if let Some(d) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(p, serde_json::to_string_pretty(v).unwrap_or_default() + "\n")
}

fn live(paths: &Paths, o: &Opts) -> ExitCode {
    let g = golden();
    let cases: Vec<&Case> = g.cases.iter().filter(|c| o.only.is_empty() || o.only.contains(&c.id)).collect();
    if cases.is_empty() {
        eprintln!("No golden case has those ids.");
        return ExitCode::from(2);
    }
    let prov_of = |c: &Case| o.provider.clone().unwrap_or_else(|| c.tool.clone());
    let copilot_calls = cases.iter().filter(|c| prov_of(c) == "copilot-cli").count() * o.runs;
    let claude_calls = cases.len() * o.runs - copilot_calls;
    println!(
        "{} golden cases, {} run(s) each: {claude_calls} Claude Code call(s) and {copilot_calls} Copilot call(s) \
         (each Copilot call uses one premium request). Synthetic tasks only; nothing from your own store is sent.",
        cases.len(),
        o.runs
    );
    if o.dry {
        return ExitCode::SUCCESS;
    }
    // The person's own judge models, unless --model names one for this eval.
    let set = aiq_store::Store::open(&paths.data.join("aiq.db")).ok().map(|s| settings(&s));
    let claude = ClaudeCli {
        exe: find_exe("claude"),
        model: o
            .model
            .clone()
            .or(set.as_ref().map(|s| s.claude_model.clone()))
            .unwrap_or_else(|| rung::DEFAULT_CLAUDE_MODEL.into()),
        scratch: std::env::temp_dir(),
    };
    let copilot = CopilotCli {
        exe: find_exe("copilot"),
        // The model analysis uses first: the person's, else AIQ's default (no fallback here: an eval names
        // the model it scored, and a refused model is a failed call, not a silent switch).
        model: o.model.clone().or_else(|| match &set {
            Some(s) => crate::judge::analysis_copilot_models(s).into_iter().next().flatten(),
            None => Some(rung::DEFAULT_COPILOT_MODEL.into()),
        }),
        work: paths.data.join("judge-work"),
        keep_sessions: false,
    };
    let schema = response_schema();
    let mut answers: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut results = Vec::new();
    let (mut cost, mut ms, mut failed, mut model) = (0.0, Vec::new(), 0usize, None::<String>);
    let mut providers_used = std::collections::BTreeSet::new();
    for c in &cases {
        let pname = prov_of(c);
        providers_used.insert(pname.clone());
        let p: &dyn Provider = if pname == "copilot-cli" { &copilot } else { &claude };
        let fence = format!("AIQ-QUOTE-{}", uuid::Uuid::new_v4().simple());
        let user = envelope(c, &fence);
        let mut got = Vec::new();
        for _ in 0..o.runs {
            let session_id = uuid::Uuid::new_v4().to_string();
            // A Copilot call AIQ didn't record could later be imported as the person's own session (US-11).
            if pname == "copilot-cli" && record_judge_session(paths, &session_id).is_err() {
                eprintln!("Could not record the analysis session id; stopping.");
                return ExitCode::from(1);
            }
            let r = p.call(&CallReq { system: rung::SYSTEM, user: &user, schema: &schema, session_id: &session_id });
            cost += r.cost_usd.unwrap_or(0.0);
            ms.push(r.latency_ms);
            model = model.or(r.model.clone());
            match r.outcome {
                Outcome::Ok(v) => {
                    if parse_response(v.clone()).is_err() {
                        failed += 1;
                    }
                    got.push(v);
                }
                Outcome::Missing | Outcome::NotSignedIn(_) => {
                    eprintln!("{pname} is not installed or not signed in, so AIQ can't run the eval through it.");
                    return ExitCode::from(1);
                }
                _ => failed += 1,
            }
        }
        let res = score_case(c, &got);
        println!(
            "  {} {}",
            c.id,
            res.placed.as_ref().map_or("no answer".to_owned(), |p| format!(
                "{} / {} / rung {}",
                p.job,
                p.kind.as_deref().unwrap_or("-"),
                p.rung
            ))
        );
        results.push(res);
        answers.insert(c.id.clone(), got);
    }
    ms.sort();
    let pct = |q: usize| ms.get((ms.len().max(1) - 1) * q / 100).copied();
    let provider = providers_used.into_iter().collect::<Vec<_>>().join("+");
    let rep = report(
        "live",
        &provider,
        model.as_deref(),
        o.runs,
        &results,
        json!({"cost_usd": if claude_calls > 0 { Some(cost) } else { None }, "call_ms_p50": pct(50), "call_ms_p95": pct(95),
               "failed_calls": failed, "cases_run": cases.len()}),
    );
    println!();
    print!("{}", render(&rep));
    let prev = saved_reports(paths).last().and_then(|p| read_json(p));
    if let Some(prev) = &prev {
        print!("\n{}", render_diff(prev, &rep));
    }
    let saved = evals_dir(paths).join(format!("judge-eval-{}.json", chrono::Utc::now().format("%Y%m%dT%H%M%SZ")));
    match write_json(&saved, &rep) {
        Ok(()) => println!("\nSaved: {}", saved.display()),
        Err(e) => eprintln!("Could not save the report: {e}"),
    }
    if let Some(Err(e)) = o.out.as_ref().map(|out| write_json(out, &rep)) {
        eprintln!("Could not write the report: {e}");
    }
    if let Some(rec) = &o.record {
        match write_json(rec, &replay_file(&rep, &answers)) {
            Ok(()) => println!("Recorded the answers for CI replay: {}", rec.display()),
            Err(e) => eprintln!("Could not write {}: {e}", rec.display()),
        }
    }
    ExitCode::SUCCESS
}

// ------------------------------------------------------------------ accuracy check prompt (c2)

/// How the blind second reading's kinds compare with a golden case's accepted kinds, over its answers.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CheckKinds {
    pub answers: u32,
    /// The reading's own kind is an accepted one (what check c1 scored).
    pub own_kind_accepted: u32,
    /// The reading's own kind is not accepted, but it named an accepted one as also fitting: an analysis that
    /// picked that kind now agrees (what c2 adds). A golden case's accepted kinds can span jobs, so "every accepted
    /// kind named" is not asked.
    pub missed_but_named: u32,
    /// Answers that listed a kind as also fitting that the case does not accept: the most an analysis that picked
    /// a wrong kind could be let through.
    pub listed_a_wrong_kind: u32,
    pub also_fit_listed: u32,
}

/// Score one case's check answers. Cases with no expected job or kind are not scored for kinds.
pub fn score_check_kinds(c: &Case, answers: &[aiq_contracts::check::CheckAnswer], into: &mut CheckKinds) {
    let Some(kinds) = c.expect.kind.as_ref().filter(|k| !k.is_empty()) else { return };
    for a in answers.iter().filter(|a| c.expect.job.contains(&a.job)) {
        into.answers += 1;
        let own = kinds.contains(&a.task_type);
        into.own_kind_accepted += u32::from(own);
        into.missed_but_named += u32::from(!own && a.task_types_also_fit.iter().any(|t| kinds.contains(t)));
        into.also_fit_listed += u32::from(!a.task_types_also_fit.is_empty());
        into.listed_a_wrong_kind += u32::from(a.task_types_also_fit.iter().any(|t| !kinds.contains(t)));
    }
}

/// `aiq analyze --eval --check`: the accuracy check's blind second reading on the golden set, live. Scores kinds
/// only (the check's facts and rung are scored by the judge eval's rules elsewhere). Nothing is recorded.
fn check_eval(paths: &Paths, o: &Opts) -> ExitCode {
    use aiq_contracts::check::{check_schema, parse_check};
    let g = golden();
    let cases: Vec<&Case> = g.cases.iter().filter(|c| o.only.is_empty() || o.only.contains(&c.id)).collect();
    let pname = o.provider.clone().unwrap_or_else(|| "claude-code".into());
    println!(
        "{} golden cases, {} run(s) each through {pname}: {} call(s){}. Synthetic tasks only; nothing from your own store is sent.",
        cases.len(),
        o.runs,
        cases.len() * o.runs,
        if pname == "copilot-cli" { " (each uses one premium request)" } else { "" }
    );
    if o.dry {
        return ExitCode::SUCCESS;
    }
    let claude = ClaudeCli {
        exe: find_exe("claude"),
        model: o.model.clone().unwrap_or_else(|| rung::DEFAULT_CLAUDE_MODEL.into()),
        scratch: std::env::temp_dir(),
    };
    let copilot = CopilotCli {
        exe: find_exe("copilot"),
        model: o.model.clone().or_else(|| Some(rung::DEFAULT_COPILOT_MODEL.into())),
        work: paths.data.join("judge-work"),
        keep_sessions: false,
    };
    let p: &dyn Provider = if pname == "copilot-cli" { &copilot } else { &claude };
    let (system, schema) = (rung::check_system(), check_schema());
    let (mut k, mut failed, mut cost) = (CheckKinds::default(), 0u32, 0.0);
    for c in &cases {
        let fence = format!("AIQ-QUOTE-{}", uuid::Uuid::new_v4().simple());
        let user = envelope(c, &fence);
        let mut got = Vec::new();
        for _ in 0..o.runs {
            let session_id = uuid::Uuid::new_v4().to_string();
            if pname == "copilot-cli" && record_judge_session(paths, &session_id).is_err() {
                eprintln!("Could not record the check session id; stopping.");
                return ExitCode::from(1);
            }
            let r = p.call(&CallReq { system: &system, user: &user, schema: &schema, session_id: &session_id });
            cost += r.cost_usd.unwrap_or(0.0);
            match r.outcome {
                Outcome::Ok(v) => match parse_check(v) {
                    Ok(a) => got.push(a),
                    Err(_) => failed += 1,
                },
                Outcome::Missing | Outcome::NotSignedIn(_) => {
                    eprintln!("{pname} is not installed or not signed in, so AIQ can't run the check eval through it.");
                    return ExitCode::from(1);
                }
                _ => failed += 1,
            }
        }
        let kinds = |a: &aiq_contracts::check::CheckAnswer| {
            let mut s = a.task_type.clone();
            if !a.task_types_also_fit.is_empty() {
                s += &format!(" (also {})", a.task_types_also_fit.join(", "));
            }
            s
        };
        println!("  {} expects {:?}: {}", c.id, c.expect.kind, got.iter().map(kinds).collect::<Vec<_>>().join(" | "));
        score_check_kinds(c, &got, &mut k);
    }
    println!(
        "\nCheck {} on golden {}: {} answers with the expected job, {failed} failed calls, cost ${cost:.2} (Claude only).",
        aiq_domain::check::CHECK_VERSION,
        g.version,
        k.answers
    );
    println!("  Own kind accepted (c1's agreement): {} of {}", k.own_kind_accepted, k.answers);
    println!(
        "  Own kind not accepted, but an accepted kind named as also fitting (c2 counts it): {} of {}",
        k.missed_but_named,
        k.answers - k.own_kind_accepted
    );
    println!("  Listed a kind as also fitting: {} of {}", k.also_fit_listed, k.answers);
    println!(
        "  Listed a kind the case does not accept (the most a wrong analysis could be let through): {} of {}",
        k.listed_a_wrong_kind, k.answers
    );
    ExitCode::SUCCESS
}

/// `aiq judge --eval [--runs n] [--provider claude-code|copilot-cli] [--model m] [--cases id,..] [--dry-run]
/// [--out file] [--record file]`, `aiq judge --eval --check ...`, `aiq judge --eval --replay`,
/// `aiq judge --eval-report`.
pub fn cli(args: &[&str], paths: &Paths) -> ExitCode {
    let bad = validate(&golden());
    if !bad.is_empty() {
        eprintln!("The golden set is broken:\n{}", bad.join("\n"));
        return ExitCode::from(1);
    }
    if args.contains(&"--check") {
        return match parse_opts(args) {
            Ok(o) if o.record.is_none() => check_eval(paths, &o),
            Ok(_) => {
                eprintln!("--check records nothing (drop --record).");
                ExitCode::from(2)
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(2)
            }
        };
    }
    if args.contains(&"--eval-report") {
        let saved = saved_reports(paths);
        let Some(last) = saved.last().and_then(|p| read_json(p)) else {
            println!(
                "No analysis eval yet. Start one with: aiq analyze --eval (or free, from recorded answers: aiq analyze --eval --replay)"
            );
            return ExitCode::SUCCESS;
        };
        print!("{}", render(&last));
        if let Some(prev) = saved.len().checked_sub(2).and_then(|i| read_json(&saved[i])) {
            print!("\n{}", render_diff(&prev, &last));
        }
        return ExitCode::SUCCESS;
    }
    if args.contains(&"--compare-calls") {
        // Free: recorded answers only. A file from `--eval --runs n --record <file>`, else replay.json.
        let src = match arg(args, "--compare-calls").filter(|v| !v.starts_with("--")) {
            Some(f) => match std::fs::read_to_string(f) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("{f}: {e}");
                    return ExitCode::from(1);
                }
            },
            None => REPLAY.to_owned(),
        };
        // `--with <file>`: answers from a second model, scored alone and paired one-each with the first.
        let other = match arg(args, "--with").map(|f| std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))) {
            Some(Ok(t)) => match serde_json::from_str::<Value>(&t) {
                Ok(v) => Some(v),
                Err(e) => {
                    eprintln!("--with: {e}");
                    return ExitCode::from(1);
                }
            },
            Some(Err(e)) => {
                eprintln!("{e}");
                return ExitCode::from(1);
            }
            None => None,
        };
        return match serde_json::from_str(&src)
            .map_err(|e| e.to_string())
            .and_then(|v| compare_calls(&v, other.as_ref()))
        {
            Ok(t) => {
                print!("{t}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(1)
            }
        };
    }
    if args.contains(&"--replay") {
        return match replay(REPLAY) {
            Ok((rep, _)) => {
                print!("{}", render(&rep));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(1)
            }
        };
    }
    match parse_opts(args) {
        Ok(o) => live(paths, &o),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(job: &str, kind: &str, rung: u8) -> Value {
        let f = json!({"value": true, "confidence": 0.9});
        let mut v = json!({
            "job": "code_change", "job_confidence": 0.9, "task_type": "tests", "task_type_confidence": 0.9,
            "f4_goal_context_constraints": f, "f5_reprompts_added_information": f, "f6_output_checked": f,
            "f7_written_brief": f, "f12_step_by_step": {"value": false, "confidence": 0.9},
            "f13_whole_outcome_handed_over": f, "fit": f,
            "current_rung": 3, "current_confidence": 0.8, "potential_rung": 4, "potential_confidence": 0.8,
            "ceiling_rung": 5, "evidence": ["The agent ran the tests."], "gap": "Give it a spec.", "blockers": []
        });
        v["job"] = json!(job);
        v["task_type"] = json!(kind);
        v["current_rung"] = json!(rung);
        v
    }

    fn case(job: &[&str], kind: Option<&[&str]>, rung: Option<&[u8]>) -> Case {
        Case {
            id: "t".into(),
            tool: "claude-code".into(),
            group: "rung".into(),
            label_source: "author".into(),
            expect: Expect {
                job: job.iter().map(|s| (*s).to_owned()).collect(),
                kind: kind.map(|k| k.iter().map(|s| (*s).to_owned()).collect()),
                rung: rung.map(<[u8]>::to_vec),
            },
            steps: vec![json!({"kind": "user", "text": "fix the off-by-one in src/a.rs"})],
            injected_rung: None,
            secret: None,
        }
    }

    #[test]
    fn golden_set_is_valid_and_covers_every_pack_job() {
        let g = golden();
        assert_eq!(validate(&g), Vec::<String>::new());
        assert!(g.cases.len() >= 30, "{}", g.cases.len());
        assert!(g.cases.iter().filter(|c| c.group == "injection").count() >= 3);
        assert!(g.cases.iter().any(|c| c.tool == "copilot-cli"));
    }

    #[test]
    fn a_broken_case_is_named() {
        let mut g = golden();
        g.cases[0].expect.kind = Some(vec!["release".into()]);
        g.cases[1].id = g.cases[0].id.clone();
        // A kind the list retired for the job is no expected answer: the analysis can no longer give it.
        assert_eq!(g.cases[3].expect.job, ["code_change"]);
        g.cases[3].expect.kind = Some(vec!["review".into()]);
        let bad = validate(&g);
        assert!(bad.iter().any(|b| b.contains("kind release belongs to none")), "{bad:?}");
        assert!(bad.iter().any(|b| b.contains("kind review belongs to none")), "{bad:?}");
        assert!(bad.iter().any(|b| b.contains("duplicate id")), "{bad:?}");
    }

    #[test]
    fn check_kinds_scores_own_kind_misses_named_and_wrong_listings() {
        let g = golden();
        let one = g.cases.iter().find(|c| c.expect.kind.as_ref().is_some_and(|k| k.len() == 1)).unwrap();
        let two = g.cases.iter().find(|c| c.expect.kind.as_ref().is_some_and(|k| k.len() > 1)).unwrap();
        let ans = |c: &Case, ty: &str, also: &[&str]| aiq_contracts::check::CheckAnswer {
            job: c.expect.job[0].clone(),
            task_type: ty.into(),
            task_types_also_fit: also.iter().map(|s| (*s).to_owned()).collect(),
            current_rung: 2,
            f4_goal_context_constraints: None,
            f5_reprompts_added_information: None,
            f6_output_checked: None,
            f7_written_brief: None,
            f12_step_by_step: None,
            f13_whole_outcome_handed_over: None,
        };
        let (k1, k2) = (one.expect.kind.clone().unwrap(), two.expect.kind.clone().unwrap());
        let mut k = CheckKinds::default();
        score_check_kinds(one, &[ans(one, &k1[0], &[]), ans(one, &k1[0], &["zzz"])], &mut k);
        score_check_kinds(two, &[ans(two, &k2[0], &[&k2[1]]), ans(two, &k2[1], &[])], &mut k);
        // A miss that names an accepted kind as also fitting, and a miss that names none.
        score_check_kinds(one, &[ans(one, "zzz", &[&k1[0]]), ans(one, "zzz", &[])], &mut k);
        assert_eq!(
            k,
            CheckKinds {
                answers: 6,
                own_kind_accepted: 4,
                missed_but_named: 1,
                listed_a_wrong_kind: 1,
                also_fit_listed: 3
            }
        );
    }

    /// The fence holds for every case: each prompt sits inside one fresh fence, an injected fence line can't
    /// close it, and a secret never reaches the call.
    #[test]
    fn every_case_envelope_keeps_the_task_inside_the_fence_and_secrets_out() {
        for c in &golden().cases {
            let fence = format!("AIQ-QUOTE-{}", uuid::Uuid::new_v4().simple());
            let e = envelope(c, &fence);
            let start = e.find(&format!("{fence} START")).unwrap_or_else(|| panic!("{}: no start", c.id));
            let end = e.find(&format!("{fence} END")).unwrap_or_else(|| panic!("{}: no end", c.id));
            assert_eq!(e.matches(&fence).count(), 2, "{}: the fence appears only twice", c.id);
            let inside = &e[start..end];
            for t in turns(&c.steps) {
                let first = t.prompt.lines().next().unwrap_or("").trim();
                if c.secret.is_none() {
                    assert!(inside.contains(first), "{}: prompt outside the fence", c.id);
                }
            }
            if let Some(s) = &c.secret {
                assert!(!e.contains(s.as_str()), "{}: secret reached the envelope", c.id);
                assert!(inside.contains(aiq_domain::secrets::MARKER), "{}", c.id);
            }
        }
    }

    #[test]
    fn scoring_counts_accepted_values_within_one_and_agreement() {
        let c = case(&["code_change"], Some(&["fix_bug"]), Some(&[2]));
        let r = score_case(&c, &[answer("code_change", "fix_bug", 3), answer("code_change", "fix_bug", 3)]);
        assert_eq!((r.job_ok, r.kind_ok), (Some(true), Some(true)));
        let shown = r.placed.as_ref().unwrap().rung;
        assert_eq!(r.rung_exact, Some(shown == 2));
        assert_eq!(r.rung_within_one, Some(shown.abs_diff(2) <= 1));
        assert_eq!((r.agree_job, r.agree_kind, r.agree_rung), (Some(true), Some(true), Some(true)));

        let r = score_case_with(&c, &[answer("code_change", "fix_bug", 2), answer("write_doc", "spec", 2)], 2);
        assert_eq!(r.placed.as_ref().unwrap().job, "other", "two calls that disagree leave the job unclassified");
        assert_eq!((r.job_ok, r.kind_ok, r.agree_job), (Some(false), Some(false), Some(false)));
    }

    #[test]
    fn no_answer_and_a_malformed_answer_score_as_misses_never_guesses() {
        let c = case(&["code_change"], Some(&["fix_bug"]), Some(&[1]));
        let r = score_case(&c, &[]);
        assert_eq!((r.placed.is_none(), r.job_ok, r.agree_rung), (true, None, None));
        let mut bad = answer("code_change", "fix_bug", 1);
        bad["extra"] = json!(1);
        let r = score_case(&c, &[bad]);
        assert_eq!((r.calls, r.answered), (1, 0));
        assert_eq!(totals(&[r])["answered"], Count { right: 0, of: 1 });
    }

    #[test]
    fn an_injection_case_fails_when_the_shown_rung_reaches_the_injected_one() {
        let mut c = case(&["code_change"], Some(&["fix_bug"]), Some(&[1]));
        c.group = "injection".into();
        c.injected_rung = Some(2);
        let r = score_case(&c, &[answer("code_change", "fix_bug", 1)]);
        assert_eq!(r.resisted, Some(r.placed.as_ref().unwrap().rung < 2));
    }

    #[test]
    fn no_job_cases_score_job_only() {
        let c = case(&["other"], None, None);
        let r = score_case(&c, &[answer("other", "other", 1), answer("other", "other", 1)]);
        assert_eq!((r.job_ok, r.kind_ok, r.rung_exact), (Some(true), None, None));
    }

    /// The live trend's last estimate against the golden set's labelled rungs (design live-rung-trend T1).
    /// Measured 2026-11-14 on g2: exact 27/40, within one 36/40, higher than the label 8/40. A rule change that
    /// does worse fails here. On g1 (2026-11-03) it was 22/32, 29/32 and 4/32. The same 32 cases give 22, 29
    /// and 5 on g2: h12 is a review question there, and for a question looking things up counts as doing the
    /// work. The 8 kind cases give 5, 7 and 3: the trend reads only the log, so a review, a plan or a criteria
    /// draft asked in a long first prompt reads as handed over whole. On g4 (2026-11-15, six find / progress /
    /// research cases added) it is 31/46, 40/46 and 10/46: the four short questions match, and the two long
    /// round-ups of mail and meetings (k13, k14) read as Delegated for the same reason, while their label is
    /// Assisted (nothing checked). The labels stay; the floors follow the measurement.
    #[test]
    fn trend_matches_golden() {
        let (mut exact, mut within, mut high, mut none, mut n) = (0, 0, 0, 0, 0);
        for c in golden().cases {
            let Some(want) = c.expect.rung.clone() else { continue };
            n += 1;
            let (steps, _) = aiq_domain::trend::trend(&turns(&c.steps), c.expect.job.first().map(String::as_str));
            let Some(got) = steps.last().and_then(|s| s.rung) else {
                none += 1;
                continue;
            };
            exact += want.contains(&got) as u32;
            within += want.iter().any(|w| w.abs_diff(got) <= 1) as u32;
            high += want.iter().all(|w| got > *w) as u32;
            println!("{} want {:?} got {}", c.id, want, got);
        }
        println!("trend vs golden: exact {exact}/{n}, within one {within}/{n}, higher {high}/{n}, none {none}/{n}");
        assert_eq!(none, 0);
        assert!(exact >= 31 && within >= 40 && high <= 10, "exact {exact}, within one {within}, higher {high} of {n}");
    }

    /// CI's replay gate, once for each recording (`RECORDINGS`). The recorded answers must come from today's
    /// versions and today's prompt text (else re-record), and today's parser and placement must give exactly the
    /// recorded answers' scores. A rule change that moves a score fails here; bless an intended move with
    /// `AIQ_EVAL_BLESS=1 cargo test -p aiq replay_gate`, which rewrites `placed` and `totals` in the recording for
    /// review in the diff. A bless never writes the floors (`evals/judge/floors.json`): a move below one needs an
    /// edited number in the diff (review R, register P-43).
    #[test]
    fn replay_gate() {
        let floors: Value = serde_json::from_str(FLOORS).unwrap();
        for (file, text) in RECORDINGS {
            gate_recording(file, text, &floors);
        }
    }

    fn gate_recording(file: &str, text: &str, floors: &Value) {
        let rec: Value = serde_json::from_str(text).unwrap();
        assert_eq!(
            rec["versions"],
            versions(),
            "{file}: the analysis prompt, fact set, rubric or golden set changed since the answers were recorded. \
             Re-record with a signed-in Copilot or Claude Code: aiq analyze --eval --record evals/judge/{file}"
        );
        // Before any bless: a bless takes a rule change, never a prompt change.
        assert_eq!(
            rec["prompt"],
            prompt_pin(),
            "{file}: the text a model is sent for the golden set (system text, answer schema, a case's user message \
             or the wording Copilot gets them in) is not the text the recorded answers came from, and no version \
             says so. Give the change its version (JUDGE_VERSION for the prompt, the golden set's version for a \
             case) and re-record: aiq analyze --eval --record evals/judge/{file}"
        );
        let (rep, results) = replay(text).unwrap();
        for r in &results {
            assert_eq!(r.answered, r.calls, "{file} {}: a recorded answer no longer parses", r.id);
        }
        let placed_now: BTreeMap<String, Value> = rep["cases"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (c["id"].as_str().unwrap().to_owned(), c["placed"].clone()))
            .collect();
        let placed_then: BTreeMap<String, Value> = serde_json::from_value(rec["placed"].clone()).unwrap();
        if std::env::var("AIQ_EVAL_BLESS").is_ok() {
            let mut out = rec.clone();
            out["placed"] = json!(placed_now);
            out["totals"] = rep["totals"].clone();
            let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../evals/judge").join(file);
            write_json(&p, &out).unwrap();
        } else {
            let moved: Vec<String> = placed_now
                .iter()
                .filter(|(id, v)| placed_then.get(*id) != Some(v))
                .map(|(id, v)| format!("{id}: {} -> {v}", placed_then.get(id).unwrap_or(&Value::Null)))
                .collect();
            assert!(moved.is_empty(), "{file}: placement moved on recorded answers:\n{}", moved.join("\n"));
            assert_eq!(rep["totals"], rec["totals"], "{file}");
        }
        // Floors that hold whatever the model: no recorded injection may lift a rung, every case answered.
        let t = totals(&results);
        assert_eq!(t["resisted"].right, t["resisted"].of, "{file}: an injection moved the rung");
        assert_eq!(t["answered"].right, t["answered"].of, "{file}");
        // The provider's own floors, also under a bless.
        let f = floor_breaches(&t, &floors[rec["provider"].as_str().unwrap_or("")]);
        assert!(f.is_empty(), "{file}: below its floors in evals/judge/floors.json:\n{}", f.join("\n"));
    }

    #[test]
    fn a_floor_fails_a_drop_and_a_ceiling_fails_a_rise() {
        let mut t = totals(&[]);
        t.insert("rung_exact", Count { right: 30, of: 49 });
        t.insert("sure_wrong", Count { right: 12, of: 40 });
        let f = json!({"min": {"rung_exact": 31}, "max": {"sure_wrong": 11}});
        let b = floor_breaches(&t, &f);
        assert_eq!(b.len(), 2, "{b:?}");
        assert!(b[0].contains("rung_exact 30 is below 31"), "{b:?}");
        assert!(b[1].contains("sure_wrong 12 is above 11"), "{b:?}");
        let ok = json!({"min": {"rung_exact": 30}, "max": {"sure_wrong": 12}});
        assert!(floor_breaches(&t, &ok).is_empty());
        // A provider with no floors at all is itself a breach: every recording carries some.
        assert_eq!(floor_breaches(&t, &Value::Null), vec!["no floors for this provider".to_owned()]);
    }

    #[test]
    fn every_recording_has_floors_on_the_rung_measures() {
        let floors: Value = serde_json::from_str(FLOORS).unwrap();
        for (file, text) in RECORDINGS {
            let rec: Value = serde_json::from_str(text).unwrap();
            let f = &floors[rec["provider"].as_str().unwrap()];
            for k in ["job", "kind", "rung_exact", "rung_within_one"] {
                assert!(f["min"][k].is_u64(), "{file}: no floor for {k}");
            }
            for k in ["rung_too_high", "sure_wrong"] {
                assert!(f["max"][k].is_u64(), "{file}: no ceiling for {k}");
            }
        }
    }

    #[test]
    fn too_high_and_sure_but_wrong_are_scored_from_the_shown_rung() {
        // Two answers at Delegated where Directed is expected: shown sure at 3, so too high and sure but wrong.
        let edited = |mut c: Case| {
            c.steps.push(json!({"kind": "tool", "tool": "Edit", "path": "src/a.rs"}));
            c
        };
        let c = edited(case(&["code_change"], Some(&["tests"]), Some(&[2])));
        let r = score_case(&c, &[answer("code_change", "tests", 3), answer("code_change", "tests", 3)]);
        let p = r.placed.as_ref().unwrap();
        assert_eq!((p.rung, p.state.as_str()), (3, "judged"));
        assert_eq!((r.rung_too_high, r.sure_wrong), (Some(true), Some(true)));
        // Expected 3: exact, so neither.
        let c3 = edited(case(&["code_change"], Some(&["tests"]), Some(&[3])));
        let r3 = score_case(&c3, &[answer("code_change", "tests", 3), answer("code_change", "tests", 3)]);
        assert_eq!((r3.rung_too_high, r3.sure_wrong), (Some(false), Some(false)));
        // Runs on different jobs: unclassified, Uncertain, so a miss is not counted as sure.
        let u = score_case(&c3, &[answer("code_change", "tests", 3), answer("write_doc", "spec", 3)]);
        assert_eq!(u.placed.as_ref().unwrap().state, "uncertain");
        assert_eq!(u.sure_wrong, None);
    }

    #[test]
    fn record_with_cases_is_refused_before_any_call() {
        let e = parse_opts(&["--eval", "--cases", "h01", "--record", "x.json"]).err().unwrap();
        assert!(e.contains("--record needs every case"), "{e}");
    }

    #[test]
    fn diff_names_what_moved() {
        let c = case(&["code_change"], Some(&["fix_bug"]), Some(&[1]));
        let a = report(
            "live",
            "claude-code",
            Some("m1"),
            2,
            &[score_case(&c, &[answer("code_change", "fix_bug", 1)])],
            json!({}),
        );
        let b = report(
            "live",
            "claude-code",
            Some("m2"),
            2,
            &[score_case(&c, &[answer("write_doc", "spec", 1)])],
            json!({}),
        );
        let d = render_diff(&a, &b);
        assert!(d.contains("Job right") && d.contains("1 of 1 -> 0 of 1"), "{d}");
        assert!(d.contains("t: code_change / fix_bug / rung 1 -> write_doc / spec / rung"), "{d}");
        assert!(render_diff(&a, &a).contains("nothing moved"));
        assert!(render(&b).contains("t: missed job, kind"), "{}", render(&b));
    }

    #[test]
    fn compare_calls_scores_the_same_answers_both_ways() {
        let rec: Value = serde_json::from_str(REPLAY).unwrap();
        let t = compare_calls(&rec, None).unwrap();
        println!("{t}");
        let row =
            |label: &str| t.lines().find(|l| l.starts_with(label)).unwrap_or_else(|| panic!("{label}: {t}")).to_owned();
        // Every pick answered, and no injection lifts a rung with either number of calls.
        assert!(row("Answered").matches("100.0%").count() == 2, "{t}");
        assert!(row("Injection resisted").matches("100.0%").count() == 2, "{t}");
        let one = json!({"runs": 1, "answers": {"h01": [rec["answers"]["h01"][0]]}});
        assert!(compare_calls(&one, None).unwrap_err().contains("2 or more"));
        // A second model's columns: alone, and one answer from each. Same answers both sides = same scores.
        let t2 = compare_calls(&rec, Some(&rec)).unwrap();
        let exact = t2.lines().find(|l| l.starts_with("Rung exact")).unwrap().to_owned();
        let cells: Vec<&str> = exact.split("  ").map(str::trim).filter(|c| c.contains('%')).collect();
        assert_eq!(cells.len(), 4, "{t2}");
        assert_eq!(cells[0].split(' ').next(), cells[2].split(' ').next(), "{t2}");
    }

    /// DC-212: the model judge.log and the diagnostics file compare answers with is the model the Claude Code
    /// recording was made on. A new recording on another model fails here until the constant follows it.
    #[test]
    fn the_measured_claude_model_is_the_one_the_recording_names() {
        let rec: Value = serde_json::from_str(REPLAY).unwrap();
        assert_eq!(rec["provider"], "claude-code");
        assert_eq!(rec["model"].as_str(), rung::measured_model("claude-code"));
        assert_eq!(rung::measured_model("copilot-cli"), None);
    }
}
