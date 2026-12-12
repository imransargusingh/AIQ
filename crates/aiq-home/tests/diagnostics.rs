//! The diagnostics file over a seeded store (design diagnostics-file, Test plan). The load-bearing promise: without
//! "Include my prompts" no prompt text, analysis sentence, folder name or personal name reaches the file.
#[path = "support/seed.rs"]
mod seed;

use aiq_core::pack::BundledPack;
use aiq_core::paths::Paths;
use aiq_domain::PackSource;
use aiq_domain::clock::Now;
use aiq_domain::scrub::Scrub;
use aiq_home::diagnostics::{FORMAT, Options, build, file_name, save};
use seed::*;

fn now() -> Now {
    Now { utc_ms: NOW, offset_min: 0 }
}

fn me() -> Scrub {
    Scrub {
        home: Some(r"c:\users\imran".into()),
        user: Some("imran".into()),
        computer: Some("IMRAN-LAPTOP".into()),
        never: vec!["https://example.internal/team/tips.git".into(), "example.internal".into()],
    }
}

fn seeded() -> (tempfile::TempDir, Paths) {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    standard(&p, true);
    let mut s = Seed::new(&p);
    s.setting(r"project_name.c:\users\imran\source\repos\foresight", "Foresight Secret Codename", NOW - DAY);
    drop(s);
    std::fs::write(
        p.data.join("label.log"),
        "label t1 copilot-cli error -/- ms=1790 wait_ms=2011\n\
         why t1 error: cannot read C:\\Users\\imran\\.copilot\\config.json for imran@contoso.com via https://example.internal/team/tips.git\n",
    )
    .unwrap();
    std::fs::write(
        p.data.join("aiq.log"),
        "{\"level\":\"INFO\",\"fields\":{\"message\":\"noise\"}}\n\
         {\"level\":\"WARN\",\"fields\":{\"message\":\"spool at C:\\\\Users\\\\imran\\\\.aiq\\\\spool.d on IMRAN-LAPTOP\"}}\n",
    )
    .unwrap();
    (d, p)
}

fn make(p: &Paths, prompts: bool) -> (String, serde_json::Value) {
    let pack = BundledPack.load().unwrap();
    let d = build(p, &pack, now(), Options { prompts }, &me(), Some(true)).unwrap();
    let v: serde_json::Value = serde_json::from_str(&d.text).unwrap();
    assert_eq!(d.bytes, d.text.len());
    (d.text, v)
}

/// Prompts the seed wrote inside the 14-day window: never in the file unless the person chose prompts.
const PROMPTS: &[&str] = &[
    "refactor the login handler to return typed errors",
    "write a spec for the export button",
    "draft the release notes",
];

/// Text that must never reach the file, whatever the person chose.
const NEVER: &[&str] = &[
    // the analysis's sentences
    "You gave the agent the goal",
    "Hand the agent the whole change",
    "You handed the agent the whole plan",
    // folder names and project names
    "repos\\\\aiq",
    "foresight",
    "pipeline",
    "Executive_Presence",
    "Secret Codename",
    "aiq-copilot-probe",
    // personal names and addresses
    "imran",
    "IMRAN-LAPTOP",
    "contoso.com",
    "example.internal",
];

/// The project's public repository address is the one kept on purpose; it holds the seed's user name.
fn lower_has(text: &str, needle: &str) -> bool {
    text.to_lowercase().replace("github.com/imransargusingh", "").contains(&needle.to_lowercase())
}

#[test]
fn without_prompts_the_file_holds_no_prompt_text_sentence_folder_or_name() {
    let (_d, p) = seeded();
    let (text, v) = make(&p, false);
    for n in PROMPTS.iter().chain(NEVER) {
        assert!(!lower_has(&text, n), "{n:?} reached the file:\n{text}");
    }
    assert_eq!(v["about"]["format"], FORMAT);
    assert_eq!(v["about"]["prompts"], false);
    assert!(v["about"]["left_out"].as_array().unwrap().iter().any(|x| x == "your prompts"));
    assert!(v["tasks"].as_array().unwrap().iter().all(|t| t.get("prompt_text").is_none()));
}

