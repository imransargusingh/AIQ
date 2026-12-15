//! D4: real SQLite store in a temp dir.
use aiq_contracts::codes;
use aiq_domain::clock::Now;
use aiq_store::*;
use tempfile::TempDir;

fn open() -> (TempDir, Store) {
    let d = TempDir::new().unwrap();
    let s = Store::open(&d.path().join("aiq.db")).unwrap();
    (d, s)
}

fn ev<'a>(id: &'a str, session: &'a str, text: Option<&'a str>) -> NewEvent<'a> {
    NewEvent {
        event_id: id,
        surface: "claude-code",
        session,
        kind: "prompt",
        ts_utc_ms: 1,
        prompt_id: Some("p"),
        trace_id: None,
        collector_version: "0.1.0",
        prompt_chars: text.map(|t| t.len() as i64),
        payload_meta: "{}",
        text,
        client: None,
    }
}

fn seed(s: &mut Store) {
    s.insert_event(&ev("e1", "s", Some("hello world")), 10).unwrap();
    s.insert_signal(
        &NewSignal {
            signal_id: "sig1",
            task_id: "e1",
            surface: "claude-code",
            session: "s",
            detector_id: "reprompt",
            detector_version: 1,
            pack_version: "p",
            opportunity_id: "reprompt",
            reprompt_count: 3,
            score: 1.0,
            evidence: &["e1".to_string()],
        },
        10,
    )
    .unwrap();
    decide(s, "d1", "c1", "show_ready", "ok", 10);
    s.insert_folder_rule("/ep", "set_aside", "template", "live", 10).unwrap();
    s.set_setting("daily_cap", "5", 10).unwrap();
    s.insert_delivery("c1", "claude-code", "s", Now { utc_ms: 20, offset_min: 0 }).unwrap();
    s.insert_open("c1", "cli", 30).unwrap();
}

fn decide(s: &Store, did: &str, cid: &str, outcome: &str, reason: &str, at: i64) {
    s.insert_decision(
        &NewDecision {
            decision_id: did,
            card_id: cid,
            signal_id: "sig1",
            surface: "claude-code",
            session: "s",
            outcome,
            reason_code: reason,
            rule_id: "in_moment.v1",
            pack_version: "p",
            card_json: "{}",
        },
        at,
    )
    .unwrap();
}

#[test]
fn open_creates_latest_schema_version() {
    let (_d, s) = open();
    assert_eq!(s.user_version().unwrap(), MIGRATIONS.len() as i64);
}

#[test]
fn v1_store_migrates_to_latest_keeping_data() {
    let d = TempDir::new().unwrap();
    let p = d.path().join("aiq.db");
    {
        let mut s = Store::open_with(&p, &[SCHEMA_V1]).unwrap();
        s.insert_event(&ev("e1", "s", Some("keep")), 1).unwrap();
        assert_eq!(s.user_version().unwrap(), 1);
    }
    let s = Store::open(&p).unwrap();
    assert_eq!(s.user_version().unwrap(), MIGRATIONS.len() as i64);
    assert_eq!(s.events_by_kind().unwrap(), vec![("prompt".to_string(), 1)]);
    assert!(s.import_counts().unwrap().is_empty());
    s.insert_open("c1", "cli", 5).unwrap();
    assert!(s.opened("c1").unwrap() && !s.opened("c2").unwrap());
}

#[test]
fn fact_tables_reject_update_and_delete() {
    let (_d, mut s) = open();
    seed(&mut s);
    for (table, col) in [
        ("surface_session", "first_seen_utc_ms"),
        ("event", "ts_utc_ms"),
        ("signal", "score"),
        ("card_decision", "utc_ms"),
        ("card_delivery", "delivered_utc_ms"),
        ("setting_change", "utc_ms"),
        ("card_open", "utc_ms"),
        ("folder_rule", "utc_ms"),
    ] {
        let u = s.raw().execute(&format!("UPDATE {table} SET {col} = {col} + 1"), []);
        assert!(u.unwrap_err().to_string().contains(codes::STORE_APPEND_ONLY), "update {table}");
        let d = s.raw().execute(&format!("DELETE FROM {table}"), []);
        assert!(d.unwrap_err().to_string().contains(codes::STORE_APPEND_ONLY), "delete {table}");
    }
}

