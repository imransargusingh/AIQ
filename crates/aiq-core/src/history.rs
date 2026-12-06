//! A tool's session log read whole, one turn at a time, by the rules the live core applies to each turn (DC-192).
//!
//! The live core decides who wrote a turn when its hook runs: from the turn's own record (`projects::turn_at` for Claude
//! Code, `copilot_log::turn_at` for Copilot), a message handed to a running turn by its own record (`projects::queued`),
//! then rules TOOL and WRAP (`automated::not_typed`). The history import, the prompt check (`aiq check`), `aiq aside` and
//! the analysis's turn reader read whole logs after the fact. They read them through `projects::TranscriptTurns` and
//! `copilot_log::LogTurns`, which apply the same per-record functions, so a turn counts in the history exactly when the
//! live core would have counted it.
//!
//! What only the live core can know is not here: rule FAST (a guess for turns no log answers; a log read whole always
//! answers), rule AGENT (sessions the store holds) and a project message handed to a later session again.
use aiq_domain::automated::{PromptFacts, not_typed};
use aiq_domain::text::Mode;

/// One turn a session log holds, and whether it is a person's typed prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// When the person sent it: the record's time (a handed-over message: when it was sent, else handed over).
    pub ts_ms: Option<i64>,
    /// The words as the log holds them.
    pub text: String,
    pub mode: Option<Mode>,
    /// The live core counts it as the person's prompt.
    pub person: bool,
}

/// A turn whose own record says who wrote it (`by_record`), then rules TOOL and WRAP on its words, as the live core
/// applies them to a prompt whose log named its writer (`log_says_typed`, so rule FAST does not run).
pub(crate) fn said(ts_ms: Option<i64>, text: String, mode: Option<Mode>, by_record: bool) -> Said {
    let facts = PromptFacts {
        text: Some(&text),
        chars: text.chars().count(),
        pasted: false,
        gap_ms: None,
        agent_session: false,
        counted_folder: false,
        log_says_typed: true,
    };
    let person = by_record && not_typed(&facts).is_none();
    Said { ts_ms, text, mode, person }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_counts_when_its_record_names_a_person_and_rules_tool_and_wrap_agree() {
        assert!(said(None, "fix the login test".into(), None, true).person);
        assert!(!said(None, "fix the login test".into(), None, false).person, "its record names no person");
        assert!(!said(None, "[Scheduled prompt #3] check the build".into(), None, true).person, "rule TOOL");
        let envelope = "<coordinator-relay><relay from=\"coordinator\"><note>x</note></relay></coordinator-relay>";
        assert!(!said(None, envelope.into(), None, true).person, "rule WRAP: no person's words in it");
        // Rule FAST is a guess for turns no log answers: a long prompt read from the log still counts.
        assert!(said(None, "x".repeat(400), None, true).person);
    }
}
