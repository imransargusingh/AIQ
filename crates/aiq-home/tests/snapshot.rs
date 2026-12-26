//! Read-model tests over a seeded store (design aiq-home-app, Test plan: Integration).
#[path = "support/seed.rs"]
mod seed;

use aiq_core::pack::BundledPack;
use aiq_core::paths::Paths;
use aiq_domain::PackSource;
use aiq_domain::clock::Now;
use aiq_home::{MAX_ITEMS, snapshot};
use seed::*;

fn now() -> Now {
    Now { utc_ms: NOW, offset_min: 0 }
}

fn snap(paths: &Paths) -> aiq_home::Snapshot {
    snapshot(paths, &BundledPack.load().unwrap(), now())
}

#[test]
fn missing_store_is_empty_and_creates_nothing() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let s = snap(&p);
    assert!(!s.status.store_found);
    assert!(s.status.error.is_none());
    assert_eq!((s.home.tasks_in_window, s.data.events, s.tasks.len()), (0, 0, 0));
    assert_eq!(s.home.weeks.len(), 4);
    assert_eq!(s.settings.daily_cap, 5, "pack default");
    assert!(!p.db().exists(), "a read must never create the store");
}

#[test]
fn tasks_follow_the_task_rule_window_and_set_aside() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    standard(&p, false);
    let s = snap(&p);
    assert!(s.status.error.is_none(), "{:?}", s.status.error);
    // cc1 (3 prompts), cp1 x2 (gap split), vscode v1 (one chat, 2 prompts), cc2 (deleted text), cp2 = 6. Old and pipeline excluded.
    let shape: Vec<(&str, u32)> = s.tasks.iter().map(|t| (t.tool.as_str(), t.prompts)).collect();
    assert_eq!(
        shape,
        vec![
            ("copilot-cli", 1),
            ("claude-code", 3),
            ("copilot-cli", 1),
            ("copilot-cli", 1),
            ("vscode", 2),
            ("claude-code", 1)
        ]
    );
    assert_eq!(s.home.tasks_in_window, 6);
    assert!(s.tasks.iter().all(|t| t.origin == "live"));
    // Judged tasks carry their current judgment; the rest stay unjudged (nothing guessed).
    let judged: Vec<(&str, Option<u8>)> =
        s.tasks.iter().filter(|t| t.judgment.is_some()).map(|t| (t.tool.as_str(), t.rung)).collect();
    assert_eq!(judged, vec![("claude-code", Some(2)), ("copilot-cli", Some(1))]);
    assert!(s.tasks.iter().filter(|t| t.judgment.is_none()).all(|t| t.rung.is_none() && t.job.is_none()));
    assert_eq!((s.home.judged, s.home.uncertain), (2, 1));
    assert_eq!(s.home.rungs, [0, 1, 0, 0, 0], "Uncertain judgments are not counted on a rung");
    assert_eq!(s.home.most_common_rung, Some(2));
    // Next steps are per kind of task now (coaching): two judged tasks of unknown kind make no row.
    assert!(s.coaching.opportunities.is_empty());
    assert_eq!(s.coaching.untyped, 1, "the non-Uncertain judged task has no kind yet (j1)");
    let j = s.tasks[1].judgment.as_ref().unwrap();
    assert_eq!(j.evidence[1], "You checked the diff before keeping it <b>bold</b>.", "kept as text");
    assert_eq!((j.read_prompts, j.read_actions), (3, true));
    // Two judgments' calls landed today (local midnight 00:00, NOW is 12:00): 4 calls, 2 tasks, Claude's cost only.
    assert_eq!((s.home.judge_today.tasks, s.home.judge_today.calls), (2, 4));
    assert!((s.home.judge_today.cost_usd.unwrap() - 0.04).abs() < 1e-9);
    assert_eq!(s.tasks[1].folder.as_deref(), Some(AIQ));
    assert_eq!(s.tasks[4].folder, None, "vscode prompts carried no folder");
    assert!(s.tasks.iter().all(|t| t.folder.as_deref() != Some(PIPELINE)));
    assert_eq!(s.home.set_aside.len(), 3, "pipeline and two AIQ probe folders");
    assert_eq!((s.home.set_aside[0].folder.as_str(), s.home.set_aside[0].runs), (PIPELINE, 12));
    // Weeks: oldest first, last ends now: [-28d,-21d) [-21d,-14d) [-14d,-7d) [-7d,now). Tasks at -20d, -16d | -9d x2 | -2d, -30min.
    let w: Vec<u32> = s.home.weeks.iter().map(|w| w.tasks).collect();
    assert_eq!(w, vec![0, 2, 2, 2]);
    assert_eq!(s.home.by_tool[0], ("copilot-cli".to_string(), 3));
}

#[test]
fn a_session_captured_live_and_imported_is_one_task() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let t0 = NOW - 2 * DAY;
    // VS Code agent mode: the hooks saw two prompts; Copilot's own log (imported) also holds the one typed while
    // the agent worked, and its copies of the other two land 2-3 s later.
    let v1 = s.prompt("vscode", "S", t0, Some(AIQ), "fix the build");
    s.prompt("vscode", "S", t0 + 10 * MIN, Some(AIQ), "now the tests");
    s.imported_session(
        "copilot-cli",
        "S",
        AIQ,
        "imported",
        &[
            (t0 + 2_500, "fix the build"),
            (t0 + 5 * MIN, "use the other runner"),
            (t0 + 10 * MIN + 3_000, "now the tests"),
        ],
    );
    // Claude Code: the same session twice, nothing extra.
    let c1 = s.prompt("claude-code", "C", t0 + DAY, Some(AIQ), "write the spec");
    s.imported_session("claude-code", "C", AIQ, "imported", &[(t0 + DAY + 1_000, "write the spec")]);
    // Imported only (before live capture began): a task as before.
    s.imported_session("claude-code", "OLD", AIQ, "imported", &[(t0 - DAY, "an older session")]);
    let snap = snap(&p);
    assert!(snap.status.error.is_none(), "{:?}", snap.status.error);
    let shape: Vec<(&str, &str, u32, &str)> =
        snap.tasks.iter().map(|t| (t.task_id.as_str(), t.tool.as_str(), t.prompts, t.origin)).collect();
    assert_eq!(
        shape,
        vec![
            (c1.as_str(), "claude-code", 1, "live"),
            (v1.as_str(), "vscode", 3, "live"),
            ("import:claude-code:OLD:0", "claude-code", 1, "imported"),
        ]
    );
    let merged = &snap.tasks[1];
    assert_eq!(merged.members[1].0, "import:copilot-cli:S:2", "the prompt only the import holds joins in order");
    assert_eq!(merged.folder.as_deref(), Some(AIQ));
    assert_eq!(snap.home.tasks_in_window, 3);
}

#[test]
fn tips_settings_and_data() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    standard(&p, false);
    let s = snap(&p);
    assert_eq!(s.tips.len(), 2);
    assert_eq!(s.tips[0].tool, "copilot-cli");
    assert!(!s.tips[0].opened);
    assert!(s.tips[1].opened);
    assert!(s.tips[1].noticed.starts_with("This request went round"));
    assert_eq!(s.home.tips_today, 1);
    assert_eq!(s.settings.daily_cap, 3);
    assert_eq!(s.settings.copilot_tip_stays, "next-prompt");
    assert!(s.settings.copilot_tip_in_chat && s.settings.tip_popup && s.settings.tip_highlight, "all on by default");
    assert_eq!((s.data.events, s.data.prompts, s.data.turn_ends), (13, 11, 2));
    assert_eq!(s.data.items.len(), 13);
    let deleted: Vec<_> = s.data.items.iter().filter(|i| i.deleted).collect();
    assert_eq!(deleted.len(), 1);
    assert!(deleted[0].text.is_none());
    assert!(s.data.items.iter().filter(|i| i.kind == "stop").all(|i| !i.deleted && i.text.is_none()));
    assert!(s.data.items.windows(2).all(|w| w[0].ts_ms >= w[1].ts_ms), "newest first");
    assert_eq!(s.status.last_event_ms, Some(NOW - 30 * MIN));
    assert!(s.data.store_bytes > 0);
}

#[test]
fn imported_tasks_are_tasks_and_automated_ones_are_not() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    standard(&p, true);
    let s = snap(&p);
    assert!(s.status.error.is_none(), "{:?}", s.status.error);
    let imported: Vec<_> = s.tasks.iter().filter(|t| t.origin == "imported").collect();
    assert_eq!(imported.len(), 1, "automated imported session is set aside");
    assert_eq!(imported[0].prompts, 2);
    assert_eq!(imported[0].folder.as_deref(), Some(FORESIGHT), "folder normalised like live folders");
    assert_eq!(s.home.imported_in_window, 1);
    assert_eq!((s.data.imported_sessions, s.data.imported_events), (1, 6));
}

#[test]
fn paused_flag_is_read() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    standard(&p, false);
    aiq_core::control::set_paused(&p, true, std::time::Duration::from_millis(20)).unwrap();
    assert!(snap(&p).status.paused);
}

#[test]
fn unreadable_store_reports_code_not_a_panic() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    p.ensure_dirs().unwrap();
    std::fs::write(p.db(), b"this is not a sqlite database, it is just text padded out to a page").unwrap();
    let s = snap(&p);
    assert!(s.status.store_found);
    assert!(s.status.error.as_deref().unwrap().starts_with("AIQ-HOME-STORE-READ"), "{:?}", s.status.error);
    assert_eq!(s.tasks.len(), 0);
}

#[test]
fn read_never_writes_the_store() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    standard(&p, false);
    let before = std::fs::read(p.db()).unwrap();
    let st = aiq_store::Store::open_read_only(&p.db()).unwrap();
    assert!(st.raw().execute("INSERT INTO setting_change (key, value, utc_ms) VALUES ('x', 'y', 1)", []).is_err());
    drop(st);
    let _ = snap(&p);
    assert_eq!(before, std::fs::read(p.db()).unwrap());
}

#[test]
fn items_are_capped_counts_exact_and_read_is_fast() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    // 5,000 prompts over 30 days in 250 sessions: the design's performance case.
    for i in 0..5_000i64 {
        let at = NOW - 29 * DAY + i * (29 * DAY / 5_000);
        s.prompt("claude-code", &format!("s{}", i / 20), at, Some(AIQ), "write tests for the parser module");
    }
    drop(s);
    let mut times = Vec::new();
    let mut last = None;
    for _ in 0..10 {
        let snap = snap(&p);
        times.push(snap.status.read_ms);
        last = Some(snap);
    }
    let snap = last.unwrap();
    assert_eq!(snap.data.events, 5_000);
    assert_eq!(snap.data.items.len(), MAX_ITEMS);
    assert!(snap.data.items_capped);
    assert_eq!(snap.home.tasks_in_window, 250);
    times.sort_unstable();
    let p95 = times[9];
    eprintln!("snapshot read_ms over 10 runs (5,000 prompts): {times:?}");
    // Debug builds are slower than release; the design's 150 ms budget is checked with headroom.
    assert!(p95 <= 600, "snapshot p95 {p95} ms");
}