#[test]
fn content_allows_delete_forbids_update() {
    let (_d, mut s) = open();
    s.insert_event(&ev("e1", "s", Some("secret")), 1).unwrap();
    let u = s.raw().execute("UPDATE content SET text = 'x'", []);
    assert!(u.unwrap_err().to_string().contains(codes::STORE_APPEND_ONLY));
    assert_eq!(s.raw().execute("DELETE FROM content", []).unwrap(), 1);
}

#[test]
fn insert_event_replay_stores_one_row() {
    let (_d, mut s) = open();
    assert!(s.insert_event(&ev("e1", "s", Some("a")), 1).unwrap());
    assert!(!s.insert_event(&ev("e1", "s", Some("a")), 2).unwrap());
    let n: i64 = s.raw().query_row("SELECT count(*) FROM content", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    assert_eq!(s.events_by_kind().unwrap(), vec![("prompt".to_string(), 1)]);
}

#[test]
fn insert_event_missing_prompt_stores_no_content() {
    let (_d, mut s) = open();
    s.insert_event(&ev("e1", "s", None), 1).unwrap();
    let n: i64 = s.raw().query_row("SELECT count(*) FROM content", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

#[test]
fn second_delivery_same_session_conflicts_even_bypassing_loop() {
    let (_d, mut s) = open();
    seed(&mut s);
    let e = s.insert_delivery("c2", "claude-code", "s", Now { utc_ms: 30, offset_min: 0 }).unwrap_err();
    assert_eq!(e.code, codes::DELIVERY_CONFLICT);
    s.insert_delivery("c3", "claude-code", "other", Now { utc_ms: 30, offset_min: 0 }).unwrap();
}

#[test]
fn ready_card_excludes_delivered_and_expired() {
    let (_d, mut s) = open();
    seed(&mut s); // c1 delivered
    assert!(s.ready_card("claude-code", "s").unwrap().is_none());
    decide(&s, "d2", "c2", "show_ready", "ok", 40);
    assert_eq!(s.ready_card("claude-code", "s").unwrap().unwrap().card_id, "c2");
    assert!(s.stale_ready(0, i64::MAX).unwrap().is_empty(), "its turn is still running: no age ends the wait (DC-189)");
    let stop = |id| NewEvent { kind: "stop", prompt_chars: None, ..ev(id, "s", None) };
    s.insert_event(&stop("st0"), 30).unwrap(); // an earlier turn's end: not this card's
    assert!(s.stale_ready(i64::MAX, 0).unwrap().is_empty());
    s.insert_event(&stop("st1"), 45).unwrap(); // the card's turn ends
    s.insert_event(&stop("st2"), 90).unwrap();
    assert!(s.stale_ready(45, 0).unwrap().is_empty(), "the window runs from the turn's end");
    assert_eq!(s.stale_ready(46, 0).unwrap().len(), 1);
    decide(&s, "d3", "c2", "drop", "expired", 50);
    assert!(s.ready_card("claude-code", "s").unwrap().is_none());
    let rec = s.card("c2").unwrap().unwrap();
    assert_eq!((rec.outcome.as_str(), rec.reason_code.as_str()), ("drop", "expired"));
}

#[test]
fn turn_over_at_reads_the_sessions_latest_event_as_it_stood_then() {
    let (_d, mut s) = open();
    let prompt = |id, at| NewEvent { ts_utc_ms: at, ..ev(id, "s", Some("go")) };
    let stop = |id, at| NewEvent { kind: "stop", prompt_chars: None, ts_utc_ms: at, ..ev(id, "s", None) };
    assert!(!s.turn_over_at("claude-code", "s", 100).unwrap(), "no event yet");
    s.insert_event(&prompt("p1", 10), 10).unwrap();
    assert!(!s.turn_over_at("claude-code", "s", 15).unwrap(), "the agent works");
    s.insert_event(&stop("st1", 20), 20).unwrap();
    assert!(s.turn_over_at("claude-code", "s", 25).unwrap(), "the turn has ended");
    assert!(!s.turn_over_at("claude-code", "s", 15).unwrap(), "it had not ended then");
    s.insert_event(&prompt("p2", 30), 30).unwrap();
    assert!(!s.turn_over_at("claude-code", "s", 35).unwrap(), "a new turn runs");
    assert!(s.turn_over_at("claude-code", "s", 25).unwrap(), "between the two turns it was over");
    assert!(!s.turn_over_at("claude-code", "other", 35).unwrap(), "another session");
}

#[test]
fn setting_latest_row_wins() {
    let (_d, s) = open();
    assert_eq!(s.setting("paused").unwrap(), None);
    s.set_setting("paused", "true", 1).unwrap();
    s.set_setting("paused", "false", 2).unwrap();
    assert_eq!(s.setting("paused").unwrap().as_deref(), Some("false"));
}

#[test]
fn delivery_days_use_stored_offset() {
    let (_d, s) = open();
    let t = 1_793_489_400_000; // 2026-10-31T23:30Z
    s.insert_delivery("a", "claude-code", "x", Now { utc_ms: t, offset_min: 60 }).unwrap();
    s.insert_delivery("b", "claude-code", "y", Now { utc_ms: t, offset_min: 0 }).unwrap();
    let mut d = s.delivery_days().unwrap();
    d.sort();
    assert_eq!(d[1] - d[0], 1);
}

#[test]
fn card_evidence_deleted_content_reports_none() {
    let (_d, mut s) = open();
    seed(&mut s);
    assert_eq!(s.card("c1").unwrap().unwrap().evidence, vec![(1, Some("hello world".to_string()))]);
    s.raw().execute("DELETE FROM content", []).unwrap();
    let rec = s.card("c1").unwrap().unwrap();
    assert_eq!(rec.evidence, vec![(1, None)]);
    assert!(rec.delivered);
    assert!(s.card("nope").unwrap().is_none());
}

#[test]
fn failing_migration_leaves_version_and_data_unchanged() {
    let d = TempDir::new().unwrap();
    let p = d.path().join("aiq.db");
    {
        let mut s = Store::open_with(&p, &[SCHEMA_V1]).unwrap();
        s.insert_event(&ev("e1", "s", Some("keep")), 1).unwrap();
    }
    let bad = "CREATE TABLE new_thing (x INTEGER); INSERT INTO no_such_table VALUES (1);";
    let e = Store::open_with(&p, &[SCHEMA_V1, bad]).err().unwrap();
    assert_eq!(e.code, codes::STORE_MIGRATION);
    let s = Store::open_with(&p, &[SCHEMA_V1]).unwrap();
    assert_eq!(s.user_version().unwrap(), 1);
    let t: i64 =
        s.raw().query_row("SELECT count(*) FROM sqlite_master WHERE name = 'new_thing'", [], |r| r.get(0)).unwrap();
    assert_eq!(t, 0);
    assert_eq!(s.events_by_kind().unwrap(), vec![("prompt".to_string(), 1)]);
}

#[cfg(unix)]
#[test]
fn store_file_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let (_d, mut s) = open();
    s.insert_event(&ev("e1", "s", Some("x")), 1).unwrap();
    for suffix in ["", "-wal"] {
        let p = format!("{}{suffix}", s.path().display());
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{p}");
    }
}

#[test]
fn delete_store_files_removes_all_and_tolerates_missing() {
    let (d, mut s) = open();
    s.insert_event(&ev("e1", "s", Some("x")), 1).unwrap();
    let p = s.path().to_owned();
    drop(s);
    // Security review S10: side files hold prompt text too. SQLite removes them on a clean close, so make
    // them exist, as after a crash.
    for side in ["-wal", "-shm", "-journal"] {
        std::fs::write(format!("{}{side}", p.display()), b"x").unwrap();
    }
    delete_store_files(&p).unwrap();
    delete_store_files(&p).unwrap();
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0);
}

#[test]
fn last_delivery_and_session_queries() {
    let (_d, mut s) = open();
    assert_eq!(s.last_delivery_ms().unwrap(), None);
    seed(&mut s);
    assert_eq!(s.last_delivery_ms().unwrap(), Some(20));
    assert_eq!(s.last_event_kind("claude-code", "s").unwrap().as_deref(), Some("prompt"));
    assert_eq!(s.latest_session("claude-code").unwrap().as_deref(), Some("s"));
    assert_eq!(s.latest_session("copilot-cli").unwrap(), None);
    let (id, _, at) = s.delivered_card("claude-code", "s").unwrap().unwrap();
    assert_eq!((id.as_str(), at), ("c1", 20));
    assert_eq!(s.prompts_after("claude-code", "s", 0).unwrap(), 1);
    assert_eq!(s.prompts_after("claude-code", "s", i64::MAX).unwrap(), 0);
}

#[test]
fn folder_rule_newest_action_wins() {
    let (_d, s) = open();
    assert!(s.set_aside_folders().unwrap().is_empty());
    s.insert_folder_rule("/ep", "set_aside", "template", "live", 1).unwrap();
    s.insert_folder_rule("/b", "set_aside", "burst", "live", 2).unwrap();
    assert_eq!(
        s.set_aside_folders().unwrap(),
        vec![("/b".to_string(), "burst".to_string(), 2), ("/ep".to_string(), "template".to_string(), 1)]
    );
    s.insert_folder_rule("/ep", "include", "person", "person", 3).unwrap();
    assert_eq!(s.set_aside_folders().unwrap().len(), 1);
    let now = s.folder_rules_now().unwrap();
    assert_eq!((now["/ep"].as_str(), now["/b"].as_str()), ("include", "set_aside"));
    s.insert_folder_rule("/ep", "set_aside", "burst", "live", 4).unwrap();
    assert_eq!(s.set_aside_folders().unwrap()[0].0, "/ep");
    assert!(s.insert_folder_rule("/x", "maybe", "r", "live", 5).is_err(), "action is checked");
}

#[test]
fn session_known_after_first_event() {
    let (_d, mut s) = open();
    assert!(!s.session_known("claude-code", "s").unwrap());
    s.insert_event(&ev("e1", "s", Some("x")), 1).unwrap();
    assert!(s.session_known("claude-code", "s").unwrap() && !s.session_known("copilot-cli", "s").unwrap());
}

fn judgment(id: &str, task: &str, origin: &str, at: i64, rung: u8) -> JudgmentRow {
    JudgmentRow {
        judgment_id: id.into(),
        task_id: task.into(),
        origin: origin.into(),
        provider: "claude-code".into(),
        model: Some("m".into()),
        judged_utc_ms: at,
        job: "code_change".into(),
        job_confidence: 0.9,
        model_rung: rung,
        current_rung: rung,
        current_confidence: 0.8,
        potential_rung: rung,
        potential_confidence: 0.8,
        ceiling_rung: 5,
        state: "right_rung".into(),
        coachable: false,
        facts: "{}".into(),
        evidence: r#"["e"]"#.into(),
        gap: String::new(),
        blockers: "[]".into(),
        placement: "[]".into(),
        read: "{}".into(),
        call_ids: "[]".into(),
        fact_set_version: "fs1".into(),
        rubric_version: "r1".into(),
        judge_version: "j1".into(),
        task_type: None,
        task_type_confidence: None,
    }
}

fn call<'a>(id: &'a str, task: &'a str, at: i64, outcome: &'a str) -> NewJudgeCall<'a> {
    NewJudgeCall {
        call_id: id,
        task_id: task,
        run: 1,
        provider: "claude-code",
        model: None,
        started_utc_ms: at,
        latency_ms: 10,
        outcome,
        code: None,
        input_chars: 100,
        tool_session_id: None,
        cost_usd: Some(0.01),
        tokens_in: None,
        tokens_out: None,
    }
}

