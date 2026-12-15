//! Stable error codes (one registry). Design: "Telemetry → Stable error codes".
pub const HOOK_PARSE: &str = "AIQ-HOOK-PARSE";
pub const HOOK_FOREIGN_HOST: &str = "AIQ-HOOK-FOREIGN-HOST";
/// A hook payload past the hook's 16 MiB read bound: it cannot be parsed, so its prompt is lost (DC-121). Should be 0.
pub const HOOK_TOO_LARGE: &str = "AIQ-HOOK-TOO-LARGE";
pub const HOOK_SPOOLED: &str = "AIQ-HOOK-SPOOLED";
pub const HOOK_STOP_TIMEOUT: &str = "AIQ-HOOK-STOP-TIMEOUT";
pub const SPOOL_DROPPED: &str = "AIQ-SPOOL-DROPPED";
pub const SPOOL_BAD_LINE: &str = "AIQ-SPOOL-BAD-LINE";
/// A spool file the drain could not read or remove (a scanner holding it on Windows). It is left in place and read
/// at the next drain; nothing is lost (DC-122). A count.
pub const SPOOL_UNREADABLE: &str = "AIQ-SPOOL-UNREADABLE";
pub const API_AUTH: &str = "AIQ-API-AUTH";
pub const INGEST_SHAPE: &str = "AIQ-INGEST-SHAPE";
pub const INGEST_BACKPRESSURE: &str = "AIQ-INGEST-BACKPRESSURE";
/// The writer did not render a status line within the renderers' wait (busy, or its channel full): the line the
/// session last showed, or the "connected" line, went out instead of a blank (DC-172). A count; should stay rare.
pub const TIP_LINE_LATE: &str = "AIQ-TIP-LINE-LATE";
/// An AIQ update waited to install, so background analysis stopped after its current task and started no new run
/// until it installed (DC-217). Logged once per run that stopped early.
pub const UPDATE_YIELD: &str = "AIQ-UPDATE-YIELD";
/// A prompt or stop of an automated session (import spec US-12): recorded nothing.
pub const INGEST_AUTOMATED: &str = "AIQ-INGEST-AUTOMATED";
/// A prompt the core was keeping in memory for its record in the tool's own log (Claude Code's transcript, Copilot's
/// session log) when it stopped, taken up again by the next core from the file kept beside the spool (DC-174). A count.
pub const INGEST_HELD_RESTORED: &str = "AIQ-INGEST-HELD-RESTORED";
/// A waiting prompt's file beside the spool could not be written or removed. The prompt is still decided from
/// memory; only a core stopped in that moment can lose or repeat it (DC-174). Should be 0.
pub const INGEST_HELD_KEEP: &str = "AIQ-INGEST-HELD-KEEP";
/// Waiting prompts let go because too many sessions had one waiting for its record (DC-174: this was silent
/// before). Should be 0.
pub const INGEST_HELD_DROPPED: &str = "AIQ-INGEST-HELD-DROPPED";
/// A Copilot message typed while the agent was working, read from Copilot's own session log because no hook
/// fires for it (`copilot_log`). A count, not an error.
pub const INGEST_MID_TURN: &str = "AIQ-INGEST-MID-TURN";
/// Copilot's session log could not be read at agentStop (missing file, locked). A count; nothing is lost but
/// that read's mid-turn messages.
pub const INGEST_LOG_READ: &str = "AIQ-INGEST-LOG-READ";
/// A live turn whose agent actions AIQ could not read from the tool's log (no log, read error, a line that
/// did not parse, more than 16 MB waiting). Stored as "not recorded", never guessed.
pub const INGEST_ACTIONS_NOT_RECORDED: &str = "AIQ-INGEST-ACTIONS-NOT-RECORDED";
/// A secret (API key, token, private key, password value) removed from a stored prompt (security review S2).
/// A count, not an error.
pub const INGEST_SECRET_REMOVED: &str = "AIQ-INGEST-SECRET-REMOVED";
pub const DELIVERY_CONFLICT: &str = "AIQ-DELIVERY-CONFLICT";
/// A tip handed to a turn-end hook that never said it printed it (its wait ran out first), or offered to a VS Code
/// poll that had stopped waiting for the reply (DC-173): the tip is ready again for the next turn end or poll
/// instead of counting as shown (DC-022). A count.
pub const CARD_UNCONFIRMED: &str = "AIQ-CARD-UNCONFIRMED";
/// A "tip printed" note for a tip that is neither handed over nor ready in that session. Ignored; a count.
pub const CARD_SHOWN_UNKNOWN: &str = "AIQ-CARD-SHOWN-UNKNOWN";
/// A tip held at its task's first prompt for the budget, decided again at a later turn end of the same task (review
/// T, 2026-12-02). A count.
pub const CARD_REDECIDED: &str = "AIQ-CARD-REDECIDED";
/// The hook printed a tip but could not tell the core (its 20 ms send missed). The tip may show once more.
pub const HOOK_SHOWN_UNSENT: &str = "AIQ-HOOK-SHOWN-UNSENT";
pub const STORE_OPEN: &str = "AIQ-STORE-OPEN";
pub const STORE_MIGRATION: &str = "AIQ-STORE-MIGRATION";
pub const STORE_WRITE: &str = "AIQ-STORE-WRITE";
pub const STORE_APPEND_ONLY: &str = "AIQ-STORE-APPEND-ONLY";
pub const CORE_ALREADY_RUNNING: &str = "AIQ-CORE-ALREADY-RUNNING";
pub const CORE_START_BACKOFF: &str = "AIQ-CORE-START-BACKOFF";
/// A hook found the core down while an update swapped the exes (`update-swapping`), so it did not start one: a core
/// started then holds aiq.exe and fails the swap (devbox, 2026-11-13, DC-071).
pub const CORE_START_UPDATING: &str = "AIQ-CORE-START-UPDATING";
/// A hook found the core down after the person chose Quit AIQ, so it kept the prompt in the spool and did not start
/// one (design presence.md, "Quit"). It starts one anyway once the spool passes half its size, so nothing is dropped.
pub const CORE_START_QUIT: &str = "AIQ-CORE-START-QUIT";
/// A hook running inside an app package (the Claude desktop app) found the core down and asked Explorer to start it,
/// so the core is not part of that app and is not closed when the app updates (DC-201).
pub const CORE_START_EXPLORER: &str = "AIQ-CORE-START-EXPLORER";
/// The core could not write the per-user Windows Run entry that starts AIQ at sign-in.
pub const CORE_LOGIN_START: &str = "AIQ-CORE-LOGIN-START";
/// AIQ home could not read the store (locked past the busy timeout, or unreadable).
pub const HOME_STORE_READ: &str = "AIQ-HOME-STORE-READ";
/// AIQ home could not run `aiq core` (the aiq exe beside it is missing or blocked).
pub const HOME_CORE_START: &str = "AIQ-HOME-CORE-START";
/// `aiq export` could not write its folder (not writable, disk full); the partial folder is removed.
pub const EXPORT_WRITE: &str = "AIQ-EXPORT-WRITE";
/// A sync change file could not be written to the person's own sync folder (folder gone, disk full); nothing is
/// marked sent, so the same file is cut again next time. Also: a file there that the store has not marked could not
/// be read or removed, so nothing is cut until it can be (DC-176).
pub const SYNC_WRITE: &str = "AIQ-SYNC-WRITE";
/// A change file from another of the person's computers could not be applied; none of it was, and it is tried again.
pub const SYNC_APPLY: &str = "AIQ-SYNC-APPLY";
/// The other computer's sync folder could not be read (Remote Desktop drive gone mid-read).
pub const SYNC_READ: &str = "AIQ-SYNC-READ";

