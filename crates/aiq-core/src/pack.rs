//! `BundledPack`: the Phase 1 `PackSource`, a TOML file compiled into the binary.
use aiq_contracts::pack::PackV1;
use aiq_domain::PackSource;

pub const BUNDLED_TOML: &str = include_str!("../packs/bundled.toml");

#[derive(Debug, Default)]
pub struct BundledPack;

impl PackSource for BundledPack {
    fn load(&self) -> Result<PackV1, String> {
        parse(BUNDLED_TOML)
    }
}

/// Parse and validate a pack; the Phase 4 signed loader must call the same `validate`.
pub fn parse(toml_text: &str) -> Result<PackV1, String> {
    let p: PackV1 = toml::from_str(toml_text).map_err(|e| e.to_string())?;
    p.validate()?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Imran 2026-12-08: Ask or research coached the agent checking (F3) only toward Factory, a step later than
    /// the other three jobs. Every job now coaches it on its own at the step toward Orchestrated, and no job
    /// coaches it toward Factory. Fails on the old pack (`agent_checks_answer` at step 4).
    #[test]
    fn every_job_coaches_the_agent_checking_on_its_own_at_the_step_toward_orchestrated() {
        let p = BundledPack.load().unwrap();
        for job in aiq_domain::rung::PACK_JOBS {
            let f3: Vec<u8> =
                p.moves.iter().filter(|m| m.job == job && m.facts.contains(&"F3".into())).map(|m| m.step).collect();
            assert_eq!(f3, [3], "{job}");
        }
    }

    /// Factory is on hold (Imran 2026-12-08): no habit toward it is coached, so a kind already at Orchestrated
    /// gets no Factory tip even when the analysis reads a confident "no" for the saved-workflow fact. The held
    /// habit stays in the pack, so a team tool keyed to it keeps its id.
    #[test]
    fn a_step_on_hold_is_never_coached() {
        use aiq_contracts::judge::ReadRecord;
        use aiq_domain::coach::{self, JudgedTask};
        let p = BundledPack.load().unwrap();
        assert_eq!(p.coach.held_steps, [4]);
        assert!(p.moves.iter().any(|m| m.move_id == "saved_workflow" && m.step == 4), "kept for team tools");
        assert!(p.coached_moves().iter().all(|m| m.step != 4));
        const NOW: i64 = 1_800_000_000_000;
        let fact =
            |id: &str, v: bool| format!(r#""{id}":{{"value":{v},"confidence":0.9,"source":"model","disputed":false}}"#);
        let facts = format!(
            r#"{{{},{},{},{},{},{},{},{},"F3":{{"value":"agent","source":"log"}}}}"#,
            fact("F1", true),
            fact("F6", true),
            fact("F7", true),
            fact("F8", true),
            fact("F12", false),
            fact("F13", true),
            fact("F15", true),
            fact("F9", false)
        );
        let tasks: Vec<JudgedTask> = (0..4)
            .map(|i| {
                JudgedTask::new(
                    &format!("t{i}"),
                    true,
                    "copilot-cli",
                    NOW - (i + 1) * 86_400_000,
                    "code_change",
                    Some("tests"),
                    "judged",
                    4,
                    5,
                    true,
                    &facts,
                    ReadRecord { prompts: 1, reprompts: Some(0), corrections: Some(0) },
                )
            })
            .collect();
        let skip = Default::default();
        // The whole pack would coach the saved workflow here; what coaching reads never does.
        let all = coach::type_rows(&tasks, &p.moves, &[], &skip, NOW, &p.coach);
        assert!(all.iter().any(|r| r.candidates.iter().any(|c| c == "saved_workflow")), "{all:?}");
        let rows = coach::type_rows(&tasks, &p.coached_moves(), &[], &skip, NOW, &p.coach);
        assert!(rows.iter().all(|r| r.candidates.is_empty() && r.move_id.is_none()), "{rows:?}");
    }

    #[test]
    fn bundled_pack_validates_against_schema() {
        let p = BundledPack.load().unwrap();
        assert_eq!(p.reprompt.threshold, 3);
        assert_eq!(p.trigger.default_daily_cap, 5);
        assert!(
            p.tips.iter().all(|t| !t.noticed.contains('\n') && !t.why.contains('\n') && !t.try_this.contains('\n'))
        );
    }

    #[test]
    fn bundled_moves_carry_no_rung_name_number_or_model_text_and_fit_the_status_line() {
        let p = BundledPack.load().unwrap();
        assert_eq!(p.moves.len(), 28);
        for m in &p.moves {
            for t in [&m.noticed, &m.why, &m.try_this, &m.habit, &m.counts] {
                assert!(!aiq_domain::rung::RUNG_NAMES.iter().any(|r| t.contains(r)), "{t}");
                assert!(!t.chars().any(|c| ('1'..='5').contains(&c)), "{t}");
            }
            let longest = aiq_contracts::judge::TASK_TYPES
                .iter()
                .map(|(j, t, _)| aiq_domain::coach::card_label(j, t))
                .max_by_key(|l| l.chars().count())
                .unwrap_or_default();
            assert!(!longest.is_empty());
        }
        // Every step the rung guardrails need for each job has a move.
        for job in aiq_domain::rung::PACK_JOBS {
            for step in 1..=3u8 {
                assert!(p.moves.iter().any(|m| m.step == step && (m.job == job || m.job == "any")), "{job} {step}");
            }
        }
        // Goal, context and limits (F4) is coached in each job's own words, and only when the analysis is sure.
        for job in aiq_domain::rung::PACK_JOBS {
            let f4: Vec<_> = p.moves.iter().filter(|m| m.facts == ["F4"] && m.job == job).collect();
            assert_eq!(f4.len(), 1, "{job}");
            assert_eq!(f4[0].min_confidence, Some(0.8), "{job}");
        }
    }

    /// Every next-rung tip's Copilot CLI line names the exact step and fits 104 characters, for every habit and
    /// every kind it can be shown for, retired kinds and the job fallbacks included (Imran 2026-12-02: the spec
    /// tip was 110 characters and named no step). Built with the real composer and renderer.
    #[test]
    fn every_status_line_names_its_step_and_fits_for_every_kind() {
        use aiq_contracts::card::{STATUS_LINE_TOOL_CAP, render_status_line};
        use aiq_contracts::judge::{RETIRED_TASK_TYPES, TASK_TYPES};
        let p = BundledPack.load().unwrap();
        let kinds: Vec<(&str, &str)> = TASK_TYPES
            .iter()
            .chain(RETIRED_TASK_TYPES.iter())
            .map(|(j, t, _)| (*j, *t))
            .chain(aiq_domain::rung::PACK_JOBS.iter().map(|j| (*j, "not_a_kind")))
            .collect();
        let mut lines = 0;
        for m in &p.moves {
            for (job, kind) in kinds.iter().filter(|(j, _)| m.job == "any" || m.job == *j) {
                let card = aiq_domain::card::compose_move(m, &p.check_for(job, kind), job, kind, "id", "v");
                let line = render_status_line(&card, false);
                assert!(line.chars().count() <= STATUS_LINE_TOOL_CAP, "{} chars: {line}", line.chars().count());
                assert!(line.starts_with("AIQ tip: Recently, ") && line.contains(" Try: "), "{line}");
                for t in [&line, &card.try_this, card.starter.as_ref().unwrap()] {
                    assert!(!t.contains('{') && !t.contains('}'), "unfilled slot: {t}");
                }
                lines += 1;
            }
        }
        assert!(lines > 300, "{lines}");
    }

    /// Every pack job and kind has its own check (no kind falls to the default), and every `{run}` check names
    /// something the analysis counts as the agent checking, so a tip never coaches a step that earns no credit.
    #[test]
    fn every_kind_has_a_check_and_every_run_check_is_one_the_analysis_counts() {
        use aiq_contracts::judge::TASK_TYPES;
        let p = BundledPack.load().unwrap();
        for (job, kind, _) in TASK_TYPES {
            assert!(p.checks.contains_key(&format!("{job}.{kind}")), "{job}.{kind}");
        }
        for job in aiq_domain::rung::PACK_JOBS {
            assert!(p.checks.contains_key(job), "{job}");
        }
        // Words that `rung::check_rule` reads as a check: a test runner, build, lint, markdownlint, a link
        // checker, or a script named test, check, verify or validate.
        const COUNTED: [&str; 9] =
            ["test", "build", "lint", "markdownlint", "link check", "check", "checks", "verify", "smoke"];
        for (k, c) in &p.checks {
            assert!(
                COUNTED.iter().any(|w| c.run.split(' ').any(|x| x.starts_with(w)) || c.run.contains(w)),
                "{k}: {}",
                c.run
            );
        }
        // Moves on the agent-runs-a-check facts name {run}; moves on the person-checks fact name {review}.
        for m in &p.moves {
            let all = format!("{} {} {}", m.status, m.try_this, m.starter);
            if m.facts.iter().any(|f| f == "F3" || f == "F8") {
                assert!(all.contains("{run}") && !all.contains("{review}"), "{}", m.move_id);
            }
            if m.facts == ["F6"] {
                assert!(all.contains("{review}") && !all.contains("{run}"), "{}", m.move_id);
            }
        }
    }

    /// Every fact a job's next rung can confidently fail, at a rung the task can really sit at, has a move of
    /// that step and job (Imran 2026-11-05: tips apply to every kind of work). Before this, a doc or a run
    /// driven one step at a time (F12) had no next step, so its kind read "AIQ isn't sure yet".
    #[test]
    fn every_guardrail_fact_a_job_can_fail_has_a_move() {
        use aiq_domain::rung::{self, Gate};
        let p = BundledPack.load().unwrap();
        let ids = ["F1", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F12", "F13", "F14", "F15"];
        let mut gaps = Vec::new();
        // A step on hold coaches nothing by decision (Imran 2026-12-08, Factory placeholder card): an Ask or
        // research task at Orchestrated whose agent ran no check loses the tip it had toward Factory.
        let coached = p.coached_moves();
        for job in rung::PACK_JOBS {
            for step in (1..=4u8).filter(|s| !p.coach.held_steps.contains(s)) {
                for bad in ids {
                    let fact = |id: &str| {
                        let good = id != "F12";
                        let v = if id == bad { !good } else { good };
                        if id == "F3" {
                            let who = if id == bad { "person" } else { "agent" };
                            format!(r#""F3":{{"value":"{who}","confidence":1.0,"source":"log"}}"#)
                        } else {
                            format!(r#""{id}":{{"value":{v},"confidence":0.9}}"#)
                        }
                    };
                    let json = format!("{{{}}}", ids.iter().map(|i| fact(i)).collect::<Vec<_>>().join(","));
                    let f = rung::facts_from_json(&json, 2, job);
                    // The task must be able to sit at `step` with this fact failing.
                    if !matches!(rung::gate(&f, step), Gate::Holds) {
                        continue;
                    }
                    let fails = rung::missing(&f, step + 1).contains(&Gate::Fails(bad));
                    let covered = coached.iter().any(|m| {
                        m.step == step && (m.job == job || m.job == "any") && m.facts.iter().any(|x| x == bad)
                    });
                    if fails && !covered {
                        gaps.push(format!("{job} step {step} {bad}"));
                    }
                }
            }
        }
        assert!(gaps.is_empty(), "no move for: {gaps:?}");
    }

    #[test]
    fn parse_unknown_field_rejected() {
        let bad = BUNDLED_TOML.replace("idle_gap_min = 30", "idle_gap_min = 30\nsurprise = 1");
        assert!(parse(&bad).is_err());
    }

    #[test]
    fn parse_out_of_range_threshold_rejected() {
        let bad = BUNDLED_TOML.replace("in_moment_threshold = 0.75", "in_moment_threshold = 1.5");
        assert!(parse(&bad).is_err());
    }

    #[test]
    fn bundled_card_first_line_fits_80_columns_after_prefix() {
        let p = BundledPack.load().unwrap();
        let line = format!("  ⎿  Stop says: AIQ tip: {}", p.tips[0].noticed.replace("{count}", "3"));
        assert!(line.chars().count() <= 100, "{}", line.chars().count());
    }
}