#[test]
fn judgments_are_versioned_append_only_and_the_newest_is_current() {
    let (_d, s) = open();
    s.insert_judgment(&judgment("j1", "t1", "live", 10, 2)).unwrap();
    s.insert_judgment(&judgment("j2", "t1", "live", 20, 3)).unwrap();
    s.insert_judgment(&judgment("j3", "t2", "imported", 15, 1)).unwrap();
    let cur = s.current_judgments().unwrap();
    assert_eq!(cur.len(), 2);
    assert_eq!(cur["t1"].judgment_id, "j2");
    assert_eq!(cur["t1"].current_rung, 3);
    let e = s.raw().execute("UPDATE judgment SET current_rung = 5", []).unwrap_err();
    assert!(e.to_string().contains(codes::STORE_APPEND_ONLY));
    // Invariants the schema itself holds: potential within one rung, evidence never empty.
    let mut bad = judgment("j4", "t3", "live", 1, 2);
    bad.potential_rung = 4;
    assert!(s.insert_judgment(&bad).is_err());
    let mut bad = judgment("j5", "t3", "live", 1, 2);
    bad.evidence = "[]".into();
    assert!(s.insert_judgment(&bad).is_err());
}

#[test]
fn judge_calls_are_read_back_by_time_and_forget_imported_takes_imported_judgments() {
    let (_d, mut s) = open();
    s.insert_judge_call(&call("c1", "e1", 100, "ok")).unwrap();
    s.insert_judge_call(&call("c2", "import:copilot-cli:s:0", 200, "timeout")).unwrap();
    let calls = s.judge_calls_since(150).unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].outcome, "timeout");
    assert!(s.raw().execute("UPDATE judge_call SET outcome = 'ok'", []).is_err());
    s.insert_judgment(&judgment("j1", "e1", "live", 1, 2)).unwrap();
    s.insert_judgment(&judgment("j2", "import:copilot-cli:s:0", "imported", 1, 2)).unwrap();
    s.forget_imported().unwrap();
    let cur = s.current_judgments().unwrap();
    assert_eq!(cur.keys().collect::<Vec<_>>(), vec!["e1"]);
    assert_eq!(s.judge_calls_since(0).unwrap().len(), 1);
}