/// Rung judge (design docs/design/rung-judge.md, Failure-mode analysis).
/// AIQ guessed the kind of task right fewer than 8 in 10 times and turned next-rung tips off (coaching D10).
pub const COACH_GUESS_LOW: &str = "AIQ-COACH-GUESS-LOW";
/// A next-step tip was held back because the accuracy check paused its job or kind (design K6b). A count.
pub const COACH_ACCURACY_PAUSED: &str = "AIQ-COACH-ACCURACY-PAUSED";
/// A new task's kind was not matched by words, so AIQ asked a small model to label it (design kind-label). A count.
pub const COACH_LABEL_REQUESTED: &str = "AIQ-COACH-LABEL-REQUESTED";
pub const JUDGE_MISSING: &str = "AIQ-JUDGE-MISSING";
pub const JUDGE_SIGNIN: &str = "AIQ-JUDGE-SIGNIN";
pub const JUDGE_SCHEMA: &str = "AIQ-JUDGE-SCHEMA";
pub const JUDGE_TIMEOUT: &str = "AIQ-JUDGE-TIMEOUT";
pub const JUDGE_ERROR: &str = "AIQ-JUDGE-ERROR";

/// Every code, for status output and the registry test.
pub const ALL: &[&str] = &[
    COACH_GUESS_LOW,
    COACH_ACCURACY_PAUSED,
    COACH_LABEL_REQUESTED,
    HOOK_PARSE,
    HOOK_FOREIGN_HOST,
    HOOK_TOO_LARGE,
    HOOK_SPOOLED,
    HOOK_STOP_TIMEOUT,
    SPOOL_DROPPED,
    SPOOL_BAD_LINE,
    SPOOL_UNREADABLE,
    API_AUTH,
    INGEST_SHAPE,
    INGEST_BACKPRESSURE,
    TIP_LINE_LATE,
    INGEST_AUTOMATED,
    INGEST_HELD_RESTORED,
    INGEST_HELD_KEEP,
    INGEST_HELD_DROPPED,
    INGEST_MID_TURN,
    INGEST_LOG_READ,
    INGEST_ACTIONS_NOT_RECORDED,
    INGEST_SECRET_REMOVED,
    DELIVERY_CONFLICT,
    CARD_UNCONFIRMED,
    CARD_SHOWN_UNKNOWN,
    CARD_REDECIDED,
    HOOK_SHOWN_UNSENT,
    STORE_OPEN,
    STORE_MIGRATION,
    STORE_WRITE,
    STORE_APPEND_ONLY,
    CORE_ALREADY_RUNNING,
    CORE_START_BACKOFF,
    CORE_START_UPDATING,
    CORE_START_QUIT,
    CORE_START_EXPLORER,
    CORE_LOGIN_START,
    HOME_STORE_READ,
    HOME_CORE_START,
    EXPORT_WRITE,
    SYNC_WRITE,
    SYNC_APPLY,
    SYNC_READ,
    JUDGE_MISSING,
    JUDGE_SIGNIN,
    JUDGE_SCHEMA,
    JUDGE_TIMEOUT,
    JUDGE_ERROR,
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_codes_unique_and_prefixed() {
        let mut v = ALL.to_vec();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), ALL.len());
        assert!(ALL.iter().all(|c| c.starts_with("AIQ-")));
    }
}