/// Task detail (design aiq-home-deferred-pages E8, E9): the same task as the list, with its prompts in order.
#[test]
fn task_detail_lists_the_tasks_prompts_live_and_imported() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    standard(&p, true);
    let pack = BundledPack.load().unwrap();
    let s = snap(&p);
    let cc1 = s.tasks.iter().find(|t| t.tool == "claude-code" && t.prompts == 3).unwrap();
    let det = aiq_home::task_detail(&p, &pack, now(), &cc1.task_id).unwrap();
    assert_eq!(&det.task, cc1);
    let texts: Vec<_> = det.prompts.iter().map(|x| x.text.as_deref().unwrap()).collect();
    assert_eq!(
        texts,
        vec![
            "refactor the login handler to return typed errors",
            "refactor login handler so it returns typed errors",
            "please refactor the login handler, typed errors returned"
        ]
    );
    assert!(det.prompts.windows(2).all(|w| w[0].ts_ms < w[1].ts_ms));

    // Deleted text: the prompt stays, marked deleted.
    let gone = s.tasks.iter().find(|t| t.first_ms == NOW - 20 * DAY).unwrap();
    let det = aiq_home::task_detail(&p, &pack, now(), &gone.task_id).unwrap();
    assert_eq!((det.prompts.len(), det.prompts[0].text.is_none(), det.prompts[0].deleted), (1, true, true));

    // Imported: text from the import tables.
    let imp = s.tasks.iter().find(|t| t.origin == "imported").unwrap();
    let det = aiq_home::task_detail(&p, &pack, now(), &imp.task_id).unwrap();
    let texts: Vec<_> = det.prompts.iter().map(|x| x.text.as_deref().unwrap()).collect();
    assert_eq!(texts, vec!["plan the migration", "go"]);

    assert!(aiq_home::task_detail(&p, &pack, now(), "no-such-task").is_none());
    // The snapshot never carries prompt ids or text per task.
    let json = serde_json::to_string(&s).unwrap();
    assert!(!json.contains("members"));
}

#[test]
fn setup_done_follows_the_flag() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    assert!(!snap(&p).setup.done);
    aiq_core::control::finish_setup(&p).unwrap();
    let s = snap(&p);
    assert!(s.setup.done);
    assert_eq!(s.setup.tools.iter().map(|t| t.tool).collect::<Vec<_>>(), vec!["claude-code", "copilot", "vscode"]);
}

#[test]
fn tour_seen_follows_its_own_flag() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    aiq_core::control::finish_setup(&p).unwrap();
    assert!(!snap(&p).setup.tour_seen, "finishing setup doesn't count as seeing the tour");
    aiq_core::control::mark_tour_seen(&p).unwrap();
    assert!(snap(&p).setup.tour_seen);
}

/// A coaching judgment: Delegated, the person ran the checks (the kind coaches the step-3 moves).

#[test]
fn coaching_split_kinds_habits_and_settings_derive_from_judgments() {
    let d = tempfile::TempDir::new().unwrap();
    let paths = Paths::at(d.path());
    let mut sd = Seed::new(&paths);
    let mut ids = vec![];
    // Eleven tasks two hours apart, so each prompt is its own task.
    for i in 0..11 {
        ids.push(sd.prompt(
            "copilot-cli",
            &format!("s{i}"),
            NOW - (i + 1) * 2 * 60 * MIN,
            Some(AIQ),
            "write unit tests for the parser",
        ));
    }
    for (i, id) in ids.iter().enumerate() {
        let row = match i {
            0..=5 => coach_row(id, "code_change", "tests", 3, "judged", 0), // finished
            6 => coach_row(id, "code_change", "tests", 3, "judged", 1), // corrected: could finish (tests coaches 3 → 4)
            7 | 8 => coach_row(id, "code_change", "fix_bug", 1, "right_rung", 0), // needs you
            9 => coach_row(id, "code_change", "fix_bug", 1, "right_rung", 0),
            _ => coach_row(id, "code_change", "tests", 3, "uncertain", 0), // left out
        };
        sd.store.insert_judgment(&row).unwrap();
    }
    sd.store
        .insert_guidance_flag(&aiq_store::GuidanceFlagRow {
            job: "code_change".into(),
            task_type: "fix_bug".into(),
            move_id: "brief".into(),
            action: "flag".into(),
            reason: Some("other".into()),
            note: None,
            utc_ms: NOW - MIN,
        })
        .unwrap();
    sd.store
        .insert_tip_feedback(&aiq_store::TipFeedbackRow {
            card_id: None,
            tip_id: "next_rung.agent_checks".into(),
            answer: "off".into(),
            surface: "cli".into(),
            utc_ms: NOW - MIN,
        })
        .unwrap();
    drop(sd);
    let s = snap(&paths);
    let c = &s.coaching;
    assert_eq!((c.split.tasks, c.split.finished, c.split.could, c.split.needs, c.split.uncertain), (10, 6, 1, 3, 1));
    assert_eq!(c.split.finished + c.split.could + c.split.needs, c.split.tasks);
    assert!(c.rule.contains("Delegated or higher") && c.rule.contains("no re-prompt correcting"));
    let tests = c.kinds.iter().find(|k| k.task_type == "tests").unwrap();
    assert_eq!(
        (tests.state, tests.today, tests.potential, tests.tasks, tests.uncertain),
        ("coach", Some(3), Some(4), 8, 1)
    );
    assert_eq!(tests.label, "Writing tests");
    assert_eq!(tests.next.as_ref().unwrap().move_id, "written_brief");
    assert_eq!(tests.last_gap.as_deref(), Some("Give the agent <b>a brief</b>."), "judge text kept as plain text");
    let fix = c.kinds.iter().find(|k| k.task_type == "fix_bug").unwrap();
    assert_eq!(fix.state, "right_rung");
    assert_eq!(c.opportunities.len(), 1);
    assert_eq!(c.opportunities[0].task_type, "tests");
    assert!(c.habits.iter().any(|h| h.move_id == "agent_checks" && h.state == "not_yet" && h.eligible == 10));
    assert!(c.habits.iter().any(|h| h.move_id == "brief" && h.state == "adopted"));
    assert_eq!(s.settings.next_rung_tips, "auto");
    assert!(s.settings.next_rung_on && !s.settings.guess_auto_off);
    assert_eq!(s.settings.tips_off, vec!["next_rung.agent_checks".to_string()]);
    let j = s.tasks.iter().find(|t| t.task_id == ids[0]).unwrap().judgment.as_ref().unwrap();
    assert_eq!(j.task_type_label, Some("Writing tests"));
    assert_eq!(c.weeks.iter().map(|w| w.tasks).sum::<u32>(), 10);
}

#[test]
fn progress_compares_each_kinds_typical_rung_over_two_30_day_halves() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    progress(&p);
    let s = snap(&p);
    assert!(s.status.error.is_none(), "{:?}", s.status.error);
    let c = &s.coaching;
    assert_eq!((c.progress_days, c.progress_min, c.habit_change_min, c.shift_days), (30, 3, 5, 14));
    let got: Vec<_> = c
        .progress
        .iter()
        .map(|r| (r.task_type.as_str(), r.trend, r.recent, r.earlier, r.uncertain, r.recent_rung, r.earlier_rung))
        .collect();
    assert_eq!(
        got,
        vec![
            ("tests", "up", 5, 5, 1, Some(3), Some(2)),
            ("spec", "down", 5, 5, 0, Some(2), Some(3)),
            ("feature", "same", 3, 3, 0, Some(3), Some(1)),
            ("fix_bug", "same", 3, 3, 0, Some(1), Some(1)),
            ("refactor", "too_few", 1, 1, 0, Some(2), Some(2)),
        ],
        "the earlier half is older than the 30-day window; feature's flip is within chance"
    );
    // The earlier half reaches progress only: the window's tasks stay the last 30 days.
    assert!(s.tasks.iter().all(|t| t.first_ms >= NOW - 30 * DAY));
    // The Kind page's chart draws what the trend compared: both halves, Uncertain marked (whole-product review: it
    // drew only the 30-day window, so the earlier half was never on it).
    for r in &c.progress {
        let pts = &r.points;
        assert_eq!(pts.len() as u32, r.recent + r.earlier + r.uncertain, "{}", r.task_type);
        assert!(pts.windows(2).all(|w| w[0].first_ms <= w[1].first_ms), "oldest first");
        let earlier = pts.iter().filter(|x| !x.uncertain && x.first_ms < NOW - 30 * DAY).count() as u32;
        assert_eq!(earlier, r.earlier, "{}: the earlier half is on the chart", r.task_type);
    }
    let tests = c.progress.iter().find(|r| r.task_type == "tests").unwrap();
    assert_eq!(tests.points.iter().filter(|x| x.uncertain).count(), 1);
    let hc: Vec<_> = c
        .habit_changes
        .iter()
        .map(|h| {
            (
                h.task_type.as_str(),
                h.move_id.as_str(),
                h.dir,
                h.earlier_seen,
                h.earlier_eligible,
                h.recent_seen,
                h.recent_eligible,
            )
        })
        .collect();
    assert_eq!(hc, vec![("tests", "written_brief", "up", 0, 5, 5, 5)]);
    // An empty store has no rows but still says the window and minimum.
    let e = tempfile::tempdir().unwrap();
    let es = snap(&Paths::at(e.path()));
    assert!(es.coaching.progress.is_empty() && es.coaching.habit_changes.is_empty());
    assert_eq!((es.coaching.progress_days, es.coaching.progress_min), (30, 3));
}

#[test]
fn milestones_read_the_whole_history_and_stay_out_of_projects() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    progress(&p);
    // Three Delegated clean-ups 100 to 104 days ago: older than the progress halves, still a milestone.
    let mut s = Seed::new(&p);
    s.skip_ids(30_000);
    for (i, days) in [104, 102, 100].iter().enumerate() {
        let at = NOW - days * DAY;
        let se = format!("old{i}");
        let id = s.prompt("copilot-cli", &se, at, Some(AIQ), "tidy the cart module");
        s.stop("copilot-cli", &se, at + 3 * MIN);
        s.store.insert_judgment(&coach_row(&id, "code_change", "refactor", 3, "judged", 0)).unwrap();
    }
    drop(s);
    let snap = snap(&p);
    assert!(snap.status.error.is_none(), "{:?}", snap.status.error);
    let c = &snap.coaching;
    assert_eq!((c.milestone_tasks, c.milestone_days), (3, 30));
    let got: Vec<_> = c
        .milestones
        .iter()
        .map(|m| (m.task_type.as_str(), m.kind, m.rung, m.from_rung, (NOW - m.earned_ms) / DAY))
        .collect();
    assert!(got.contains(&("refactor", "reached", 3, None, 100)), "{got:?}");
    assert!(got.contains(&("tests", "reached", 3, None, 5)), "{got:?}");
    // tests' first Delegated task is 9 days old, so its move has not held `MOVE_HOLD_DAYS` (10): not a milestone yet.
    assert!(!got.iter().any(|m| m.0 == "tests" && m.1 == "moved_up"), "{got:?}");
    // ...so it shows as moving up, with the days it has held (Imran 2026-12-11).
    let mv: Vec<_> = c.milestones_moving.iter().map(|m| (m.task_type.as_str(), m.from_rung, m.rung)).collect();
    assert_eq!(mv, vec![("tests", 2, 3)]);
    assert!((1..c.milestone_hold_days).contains(&c.milestones_moving[0].held_days), "{:?}", c.milestones_moving);
    assert!(snap.projects.iter().all(|p| p.coaching.milestones_moving.is_empty()), "whole record only");
    assert!(!got.iter().any(|m| m.0 == "feature" && m.2 == 3), "3 Delegated features spread over 33 days: {got:?}");
    let mut sorted = c.milestones.iter().map(|m| m.earned_ms).collect::<Vec<_>>();
    sorted.sort_by(|a, b| b.cmp(a));
    assert_eq!(sorted, c.milestones.iter().map(|m| m.earned_ms).collect::<Vec<_>>(), "newest first");
    // tests reached Delegated; its 5 recent tasks hold no Orchestrated one, so it is not near.
    assert!(c.milestones_near.iter().all(|n| n.have >= 1 && n.have < 3 && n.rung >= 2), "{:?}", c.milestones_near);
    assert!(!c.milestones_near.iter().any(|n| n.task_type == "tests"), "{:?}", c.milestones_near);
    assert!(snap.projects.iter().all(|p| p.coaching.milestones.is_empty()), "whole record only");
    assert!(snap.tasks.iter().all(|t| t.first_ms >= NOW - 30 * DAY), "old tasks never join the window");
}

