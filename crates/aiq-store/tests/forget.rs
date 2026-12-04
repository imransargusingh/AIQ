//! "Delete this prompt" clears the words everywhere AIQ keeps them, and the delete stays standing (DC-130, review
//! finding D): the imported copy of the same session, the analysis's sentences, a synced or re-imported copy that
//! arrives later, and the change files on disk.
use aiq_store::forget::REMOVED;
use aiq_store::sync::Segment;
use aiq_store::*;
use tempfile::TempDir;

const SECRET: &str = "ship the merger plan to Dana before Friday";

fn open() -> (TempDir, Store) {
    let d = TempDir::new().unwrap();
    let s = Store::open(&d.path().join("aiq.db")).unwrap();
    (d, s)
}

fn live(s: &mut Store, id: &str, session: &str, text: &str, ts: i64) {
    s.insert_event(
        &NewEvent {
            event_id: id,
            surface: "copilot-cli",
            session,
            kind: "prompt",
            ts_utc_ms: ts,
            prompt_id: None,
            trace_id: None,
            collector_version: "0.1.0",
            prompt_chars: Some(text.len() as i64),
            payload_meta: "{}",
            text: Some(text),
            client: None,
        },
        ts,
    )
    .unwrap();
}

/// The same session as `aiq import` reads it from the tool's file: each prompt a moment after the hook saw it.
fn imported(session: &str, mtime: i64, prompts: &[(&str, i64)]) -> ImportedSession {
    ImportedSession {
        tool: "copilot-cli".into(),
        source_session_id: session.into(),
        source_mtime_ms: mtime,
        folder: "C:\\src\\shop".into(),
        started_utc_ms: Some(prompts[0].1),
        human_turns: prompts.len() as u32,
        non_interactive: None,
        template_key: None,
        outcome: "imported".into(),
        why: String::new(),
        client: None,
        events: prompts
            .iter()
            .map(|(t, ts)| ImportedEvent {
                kind: "prompt".into(),
                ts_utc_ms: Some(*ts),
                text: Some((*t).into()),
                actions: None,
                mode: None,
            })
            .collect(),
    }
}

/// An analysis of the task holding `keys`, whose model sentences quote the prompt.
fn analysis(id: &str, keys: &[&str]) -> JudgmentRow {
    JudgmentRow {
        judgment_id: id.into(),
        task_id: keys[0].into(),
        origin: "live".into(),
        provider: "copilot-cli".into(),
        model: Some("m".into()),
        judged_utc_ms: 50_000,
        job: "code_change".into(),
        job_confidence: 0.9,
        model_rung: 2,
        current_rung: 2,
        current_confidence: 0.8,
        potential_rung: 3,
        potential_confidence: 0.7,
        ceiling_rung: 5,
        state: "judged".into(),
        coachable: true,
        facts: "{}".into(),
        evidence: serde_json::json!([format!("You asked the agent to {SECRET}."), "AIQ's own note."]).to_string(),
        gap: format!("Hand the agent done criteria for '{SECRET}'."),
        blockers: serde_json::json!([format!("No access to {SECRET}")]).to_string(),
        placement: serde_json::json!(["AIQ's own note."]).to_string(),
        read: serde_json::json!({"keys": keys, "prompts": keys.len()}).to_string(),
        call_ids: "[]".into(),
        fact_set_version: "fs1".into(),
        rubric_version: "r1".into(),
        judge_version: "j1".into(),
        task_type: None,
        task_type_confidence: None,
    }
}

fn count(s: &Store, sql: &str) -> i64 {
    s.raw().query_row(sql, [], |r| r.get(0)).unwrap()
}

/// Every place the words could be, read straight from the store.
fn secret_anywhere(s: &Store) -> bool {
    let like = format!("%{}%", "merger plan");
    let q = |sql: &str| -> i64 { s.raw().query_row(sql, [&like], |r| r.get(0)).unwrap() };
    q("SELECT count(*) FROM content WHERE text LIKE ?1") > 0
        || q("SELECT count(*) FROM import_event WHERE text LIKE ?1") > 0
        || q("SELECT count(*) FROM judgment WHERE evidence LIKE ?1 OR gap LIKE ?1 OR blockers LIKE ?1") > 0
}

