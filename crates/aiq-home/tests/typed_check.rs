//! The typed-turn check over a seeded store: it reads only prompts the rules counted as typed, and finds the gap to the
//! session's turn end from stored turn ends.
#[path = "support/seed.rs"]
mod seed;

use aiq_core::pack::BundledPack;
use aiq_core::paths::Paths;
use aiq_domain::PackSource;
use aiq_home::typed_check::{Signal, from_store};
use seed::*;

#[test]
fn the_check_reads_counted_prompts_and_their_turn_ends() {
    let d = tempfile::tempdir().unwrap();
    let p = Paths::at(d.path());
    let mut s = Seed::new(&p);
    let t0 = NOW - 2 * DAY;
    let min = 60_000;
    let nudge = "You have not yet marked the task as complete using the task_complete tool. ".repeat(3);
    let status = "Parent update for this same task: the original run passed and the copy did not. Carry on. ".repeat(2);
    for (i, sid) in ["a", "b", "c"].iter().enumerate() {
        let at = t0 + i as i64 * 3_600_000;
        s.prompt("copilot-cli", sid, at, None, "fix the parser");
        s.stop("copilot-cli", sid, at + min);
        s.prompt("copilot-cli", sid, at + min + 2_000, None, &nudge); // rule TOOL: left out, never flagged
        s.stop("copilot-cli", sid, at + 2 * min);
    }
    s.stop("copilot-cli", "d", t0 + 10 * min);
    s.prompt("copilot-cli", "d", t0 + 10 * min + 17_339, None, &status); // counted, 17 s after the turn end
    s.stop("copilot-cli", "e", t0 + 10 * min);
    s.prompt("copilot-cli", "e", t0 + 10 * min + 6_577, None, &status); // rule FAST: left out
    s.prompt("copilot-cli", "f", NOW - 40 * DAY, None, &status); // outside the window
    // DC-166: the check reads what every rule left counted. A parent's status message in its worker session is rule
    // AGENT's (a script that left AGENT out counted 11 such prompts where the check finds 1), and a message between
    // sessions is rule TOOL's.
    let parent = "5d6e7f80-1a2b-4c3d-8e4f-90a1b2c3d4e5";
    s.prompt("copilot-cli", parent, t0 + 20 * min, None, "plan the release and split it into slices");
    let brief = format!("Implement one slice of the plan. Parent session {parent} owns integration; report back.");
    s.prompt("copilot-cli", "w", t0 + 21 * min, None, &brief);
    s.stop("copilot-cli", "w", t0 + 22 * min);
    s.prompt("copilot-cli", "w", t0 + 22 * min + 17_339, None, &status); // rule AGENT: left out, never flagged
    s.stop("copilot-cli", parent, t0 + 23 * min);
    let message = format!("[Message from 9b2d1e40-5c3a-4b6f-8e21-7a4c3d2e1f00]\n{status}");
    s.prompt("copilot-cli", parent, t0 + 23 * min + 20_000, None, &message); // rule TOOL: left out, never flagged
    drop(s);
    let store = aiq_store::Store::open_read_only(&p.db()).unwrap();
    let pack = BundledPack.load().unwrap();
    let got = from_store(&store, &pack, NOW, 30).unwrap();
    assert_eq!((got.counted, got.flagged), (5, 1), "{got:?}");
    assert_eq!(got.groups.len(), 1);
    assert_eq!((got.groups[0].signal, got.groups[0].prompts), (Signal::SoonAfterTurnEnd, 1));
    assert!(got.groups[0].opening.starts_with("Parent update"));
}