#[test]
fn projects_split_home_by_folder_and_add_up() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    coaching(&p);
    let s = snap(&p);
    assert!(s.status.error.is_none(), "{:?}", s.status.error);
    let rows: Vec<(&str, &str, u32, u32, u32, bool)> = s
        .projects
        .iter()
        .map(|x| {
            (x.key.as_str(), x.name.as_str(), x.tasks_in_window, x.coaching.split.up, x.coaching.split.tasks, x.renamed)
        })
        .collect();
    // aiq: 12 tasks, 11 judged sure (one Uncertain); 3 could move up a rung (the tests task with a correction
    // and the 2 refactors; the other tests tasks are finished). foresight: the 4 specs, all one rung from
    // Delegated, but under the split minimum (10), so it ranks after aiq.
    assert_eq!(rows, vec![(AIQ, "aiq", 12, 3, 11, false), (FORESIGHT, "foresight", 4, 4, 4, false)]);
    // The projects add up to Home.
    let sum = |f: &dyn Fn(&aiq_home::Project) -> u32| s.projects.iter().map(f).sum::<u32>();
    assert_eq!(sum(&|x| x.tasks_in_window), s.home.tasks_in_window);
    assert_eq!(sum(&|x| x.judged), s.home.judged);
    for r in 0..5 {
        assert_eq!(sum(&|x| x.rungs[r]), s.home.rungs[r], "rung {}", r + 1);
    }
    assert_eq!(sum(&|x| x.coaching.split.tasks), s.coaching.split.tasks);
    // Same rules on the project's tasks only: foresight's one kind is the spec, with its next step.
    let f = &s.projects[1];
    assert_eq!(f.most_common_rung, Some(2));
    let kinds: Vec<(&str, &str)> = f.coaching.kinds.iter().map(|k| (k.task_type.as_str(), k.state)).collect();
    assert_eq!(kinds, vec![("spec", "coach")]);
    assert_eq!(f.coaching.opportunities.len(), 1);
    assert_eq!(f.weeks.iter().map(|w| w.tasks).sum::<u32>(), 4);
}

#[test]
fn a_renamed_project_keeps_its_name_and_an_empty_name_goes_back() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    s.prompt("claude-code", "a", NOW - DAY, Some(AIQ), "fix the build");
    s.prompt("vscode", "b", NOW - 2 * DAY, None, "explain this");
    s.setting(&format!("project_name.{AIQ}"), "AI coach", NOW - 3 * DAY);
    drop(s);
    let names = |s: &aiq_home::Snapshot| -> Vec<(String, bool)> {
        let mut v: Vec<_> = s.projects.iter().map(|x| (x.name.clone(), x.renamed)).collect();
        v.sort();
        v
    };
    assert_eq!(names(&snap(&p)), vec![("AI coach".into(), true), (aiq_home::NO_FOLDER.into(), false)]);
    Seed::new(&p).setting(&format!("project_name.{AIQ}"), "", NOW - DAY);
    assert_eq!(names(&snap(&p)), vec![(aiq_home::NO_FOLDER.into(), false), ("aiq".into(), false)]);
}

/// Design live-rung-trend C: the open task's estimate after each turn, from recorded actions only.
#[test]
fn live_trend_reads_the_open_task_turn_by_turn() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    coaching(&p);
    open_task(&p);
    let s = snap(&p);
    let l = s.live.first().expect("a task is open");
    assert_eq!(s.live.len(), 1, "one task open");
    assert_eq!((l.trend.surface.as_str(), l.trend.prompts, l.trend.working), ("copilot-cli", 5, true));
    // Turn 1 only read files (Assisted); turn 2 edited from a full brief (Delegated); turn 3 is the third prompt
    // (Directed); turn 4 was not recorded, so it adds nothing and the estimate stays.
    let rungs: Vec<Option<u8>> = l.trend.steps.iter().map(|x| x.rung).collect();
    assert_eq!(rungs, [Some(1), Some(3), Some(2), Some(2)]);
    assert_eq!(l.trend.unrecorded, [4]);
    assert_eq!(l.trend.unrecorded_why, ["read_error"]);
    assert_eq!((l.trend.rung, l.trend.could), (Some(2), Some(3)), "could reach comes from the spec kind's row");
    assert_eq!(l.kind, Some("Writing a spec or PRD"));
    assert_eq!(l.trend.tip.as_ref().map(|t| t.turn), Some(3));
    assert!(s.tasks.iter().any(|t| t.task_id == l.task_id), "opens a task the list has");
    let json = serde_json::to_string(l).unwrap();
    assert!(!json.contains("tighten the wording") && !json.contains("Write the spec"), "no prompt text in the card");
}

/// Imran 2026-12-04: the Right now card named an open task "Looking up a fact" while the Tasks list said "Not
/// classified yet" for the same task. The list now carries the first-prompt label the card reads, so both name the
/// kind alike until the analysis names the job.
#[test]
fn the_tasks_list_names_an_open_task_as_the_right_now_card_does() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    coaching(&p);
    open_task(&p);
    let s = snap(&p);
    let l = s.live.first().expect("a task is open");
    let t = s.tasks.iter().find(|t| t.task_id == l.task_id).expect("the list has the open task");
    assert!(t.judgment.is_none() && t.job.is_none(), "not analyzed yet");
    let so_far = t.so_far.as_ref().expect("the list names the label's kind");
    assert_eq!((so_far.job.as_str(), so_far.kind), ("write_doc", l.kind));
    let json = serde_json::to_value(t).unwrap();
    assert_eq!(json["so_far"]["kind"], "Writing a spec or PRD");
}

/// Imran 2026-12-05: the Right now card's task name links to the task's page. That page, for a task still open,
/// says when AIQ will analyze it: never "isn't listed any more", never an empty analysis.
#[test]
fn the_right_now_cards_link_opens_a_page_that_says_when_the_open_task_is_analyzed() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    coaching(&p);
    let mut seed = open_task(&p);
    seed.setting("judge", "auto", NOW - 60 * MIN);
    drop(seed);
    let s = snap(&p);
    let l = s.live.first().expect("a task is open");
    let pack = BundledPack.load().unwrap();
    let det = aiq_home::task_detail(&p, &pack, now(), &l.task_id).expect("the open task has a page");
    assert_eq!(det.task.task_id, l.task_id);
    assert_eq!(det.analysis.state, "open");
    assert!(det.analysis.closes_ms.is_some_and(|c| c > now().utc_ms), "{:?}", det.analysis.closes_ms);
    assert_eq!(det.prompts.len() as u32, l.trend.prompts, "the page lists the prompts the card counts");
}

/// Several open tasks (Imran 2026-11-07, option A): every live session with a turn ended inside the idle gap,
/// the newest activity first. A session whose first turn is still running, or whose last event is older than the
/// gap, is not open on the card.
#[test]
fn live_trend_lists_every_open_task_newest_activity_first() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    coaching(&p);
    let mut s = open_task(&p);
    s.prompt("vscode", "vs2", NOW - 9 * MIN, Some(AIQ), "fix the date parser in src/parse.rs and run its tests");
    s.stop("vscode", "vs2", NOW - MIN / 2);
    s.prompt("claude-code", "cc3", NOW - MIN, Some(AIQ), "write tests for the export");
    s.prompt("claude-code", "old", NOW - 50 * MIN, Some(AIQ), "rename the module");
    s.stop("claude-code", "old", NOW - 40 * MIN);
    drop(s);
    let snap = snap(&p);
    let open: Vec<(&str, &str)> =
        snap.live.iter().map(|l| (l.trend.surface.as_str(), l.trend.session.as_str())).collect();
    assert_eq!(open, [("vscode", "vs2"), ("copilot-cli", "live1")], "newest activity first; running and idle left out");
    for l in &snap.live {
        let t = snap.tasks.iter().find(|t| t.task_id == l.task_id).expect("each opens a task the list has");
        assert_eq!(l.folder, t.folder, "the chip names the task's own project");
    }
    assert_ne!(snap.live[0].task_id, snap.live[1].task_id);
    // The running one is not lost (Imran 2026-11-08): the card names it as starting until its first turn ends.
    let starting: Vec<(&str, u32, bool)> =
        snap.starting.iter().map(|x| (x.surface.as_str(), x.prompts, x.working)).collect();
    assert_eq!(starting, [("claude-code", 1, true)]);
    assert_eq!(snap.starting[0].first_ms, NOW - MIN);
    // Each tool's newest event, newest first, and the newest overall from the same read.
    let seen: Vec<(&str, i64)> = snap.seen.iter().map(|x| (x.surface.as_str(), x.last_ms)).collect();
    assert!(seen.windows(2).all(|w| w[0].1 >= w[1].1), "newest first: {seen:?}");
    assert!(seen.contains(&("vscode", NOW - MIN / 2)) && seen.contains(&("claude-code", NOW - MIN)), "{seen:?}");
    assert_eq!(seen.len(), 3, "one row per tool: {seen:?}");
    assert_eq!(snap.status.last_event_ms, Some(snap.seen[0].last_ms));
}