#[test]
fn a_tool_is_down_from_the_first_of_its_unbroken_signed_out_calls_and_up_after_one_good_call() {
    let (_d, s) = open();
    assert!(s.tools_down().unwrap().is_empty(), "no calls: nothing down");
    s.insert_judge_call(&call("c1", "t1", 100, "ok")).unwrap();
    s.insert_judge_call(&call("c2", "t2", 200, "timeout")).unwrap();
    s.insert_judge_call(&call("c3", "t3", 300, "not_signed_in")).unwrap();
    s.insert_judge_call(&call("c4", "t3", 400, "not_signed_in")).unwrap();
    // since = 300: the timeout before it is not a sign-in failure, so the run starts at the first signed-out call.
    assert_eq!(s.tools_down().unwrap(), vec![("claude-code".to_owned(), "not_signed_in".to_owned(), 300)]);
    // Another computer's signed-out calls arrive by sync and say nothing about this computer's tools.
    s.raw()
        .execute(
            "INSERT INTO judge_call (call_id, task_id, run, provider, started_utc_ms, latency_ms, outcome, input_chars,
               computer) VALUES ('x1', 'tx', 1, 'copilot-cli', 450, 10, 'not_signed_in', 1, 'devbox')",
            [],
        )
        .unwrap();
    assert_eq!(s.tools_down().unwrap().len(), 1);
    assert!(s.newest_judge_call_per_provider().unwrap().iter().all(|(p, _, _)| p == "claude-code"));
    // Signed in again: one good call and the tool is up.
    s.insert_judge_call(&call("c5", "t3", 500, "ok")).unwrap();
    assert!(s.tools_down().unwrap().is_empty());
}

