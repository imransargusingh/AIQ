//! The typed-turn check: prompts AIQ counted as typed that look automated (DC-164).
//!
//! Every rule that leaves a prompt out as "not typed" was added after the person found a wrong prompt in a task:
//! DC-058, DC-062, DC-065, DC-089, DC-162, DC-163 (Imran 2026-12-04: "several similar fixes … some sort of systemic
//! issue/gap in validation"). Each rule knows a shape already seen, so a new shape is counted until someone reads it.
//! This check reads the other side: the prompts that *were* counted, after every rule, and flags the ones with an
//! automated sign. It changes nothing: a flagged prompt still counts. `aiq status` says how many, `aiq typed-check`
//! lists them, and the diagnostics file carries the counts, so a new shape shows up in a check, not in a task list.
//!
//! Two signs, both measured on the laptop store with the Devbox's synced rows (2026-12-04, last 30 days, rules TOOL,
//! WRAP, AGENT and FAST applied by a read-only script, 583 prompts counted; DC-166 corrected a first count that left
//! rule AGENT out):
//! - `Repeat`: the same opening on [`REPEAT_MIN_PROMPTS`] or more long prompts. A tool, an app or a scheduler sends
//!   its text again and again; before the rules, every not-typed class so far repeated (41 fleet wrappers, 22 autopilot
//!   nudges, 12 turn-end hook texts, 9 relays). After them: 5 openings, 53 prompts: two requests repeated inside
//!   `/fleet` runs that only the person can say are theirs, 4 runs of an app, one request reused in one session, and
//!   one text a parent agent sent into 3 sessions within 10 s. The 16 "[Message from <session>]" messages it also
//!   found are rule TOOL's since DC-166.
//! - `SoonAfterTurnEnd`: a long, unpasted prompt 15 to 60 s after its session's turn end, on a tool whose hook names
//!   no transcript (Claude Code's own record decides its turns). Past rule FAST's window, a person may have typed it,
//!   so it is only a sign: 2 such prompts, a parent agent's status message in a worker session whose brief names no
//!   session, and one of the `/fleet` requests. A person's follow-up 30 s after a turn end is in the store too, which
//!   is why this stays a sign and not a rule.
//!
//! assume: a person rarely sends the same 150-character opening three times, or 150 characters within a minute of a
//! turn end. If false: the check lists prompts the person typed (a prompt they reuse). Nothing is left out because of it.
use aiq_domain::automated::{FAST_AFTER_STOP_MS, FAST_MIN_CHARS};
use std::collections::{BTreeMap, BTreeSet};

/// The window the check reads by default.
pub const DAYS: i64 = 30;
/// Shortest prompt either sign looks at (the person's words, characters): the same floor as rule FAST.
pub const MIN_CHARS: usize = FAST_MIN_CHARS;
/// How many long prompts must share an opening to be a `Repeat`.
pub const REPEAT_MIN_PROMPTS: usize = 3;
/// Characters of the opening compared (whitespace collapsed, case ignored).
pub const OPENING_CHARS: usize = 40;
/// Characters of the opening shown.
pub const SHOWN_CHARS: usize = 60;
/// `SoonAfterTurnEnd` window after a turn end: from rule FAST's end to a minute.
pub const SOON_FROM_MS: i64 = FAST_AFTER_STOP_MS;
pub const SOON_TO_MS: i64 = 60_000;
/// Most groups listed (the counts cover all).
pub const MAX_GROUPS: usize = 50;

/// Why a prompt was flagged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Signal {
    /// The same opening on several long prompts.
    Repeat,
    /// A long prompt soon after its session's turn end.
    SoonAfterTurnEnd,
}

/// Flagged prompts that share a sign, a tool and an opening.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Group {
    pub signal: Signal,
    pub tool: String,
    /// The first [`SHOWN_CHARS`] characters of the first prompt's words, whitespace collapsed.
    pub opening: String,
    pub prompts: usize,
    pub sessions: usize,
    pub last_ms: i64,
}

/// The check's result.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct TypedCheck {
    pub days: i64,
    /// Live prompts counted as typed in the window.
    pub counted: usize,
    /// Of those, how many carry a sign (each prompt once, whatever its signs).
    pub flagged: usize,
    /// Largest first, at most [`MAX_GROUPS`].
    pub groups: Vec<Group>,
}

/// One counted prompt, as the check reads it.
#[derive(Debug, Clone, Copy)]
pub struct Counted<'a> {
    pub id: &'a str,
    pub tool: &'a str,
    pub session: &'a str,
    pub utc_ms: i64,
    /// The person's words (a wrapper or envelope already taken off).
    pub words: &'a str,
    /// Time since the same session's last turn end on the same computer; None when there was none.
    pub gap_ms: Option<i64>,
    pub pasted: bool,
}