/// Imran 2026-11-14: a Copilot session open on the Devbox was missing from Right now on the laptop, while the card's
/// "last turn" line showed that Devbox turn as this computer's. Every computer's open task shows, each naming its
/// computer, and each tool's newest event is kept per computer so the card can name where it happened.
#[test]
fn right_now_shows_every_computers_open_task_and_names_the_computer() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    coaching(&p);
    more_open_tasks(&p); // this computer: VS Code and Claude Code, no Copilot
    // The Devbox: an open Copilot task, carried here by a real change file (sync), as over Remote Desktop.
    let dv = tempfile::tempdir().unwrap();
    let mut devbox = open_task(&Paths::at(dv.path()));
    let devbox_id = devbox.store.device_id().unwrap();
    let mut text = String::new();
    devbox
        .store
        .sync_export(
            100_000,
            |seg| {
                text = seg.to_jsonl("test");
                Ok(())
            },
            NOW,
        )
        .unwrap()
        .expect("the Devbox has rows to send");
    let seg = aiq_store::sync::Segment::from_jsonl(&text).unwrap();
    let mut here = aiq_store::Store::open(&p.db()).unwrap();
    assert!(matches!(here.sync_apply(&seg, NOW).unwrap(), aiq_store::sync::Applied::Done { .. }));
    drop(here);
    let snap = snap(&p);
    let dev: Vec<_> = snap.live.iter().filter(|l| l.computer.is_some()).collect();
    assert_eq!(dev.len(), 1, "the Devbox's open task shows: {:?}", snap.live);
    assert_eq!((dev[0].trend.surface.as_str(), dev[0].trend.prompts), ("copilot-cli", 5));
    assert_eq!(dev[0].computer.as_deref(), Some(devbox_id.as_str()));
    let t = snap.tasks.iter().find(|t| t.task_id == dev[0].task_id).expect("opens the Devbox task the list has");
    assert_eq!(t.computer.as_deref(), Some(devbox_id.as_str()));
    assert!(snap.live.iter().any(|l| l.computer.is_none()), "this computer's open tasks stay");
    // One Copilot row per computer, newest first: the Devbox's recent turn is never read as this computer's.
    let copilot: Vec<(Option<&str>, i64)> =
        snap.seen.iter().filter(|x| x.surface == "copilot-cli").map(|x| (x.computer.as_deref(), x.last_ms)).collect();
    assert_eq!(copilot.len(), 2, "{copilot:?}");
    assert_eq!(copilot[0].0, Some(devbox_id.as_str()), "{copilot:?}");
    assert!(copilot[0].1 > NOW - 30 * MIN && copilot[1].1 < copilot[0].1 && copilot[1].0.is_none(), "{copilot:?}");
    assert!(snap.seen.iter().filter(|x| x.surface != "copilot-cli").all(|x| x.computer.is_none()));
}

/// Imran 2026-12-26: Right now said "nothing in progress" on the laptop while all three Devboxes ran Copilot CLI work.
/// On SJZWD the person's last typed turn had ended hours before; the parent session ran on by itself (sub-agents'
/// notices), and AIQ kept no trace of those turns. The agent's own turns (`agent_activity`, synced) keep the person's
/// task open, named for its computer, until the agent too has been quiet for the idle gap.
#[test]
fn right_now_keeps_a_devbox_task_open_while_its_agent_works_on_after_the_persons_last_turn() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    coaching(&p);
    let dv = tempfile::tempdir().unwrap();
    let mut devbox = open_task(&Paths::at(dv.path()));
    devbox.stop("copilot-cli", "live1", NOW); // the person's last turn ends
    let quiet = NOW + 3 * 60 * MIN; // three hours on, the agent still runs the plan
    for (at, kind) in [(quiet - 20 * MIN, "prompt"), (quiet - 12 * MIN, "stop"), (quiet - 10 * MIN, "prompt")] {
        assert!(devbox.store.insert_agent_activity("copilot-cli", "live1", at, kind, "not-typed").unwrap());
    }
    devbox.store.insert_agent_activity("copilot-cli", "live1", quiet - 5 * MIN, "stop", "not-typed").unwrap();
    let devbox_id = devbox.store.device_id().unwrap();
    let mut text = String::new();
    devbox
        .store
        .sync_export(
            100_000,
            |seg| {
                text = seg.to_jsonl("test");
                Ok(())
            },
            quiet,
        )
        .unwrap()
        .expect("the Devbox has rows to send");
    let seg = aiq_store::sync::Segment::from_jsonl(&text).unwrap();
    let mut here = aiq_store::Store::open(&p.db()).unwrap();
    assert!(matches!(here.sync_apply(&seg, quiet).unwrap(), aiq_store::sync::Applied::Done { .. }));
    drop(here);
    let pack = BundledPack.load().unwrap();
    let at = |ms: i64| snapshot(&p, &pack, Now { utc_ms: ms, offset_min: 0 });
    let snap = at(quiet);
    let dev: Vec<_> = snap.live.iter().filter(|l| l.computer.is_some()).collect();
    assert_eq!(dev.len(), 1, "the agent is still at work: {:?}", snap.live);
    assert_eq!(dev[0].computer.as_deref(), Some(devbox_id.as_str()));
    assert_eq!((dev[0].trend.session.as_str(), dev[0].trend.prompts), ("live1", 5), "the person's prompts only");
    assert_eq!(dev[0].trend.agent_ms, Some(quiet - 5 * MIN), "the agent's newest turn");
    // The agent too quiet for the idle gap: the task has ended.
    let gone = at(quiet + 26 * MIN);
    assert!(gone.live.iter().all(|l| l.computer.is_none()), "{:?}", gone.live);
}

/// Judging off says since when only from a stored setting change (UI review item 8); never switched, no time.
#[test]
fn judging_says_when_it_was_last_switched() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    standard(&p, false);
    assert_eq!(snap(&p).settings.judge_since_ms, None, "never switched: no time");
    let mut seed = Seed::new(&p);
    seed.setting("judge", "auto", NOW - 3 * 60 * MIN);
    seed.setting("judge", "off", NOW - 2 * 60 * MIN);
    let s = snap(&p);
    assert_eq!(s.settings.judge, "off");
    assert_eq!(s.settings.judge_since_ms, Some(NOW - 2 * 60 * MIN), "the newest change");
}

#[test]
fn live_trend_goes_when_the_task_ends_or_is_switched_off() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    coaching(&p);
    let mut seed = open_task(&p);
    seed.stop("copilot-cli", "live1", NOW - MIN / 2); // the agent finished prompt 5
    let later = Now { utc_ms: NOW + 31 * MIN, offset_min: 0 };
    assert!(snapshot(&p, &BundledPack.load().unwrap(), later).live.is_empty(), "idle gap passed: the task ended");
    seed.setting("live_trend", "off", NOW - MIN);
    seed.prompt("claude-code", "cc9", NOW - MIN, Some(AIQ), "write tests for the export");
    let off = snap(&p);
    assert!(off.live.is_empty() && off.starting.is_empty(), "switched off: no open or starting task");
}

/// Imran 2026-12-09 (DC-197): Right now said nothing was in progress while Claude Code worked. The hooks send a
/// prompt and a turn end, nothing in between, so the idle gap closed a task 30 minutes into a turn the agent was
/// still working on. 14% of the laptop's turns in 30 days (126 of 904) ran past 30 minutes. A running turn keeps its
/// task open up to `RUNNING_TURN_MAX_MS`; a finished turn still ends the task one idle gap after it.
#[test]
fn right_now_keeps_a_task_whose_agent_is_still_working_past_the_idle_gap() {
    use aiq_core::live_trend::RUNNING_TURN_MAX_MS;
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    coaching(&p);
    let mut s = open_task(&p); // Copilot: the agent on prompt 5, sent a minute ago
    // Claude Code: a first turn running for 50 minutes, and a later turn of another session running for 45.
    s.prompt("claude-code", "long1", NOW - 50 * MIN, Some(AIQ), "port the importer and run its tests");
    s.prompt("claude-code", "long2", NOW - 80 * MIN, Some(AIQ), "fix the date parser in src/parse.rs");
    s.stop("claude-code", "long2", NOW - 70 * MIN);
    s.prompt("claude-code", "long2", NOW - 45 * MIN, Some(AIQ), "now the time zone cases");
    // Ended: its last turn finished 40 minutes ago. Abandoned: a prompt with no turn end, past the ceiling.
    s.prompt("claude-code", "done", NOW - 50 * MIN, Some(AIQ), "rename the module");
    s.stop("claude-code", "done", NOW - 40 * MIN);
    s.prompt("claude-code", "gone", NOW - RUNNING_TURN_MAX_MS - MIN, Some(AIQ), "write tests for the export");
    drop(s);
    let snap = snap(&p);
    let open: Vec<(&str, bool)> = snap.live.iter().map(|l| (l.trend.session.as_str(), l.trend.working)).collect();
    assert_eq!(open, [("live1", true), ("long2", true)], "the 45-minute turn is still in progress");
    let starting: Vec<(&str, i64)> = snap.starting.iter().map(|x| (x.surface.as_str(), x.first_ms)).collect();
    assert_eq!(starting, [("claude-code", NOW - 50 * MIN)], "the 50-minute first turn is still starting");
    assert!(snap.starting.iter().all(|x| x.working));
    // Past the ceiling, the running turns go too.
    let later = Now { utc_ms: NOW + RUNNING_TURN_MAX_MS, offset_min: 0 };
    let after = snapshot(&p, &BundledPack.load().unwrap(), later);
    assert!(after.live.is_empty() && after.starting.is_empty(), "{:?} {:?}", after.live.len(), after.starting);
}

/// The Set aside list (design aiq-home-app D11): per folder, the sessions AIQ still leaves out (live and imported) and the newest one, the
/// person's own tasks there it kept, and AIQ's own check folders after the person's.
#[test]
fn set_aside_rows_count_runs_kept_tasks_and_put_aiq_checks_last() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let check = r"c:\users\imran\appdata\local\temp\aiq-copilot-probe-1\run0";
    {
        let mut s = Seed::new(&p);
        s.store.insert_folder_rule(check, "set_aside", "aiq-check", "live", NOW - 5 * DAY).unwrap();
        s.set_aside(PIPELINE, NOW - 3 * DAY);
        for (sid, at) in [("a1", NOW - 3 * DAY), ("a2", NOW - 2 * DAY), ("me", NOW - DAY)] {
            s.store.insert_set_aside_session("copilot-cli", sid, PIPELINE, "template", at).unwrap();
        }
        // The person's session there: its second prompt rescued it, so it is recorded and kept, not set aside.
        s.prompt("copilot-cli", "me", NOW - DAY, Some(PIPELINE), "look at the failing job");
        s.prompt("copilot-cli", "me", NOW - DAY + MIN, Some(PIPELINE), "now fix it");
        s.imported_session(
            "copilot-cli",
            "old",
            r"C:\Users\Imran\source\repos\Pipeline",
            "automated",
            &[(NOW - 9 * DAY, "summarise record 9")],
        );
    }
    let s = snap(&p);
    assert!(s.status.error.is_none(), "{:?}", s.status.error);
    type Row<'a> = (&'a str, &'a str, bool, u32, Option<i64>, u32);
    let rows: Vec<Row> = s
        .home
        .set_aside
        .iter()
        .map(|r| (r.folder.as_str(), r.reason.as_str(), r.own, r.runs, r.last_ms, r.kept))
        .collect();
    assert_eq!(
        rows,
        vec![(PIPELINE, "burst", false, 3, Some(NOW - 2 * DAY), 1), (check, "aiq-check", true, 0, None, 0),],
        "2 live + 1 imported set aside; the rescued session is kept, not counted"
    );
    assert_eq!(s.home.set_aside[0].since_ms, NOW - 3 * DAY);
}