/// DC-075 (laptop 2026-11-13): 2,136 failed Devbox calls on laptop task ids, synced in, gave up on 135 laptop tasks
/// (6 failures each), so the laptop never re-analyzed them. Only this computer's calls reach the queue and budget.
#[test]
fn another_computers_calls_never_count_against_this_computers_tasks() {
    let (_d, s) = open();
    s.insert_judge_call(&call("c1", "t1", 100, "error")).unwrap();
    for i in 0..6 {
        s.raw()
            .execute(
                "INSERT INTO judge_call (call_id, task_id, run, provider, started_utc_ms, latency_ms, outcome, input_chars,
                   computer) VALUES (?1, 't2', 1, 'copilot-cli', ?2, 10, 'error', 1, 'devbox')",
                rusqlite::params![format!("x{i}"), 200 + i],
            )
            .unwrap();
    }
    let calls = s.judge_calls_since(0).unwrap();
    assert_eq!(calls.iter().map(|c| c.task_id.as_str()).collect::<Vec<_>>(), ["t1"], "the Devbox's six are left out");
}

// ------------------------------------------------------------ schema v6 (coaching from rung results)

#[test]
fn v5_store_migrates_to_v6_and_old_judgments_have_no_type() {
    let d = TempDir::new().unwrap();
    let p = d.path().join("aiq.db");
    {
        let s = Store::open_with(&p, &aiq_store::MIGRATIONS[..5]).unwrap();
        assert_eq!(s.user_version().unwrap(), 5);
        // A v5 row: written without the v6 columns.
        s.raw()
            .execute(
                "INSERT INTO judgment (judgment_id, task_id, origin, provider, judged_utc_ms, job, job_confidence,
                   model_rung, current_rung, current_confidence, potential_rung, potential_confidence, ceiling_rung,
                   state, coachable, facts, evidence, gap, blockers, placement, read, call_ids, fact_set_version,
                   rubric_version, judge_version)
                 VALUES ('j0','t0','live','claude-code',1,'code_change',0.9,2,2,0.8,3,0.9,5,'judged',1,'{}','[\"x\"]','',
                   '[]','[]','{}','[]','fs1','r1','j1')",
                [],
            )
            .unwrap();
        // Read-only before migrating (AIQ home on an older store): the type reads as unknown.
        drop(s);
        let ro = Store::open_read_only(&p).unwrap();
        assert_eq!(ro.current_judgments().unwrap()["t0"].task_type, None);
    }
    let s = Store::open(&p).unwrap();
    assert_eq!(s.user_version().unwrap(), MIGRATIONS.len() as i64);
    let j = &s.current_judgments().unwrap()["t0"];
    assert_eq!((j.task_type.as_deref(), j.judge_version.as_str()), (None, "j1"));
    let mut typed = judgment("j1", "t1", "live", 2, 3);
    typed.task_type = Some("tests".into());
    typed.task_type_confidence = Some(0.9);
    s.insert_judgment(&typed).unwrap();
    assert_eq!(s.current_judgments().unwrap()["t1"].task_type.as_deref(), Some("tests"));
}