#[test]
fn with_prompts_the_task_prompts_go_in_scrubbed_and_the_rest_stays_out() {
    let (_d, p) = seeded();
    let (text, v) = make(&p, true);
    for n in PROMPTS {
        assert!(lower_has(&text, n), "{n:?} missing with prompts chosen");
    }
    for n in NEVER {
        assert!(!lower_has(&text, n), "{n:?} reached the file:\n{text}");
    }
    assert_eq!(v["about"]["prompts"], true);
    // The task whose text the person deleted shows a gap, not old text.
    assert!(!lower_has(&text, "secret project notes"));
}

#[test]
fn tasks_carry_kind_analysis_numbers_tip_path_and_folder_letters() {
    let (_d, p) = seeded();
    let (_, v) = make(&p, false);
    let tasks = v["tasks"].as_array().unwrap();
    let judged = tasks.iter().find(|t| t["analysis"]["job"] == "code_change").expect("judged task");
    assert_eq!(judged["analysis"]["rung"], 2);
    assert!(judged["analysis"].get("evidence").is_none() && judged["analysis"].get("gap").is_none());
    // Each tip as the person saw it, with what matched, so "was this the right tip?" can be answered from the file.
    let tip = &judged["tips"][0];
    assert_eq!(tip["noticed"], "This request went round 3 times. The agent may need one new detail.");
    assert_eq!(tip["try_this"], "Say what is wrong with the last answer and add the one fact it lacked.");
    assert!(tip["matched"]["detector"].is_string() && tip["matched"]["score"].is_number(), "{tip}");
    // Folders are letters only.
    for t in tasks {
        let f = &t["folder"];
        assert!(f.is_null() || f.as_str().is_some_and(|s| s.chars().all(|c| c.is_ascii_uppercase())), "{f}");
    }
    // Tip path steps from tasks outside the task list are kept (labelled as such).
    assert!(tasks.iter().any(|t| t["task"] == "t1" && t["tip_path"][0]["step"] == "label_asked"));
    assert_eq!(v["counts"]["set_aside_sessions"], 14);
    assert_eq!(v["settings"]["project names set"], 1);
}

#[test]
fn a_failed_label_carries_only_its_cause_word() {
    // DC-110: a line written before the change holds the tool's words (which can quote the task); the file
    // carries only the cause word.
    let (_d, p) = seeded();
    let (_, v) = make(&p, false);
    let log: Vec<&str> = v["logs"]["label.log"].as_array().unwrap().iter().filter_map(|x| x.as_str()).collect();
    assert_eq!(log[1], "why t1 other", "{log:?}");
    let warn: Vec<&str> = v["logs"]["aiq.log"].as_array().unwrap().iter().filter_map(|x| x.as_str()).collect();
    assert_eq!(warn.len(), 1, "only warnings and errors: {warn:?}");
    assert!(warn[0].contains(r"%USERPROFILE%\\.aiq") && warn[0].contains("<computer>"), "{warn:?}");
}