/// A turn whose stop has no turn_action row (the core never read its log) is not recorded, with the reason
/// `not_read`; a one-turn task with only that turn has no estimate.
#[test]
fn live_trend_names_a_turn_the_core_never_read() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = seed::Seed::new(&p);
    let brief = "Fix the failing parser test in tests/parse.rs. Context: it fails only on Windows paths; keep the \
                 public API unchanged and run the suite after";
    s.prompt("vscode", "vs9", NOW - 44 * MIN, Some(AIQ), brief);
    s.stop("vscode", "vs9", NOW - 2 * MIN);
    let l = snap(&p).live.into_iter().next().expect("a task is open");
    assert_eq!((l.trend.unrecorded.clone(), l.trend.unrecorded_why.clone()), (vec![1], vec!["not_read".to_string()]));
    assert_eq!(l.trend.rung, None);
}

/// Imran 2026-11-08: the card read "Nothing in progress" with Claude Code idle for a day while every turn was set
/// aside. The core notes each tool's newest set-aside activity (`aside.<surface>`); Home reads it for the card.
#[test]
fn set_aside_activity_reaches_the_card() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    standard(&p, false);
    let mut s = Seed::new(&p);
    s.skip_ids(10_000);
    let today = now().local_day();
    let v = format!("{} projects {today} 46", NOW - 2 * MIN);
    s.store.set_setting("aside.claude-code", &v, NOW - 2 * MIN).unwrap();
    s.store.set_setting("aside.copilot-cli", "not-a-time burst", NOW).unwrap();
    // Yesterday's count is not today's.
    s.store.set_setting("aside.vscode", &format!("{} template {} 9", NOW - DAY, today - 1), NOW - DAY).unwrap();
    s.prompt("claude-code", "today1", NOW - 5 * MIN, Some(AIQ), "fix the flaky login test in the api service");
    let mid = now().local_midnight_utc_ms();
    let want: u32 = s
        .store
        .raw()
        .query_row(
            "SELECT count(*) FROM event WHERE surface = 'claude-code' AND kind = 'prompt' AND ts_utc_ms >= ?1",
            [mid],
            |r| r.get(0),
        )
        .unwrap();
    assert!(want > 0);
    drop(s);
    let snap = snap(&p);
    let aside: Vec<(&str, i64, &str, u32)> =
        snap.aside.iter().map(|a| (a.surface.as_str(), a.last_ms, a.reason.as_str(), a.left_out_today)).collect();
    assert_eq!(
        aside,
        [("claude-code", NOW - 2 * MIN, "projects", 46), ("vscode", NOW - DAY, "template", 0)],
        "a malformed value is left out, not guessed"
    );
    assert_eq!(snap.aside[0].counted_today, want, "today's counted prompts come from the events");
}

/// Design task-tips: the task page shows the tip shown for the task (the same row as Tip history, with the person's
/// answer), the tip AIQ held back and why, and the funnel's no-tip reason.
#[test]
fn task_detail_shows_the_tasks_tips() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    standard(&p, false);
    let pack = BundledPack.load().unwrap();
    let s = snap(&p);
    let cp2 = s.tasks.iter().find(|t| t.first_ms == NOW - 30 * MIN).unwrap().task_id.clone();
    // A task with no tip shown (the deleted-text task), for the held tip.
    let cc1 = s.tasks.iter().find(|t| t.first_ms == NOW - 20 * DAY).unwrap().task_id.clone();
    assert!(!s.tips.iter().any(|t| t.task_id.as_deref() == Some(cc1.as_str())));

    // Shown: Tip history names the task, and the task page carries that same row.
    let row = s.tips.iter().find(|t| t.task_id.as_deref() == Some(cp2.as_str())).expect("Tip history links the task");
    assert_eq!(row.answer, None);
    let det = aiq_home::task_detail(&p, &pack, now(), &cp2).unwrap();
    assert_eq!(det.tips.shown, vec![row.clone()]);
    assert_eq!(det.tips.held, None);

    // The answer: the newest of helpful / not helpful / snooze / off; a no_answer never overwrites it.
    let store = aiq_store::Store::open(&p.db()).unwrap();
    for (answer, at) in [("not_helpful", NOW - 15 * MIN), ("helpful", NOW - 10 * MIN), ("no_answer", NOW - 5 * MIN)] {
        store
            .insert_tip_feedback(&aiq_store::TipFeedbackRow {
                card_id: Some(row.card_id.clone()),
                tip_id: "reprompt.restate".into(),
                answer: answer.into(),
                surface: "cli".into(),
                utc_ms: at,
            })
            .unwrap();
    }
    let det = aiq_home::task_detail(&p, &pack, now(), &cp2).unwrap();
    assert_eq!(det.tips.shown[0].answer.as_deref(), Some("helpful"));

    // Held: decided for cc1, never delivered; the newest decision's reason, in words, with what helps.
    store
        .insert_signal(
            &aiq_store::NewSignal {
                signal_id: "sig-held",
                task_id: &cc1,
                surface: "claude-code",
                session: "cc1",
                detector_id: "next_rung",
                detector_version: 1,
                pack_version: "bundled-4",
                opportunity_id: "next_rung",
                reprompt_count: 0,
                score: 1.0,
                evidence: std::slice::from_ref(&cc1),
            },
            NOW - 2 * DAY,
        )
        .unwrap();
    let card = serde_json::json!({
        "schema": "aiq.card.v1", "card_id": "card-held", "opportunity_id": "next_rung", "tip_id": "next_rung.check_code",
        "noticed": "This looks like a kind of task you repeat.", "why": "One step would let the agent take more of it.",
        "try_this": "Check the diff or run the tests before using the result.",
        "evidence_ref": "aiq show card-held", "pack_version": "bundled-4"
    })
    .to_string();
    for (id, outcome, reason, at) in
        [("dec-1", "show_ready", "ok", NOW - 2 * DAY), ("dec-2", "hold", "daily_cap", NOW - 2 * DAY + MIN)]
    {
        store
            .insert_decision(
                &aiq_store::NewDecision {
                    decision_id: id,
                    card_id: "card-held",
                    signal_id: "sig-held",
                    surface: "claude-code",
                    session: "cc1",
                    outcome,
                    reason_code: reason,
                    rule_id: "in_moment.v1",
                    pack_version: "bundled-4",
                    card_json: &card,
                },
                at,
            )
            .unwrap();
    }
    store.insert_tip_step(&cc1, "claude-code", "decided", Now { utc_ms: NOW - 2 * DAY, offset_min: 0 }).unwrap();
    let det = aiq_home::task_detail(&p, &pack, now(), &cc1).unwrap();
    assert!(det.tips.shown.is_empty());
    let h = det.tips.held.expect("held tip");
    assert_eq!((h.card_id.as_str(), h.outcome.as_str(), h.reason.as_str()), ("card-held", "hold", "daily_cap"));
    assert_eq!(h.reason_words, "daily tip limit reached");
    assert_eq!(h.reason_help, "You can change Tips a day in Settings.");
    assert_eq!(h.tip_id, "next_rung.check_code");
    assert_eq!(det.tips.step.as_deref(), Some("decided"));

    // No tip: the funnel's last step for the task, in words and with what helps.
    let vs = s.tasks.iter().find(|t| t.tool == "vscode").unwrap().task_id.clone();
    let det = aiq_home::task_detail(&p, &pack, now(), &vs).unwrap();
    assert_eq!(
        (det.tips.shown.len(), det.tips.held.is_none(), det.tips.step.is_none()),
        (0, true, true),
        "not recorded"
    );
    store.insert_tip_step(&vs, "vscode", "label_asked", Now { utc_ms: NOW - 16 * DAY, offset_min: 0 }).unwrap();
    store.insert_tip_step(&vs, "vscode", "label_unsure", Now { utc_ms: NOW - 16 * DAY + MIN, offset_min: 0 }).unwrap();
    let det = aiq_home::task_detail(&p, &pack, now(), &vs).unwrap();
    assert_eq!(det.tips.step.as_deref(), Some("label_unsure"), "the newest step wins");
    assert_eq!(det.tips.step_words, "AIQ wasn't sure what kind of task it was");
    assert!(det.tips.step_help.starts_with("AIQ reads how a task starts."));
}

// Devbox 2026-11-12: rows stored (or synced from a computer) before the core's TOOL and AGENT rules. A sub-agent's brief
// names its parent's session id, and the tool writes notifications and scheduled prompts: none is the person's task.
#[test]
fn sub_agent_briefs_and_tool_written_prompts_are_not_tasks() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let parent = "a1b2c3d4-4040-446f-ab83-9bed2f4ecfb0";
    let t0 = NOW - 10 * 3_600_000;
    let min = 60_000;
    s.prompt("copilot-cli", parent, t0, Some("c:\\repos\\work"), "You are now in fleet mode. Finish the plan.");
    let brief = format!("Implement one bounded slice. Parent session {} owns integration.", parent.to_uppercase());
    s.prompt("copilot-cli", "9b2d1e40-1111-4222-8333-944455556666", t0 + min, Some("c:\\repos\\work"), &brief);
    s.prompt(
        "copilot-cli",
        "9b2d1e40-1111-4222-8333-944455556666",
        t0 + 2 * min,
        Some("c:\\repos\\work"),
        "And the test.",
    );
    let late = t0 + 3 * 3_600_000;
    s.prompt("copilot-cli", parent, late, None, "<system_notification> Agent \"slice\" has finished.");
    s.prompt("copilot-cli", parent, late + min, None, "keep going");
    s.prompt("copilot-cli", parent, late + 5 * 3_600_000, None, "[Scheduled prompt #1] Continue the plan.");
    s.prompt(
        "copilot-cli",
        "5d6e7f80-1111-4222-8333-944455556666",
        late,
        None,
        "why did 0000aaaa-1111-4222-8333-944455556666 stall?",
    );
    drop(s);
    let snap = snap(&p);
    let mut got: Vec<(&str, u32)> = snap.tasks.iter().map(|t| (t.session.as_str(), t.prompts)).collect();
    got.sort();
    assert_eq!(
        got,
        vec![("5d6e7f80-1111-4222-8333-944455556666", 1), (parent, 1), (parent, 1)],
        "the fleet prompt and 'keep going' are the person's; an unknown id names no parent"
    );
}