fn collapsed(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The signs over counted prompts.
pub fn check(rows: &[Counted<'_>], days: i64) -> TypedCheck {
    type Key = (Signal, String, String);
    let mut by: BTreeMap<Key, Vec<&Counted<'_>>> = BTreeMap::new();
    for r in rows.iter().filter(|r| r.words.trim().chars().count() >= MIN_CHARS) {
        let open: String = collapsed(r.words).to_lowercase().chars().take(OPENING_CHARS).collect();
        by.entry((Signal::Repeat, r.tool.to_owned(), open.clone())).or_default().push(r);
        let soon =
            r.tool != "claude-code" && !r.pasted && r.gap_ms.is_some_and(|g| (SOON_FROM_MS..SOON_TO_MS).contains(&g));
        if soon {
            by.entry((Signal::SoonAfterTurnEnd, r.tool.to_owned(), open)).or_default().push(r);
        }
    }
    let mut flagged: BTreeSet<&str> = BTreeSet::new();
    let mut groups: Vec<Group> = by
        .into_iter()
        .filter(|((sig, ..), v)| *sig != Signal::Repeat || v.len() >= REPEAT_MIN_PROMPTS)
        .map(|((signal, tool, _), v)| {
            flagged.extend(v.iter().map(|r| r.id));
            Group {
                signal,
                tool,
                opening: collapsed(v[0].words).chars().take(SHOWN_CHARS).collect(),
                prompts: v.len(),
                sessions: v.iter().map(|r| r.session).collect::<BTreeSet<_>>().len(),
                last_ms: v.iter().map(|r| r.utc_ms).max().unwrap_or(0),
            }
        })
        .collect();
    groups.sort_by(|a, b| b.prompts.cmp(&a.prompts).then(b.last_ms.cmp(&a.last_ms)).then(a.signal.cmp(&b.signal)));
    groups.truncate(MAX_GROUPS);
    TypedCheck { days, counted: rows.len(), flagged: flagged.len(), groups }
}

/// The check over the store's live prompts counted as typed in the last `days` days before `now_ms`.
pub fn from_store(
    store: &aiq_store::Store,
    pack: &aiq_contracts::pack::PackV1,
    now_ms: i64,
    days: i64,
) -> Result<TypedCheck, String> {
    let since = now_ms - days * aiq_domain::clock::DAY_MS;
    // From a minute earlier, so the first prompts in the window have their turn end.
    let (rows, stops) = crate::counted_live(store, pack, since - SOON_TO_MS)?;
    let mut ends: BTreeMap<(&str, &str, Option<&str>), Vec<i64>> = BTreeMap::new();
    for (_, surface, session, ts, computer) in &stops {
        ends.entry((surface, session, computer.as_deref())).or_default().push(*ts); // in time order
    }
    let counted: Vec<Counted<'_>> = rows
        .iter()
        .filter(|r| r.3 >= since)
        .map(|(id, surface, session, ts, _, text, computer)| {
            let words = text.as_deref().unwrap_or("");
            let gap_ms = ends
                .get(&(surface.as_str(), session.as_str(), computer.as_deref()))
                .and_then(|e| e[..e.partition_point(|t| t <= ts)].last().map(|t| ts - t));
            Counted {
                id,
                tool: surface,
                session,
                utc_ms: *ts,
                words,
                gap_ms,
                pasted: aiq_domain::text::features(words, &pack.reprompt).pasted,
            }
        })
        .collect();
    Ok(check(&counted, days))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row<'a>(id: &'a str, tool: &'a str, session: &'a str, words: &'a str, gap_ms: Option<i64>) -> Counted<'a> {
        Counted { id, tool, session, utc_ms: 1_000, words, gap_ms, pasted: false }
    }

    #[test]
    fn a_long_opening_seen_three_times_is_flagged_and_two_times_is_not() {
        let msg =
            |n: &str| format!("Status from the nightly job: status: the slice {n} is done. {}", "Tested. ".repeat(20));
        let (a, b, c) = (msg("a"), msg("b"), msg("c"));
        let mine =
            "Review the plan and tell me what is left, then pick the next slice and build it with tests. ".repeat(2);
        let rows = [
            row("1", "copilot-cli", "s1", &a, None),
            row("2", "copilot-cli", "s1", &b, None),
            row("3", "copilot-cli", "s2", &c, None),
            row("4", "copilot-cli", "s3", &mine, None),
            row("5", "copilot-cli", "s4", &mine, None),
            row("6", "copilot-cli", "s4", "Status from the nightly job: ok", None), // short: never a sign
        ];
        let got = check(&rows, 30);
        assert_eq!((got.counted, got.flagged), (6, 3));
        assert_eq!(got.groups.len(), 1);
        let g = &got.groups[0];
        assert_eq!((g.signal, g.prompts, g.sessions), (Signal::Repeat, 3, 2));
        assert!(g.opening.starts_with("Status from the nightly job: status: the slice a"), "{}", g.opening);
    }

    #[test]
    fn a_long_prompt_soon_after_a_turn_end_is_flagged_on_tools_with_no_transcript() {
        let long = "Parent update for this same task: the original run passed, the copy did not; carry on. ".repeat(2);
        let rows = [
            row("1", "copilot-cli", "s1", &long, Some(17_339)),
            row("2", "copilot-cli", "s2", &long, Some(14_999)), // rule FAST's window: already left out live
            row("3", "copilot-cli", "s3", &long, Some(60_000)), // a minute or more: no sign
            row("4", "claude-code", "s4", &long, Some(20_000)), // its own record decides
            Counted { pasted: true, ..row("5", "vscode", "s5", &long, Some(20_000)) },
            row("6", "vscode", "s6", "short and quick", Some(20_000)),
        ];
        let got = check(&rows, 30);
        let soon: Vec<_> = got.groups.iter().filter(|g| g.signal == Signal::SoonAfterTurnEnd).collect();
        assert_eq!(soon.len(), 1);
        assert_eq!((soon[0].tool.as_str(), soon[0].prompts), ("copilot-cli", 1));
        // The three Copilot CLI prompts also share an opening (a repeat); each prompt counts once whatever its signs.
        assert_eq!(got.flagged, 3, "{got:?}");
    }

    #[test]
    fn nothing_flagged_on_typed_prompts() {
        let rows = [
            row("1", "copilot-cli", "s1", "fix the failing test in parser.rs", Some(2_000)),
            row(
                "2",
                "vscode",
                "s2",
                "why does the build fail on Windows only? It passes on Linux and macOS for me.",
                Some(90_000),
            ),
        ];
        assert_eq!(check(&rows, 30), TypedCheck { days: 30, counted: 2, flagged: 0, groups: vec![] });
    }
}