#[test]
fn coaching_facts_are_append_only_and_read_back_in_order() {
    let (_d, s) = open();
    s.insert_type_guess(&aiq_store::TypeGuessRow {
        guess_id: "g1".into(),
        task_id: "e9".into(),
        surface: "copilot-cli".into(),
        job: "code_change".into(),
        task_type: "tests".into(),
        similarity: 0.5,
        neighbours: vec!["a".into(), "b".into()],
        utc_ms: 10,
        method: "words".into(),
    })
    .unwrap();
    for (i, a) in ["not_helpful", "off", "on"].iter().enumerate() {
        s.insert_tip_feedback(&aiq_store::TipFeedbackRow {
            card_id: Some("c1".into()),
            tip_id: "next_rung.agent_checks".into(),
            answer: (*a).into(),
            surface: "cli".into(),
            utc_ms: 20 + i as i64,
        })
        .unwrap();
    }
    s.insert_guidance_flag(&aiq_store::GuidanceFlagRow {
        job: "code_change".into(),
        task_type: "tests".into(),
        move_id: "agent_checks".into(),
        action: "flag".into(),
        reason: Some("not_useful".into()),
        note: None,
        utc_ms: 30,
    })
    .unwrap();
    assert_eq!(s.type_guesses().unwrap()[0].neighbours, vec!["a".to_string(), "b".to_string()]);
    let fb: Vec<String> = s.tip_feedback_all().unwrap().into_iter().map(|f| f.answer).collect();
    assert_eq!(fb, vec!["not_helpful", "off", "on"]);
    assert_eq!(s.guidance_flags_all().unwrap()[0].move_id, "agent_checks");
    for t in ["type_guess", "tip_feedback", "guidance_flag"] {
        let e = s.raw().execute(&format!("UPDATE {t} SET utc_ms = 0"), []).unwrap_err();
        assert!(e.to_string().contains("AIQ-STORE-APPEND-ONLY"), "{t}: {e}");
    }
    assert!(
        s.insert_tip_feedback(&aiq_store::TipFeedbackRow {
            card_id: None,
            tip_id: "x".into(),
            answer: "love_it".into(),
            surface: "cli".into(),
            utc_ms: 1,
        })
        .is_err(),
        "answer is a closed set"
    );
    assert_ne!(s.coach_fingerprint().unwrap(), (0, 0, 0, 0, 0));
}