// Rule NOLOG, Devbox 2026-12-05: /fleet sub-agent briefs that name no parent session were stored (and synced) as the
// person's; Copilot wrote no log for any of them, so every turn end read `no_log`. Once another Copilot session's turn
// was recorded nearby, such a session is not a task, and so has no Right now card, no Kind row and no tip. A session
// whose log merely failed to read, and every session on a computer where AIQ never recorded a Copilot turn, still count.
#[test]
fn copilot_sessions_with_no_log_of_their_own_are_not_tasks() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let t0 = NOW - 10 * 3_600_000;
    let min = 60_000;
    let no_log = |s: &mut Seed, session: &str, at: i64| {
        let stop = s.stop("copilot-cli", session, at);
        let row = aiq_store::TurnActionRow {
            stop_event_id: stop,
            surface: "copilot-cli".into(),
            surface_session_id: session.into(),
            ts_utc_ms: at,
            outcome: "not_recorded".into(),
            why: Some("no_log".into()),
            tool_calls: None,
            commands: None,
            files: None,
            subagents: None,
            tools: None,
            bytes_read: 0,
            read_ms: 0,
            utc_ms: at,
            actions: None,
        };
        s.store.insert_turn_action(&row).unwrap();
    };
    let parent = "a1b2c3d4-4040-446f-ab83-9bed2f4ecfb0";
    s.prompt("copilot-cli", parent, t0, Some("c:\\repos\\work"), "You are now in fleet mode. Finish the plan.");
    let stop = s.stop("copilot-cli", parent, t0 + 30 * min);
    s.turn_action(&stop, "copilot-cli", parent, t0 + 30 * min, Some(&[("bash", 2)]));
    let child = "9b2d1e40-1111-4222-8333-944455556666";
    s.prompt("copilot-cli", child, t0 + min, Some("c:\\repos\\work"), "Resume TASK-020 in the fleet request.");
    no_log(&mut s, child, t0 + 5 * min);
    s.prompt("copilot-cli", child, t0 + 6 * min, Some("c:\\repos\\work"), "Parent now confirms the delta set.");
    no_log(&mut s, child, t0 + 9 * min);
    let unread = "5d6e7f80-1111-4222-8333-944455556666";
    s.prompt("copilot-cli", unread, t0 + 2 * min, Some("c:\\repos\\work"), "fix the flaky login test");
    let stop = s.stop("copilot-cli", unread, t0 + 4 * min);
    s.turn_action(&stop, "copilot-cli", unread, t0 + 4 * min, None);
    // Weeks earlier, before AIQ recorded any Copilot turn here: the rule has nothing to go on.
    let early = "6e7f8091-1111-4222-8333-944455556666";
    let long_ago = t0 - 20 * DAY;
    s.prompt("copilot-cli", early, long_ago, Some("c:\\repos\\work"), "add a parser");
    no_log(&mut s, early, long_ago + 5 * min);
    drop(s);
    let snap = snap(&p);
    let mut got: Vec<&str> = snap.tasks.iter().map(|t| t.session.as_str()).collect();
    got.sort();
    assert_eq!(got, vec![unread, early, parent], "the logless sub-agent is not a task; the others are");
}

// DC-164, laptop store 2026-12-04: imported history never went through the not-typed rules, so 546 imported prompts
// the tool wrote ("[Scheduled prompt #N]", `<task-notification>`) counted as the person's tasks. They now go through
// the same rules as live prompts; a typed imported prompt still counts.
#[test]
fn imported_prompts_the_tool_wrote_are_not_tasks() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let t0 = NOW - 3 * DAY;
    let hour = 3_600_000;
    s.imported_session(
        "copilot-cli",
        "a1a1a1a1-1111-4222-8333-944455556666",
        r"c:\repos\work",
        "imported",
        &[(t0, "fix the flaky parser test"), (t0 + 2 * hour, "[Scheduled prompt #1]\nContinue the plan.")],
    );
    s.imported_session(
        "copilot-cli",
        "b2b2b2b2-1111-4222-8333-944455556666",
        r"c:\repos\work",
        "imported",
        &[(t0 + 5 * hour, "[Scheduled prompt #3]\nContinue the plan.")],
    );
    s.imported_session(
        "claude-code",
        "c3c3c3c3-1111-4222-8333-944455556666",
        r"c:\repos\work",
        "imported",
        &[(t0 + 8 * hour, "<task-notification>\n<task-id>b5</task-id>\n</task-notification>")],
    );
    drop(s);
    let snap = snap(&p);
    let got: Vec<(&str, u32)> = snap.tasks.iter().map(|t| (t.tool.as_str(), t.prompts)).collect();
    assert_eq!(got, vec![("copilot-cli", 1)], "only the typed imported prompt is a task");
}

// DC-163, Devbox 2026-12-04: a turn-end hook's 670-character reason, sent 5.3 and 6.6 s after the turn end, was stored as
// typed before rule FAST's window covered it, and showed in the task as the person's prompt. Home reads it as the hook's;
// a long typed prompt later, a short one right after, and a Claude Code prompt (its record decided it) still count.
#[test]
fn a_stored_turn_end_hook_prompt_is_not_the_persons() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let sid = "e9689ded-1111-4222-8333-944455556666";
    let t0 = NOW - 10 * 3_600_000;
    let min = 60_000;
    let hook = "Tacit-like: this turn made assumption-bearing edits and the ledger has nothing from them. ".repeat(4);
    let typed =
        "Resume implementation of the next slice from the plan, and keep the backlog and the plan in step.".repeat(2);
    s.prompt("copilot-cli", sid, t0, Some("c:\\repos\\work"), &typed);
    s.stop("copilot-cli", sid, t0 + 10 * min);
    s.prompt("copilot-cli", sid, t0 + 10 * min + 6_577, Some("c:\\repos\\work"), &hook);
    s.stop("copilot-cli", sid, t0 + 12 * min);
    s.prompt("copilot-cli", sid, t0 + 12 * min + 2_000, Some("c:\\repos\\work"), "and the tests?");
    s.stop("copilot-cli", sid, t0 + 14 * min);
    s.prompt("copilot-cli", sid, t0 + 14 * min + 20_000, Some("c:\\repos\\work"), &typed);
    s.prompt("claude-code", "c1aude00-1111-4222-8333-944455556666", t0, None, "first");
    s.stop("claude-code", "c1aude00-1111-4222-8333-944455556666", t0 + min);
    s.prompt("claude-code", "c1aude00-1111-4222-8333-944455556666", t0 + min + 3_000, None, &hook);
    drop(s);
    let snap = snap(&p);
    let mut got: Vec<(&str, u32)> = snap.tasks.iter().map(|t| (t.tool.as_str(), t.prompts)).collect();
    got.sort();
    assert_eq!(got, vec![("claude-code", 2), ("copilot-cli", 3)], "the hook's prompt is left out of its task");
}

// DC-187: a long message the person sent while the agent worked reaches the prompt hook 2 s after the turn end.
// When Copilot's log said the person wrote it, the core stored it with `log_says_typed`, and Home counts it too; the
// same text with no such fact (no log answered) is still read as a turn-end hook's.
#[test]
fn a_long_message_copilots_log_calls_the_persons_counts_right_after_a_turn_end() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let sid = "a9689ded-1111-4222-8333-944455556666";
    let t0 = NOW - 10 * 3_600_000;
    let min = 60_000;
    let queued = "While you are at it, move the retry settings into the config file, keep the old names working for \
                  one release, and tell me which call sites still read them directly.";
    assert!(queued.len() >= aiq_domain::automated::FAST_MIN_CHARS);
    s.prompt("copilot-cli", sid, t0, Some("c:\\repos\\work"), "fix the flaky login test");
    s.stop("copilot-cli", sid, t0 + 10 * min);
    s.prompt_log_says_typed("copilot-cli", sid, t0 + 10 * min + 2_000, Some("c:\\repos\\work"), queued);
    s.stop("copilot-cli", sid, t0 + 12 * min);
    s.prompt("copilot-cli", sid, t0 + 12 * min + 2_000, Some("c:\\repos\\work"), queued);
    drop(s);
    let snap = snap(&p);
    let got: Vec<(&str, u32)> = snap.tasks.iter().map(|t| (t.tool.as_str(), t.prompts)).collect();
    assert_eq!(got, vec![("copilot-cli", 2)], "the log's word counts it; with no log's word the rule still runs");
}

// DC-187's sweep: the history import keeps only the Copilot messages the log calls the person's, so Home's rule FAST
// must not leave out an imported one that came 3 s after the turn before it ended.
#[test]
fn an_imported_copilot_prompt_right_after_a_turn_end_counts() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let t0 = NOW - 3 * DAY;
    let long = "While you are at it, move the retry settings into the config file, keep the old names working for \
                one release, and tell me which call sites still read them directly.";
    assert!(long.len() >= aiq_domain::automated::FAST_MIN_CHARS);
    // The helper ends each imported turn one minute after its prompt.
    let sid = "d4d4d4d4-1111-4222-8333-944455556666";
    s.imported_session(
        "copilot-cli",
        sid,
        r"c:\repos\work",
        "imported",
        &[(t0, "fix the parser"), (t0 + MIN + 3_000, long)],
    );
    drop(s);
    let snap = snap(&p);
    let got: Vec<(&str, u32)> = snap.tasks.iter().map(|t| (t.tool.as_str(), t.prompts)).collect();
    assert_eq!(got, vec![("copilot-cli", 2)], "both imported prompts are the person's, as Copilot's log said");
}

#[test]
fn an_envelope_shows_the_persons_words_and_one_without_them_is_not_a_task() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let t0 = NOW - 10 * 3_600_000;
    let wake = "<wake reason=\"mention\"><thread><message trigger=\"true\" from=\"human\" author=\"Pat\">\
                why does it say &quot;Sign in&quot;?</message></thread></wake>";
    s.prompt("claude-code", "c0ffee00-1111-4222-8333-944455556666", t0, None, wake);
    s.prompt(
        "claude-code",
        "c0ffee01-1111-4222-8333-944455556666",
        t0 + 3_600_000,
        None,
        "<relay from=\"coordinator\"><note>Build fix 4.</note></relay>",
    );
    drop(s);
    let snap = snap(&p);
    let sessions: Vec<&str> = snap.tasks.iter().map(|t| t.session.as_str()).collect();
    assert_eq!(
        sessions,
        vec!["c0ffee00-1111-4222-8333-944455556666"],
        "a relay with no message from the person is not a task"
    );
    let det = aiq_home::task_detail(&p, &BundledPack.load().unwrap(), now(), &snap.tasks[0].task_id).unwrap();
    let texts: Vec<Option<&str>> = det.prompts.iter().map(|p| p.text.as_deref()).collect();
    assert_eq!(texts, vec![Some("why does it say \"Sign in\"?")]);
}

// Imran 2026-12-04: a Copilot CLI task listed two prompts as his that Copilot wrote: `/fleet`'s instructions around his
// request, and autopilot's "You have not yet marked the task as complete…" nudge. Rows stored before the core read
// Copilot's log (or synced from a computer running an older AIQ) show his request, and the nudge is not his.
#[test]
fn a_copilot_fleet_task_shows_the_request_and_not_the_tools_nudge() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let session = "3c061d5c-1111-4222-8333-944455556666";
    let t0 = NOW - 10 * 3_600_000;
    let fleet = "You are now in fleet mode. Dispatch sub-agents (via the task tool) in parallel to do the work.\n\n\
                 Now proceed with the user's request using fleet mode.\n\nUser request: Resume the build and ship it.";
    s.prompt("copilot-cli", session, t0, Some("c:\\repos\\work"), fleet);
    s.prompt(
        "copilot-cli",
        session,
        t0 + MIN,
        Some("c:\\repos\\work"),
        "You have not yet marked the task as complete using the task_complete tool. If you were planning changes \
         the user asked for, stop planning and start implementing.",
    );
    s.prompt("copilot-cli", session, t0 + 2 * MIN, Some("c:\\repos\\work"), "keep going");
    drop(s);
    let snap = snap(&p);
    assert_eq!(snap.tasks.len(), 1);
    assert_eq!(snap.tasks[0].prompts, 2, "the nudge is not one of the person's prompts");
    let det = aiq_home::task_detail(&p, &BundledPack.load().unwrap(), now(), &snap.tasks[0].task_id).unwrap();
    let texts: Vec<Option<&str>> = det.prompts.iter().map(|p| p.text.as_deref()).collect();
    assert_eq!(texts, vec![Some("Resume the build and ship it."), Some("keep going")]);
}