fn cut(s: &mut Store) -> Option<(Segment, String)> {
    let mut text = String::new();
    s.sync_export(
        10_000,
        |seg| {
            text = seg.to_jsonl("test");
            Ok(())
        },
        100,
    )
    .unwrap()
    .map(|_| (Segment::from_jsonl(&text).unwrap(), text))
}

/// One computer with a typed prompt, its imported copy, a second prompt in the same session two minutes later, and
/// an analysis of the task.
fn seeded(s: &mut Store) {
    live(s, "e1", "s1", SECRET, 10_000);
    live(s, "e2", "s1", "now add the tests", 130_000);
    s.put_import_session("r1", &imported("s1", 1, &[(SECRET, 10_400), ("now add the tests", 130_300)])).unwrap();
    s.insert_judgment(&analysis("j1", &["e1", "e2"])).unwrap();
}

#[test]
fn deleting_a_prompt_clears_its_imported_copy_and_what_the_analysis_wrote_and_nothing_else() {
    let (_d, mut s) = open();
    seeded(&mut s);
    assert!(secret_anywhere(&s));
    assert!(s.forget_content("e1").unwrap());

    assert!(!secret_anywhere(&s), "the words are gone from every table");
    assert_eq!(count(&s, "SELECT count(*) FROM event"), 2, "the prompt happened; only its words go");
    assert_eq!(count(&s, "SELECT count(*) FROM import_event"), 2, "the imported prompt still counts");
    assert_eq!(
        count(&s, "SELECT count(*) FROM import_event WHERE text = 'now add the tests'"),
        1,
        "a later prompt keeps its text"
    );
    assert_eq!(count(&s, "SELECT count(*) FROM content WHERE event_id = 'e2'"), 1);
    let (ev, gap, blockers, rung): (String, String, String, i64) = s
        .raw()
        .query_row("SELECT evidence, gap, blockers, current_rung FROM judgment", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .unwrap();
    let ev: Vec<String> = serde_json::from_str(&ev).unwrap();
    assert_eq!(ev, ["AIQ's own note.", REMOVED], "AIQ's own notes stay, then the plain reason");
    assert_eq!((gap.as_str(), blockers.as_str(), rung), ("", "[]", 2), "the rung and counts do not move");
    assert_eq!(count(&s, "SELECT count(*) FROM judgment"), 1);
    assert!(!s.forget_content("e1").unwrap(), "already deleted");
}

#[test]
fn an_analysis_of_the_imported_copy_alone_is_cleared_too() {
    let (_d, mut s) = open();
    live(&mut s, "e1", "s1", SECRET, 10_000);
    s.put_import_session("r1", &imported("s1", 1, &[(SECRET, 10_400)])).unwrap();
    s.insert_judgment(&analysis("j1", &["import:copilot-cli:s1:0"])).unwrap();
    s.forget_content("e1").unwrap();
    assert!(!secret_anywhere(&s));
}

#[test]
fn a_re_import_of_the_session_keeps_the_deleted_text_out() {
    let (_d, mut s) = open();
    seeded(&mut s);
    s.forget_content("e1").unwrap();
    // The session grew in the tool's file: `aiq import` reads it again, deleted prompt included.
    let grown = imported("s1", 2, &[(SECRET, 10_400), ("now add the tests", 130_300), ("and the docs", 200_000)]);
    s.put_import_session("r2", &grown).unwrap();
    assert!(!secret_anywhere(&s));
    assert_eq!(count(&s, "SELECT count(*) FROM import_event WHERE text IS NOT NULL"), 2);
}

#[test]
fn a_delete_reaches_the_other_computers_imported_copy_and_analysis() {
    let (_a, mut a) = open();
    let (_b, mut b) = open();
    seeded(&mut a);
    b.sync_apply(&cut(&mut a).unwrap().0, 1).unwrap();
    assert!(secret_anywhere(&b));
    a.forget_content("e1").unwrap();
    b.sync_apply(&cut(&mut a).unwrap().0, 2).unwrap();
    assert!(!secret_anywhere(&b));
    assert!(!secret_anywhere(&a));
}

#[test]
fn a_computer_that_hears_of_the_delete_before_the_prompt_never_stores_the_words() {
    // Review finding D: delete a prompt on a second computer while a third also syncs. The third applied the delete
    // first, then the first computer's rows, and kept the text for good.
    let (_a, mut a) = open();
    let (_b, mut b) = open();
    let (_c, mut c) = open();
    seeded(&mut a);
    let (from_a, _) = cut(&mut a).unwrap();
    b.sync_apply(&from_a, 1).unwrap();
    assert!(b.forget_content("e1").unwrap());
    let (from_b, _) = cut(&mut b).unwrap();

    c.sync_apply(&from_b, 2).unwrap();
    c.sync_apply(&from_a, 3).unwrap();
    assert!(!secret_anywhere(&c), "the delete stands: the copy that arrives later is cleared before it is stored");
    assert_eq!(count(&c, "SELECT count(*) FROM event"), 2);
    assert_eq!(count(&c, "SELECT count(*) FROM content"), 1, "the other prompt's words arrive as usual");
}

#[test]
fn a_change_file_cut_before_the_delete_is_cleared_at_the_same_length_and_still_applies() {
    let (_a, mut a) = open();
    seeded(&mut a);
    let (_, file) = cut(&mut a).unwrap();
    assert!(file.contains("merger plan"));
    a.forget_content("e1").unwrap();

    let mut forgotten = a.forgotten().unwrap();
    let mut cleared = String::new();
    let mut changed = 0;
    for (i, line) in file.lines().enumerate() {
        match (i > 0).then(|| forgotten.redact_line(line)).flatten() {
            Some(new) => {
                assert_eq!(new.len(), line.len(), "same length, so sync never copies an uncleared file over it");
                cleared.push_str(&new);
                changed += 1;
            }
            None => cleared.push_str(line),
        }
        cleared.push('\n');
    }
    assert_eq!(changed, 3, "the text, the imported copy and the analysis");
    assert_eq!(cleared.len(), file.len());
    assert!(!cleared.contains("merger plan"), "{cleared}");
    // Clearing again changes nothing.
    assert!(cleared.lines().skip(1).all(|l| forgotten.redact_line(l).is_none()));

    // A computer that applies the cleared file, even before it hears of the delete, never gets the words.
    let seg = Segment::from_jsonl(&cleared).unwrap();
    let (_d, mut d) = open();
    d.sync_apply(&seg, 1).unwrap();
    assert!(!secret_anywhere(&d));
    assert_eq!(count(&d, "SELECT count(*) FROM event"), 2);
    assert_eq!(count(&d, "SELECT count(*) FROM judgment"), 1);
}

#[test]
fn the_sweep_clears_what_a_delete_made_before_this_fix_left_behind() {
    let (_d, mut s) = open();
    seeded(&mut s);
    // An older AIQ deleted only the content row and noted the delete.
    s.raw()
        .execute_batch(
            "DELETE FROM content WHERE event_id = 'e1';
             INSERT INTO sync_delete (what, key, utc_ms) VALUES ('content', 'e1', 1);",
        )
        .unwrap();
    assert!(secret_anywhere(&s));
    assert_eq!(s.forget_sweep().unwrap(), 1);
    assert!(!secret_anywhere(&s));
    let before = count(&s, "SELECT count(*) FROM sync_outbox");
    s.forget_sweep().unwrap();
    assert_eq!(count(&s, "SELECT count(*) FROM sync_outbox"), before, "a second sweep touches nothing");
}