#[test]
fn a_failed_update_is_diagnosable_from_the_file_alone() {
    // The devbox on 2026-11-13: 0.1.55 failed to install on every Check for updates, and why was only in
    // upgrade-log.txt. update.json (with a byte-order mark, as Windows PowerShell writes it), the log and the held
    // log go in, scrubbed.
    let (_d, p) = seeded();
    let mut state = vec![0xEF, 0xBB, 0xBF];
    state.extend_from_slice(
        br#"{"state":"failed","at":"2026-11-01T11:00:00Z","message":"installing v0.1.55 failed","available":"v0.1.55",
            "reason":"Access to the path 'C:\\Users\\imran\\.aiq\\bin\\aiq.exe' is denied.","staged":"aiq-0.1.55-windows-x64.zip","n":3}"#,
    );
    std::fs::write(p.data.join("update.json"), state).unwrap();
    std::fs::write(
        p.data.join("upgrade-log.txt"),
        "2026-11-13 04:04:58Z AIQ v0.1.55 downloaded and checked. It installs when AIQ is idle.\n\
         2026-11-13 04:05:00Z AIQ-UPGRADE-SWAP: installing v0.1.55 failed (Access to the path 'C:\\Users\\imran\\.aiq\\bin\\aiq.exe' is denied.); kept AIQ 0.1.54. It tries again later.\n",
    )
    .unwrap();
    std::fs::write(p.data.join("upgrade-log-held.txt"), "2026-11-13 04:05:01Z AIQ-UPDATE-HOME: started AIQ home again (upgrade-log.txt could not be written: in use by IMRAN-LAPTOP)\n").unwrap();
    let (text, v) = make(&p, false);
    let u = &v["aiq"]["update"];
    assert_eq!(u["note"], "failed", "{u}");
    assert_eq!(u["reason"], r"Access to the path '%USERPROFILE%\.aiq\bin\aiq.exe' is denied.", "{u}");
    let f = &u["state_file"];
    assert_eq!(
        (f["state"].as_str(), f["available"].as_str(), f["n"].as_i64()),
        (Some("failed"), Some("v0.1.55"), Some(3)),
        "{f}"
    );
    assert_eq!(f["reason"], u["reason"], "{f}");
    let log: Vec<&str> = v["logs"]["upgrade-log.txt"].as_array().unwrap().iter().filter_map(|x| x.as_str()).collect();
    assert_eq!(log.len(), 2, "{log:?}");
    assert!(log[1].contains("AIQ-UPGRADE-SWAP") && log[1].contains(r"%USERPROFILE%\.aiq\bin\aiq.exe"), "{log:?}");
    let held: Vec<&str> =
        v["logs"]["upgrade-log-held.txt"].as_array().unwrap().iter().filter_map(|x| x.as_str()).collect();
    assert!(held.len() == 1 && held[0].contains("<computer>"), "{held:?}");
    for n in NEVER {
        assert!(!lower_has(&text, n), "{n:?} reached the file:\n{text}");
    }
}

#[test]
fn no_update_state_or_log_is_null_and_empty() {
    let (_d, p) = seeded();
    let (_, v) = make(&p, false);
    assert!(v["aiq"]["update"]["state_file"].is_null());
    assert_eq!(v["logs"]["upgrade-log.txt"], serde_json::json!([]));
    std::fs::write(p.data.join("update.json"), "not json").unwrap();
    let (_, v) = make(&p, false);
    assert_eq!(v["aiq"]["update"]["state_file"], "update.json is not a JSON object");
}

#[test]
fn a_missing_store_still_makes_a_file() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let (_, v) = make(&p, false);
    assert_eq!(v["store"], "AIQ has stored nothing yet");
    assert!(!p.db().exists(), "making the file never creates the store");
}

#[test]
fn saving_never_overwrites() {
    let d = tempfile::tempdir().unwrap();
    let name = file_name(now());
    assert!(name.starts_with("aiq-diagnostics-") && name.ends_with(".json"), "{name}");
    let a = save(d.path(), &name, "one").unwrap();
    let b = save(d.path(), &name, "two").unwrap();
    assert_ne!(a, b);
    assert_eq!(std::fs::read_to_string(a).unwrap(), "one");
    assert!(b.to_string_lossy().ends_with("-2.json"));
}

/// The typed-turn check goes in as counts and signs; its openings only when the person chose prompts.
#[test]
fn the_typed_check_carries_counts_and_shows_openings_only_with_prompts() {
    let (_d, p) = seeded();
    let msg = "Status from the nightly job: the slice is done and tested, carry on with the next one. ".repeat(2);
    let mut s = Seed::new(&p);
    s.skip_ids(10_000);
    for (i, sid) in ["m1", "m2", "m3"].iter().enumerate() {
        s.prompt("copilot-cli", sid, NOW - DAY + i as i64 * 3_600_000, None, &msg);
    }
    drop(s);
    let (text, v) = make(&p, false);
    let g = &v["typed_check"]["groups"][0];
    assert_eq!(
        (g["signal"].as_str(), g["prompts"].as_u64(), g["sessions"].as_u64()),
        (Some("repeat"), Some(3), Some(3))
    );
    assert!(v["typed_check"]["flagged"].as_u64().unwrap() >= 3);
    assert_eq!(v["typed_check"]["through_mode"], 0, "a count, written whether or not prompts are included");
    assert!(g["opening"].is_null());
    assert!(!text.contains("the slice is done"), "no prompt text without prompts chosen");
    let (_, v) = make(&p, true);
    assert!(v["typed_check"]["groups"][0]["opening"].as_str().unwrap().starts_with("Status from the nightly job:"));
}