/// DC-073 (Imran 2026-11-13): a plan handed to an agent that worked two hours, then "keep going" 10 minutes after it
/// finished, is one task, live and imported; a prompt over 30 minutes after the agent's last turn end is a new one.
#[test]
fn a_long_agent_run_is_one_task_with_the_prompt_that_started_it() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    s.prompt("copilot-cli", "fleet", NOW - 300 * MIN, Some(AIQ), "implement the plan in docs/plan.md with sub-agents");
    s.stop("copilot-cli", "fleet", NOW - 180 * MIN);
    s.prompt("copilot-cli", "fleet", NOW - 170 * MIN, Some(AIQ), "keep going");
    s.stop("copilot-cli", "fleet", NOW - 165 * MIN);
    s.prompt("copilot-cli", "fleet", NOW - 100 * MIN, Some(AIQ), "now write the release notes");
    s.stop("copilot-cli", "fleet", NOW - 99 * MIN);
    s.imported_session(
        "copilot-cli",
        "old-fleet",
        AIQ,
        "imported",
        &[(NOW - 900 * MIN, "run the plan"), (NOW - 770 * MIN, "keep going")],
    );
    s.imported_stop("copilot-cli", "old-fleet", 10, NOW - 780 * MIN);
    drop(s);
    let snap = snap(&p);
    let shape: Vec<(&str, u32)> = snap.tasks.iter().map(|t| (t.origin, t.prompts)).collect();
    assert_eq!(shape, [("live", 1), ("live", 2), ("imported", 2)], "newest first: {shape:?}");
    assert_eq!(snap.tasks[1].last_ms, NOW - 165 * MIN, "a task ends one idle gap after its last activity");
}

#[test]
fn a_progress_check_has_no_rung_of_its_own_on_home() {
    const HOUR: i64 = DAY / 24;
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let work =
        s.prompt("copilot-cli", "s1", NOW - 6 * HOUR, Some(AIQ), "Look up how the retry limit is set in the client");
    let check = s.prompt("copilot-cli", "s1", NOW - 3 * HOUR, Some(AIQ), "status?");
    let gave_goal = s.prompt("copilot-cli", "s2", NOW - 2 * HOUR, Some(AIQ), "status?");
    let read = ("ask_research", 1, 2, "judged", true);
    s.judgment(&work, "live", "copilot-cli", NOW - 5 * HOUR, read, &["e"], "g");
    s.judgment(&check, "live", "copilot-cli", NOW - 2 * HOUR, read, &["e"], "g");
    let goal = r#"{"F4":{"value":true,"confidence":0.9,"source":"model"}}"#;
    s.judgment_with_facts(&gave_goal, "live", "copilot-cli", NOW - HOUR, read, &["e"], "g", goal);
    // The kind "Checking on progress" (j7): the analysis names the check itself; the prompt has no cue word.
    // Three of them in 30 days would make a kind AIQ coaches, so they leave the kinds too. One that reads
    // Directed keeps its rung.
    let no_goal = r#"{"F4":{"value":false,"confidence":0.9,"source":"model","disputed":false}}"#;
    let mut by_kind = vec![];
    for (i, current) in [1, 1, 1, 2].into_iter().enumerate() {
        let at = NOW - (100 - 10 * i as i64) * MIN;
        let id = s.prompt("copilot-cli", &format!("k{i}"), at, Some(AIQ), "how far along is the re-import?");
        let j = aiq_store::JudgmentRow {
            facts: no_goal.into(),
            ..coach_row(&id, "ask_research", "progress", current, "judged", 0)
        };
        s.store.insert_judgment(&j).unwrap();
        by_kind.push(id);
    }
    let snap = snap(&p);
    assert!(snap.status.error.is_none(), "{:?}", snap.status.error);
    let c = &snap.coaching;
    let kinds: Vec<(&str, &str)> = c.kinds.iter().map(|k| (k.task_type.as_str(), k.state)).collect();
    assert_eq!(kinds, [("progress", "too_few")], "only the Directed one is a task of the kind; none is coached");
    let pc = |ids: &[&String]| -> Vec<bool> {
        let of = |id: &String| snap.tasks.iter().find(|t| &t.task_id == id).unwrap().judgment.as_ref().unwrap();
        ids.iter().map(|id| of(id).no_rung == Some(aiq_domain::coach::NoRung::ProgressCheck)).collect()
    };
    assert_eq!(pc(&[&work, &check, &gave_goal]), [false, true, false], "a check that states a goal keeps its rung");
    assert_eq!(pc(&by_kind.iter().collect::<Vec<_>>()), [true, true, true, false], "named by the analysis");
    // What the views are sent: the reason's id, and null for a task on a rung.
    let sent = |id: &String| {
        let row = snap.tasks.iter().find(|t| &t.task_id == id).unwrap();
        serde_json::to_value(row).unwrap()["judgment"]["no_rung"].clone()
    };
    assert_eq!((sent(&check), sent(&work)), (serde_json::json!("progress_check"), serde_json::Value::Null));
    assert_eq!((snap.home.judged, snap.home.uncertain, snap.home.no_rung.progress_checks), (7, 0, 4));
    assert_eq!(snap.home.rungs, [2, 1, 0, 0, 0], "a progress check is not counted as Assisted");
    assert_eq!((c.split.tasks, c.split.uncertain, c.split.no_rung.progress_checks), (3, 0, 4));
}

/// Every count of analyzed tasks adds up, for the whole record and for each project: on a rung, unsure, or with
/// no rung of its own. A project carries its own count of the last, sent as each reason's id with its count:
/// Home on one project named every project's progress checks while its split named the project's own.
#[test]
fn a_project_counts_its_own_tasks_with_no_rung() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    seed::no_rung(&p);
    let snap = snap(&p);
    assert!(snap.status.error.is_none(), "{:?}", snap.status.error);
    let total = |c: aiq_domain::coach::NoRungCounts| c.each().iter().map(|(_, n)| n).sum::<u32>();
    let h = &snap.home;
    assert_eq!((h.judged, h.rungs.iter().sum::<u32>(), h.uncertain, total(h.no_rung)), (20, 16, 1, 3));
    let by_project: Vec<(&str, u32, u32, u32, u32)> = snap
        .projects
        .iter()
        .map(|p| (p.name.as_str(), p.judged, p.rungs.iter().sum(), p.uncertain, total(p.no_rung)))
        .collect();
    assert_eq!(by_project, [("aiq", 16, 12, 1, 3), ("foresight", 4, 4, 0, 0)]);
    for p in &snap.projects {
        assert_eq!(p.no_rung, p.coaching.split.no_rung, "{}: Home's count and the split's are one count", p.name);
    }
    let sent = serde_json::to_value(&snap).unwrap();
    let counts = serde_json::json!({ "progress_check": 2, "release_notice": 1 });
    assert_eq!(sent["home"]["no_rung"], counts);
    assert_eq!(sent["coaching"]["split"]["no_rung"], counts);
    assert_eq!(sent["projects"][0]["no_rung"], counts);
    assert_eq!(sent["projects"][1]["no_rung"], serde_json::json!({ "progress_check": 0, "release_notice": 0 }));
}

/// A one-line release notice has no rung of its own on Home (design kinds-recut K10): the analysis names the task
/// "Releasing or publishing" and the short first prompt says the release is out. A request to do the release, a
/// notice that states a goal and one that reads Directed keep their rung, and stay tasks of the kind.
#[test]
fn a_release_notice_has_no_rung_of_its_own_on_home() {
    const HOUR: i64 = DAY / 24;
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let f4 = |goal: bool| format!(r#"{{"F4":{{"value":{goal},"confidence":0.9,"source":"model","disputed":false}}}}"#);
    // (first prompt, rung, goal given)
    let rows = [
        ("0.4.2 is published", 1, false),
        ("publish 0.4.2", 1, false),
        ("0.4.3 is published", 1, true),
        ("0.4.4 is published", 2, false),
        ("0.4.5 has been released", 1, false),
    ];
    let mut ids = vec![];
    for (i, (text, current, goal)) in rows.into_iter().enumerate() {
        let id = s.prompt("copilot-cli", &format!("r{i}"), NOW - (6 - i as i64) * HOUR, Some(AIQ), text);
        let j =
            aiq_store::JudgmentRow { facts: f4(goal), ..coach_row(&id, "run_ship", "release", current, "judged", 0) };
        s.store.insert_judgment(&j).unwrap();
        ids.push(id);
    }
    let snap = snap(&p);
    assert!(snap.status.error.is_none(), "{:?}", snap.status.error);
    let row = |id: &String| snap.tasks.iter().find(|t| &t.task_id == id).unwrap();
    let why: Vec<_> = ids.iter().map(|id| row(id).judgment.as_ref().unwrap().no_rung).collect();
    let notice = Some(aiq_domain::coach::NoRung::ReleaseNotice);
    assert_eq!(why, [notice, None, None, None, notice]);
    // What the views are sent: the reason's id, and null for a task on a rung.
    let sent = |id: &String| serde_json::to_value(row(id)).unwrap()["judgment"]["no_rung"].clone();
    assert_eq!((sent(&ids[0]), sent(&ids[1])), (serde_json::json!("release_notice"), serde_json::Value::Null));
    let h = &snap.home;
    assert_eq!((h.judged, h.uncertain, h.no_rung.release_notices, h.no_rung.progress_checks), (5, 0, 2, 0));
    assert_eq!(h.rungs, [2, 1, 0, 0, 0], "a release notice is not counted as Assisted");
    let c = &snap.coaching;
    assert_eq!((c.split.tasks, c.split.uncertain, c.split.no_rung.release_notices), (3, 0, 2));
    let kinds: Vec<(&str, u32)> = c.kinds.iter().map(|k| (k.task_type.as_str(), k.tasks)).collect();
    assert_eq!(kinds, [("release", 3)], "a notice is no task of the kind");
}

/// Home shows a habit's Try this and starter with the kind's check filled in, as the tip does, never the pack's
/// `{review}` / `{run}` slots (DC-160: the Rung guide and a kind's next step read the pack text directly).
#[test]
fn home_shows_every_habit_with_its_check_filled_never_a_slot() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::at(dir.path());
    seed::coaching(&paths);
    let s = snap(&paths);
    let json = serde_json::to_string(&s).unwrap();
    assert!(!json.contains("{run}") && !json.contains("{review}"), "an unfilled check slot reached Home");
    let split = s.guide.iter().find(|m| m.move_id == "split_and_check").unwrap();
    assert!(split.starter.contains(aiq_contracts::pack::DEFAULT_CHECK.1), "{}", split.starter);
    assert!(!s.coaching.kinds.is_empty());
}