#[test]
fn first_prompt_of_live_and_imported_tasks() {
    let (_d, mut s) = open();
    s.insert_event(&ev("e1", "s", Some("write tests for the parser")), 1).unwrap();
    let (_, text) = s.task_first_prompt("e1").unwrap().unwrap();
    assert_eq!(text.as_deref(), Some("write tests for the parser"));
    assert_eq!(s.task_first_prompt("nope").unwrap(), None);
    assert_eq!(s.task_first_prompt("import:bad").unwrap(), None);
}

#[test]
fn v7_check_rows_round_trip_are_append_only_and_imported_ones_go_with_forget_imported() {
    let (_d, mut s) = open();
    s.insert_judgment(&judgment("j1", "t1", "live", 2, 3)).unwrap();
    s.insert_judgment(&judgment("j2", "import:x", "imported", 1, 3)).unwrap();
    assert_eq!(s.judgment("j1").unwrap().unwrap().task_id, "t1");
    assert!(s.judgment("nope").unwrap().is_none());
    assert!(s.latest_check_run().unwrap().is_none());
    let run = CheckRunRow {
        run_id: "r1".into(),
        seed: u64::MAX - 3,
        requested: 30,
        sample: vec!["j1".into(), "j2".into()],
        started_utc_ms: 10,
        check_version: "c2".into(),
        scope: Some("kind:run_ship/run_job".into()),
        started_by: Some("weekly".into()),
    };
    s.insert_check_run(&run).unwrap();
    assert_eq!(s.latest_check_run().unwrap().unwrap(), run, "seed survives as u64");
    for (id, j, t) in [("c1", "j1", "t1"), ("c2", "j2", "import:x")] {
        s.insert_check(&CheckRow {
            check_id: id.into(),
            run_id: "r1".into(),
            judgment_id: j.into(),
            task_id: t.into(),
            grader_provider: "copilot-cli".into(),
            grader_model: None,
            outcome: "ok".into(),
            answer: Some("{}".into()),
            latency_ms: 5,
            cost_usd: None,
            checked_utc_ms: 11,
        })
        .unwrap();
    }
    assert_eq!(s.checks_of_run("r1").unwrap().len(), 2);
    for sql in ["UPDATE judge_check SET outcome = 'x'", "UPDATE judge_check_run SET seed = 1"] {
        let e = s.raw().execute(sql, []).unwrap_err().to_string();
        assert!(e.contains("AIQ-STORE-APPEND-ONLY"), "{e}");
    }
    s.forget_imported().unwrap();
    let left: Vec<String> = s.checks_of_run("r1").unwrap().into_iter().map(|c| c.task_id).collect();
    assert_eq!(left, vec!["t1".to_string()]);
}

#[test]
fn store_from_an_early_build_fails_with_one_clear_line_and_stays_unchanged() {
    // An early `aiq import` build wrote its import tables as v3; this build's v4 creates them again.
    let d = TempDir::new().unwrap();
    let p = d.path().join("aiq.db");
    {
        let s = Store::open_with(&p, &[SCHEMA_V1, SCHEMA_V2]).unwrap();
        s.raw().execute_batch(SCHEMA_V4).unwrap();
        s.raw().pragma_update(None, "user_version", 3).unwrap();
    }
    let e = Store::open(&p).err().unwrap();
    assert_eq!(e.code, codes::STORE_MIGRATION);
    assert!(e.detail.contains(&p.display().to_string()), "{}", e.detail);
    assert!(e.detail.contains("`aiq forget --all`, then `aiq import`"), "{}", e.detail);
    assert!(!e.detail.contains('\n') && e.detail.len() < 400, "one short line: {}", e.detail);
    let s = Store::open_with(&p, &[SCHEMA_V1, SCHEMA_V2, SCHEMA_V3]).unwrap();
    assert_eq!(s.user_version().unwrap(), 3, "nothing changed");
}