/// Whether coaching works (whole-product review, Plans): per habit, its use before and after each tip shown, set
/// against tips the daily limit held. Counts only, from analyses, over the whole history.
#[test]
fn the_coaching_measure_compares_shown_tips_with_tips_the_daily_limit_held() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    coaching(&p);
    let mut s = Seed::new(&p);
    s.skip_ids(500);
    s.held_tip("copilot-cli", "k3", NOW - 4 * 31 * 60 * MIN, vec!["k3".into()], "check_code");
    drop(s);
    let (text, v) = make(&p, false);
    let m = &v["coaching_measure"];
    assert_eq!(m["tasks_each_side"], 5);
    let habits = m["habits"].as_array().unwrap();
    let check = habits.iter().find(|h| h["move"] == "check_code").expect("check_code measured");
    assert_eq!(check["shown"]["tips"], 1, "{check}");
    assert_eq!(check["held_by_daily_limit"]["tips"], 1, "{check}");
    for arm in ["shown", "held_by_daily_limit"] {
        for side in ["before", "after"] {
            let c = &check[arm][side];
            assert!(
                c["checked"].as_u64().unwrap() > 0 && c["seen"].as_u64() <= c["checked"].as_u64(),
                "{arm} {side}: {c}"
            );
        }
    }
    assert!(!text.contains("Ask the agent to run the tests."), "counts only, never a tip's words");
}

/// DC-212: analysis asks Claude Code for the `sonnet` alias, so a newer Sonnet can answer. The file counts calls by
/// answering model and marks the ones that are not the model the scores were measured on.
#[test]
fn analysis_calls_are_counted_by_answering_model_against_the_measured_one() {
    let (_d, p) = seeded();
    let s = Seed::new(&p);
    s.store
        .insert_judge_call(&aiq_store::NewJudgeCall {
            call_id: "call-newer-sonnet",
            task_id: "t-newer",
            run: 1,
            provider: "claude-code",
            model: Some("claude-sonnet-6"),
            started_utc_ms: NOW - 60_000,
            latency_ms: 9_000,
            outcome: "ok",
            code: None,
            input_chars: 6_000,
            tool_session_id: None,
            cost_usd: Some(0.02),
            tokens_in: None,
            tokens_out: None,
        })
        .unwrap();
    s.store
        .insert_kind_label(&aiq_store::KindLabelRow {
            label_id: "lbl-newer-haiku".into(),
            task_id: "t-newer".into(),
            surface: "claude-code".into(),
            surface_session_id: "s-newer".into(),
            provider: "claude-code".into(),
            model: Some("claude-haiku-6".into()),
            outcome: "ok".into(),
            job: Some("code_change".into()),
            job_confidence: Some(0.9),
            task_type: Some("fix_bug".into()),
            task_type_confidence: Some(0.9),
            requested_utc_ms: NOW - 60_000,
            started_utc_ms: NOW - 60_000,
            latency_ms: 900,
            tokens_in: None,
            tokens_out: None,
            cost_usd: None,
            utc_ms: NOW - 59_000,
        })
        .unwrap();
    drop(s);
    let (_, v) = make(&p, false);
    let labels = v["label_calls"]["by_model"].as_array().expect("label by_model");
    let label = labels.iter().find(|r| r["model"] == "claude-haiku-6").expect("the newer label model is counted");
    assert_eq!((label["measured_on"].as_str(), label["moved"].as_bool()), (Some("claude-haiku-5-5"), Some(true)));
    let by = v["analysis_calls"]["by_model"].as_array().expect("by_model");
    let row = |tool: &str, model: &str| by.iter().find(|r| r["tool"] == tool && r["model"] == model).cloned();
    let moved = row("claude-code", "claude-sonnet-6").expect("the newer model is counted");
    assert_eq!(moved["count"], 1);
    assert_eq!(moved["measured_on"], "claude-sonnet-5-5");
    assert_eq!(moved["moved"], true);
    let same = row("claude-code", "claude-sonnet-5-5").expect("the measured model is counted");
    assert_eq!(same["moved"], false);
    assert!(by.iter().filter(|r| r["tool"] == "copilot-cli").all(|r| r["moved"].is_null()), "{by:?}");
}