// DC-168: users of the GitHub Copilot app saw no sign AIQ counted its work: its tasks showed as Copilot CLI, and the
// prompt was the app's context blocks. A row stored before the core took them off shows the person's request, and
// the task carries the client Copilot named (live, else from the imported copy) so the page names the app.
#[test]
fn a_copilot_app_task_shows_the_request_and_names_its_client() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let (app, imported, cli) = (
        "a7e9292a-1111-4222-8333-944455556666",
        "b7e9292a-1111-4222-8333-944455556666",
        "c7e9292a-1111-4222-8333-944455556666",
    );
    let t0 = NOW - 10 * 3_600_000;
    let blocks = "<copilot_tauri_workspace>\nBranch fields are JSON strings.\nproject_session_id: \
                  11111111-2222-3333-4444-555555555555\n</copilot_tauri_workspace>\n\n<copilot_artifacts>\n\
                  artifacts_dir: C:\\Users\\u\\.copilot\\session-state\\x\\files\n</copilot_artifacts>\n\n";
    s.client_session("copilot-cli", app, "github/autopilot", t0);
    s.prompt("copilot-cli", app, t0, Some("c:\\repos\\work"), &format!("{blocks}Install and open the latest tools"));
    s.prompt("copilot-cli", imported, t0 + 3 * 3_600_000, Some("c:\\repos\\work"), "fix the flaky test");
    s.imported_session(
        "copilot-cli",
        imported,
        "c:\\repos\\work",
        "imported",
        &[(t0 + 3 * 3_600_000, "fix the flaky test")],
    );
    s.store
        .raw()
        .execute("UPDATE import_session SET client = 'github/autopilot' WHERE source_session_id = ?1", [imported])
        .unwrap();
    s.client_session("copilot-cli", cli, "github/cli", t0 + 6 * 3_600_000);
    s.prompt("copilot-cli", cli, t0 + 6 * 3_600_000, Some("c:\\repos\\work"), "add a flag");
    drop(s);
    let snap = snap(&p);
    let mut by: Vec<(&str, Option<&str>)> =
        snap.tasks.iter().map(|t| (t.session.as_str(), t.client.as_deref())).collect();
    by.sort();
    assert_eq!(by, [(app, Some("github/autopilot")), (imported, Some("github/autopilot")), (cli, Some("github/cli"))]);
    let task = snap.tasks.iter().find(|t| t.session == app).unwrap();
    let det = aiq_home::task_detail(&p, &BundledPack.load().unwrap(), now(), &task.task_id).unwrap();
    let texts: Vec<Option<&str>> = det.prompts.iter().map(|p| p.text.as_deref()).collect();
    assert_eq!(texts, vec![Some("Install and open the latest tools")]);
}

#[test]
fn found_for_you_reads_whole_sessions_from_the_store() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    found(&p);
    let s = snap(&p);
    assert!(s.status.error.is_none(), "{:?}", s.status.error);
    let f = &s.found;
    assert_eq!(f.skills.len(), 1, "{:?}", f.skills);
    let k = &f.skills[0];
    assert_eq!((k.sessions, k.days), (6, 6));
    let words: Vec<&str> = k.steps.iter().map(|s| s.words).collect();
    assert_eq!(words.first(), Some(&"Look around the code"), "{words:?}");
    assert!(words.contains(&"Checks pass") && words.contains(&"Commit"), "{words:?}");
    assert!(
        k.draft.contains("`dotnet test` (6 of 6 sessions)"),
        "the draft names the check the sessions ran: {}",
        k.draft
    );
    assert!(k.draft.contains("Then commit (I asked for that in 6 of 6 sessions)."), "{}", k.draft);
    assert_eq!(k.repo.as_deref(), Some("shop-api"));
    let edge = f.lines.iter().find(|l| l.source == "reminder").expect("the repeated reminder");
    assert_eq!((edge.times, edge.days), (5, 5));
    assert_eq!(edge.line, "Use Edge, not the browser in VS Code.");
    assert_eq!(edge.repo.as_deref(), Some("shop-api"));
    assert_eq!(edge.file, None, "a folder not on this computer reads no file, never one beside where AIQ runs");
    let check = f.lines.iter().find(|l| l.source == "check").expect("dotnet test failed in all six");
    assert_eq!(
        check.line,
        "Run `dotnet test` after each change, not only at the end. It failed in 6 of 6 sessions here that ran it."
    );
    assert!(
        f.lines.iter().all(|l| !l.line.contains("commit")),
        "a next step is a skill's end, not a line: {:?}",
        f.lines
    );
    assert_eq!(f.best.len(), 1);
    let b = &f.best[0];
    assert_eq!((b.label.as_str(), b.clean, b.lower), ("Building or adding a feature", 1, 3));
    assert_eq!(b.task_id, "import:claude-code:found-best:0");
    assert_eq!(b.had, ["A clear goal and limits", "\"Done when …\" with checks"]);
    assert_eq!(f.window_days, 60);
}

// Imran 2026-12-15: the draft skill "Building or adding a feature, through to passing checks" was four generic steps,
// and the lines for the instructions file were low value. Sessions that share only their steps (no command, check,
// folder or ask) get no skill, and "commit your changes" typed every time is no line. The old code offered both.
#[test]
fn found_for_you_offers_nothing_generic() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    seed::found_generic(&p);
    let f = snap(&p).found;
    assert!(f.sessions_with_steps >= 6, "the steps were read: {f:?}");
    assert!(
        f.skills.is_empty(),
        "steps alone are no skill: {:?}",
        f.skills.iter().map(|s| &s.draft).collect::<Vec<_>>()
    );
    assert!(f.lines.iter().all(|l| !l.line.to_lowercase().contains("commit")), "{:?}", f.lines);
}

// v15: a live turn keeps its commands and files, so recent sessions give a specific draft too (before, only
// sessions imported from before AIQ had them).
#[test]
fn found_for_you_drafts_from_live_sessions() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let repo = tempfile::tempdir().unwrap();
    let folder = repo.path().join("cart-app");
    std::fs::create_dir_all(folder.join(".git")).unwrap();
    let folder = folder.to_string_lossy().into_owned();
    seed::found_live(&p, &folder);
    let f = snap(&p).found;
    assert_eq!(f.skills.len(), 1, "{:?}", f.skills);
    let k = &f.skills[0];
    assert_eq!(k.name, "Making a change in cart-app");
    for want in [
        "## Where the work usually is\n- src/pages (5 of 5 sessions)",
        "`npm run lint` (5 of 5 sessions)",
        "`npm run lint` failed in 5 of 5 sessions.",
        "## Done when\n`npm run lint` and `npx vitest run` pass.",
    ] {
        assert!(k.draft.contains(want), "{want}\n{}", k.draft);
    }
    let check = f.lines.iter().find(|l| l.source == "check").expect("npm run lint failed in all five");
    assert_eq!((check.repo.as_deref(), check.file.as_deref()), (Some("cart-app"), None));
    // Once the repo's instructions file names the check, the line goes, and the file is named for the rest.
    std::fs::write(
        std::path::Path::new(&folder).join("AGENTS.md"),
        "# Rules\n- Run `npm run lint` before you hand back.\n",
    )
    .unwrap();
    let f = snap(&p).found;
    assert!(f.lines.iter().all(|l| l.source != "check"), "{:?}", f.lines);
}

#[test]
fn found_for_you_is_empty_with_nothing_repeated() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    standard(&p, true);
    let f = snap(&p).found;
    assert!(f.skills.is_empty() && f.lines.is_empty() && f.best.is_empty(), "{f:?}");
    assert!(f.sessions_read > 0);
}

/// "Not useful" on a find, or its undo, written the way Home's button writes it.
fn hide(p: &Paths, section: &str, key: &str, action: &str, at: i64) -> Result<(), String> {
    let store = aiq_store::Store::open(&p.db()).unwrap();
    aiq_core::coaching::record_flag(&store, &BundledPack.load().unwrap(), "found", section, key, action, None, None, at)
}

#[test]
fn a_find_marked_not_useful_stays_hidden_until_brought_back() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    found(&p);
    let f = snap(&p).found;
    assert!(f.hidden.is_empty());
    let edge = f.lines.iter().find(|l| l.source == "reminder").unwrap().key.clone();
    assert_eq!(edge, "use edge, not the browser in vs code", "a line is known by the words the person typed");
    let skill = f.skills[0].key.clone();
    let best = f.best[0].key.clone();
    assert_eq!(best, "code_change/feature");

    hide(&p, "line", &edge, "flag", NOW).unwrap();
    hide(&p, "skill", &skill, "flag", NOW).unwrap();
    hide(&p, "best", &best, "flag", NOW).unwrap();
    // Every refresh reads the hides again: none of the three comes back by itself.
    for _ in 0..2 {
        let f = snap(&p).found;
        assert!(f.lines.iter().all(|l| l.key != edge), "{:?}", f.lines);
        assert_eq!(f.lines.len(), 1, "the other line stays");
        assert!(f.skills.is_empty() && f.best.is_empty(), "{f:?}");
        let h: Vec<(&str, &str)> = f.hidden.iter().map(|h| (h.section, h.key.as_str())).collect();
        assert_eq!(h, [("skill", skill.as_str()), ("line", edge.as_str()), ("best", best.as_str())]);
        assert_eq!(f.hidden[1].title, "Use Edge, not the browser in VS Code.");
    }

    // Undo brings back the one undone, and only it.
    hide(&p, "line", &edge, "undo", NOW + 1).unwrap();
    let f = snap(&p).found;
    assert_eq!(f.lines.len(), 2);
    assert!(f.skills.is_empty() && f.best.is_empty());
    assert_eq!(f.hidden.len(), 2);

    // Not counted as "This doesn't fit": no kind of task loses a next step to a hide.
    assert!(snap(&p).coaching.kinds.iter().all(|k| k.flagged.is_empty()));
}

#[test]
fn a_hide_names_a_known_section_and_a_short_key() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    found(&p);
    assert!(hide(&p, "tips", "x", "flag", NOW).unwrap_err().contains("section"));
    assert!(hide(&p, "line", "  ", "flag", NOW).unwrap_err().contains("key"));
    assert!(hide(&p, "line", &"x".repeat(201), "flag", NOW).unwrap_err().contains("key"));
    assert!(hide(&p, "line", "x", "remove", NOW).is_err());
}

#[test]
fn a_find_hidden_on_one_computer_is_hidden_on_the_other() {
    let a = tempfile::tempdir().unwrap();
    let pa = Paths::at(a.path());
    let b = tempfile::tempdir().unwrap();
    let pb = Paths::at(b.path());
    found(&pb);
    let key = snap(&pb).found.lines.iter().find(|l| l.source == "reminder").unwrap().key.clone();
    // Computer A holds only the hide; its change file reaches B the way sync carries every row.
    drop(aiq_store::Store::open(&pa.db()).unwrap());
    hide(&pa, "line", &key, "flag", NOW).unwrap();
    let mut sa = aiq_store::Store::open(&pa.db()).unwrap();
    let mut text = String::new();
    sa.sync_export(
        10_000,
        |seg| {
            text = seg.to_jsonl("test");
            Ok(())
        },
        NOW,
    )
    .unwrap()
    .expect("a change file");
    let seg = aiq_store::sync::Segment::from_jsonl(&text).unwrap();
    aiq_store::Store::open(&pb.db()).unwrap().sync_apply(&seg, NOW).unwrap();
    let f = snap(&pb).found;
    assert!(f.lines.iter().all(|l| l.key != key));
    assert_eq!(f.hidden.len(), 1);
}
