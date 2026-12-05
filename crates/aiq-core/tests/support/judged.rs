//! A judged task as the analysis stores it, shared by the tip tests (`next_rung.rs`, `tip_conservation.rs`).
use aiq_store::JudgmentRow;

/// A Delegated task where the person ran the checks: the type coaches the step-3 moves.
const FACTS: &str = r#"{"F1":{"value":true,"confidence":1.0,"source":"log","disputed":false},
 "F4":{"value":true,"confidence":0.9,"source":"model","disputed":false},
 "F5":{"value":true,"confidence":0.9,"source":"model","disputed":false},
 "F6":{"value":true,"confidence":0.9,"source":"model","disputed":false},
 "F7":{"value":false,"confidence":0.9,"source":"model","disputed":false},
 "F8":{"value":false,"confidence":1.0,"source":"log","disputed":false},
 "F12":{"value":false,"confidence":0.9,"source":"model","disputed":false},
 "F13":{"value":true,"confidence":0.9,"source":"model","disputed":false},
 "fit":{"value":true,"confidence":0.9,"source":"model","disputed":false},
 "F3":{"value":"person","source":"log"}}"#;

pub fn judgment(task_id: &str, task_type: &str) -> JudgmentRow {
    JudgmentRow {
        judgment_id: format!("j-{task_id}"),
        task_id: task_id.into(),
        origin: "live".into(),
        provider: "copilot-cli".into(),
        model: None,
        judged_utc_ms: 1,
        job: "code_change".into(),
        job_confidence: 0.9,
        model_rung: 3,
        current_rung: 3,
        current_confidence: 0.85,
        potential_rung: 4,
        potential_confidence: 0.85,
        ceiling_rung: 5,
        state: "judged".into(),
        coachable: true,
        facts: FACTS.into(),
        evidence: r#"["The agent wrote the tests."]"#.into(),
        gap: "Give it a brief.".into(),
        blockers: "[]".into(),
        placement: "[]".into(),
        read: r#"{"prompts":1,"reprompts":0,"corrections":0}"#.into(),
        call_ids: "[]".into(),
        fact_set_version: "fs1".into(),
        rubric_version: "r1".into(),
        judge_version: "j2".into(),
        task_type: Some(task_type.into()),
        task_type_confidence: Some(0.9),
    }
}
