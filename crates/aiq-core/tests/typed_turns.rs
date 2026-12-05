//! The typed-turn library (DC-164, step 3): every shape of text that reached AIQ as a prompt, typed or not, with the
//! answer `automated::not_typed` must give, run on every build. Before it, each rule was tested only on the one case
//! that found it, so nothing showed what the rules missed or whether a new rule broke an older case.
//!
//! The rows live in `evals/typed-turns/corpus.jsonl` (README there). `expect` is what AIQ answers today; `should` is
//! the right answer. A row where they differ is a known gap: listed, counted, and held, so the day a fix closes it this
//! test fails until `expect` is moved to `should`, and a fix that opens a new miss fails at once.
//! All texts are made up in the shape of what was seen; none is a person's prompt.
use aiq_domain::automated::{NotTyped, PromptFacts, not_typed, person_words};
use serde_json::Value;

const CORPUS: &str = include_str!("../../../evals/typed-turns/corpus.jsonl");

fn rows() -> Vec<Value> {
    CORPUS.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).expect("a JSON row")).collect()
}

fn answer(r: &Value) -> &'static str {
    let text = r["text"].as_str();
    let facts = PromptFacts {
        text,
        chars: text.map_or(0, |t| t.chars().count()),
        pasted: r["pasted"].as_bool().unwrap_or(false),
        gap_ms: r["gap_ms"].as_i64(),
        agent_session: r["agent_session"].as_bool().unwrap_or(false),
        counted_folder: r["counted_folder"].as_bool().unwrap_or(false),
        log_says_typed: r["log_says_typed"].as_bool().unwrap_or(false),
    };
    match not_typed(&facts) {
        None => "typed",
        Some(NotTyped::Tool) => "tool",
        Some(NotTyped::Envelope) => "envelope",
        Some(NotTyped::Agent) => "agent",
        Some(NotTyped::TurnEndHook) => "turn-end-hook",
    }
}

#[test]
fn every_row_gets_the_answer_it_expects() {
    let mut wrong = vec![];
    for r in rows() {
        let got = answer(&r);
        if got != r["expect"].as_str().unwrap() {
            wrong.push(format!("{}: expected {}, got {got} ({})", r["id"], r["expect"], r["from"]));
        }
        if let Some(w) = r["words"].as_str() {
            let text = r["text"].as_str().unwrap();
            assert_eq!(person_words(text).as_deref(), Some(w), "{}: the person's words", r["id"]);
        }
    }
    assert!(
        wrong.is_empty(),
        "rows answered differently (a gap closed: move `expect` to `should`):\n{}",
        wrong.join("\n")
    );
}

#[test]
fn rows_are_well_formed_and_cover_every_rule() {
    let rows = rows();
    let answers = ["typed", "tool", "envelope", "agent", "turn-end-hook"];
    let mut ids = std::collections::BTreeSet::new();
    for r in &rows {
        let id = r["id"].as_str().expect("an id");
        assert!(ids.insert(id), "{id}: ids are unique");
        assert!(r["from"].as_str().is_some_and(|f| !f.is_empty()), "{id}: says where the shape was seen");
        for k in ["expect", "should"] {
            assert!(answers.contains(&r[k].as_str().unwrap_or("")), "{id}: {k} is one of {answers:?}");
        }
        assert!(r["text"].as_str().is_some_and(|t| !t.trim().is_empty()), "{id}: has text");
    }
    for a in answers {
        assert!(rows.iter().any(|r| r["should"] == a), "no row whose right answer is {a}");
    }
    assert!(rows.iter().filter(|r| r["should"] == "typed").count() >= 10, "hard typed cases keep the rules honest");
}

/// Known gaps, counted so a change in either direction is seen. Each one is a shape the typed-turn check flagged on a
/// real store that no rule catches yet.
#[test]
fn known_gaps_are_listed() {
    let gaps: Vec<String> = rows()
        .iter()
        .filter(|r| r["expect"] != r["should"])
        .map(|r| format!("{} (today {}, should be {})", r["id"], r["expect"], r["should"]))
        .collect();
    assert_eq!(gaps.len(), 1, "known gaps changed:\n{}", gaps.join("\n"));
}