#[test]
fn store_from_a_newer_aiq_is_refused_not_opened_as_if_current() {
    let d = TempDir::new().unwrap();
    let p = d.path().join("aiq.db");
    drop(Store::open(&p).unwrap());
    let e = Store::open_with(&p, &[SCHEMA_V1, SCHEMA_V2]).err().unwrap();
    assert_eq!(e.code, codes::STORE_MIGRATION);
    assert!(e.detail.contains("newer than this aiq knows (up to 2)") && e.detail.contains(&p.display().to_string()));
    assert_eq!(
        Store::open(&p).unwrap().user_version().unwrap(),
        MIGRATIONS.len() as i64,
        "the store itself is untouched"
    );
}

#[test]
fn v9_turn_actions_store_once_per_stop_and_are_append_only() {
    let (_d, s) = open();
    let row = TurnActionRow {
        stop_event_id: "stop-1".into(),
        surface: "claude-code".into(),
        surface_session_id: "s".into(),
        ts_utc_ms: 5,
        outcome: "recorded".into(),
        tool_calls: Some(3),
        commands: Some(1),
        files: Some(2),
        subagents: Some(0),
        tools: Some(r#"{"Bash":1,"Edit":2}"#.into()),
        bytes_read: 900,
        read_ms: 1,
        utc_ms: 10,
        actions: None,
        ..Default::default()
    };
    assert!(s.insert_turn_action(&row).unwrap());
    assert!(!s.insert_turn_action(&row).unwrap(), "a replayed stop stores nothing");
    assert_eq!(s.turn_actions_since(0).unwrap(), vec![row]);
    assert!(s.turn_actions_since(11).unwrap().is_empty());
    let e = s.raw().execute("UPDATE turn_action SET tool_calls = 9", []).unwrap_err().to_string();
    assert!(e.contains("AIQ-STORE-APPEND-ONLY"), "{e}");
}

/// DC-189: a card decided more than the late-label wait before its own turn's end was dropped by that turn end, because
/// the decision's age counted even once the turn had ended. The age counts only for a card decided after its turn was
/// over (a label that came back late) with nothing since; a running turn waits for its end, and its end opens the
/// usual window.
#[test]
fn a_long_turn_keeps_its_tip_until_it_ends_and_only_a_late_label_tip_ages_out() {
    let (_d, mut s) = open();
    seed(&mut s); // c1 delivered; session "s" opened by prompt e1 at ts 1
    let at = |id, kind, ts| NewEvent { kind, ts_utc_ms: ts, prompt_chars: None, ..ev(id, "s", None) };
    s.insert_event(&at("p2", "prompt", 100), 100).unwrap();
    decide(&s, "d2", "c2", "show_ready", "ok", 100); // decided at the prompt: the turn runs
    assert!(s.stale_ready(0, i64::MAX).unwrap().is_empty(), "a turn of any length keeps its tip waiting");
    s.insert_event(&at("st2", "stop", 900), 900).unwrap(); // the turn ends long after the decision
    assert!(
        s.stale_ready(900, i64::MAX).unwrap().is_empty(),
        "its end opens the window; the decision's age is not read"
    );
    assert_eq!(s.stale_ready(901, 0).unwrap().len(), 1, "the window after the turn's end still ends the wait");
    decide(&s, "d3", "c2", "drop", "expired", 901); // its wait ended: out of the way of the next card

    // A tip decided after the turn was over (a late label), with no turn end since: its age ends the wait.
    decide(&s, "d4", "c4", "show_ready", "ok", 1000);
    assert!(s.stale_ready(0, 1000).unwrap().is_empty());
    assert_eq!(s.stale_ready(0, 1001).unwrap().len(), 1, "a late-label tip ages out with its turn over");
    // The person types again: a running turn waits for its end, whatever the tip's age.
    s.insert_event(&at("p5", "prompt", 1100), 1100).unwrap();
    assert!(s.stale_ready(0, i64::MAX).unwrap().is_empty(), "a new turn of the same task keeps it waiting");
}
