//! Copilot's own session log, `<copilot home>/session-state/<session>/events.jsonl`, read-only.
//!
//! Copilot CLI and VS Code agent mode both write it. `aiq import` reads whole files; the core reads only the
//! new part of a live session's file at each `agentStop`, to pick up the prompts the hook never sees.
//! Measured on Imran's laptop 2026-11-03 (Copilot CLI 1.0.106-2, 52 typed messages in 9 sessions): a message
//! sent while the agent is still working (`delivery = "steering"`) fires no `userPromptSubmitted` hook,
//! 7 of 7; `idle` and `queued` messages fire it (36 of 38). So the core takes `steering` messages from the
//! log and leaves the rest to the hook.
//! assume: Copilot keeps these field names (`type`, `agentId`, `data.delivery`, `data.content`). Confirm: a
//! message typed while the agent works shows in AIQ home's Your data. If false: those messages are missed, as
//! before (nothing else changes).
use serde_json::Value;
use std::path::{Path, PathBuf};

/// A message the person typed into a session's main line (not a sub-agent's, not one autopilot sent).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed {
    /// `idle` (agent waiting), `queued` (sent while busy, run after) or `steering` (sent into the running turn).
    pub delivery: String,
    pub ts_ms: Option<i64>,
    pub text: String,
    /// The mode the person sent it in (`mode`).
    pub mode: Option<aiq_domain::text::Mode>,
}

/// One log record as a typed message, or None. Shared with `aiq import`.
pub fn typed_message(e: &Value) -> Option<Typed> {
    if e.get("type").and_then(Value::as_str) != Some("user.message") || !e.get("agentId").is_none_or(Value::is_null) {
        return None;
    }
    let d = &e["data"];
    // Autopilot mode sends follow-up turns itself and marks them (measured 2026-11-15: a program's `copilot -p`
    // sessions passed as multi-prompt work because AIQ counted these). Only the person's own turns count.
    if d["isAutopilotContinuation"].as_bool() == Some(true) || tool_sourced(d) {
        return None;
    }
    Some(Typed {
        delivery: d["delivery"].as_str()?.to_owned(),
        ts_ms: ts_ms(&e["timestamp"]),
        text: d["content"].as_str().unwrap_or("").to_owned(),
        mode: mode(d),
    })
}

/// The mode a typed message was sent in. Copilot names it on the message: `agentMode` is `plan`, `autopilot` or
/// `interactive` (measured on the laptop 2026-12-04 over 250 sessions: 971 autopilot, 7 plan, 2 interactive, 149 none;
/// `session.mode_changed` shows 52 switches into plan, 47 of them from plan to autopilot). Autopilot is the default way
/// of working there, so only plan is kept. `/fleet` is a command the person types: its words stay in `content`.
/// assume: a typed `/fleet` keeps the command in `content`. Confirm: a new `/fleet` task's analysis shows `mode: fleet`.
/// If false: the live hook's wrapper text still names it (`aiq_domain::text::mode_of`, kept on the event at ingest).
pub fn mode(d: &Value) -> Option<aiq_domain::text::Mode> {
    if d["agentMode"].as_str() == Some("plan") {
        return Some(aiq_domain::text::Mode::Plan);
    }
    aiq_domain::text::mode_of(d["content"].as_str().unwrap_or(""))
}

/// A message Copilot wrote into the session itself, not the person. Copilot names its source on these and on no typed
/// message: `"autopilot"` (the "You have not yet marked the task as complete…" nudge) and `"memory"` (stored memories
/// read in before a turn). Measured on the laptop 2026-12-04 over 55 main-line messages in 5 sessions: 8 `memory`, 5
/// `autopilot`, 42 typed with no source. A message whose own `content` is empty carries the tool's text only in
/// `transformedContent`: also the tool's (all 13 above).
/// assume: Copilot never names a source on a message the person typed. Confirm: Home's Your data still lists typed
/// Copilot prompts after this. If false: those turns are left out as "not typed" (Home's left-out line shows the count).
fn tool_sourced(d: &Value) -> bool {
    d["source"].as_str().is_some_and(|s| !s.eq_ignore_ascii_case("user"))
        || d["content"].as_str().is_none_or(|c| c.trim().is_empty())
}

/// How far after a prompt's hook its log message may be stamped and still be that prompt's. Measured on the laptop
/// 2026-12-04 over 56 live Copilot prompts: the message was stamped 0 to 66 ms after the hook, never before it.
pub const MATCH_AFTER_MS: i64 = 5_000;
/// How far before the hook a message may be stamped (clock steps between the two writers).
pub const MATCH_BEFORE_MS: i64 = 250;

/// The turn of the live prompt whose hook ran at `prompt_ms`, from the session's own log, read from its last `max_bytes`.
/// Copilot's hook sends the text the model gets, which can be the tool's own: an autopilot nudge, or the person's words
/// inside a mode's wrapper (`/fleet`: "You are now in fleet mode… User request: …"; plan mode: "[[PLAN]] I want to create
/// an implementation plan… My request: …"). The log says who wrote the turn and keeps what the person typed apart, in
/// `data.content`. Returns `Own` with the person's words, `Other` for a message the tool wrote (`typed_message` None),
/// or `Unknown` when no message is stamped near the hook yet (Copilot writes it just after the hook runs), and the
/// matched message's time. A memory message (no `delivery`) is never a turn's message: it is written just before the
/// person's, 2 ms apart. A steering message fires no hook. `taken`: times already matched to the session's earlier
/// prompts, so one message never matches two prompts.
pub fn turn_at(
    path: &Path,
    prompt_ms: i64,
    taken: &[i64],
    max_bytes: u64,
) -> (crate::projects::Turn, Option<i64>, Option<String>) {
    use crate::projects::Turn;
    use std::io::{Read, Seek, SeekFrom};
    let unknown = (Turn::Unknown, None, None);
    let Ok(mut f) = std::fs::File::open(path) else { return unknown };
    let Ok(len) = f.metadata().map(|m| m.len()) else { return unknown };
    let start = len.saturating_sub(max_bytes);
    let mut buf = Vec::new();
    if f.seek(SeekFrom::Start(start)).is_err() || f.take(max_bytes).read_to_end(&mut buf).is_err() {
        return unknown;
    }
    let text = String::from_utf8_lossy(&buf);
    let mut best: Option<(i64, Value)> = None;
    let mut hook_said: Vec<(i64, String)> = vec![];
    for l in text.lines().skip(usize::from(start > 0)) {
        let is_hook_end = l.contains("\"hook.end\"");
        if !is_hook_end && !l.contains("\"user.message\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(l) else { continue };
        if is_hook_end {
            hook_said.extend(stop_hook_text(&v));
            continue;
        }
        let d = &v["data"];
        let turn_message = v.get("type").and_then(Value::as_str) == Some("user.message")
            && v.get("agentId").is_none_or(Value::is_null)
            && d["delivery"].as_str().is_some_and(|x| x != "steering");
        let Some(ts) = ts_ms(&v["timestamp"]).filter(|_| turn_message) else { continue };
        if taken.contains(&ts) || ts < prompt_ms - MATCH_BEFORE_MS || ts > prompt_ms + MATCH_AFTER_MS {
            continue;
        }
        if best.as_ref().is_none_or(|(b, _)| ts < *b) {
            best = Some((ts, v));
        }
    }
    match best {
        None => unknown,
        Some((ts, v)) => match own_message(&v, &hook_said) {
            Some(t) => (Turn::Own, Some(ts), Some(t.text)),
            None => (Turn::Other, Some(ts), None),
        },
    }
}

/// A log record as the person's typed message (`typed_message`), unless a turn-end hook said those words just before
/// (`stop_hook_text`): Copilot sends a blocking hook's reason as the next turn, with no mark of its own (DC-163).
pub fn own_message(v: &Value, hook_said: &[(i64, String)]) -> Option<Typed> {
    let t = typed_message(v)?;
    let ts = t.ts_ms.unwrap_or(i64::MAX);
    (!hook_said.iter().any(|(h, s)| *h <= ts && t.text.contains(s.as_str()))).then_some(t)
}

/// A Copilot session log read whole, record by record in file order, by the live core's per-turn rules (`history`). A
/// turn is a main-line `user.message` with a delivery word: the person's when it is their typed message (`own_message`,
/// as `turn_at` decides a prompt hook's turn), whatever the word (`idle` and `queued` messages run the prompt hook, and
/// the core reads `steering` ones from the log at the turn's end). A memory message has no delivery word and is no turn.
/// Rules TOOL and WRAP then apply to the words.
#[derive(Debug, Default)]
pub struct LogTurns {
    /// What turn-end hooks said so far (`stop_hook_text`).
    hook_said: Vec<(i64, String)>,
}

impl LogTurns {
    /// The turn one record holds, or None for a record that is no turn.
    pub fn take(&mut self, v: &Value) -> Option<crate::history::Said> {
        match v.get("type").and_then(Value::as_str) {
            Some("hook.end") => {
                self.hook_said.extend(stop_hook_text(v));
                None
            }
            Some("user.message") if v.get("agentId").is_none_or(Value::is_null) => {
                v["data"]["delivery"].as_str()?;
                let ts = ts_ms(&v["timestamp"]);
                Some(match own_message(v, &self.hook_said) {
                    Some(t) => crate::history::said(ts, t.text, t.mode, true),
                    None => {
                        crate::history::said(ts, v["data"]["content"].as_str().unwrap_or("").to_owned(), None, false)
                    }
                })
            }
            _ => None,
        }
    }
}

/// The shortest text a turn-end hook's output must hold to be matched to the next message (shorter strings, such as
/// a `"block"` decision, could be inside any prompt).
pub const HOOK_TEXT_MIN_CHARS: usize = 20;

/// What a turn-end hook (`agentStop`, `subagentStop`) told Copilot to send, from its `hook.end` record: every string in
/// its `output` of at least `HOOK_TEXT_MIN_CHARS`, with the record's time. A hook that blocks the stop gives a reason,
/// and Copilot sends that reason to the agent as the next turn, through the prompt hook, as a main-line message with no
/// `source` (Devbox 2026-12-04: "Tacit: this turn made assumption-bearing edits…", 670 characters, 5.3 and 6.6 s after
/// the turn end, stored as typed). Copilot logs the hook's output on `hook.end` (laptop 2026-12-01: `"output":{}` from a
/// hook that printed an empty object). Any string is taken, not one field, because the field name was not observed.
/// assume: a message holding a turn-end hook's own output word for word, just after it, was sent by the hook, and Copilot
/// logs a blocking hook's output there. Confirm: a blocking Stop hook's reason is not listed in Home's Your data. If false:
/// rule FAST (`automated::sent_by_turn_end_hook`) is the backstop.
fn stop_hook_text(v: &Value) -> Vec<(i64, String)> {
    let d = &v["data"];
    let stop = d["hookType"].as_str().is_some_and(|h| h.to_ascii_lowercase().ends_with("stop"));
    let Some(ts) = ts_ms(&v["timestamp"]).filter(|_| stop) else { return vec![] };
    let mut out = vec![];
    let mut todo = vec![&d["output"]];
    while let Some(x) = todo.pop() {
        match x {
            Value::String(s) if s.trim().chars().count() >= HOOK_TEXT_MIN_CHARS => out.push((ts, s.trim().to_owned())),
            Value::Array(a) => todo.extend(a),
            Value::Object(o) => todo.extend(o.values()),
            _ => {}
        }
    }
    out
}

pub fn ts_ms(v: &Value) -> Option<i64> {
    v.as_str().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map(|d| d.timestamp_millis())
}

/// The session's log file. None for a session id that is not a plain folder name.
pub fn session_log(copilot_home: &Path, session: &str) -> Option<PathBuf> {
    let ok = !session.is_empty()
        && session.len() <= 128
        && session.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| copilot_home.join("session-state").join(session).join("events.jsonl"))
}

/// The Copilot client named on the GitHub Copilot app's sessions (`workspace.yaml` `client_name`).
pub const APP_CLIENT: &str = "github/autopilot";

/// Which Copilot client ran the session: `client_name` in its `workspace.yaml`, verbatim (`github/cli`,
/// `github/autopilot`, `vscode-agent-host`, `vscode`). None when the file or the line is missing, or the session id is
/// not a plain folder name. Reads at most the file's first 8 KB (the field is in its first lines).
/// assume: Copilot keeps writing `client_name: <value>` as a top-level line of `workspace.yaml` (true of every session
/// on the laptop 2026-12-04, Copilot 1.0.106 to 1.0.121 and the app 1.1.35). If false: the client is not recorded and
/// the session shows under its surface's name, as before.
pub fn session_client(copilot_home: &Path, session: &str) -> Option<String> {
    client_beside(&session_log(copilot_home, session)?)
}

/// `session_client` for a session whose log file is at `log` (`workspace.yaml` sits beside it).
pub fn client_beside(log: &Path) -> Option<String> {
    use std::io::Read;
    let mut head = Vec::with_capacity(8192);
    std::fs::File::open(log.with_file_name("workspace.yaml")).ok()?.take(8192).read_to_end(&mut head).ok()?;
    client_name(&String::from_utf8_lossy(&head)).map(str::to_owned)
}

/// `client_name` from a `workspace.yaml` text, unquoted; None when absent or empty.
pub fn client_name(yaml: &str) -> Option<&str> {
    yaml.lines()
        .find_map(|l| l.strip_prefix("client_name:"))
        .map(|v| v.trim().trim_matches(|c| c == '"' || c == '\''))
        .filter(|v| !v.is_empty() && v.len() <= 64)
}

/// Steering messages in the file from byte `from` on, and the offset to read from next time (whole lines only,
/// at most `agent_actions::MAX_READ_BYTES`). The core reads them with the turn's actions (`agent_actions::read_since`).
pub fn steering_since(path: &Path, from: u64) -> std::io::Result<(Vec<Typed>, u64)> {
    let r = crate::agent_actions::read_since(path, from, crate::agent_actions::LogKind::Copilot)?;
    Ok((r.steering, r.next))
}

/// A stable event id for a message read from the log, so reading the same line again stores nothing new.
pub fn event_id(surface: &str, session: &str, t: &Typed) -> String {
    let fnv = |seed: u64| {
        [surface, "\u{1f}", session, "\u{1f}", &t.ts_ms.unwrap_or(0).to_string(), "\u{1f}", &t.text]
            .iter()
            .flat_map(|s| s.bytes())
            .fold(seed, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    };
    uuid::Uuid::from_u64_pair(fnv(0xcbf2_9ce4_8422_2325), fnv(0x6c62_272e_07bb_0142)).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn msg(delivery: &str, text: &str, ts: &str) -> String {
        json!({"type":"user.message","timestamp":ts,"data":{"content":text,"delivery":delivery}}).to_string()
    }

    #[test]
    fn takes_main_line_steering_only_and_whole_lines_only() {
        let d = tempfile::TempDir::new().unwrap();
        let p = d.path().join("events.jsonl");
        let sub = json!({"type":"user.message","agentId":"a1","data":{"content":"x","delivery":"steering"}});
        let body = [
            msg("idle", "first", "2026-11-03T00:00:00Z"),
            msg("steering", "also check the tests", "2026-11-03T00:00:05Z"),
            sub.to_string(),
            msg("queued", "then this", "2026-11-03T00:00:06Z"),
            json!({"type":"tool.execution_complete","data":{"result":"no steering here"}}).to_string(),
        ]
        .join("\n");
        std::fs::write(&p, format!("{body}\n{}", &msg("steering", "half", "2026-11-03T00:00:09Z")[..20])).unwrap();
        let (got, next) = steering_since(&p, 0).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].text, "also check the tests");
        assert_eq!(got[0].ts_ms, Some(1_793_664_005_000));
        assert_eq!(next, body.len() as u64 + 1, "the half-written last line waits");
        // The line is finished later: the next read takes it and nothing earlier again.
        std::fs::write(&p, format!("{body}\n{}\n", msg("steering", "half", "2026-11-03T00:00:09Z"))).unwrap();
        let (got, _) = steering_since(&p, next).unwrap();
        assert_eq!(got.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["half"]);
        // A replaced, shorter file is read from the start.
        std::fs::write(&p, format!("{}\n", msg("steering", "new", "2026-11-03T00:01:00Z"))).unwrap();
        assert_eq!(steering_since(&p, 10_000).unwrap().0.len(), 1);
    }

    #[test]
    fn mode_keeps_plan_and_a_typed_fleet_and_not_autopilot() {
        let d = |v: Value| v;
        assert_eq!(
            mode(&d(json!({"content":"plan the rewrite","agentMode":"plan"}))),
            Some(aiq_domain::text::Mode::Plan)
        );
        assert_eq!(
            mode(&d(json!({"content":"/fleet ship it","agentMode":"autopilot"}))),
            Some(aiq_domain::text::Mode::Fleet)
        );
        assert_eq!(mode(&d(json!({"content":"execute the plan","agentMode":"autopilot"}))), None);
        assert_eq!(mode(&d(json!({"content":"fix it"}))), None);
        let typed =
            typed_message(&json!({"type":"user.message","data":{"content":"x","delivery":"idle","agentMode":"plan"}}));
        assert_eq!(typed.and_then(|t| t.mode), Some(aiq_domain::text::Mode::Plan));
    }

    #[test]
    fn turn_at_reads_who_wrote_the_turn_near_the_hook() {
        use crate::projects::Turn;
        let d = tempfile::TempDir::new().unwrap();
        let p = d.path().join("events.jsonl");
        let hook = 1_796_152_150_019; // 2026-12-01T19:09:10.019Z
        let at = |ms: i64| crate::sysclock::format_rfc3339_ms(ms);
        let lines = [
            // An earlier autopilot turn that fired no hook (most don't): never a later prompt's message.
            json!({"type":"user.message","timestamp":at(hook - 30_000),"data":{"content":"","source":"autopilot",
                "isAutopilotContinuation":true,"delivery":"idle"}}),
            json!({"type":"user.message","timestamp":at(hook + 11),"data":{"content":"","source":"memory"}}),
            json!({"type":"user.message","timestamp":at(hook + 13),"data":{"content":"fix it","delivery":"idle",
                "transformedContent":"[[PLAN]] … My request: fix it"}}),
            json!({"type":"user.message","agentId":"a1","timestamp":at(hook + 14),"data":{"content":"brief","delivery":"idle"}}),
            json!({"type":"user.message","timestamp":at(hook + 15),"data":{"content":"also","delivery":"steering"}}),
            json!({"type":"user.message","timestamp":at(hook + 9_000),"data":{"content":"","source":"autopilot",
                "isAutopilotContinuation":true,"delivery":"idle"}}),
        ];
        std::fs::write(&p, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
        assert_eq!(turn_at(&p, hook, &[], 1 << 20), (Turn::Own, Some(hook + 13), Some("fix it".into())));
        // Already matched to an earlier prompt: nothing else near the hook yet.
        assert_eq!(turn_at(&p, hook, &[hook + 13], 1 << 20).0, Turn::Unknown);
        assert_eq!(turn_at(&p, hook + 8_990, &[], 1 << 20), (Turn::Other, Some(hook + 9_000), None));
        assert_eq!(turn_at(&d.path().join("none.jsonl"), hook, &[], 1 << 20).0, Turn::Unknown);
    }

    /// The Devbox 2026-12-04 shape: a turn-end hook blocks the stop with a reason, and Copilot sends it as the next turn
    /// with no `source`, about 6 s after the turn ended. The message is the hook's; a typed message after it is not.
    #[test]
    fn turn_at_reads_a_turn_end_hooks_reason_as_the_hooks() {
        use crate::projects::Turn;
        let d = tempfile::TempDir::new().unwrap();
        let p = d.path().join("events.jsonl");
        let hook = 1_796_152_150_019;
        let at = |ms: i64| crate::sysclock::format_rfc3339_ms(ms);
        let reason = "Tacit-like: this turn made edits and the ledger has nothing from them. Record the premise.";
        let lines = [
            json!({"type":"hook.start","timestamp":at(hook - 6_000),"data":{"hookType":"agentStop","input":{}}}),
            json!({"type":"hook.end","timestamp":at(hook - 20),"data":{"hookType":"agentStop","success":true,
                "output":{"decision":"block","reason":reason}}}),
            json!({"type":"user.message","timestamp":at(hook + 12),"data":{"content":reason,"delivery":"queued"}}),
            json!({"type":"hook.end","timestamp":at(hook + 40_000),"data":{"hookType":"agentStop","success":true,"output":{}}}),
            json!({"type":"user.message","timestamp":at(hook + 60_012),"data":{"content":"now record the premise",
                "delivery":"idle"}}),
            // Text the person repeats from an earlier hook, typed before that hook ran: still the person's.
            json!({"type":"user.message","timestamp":at(hook + 90_012),"data":{"content":"why does it say: Record the premise each change rests on?",
                "delivery":"idle"}}),
            json!({"type":"hook.end","timestamp":at(hook + 95_000),"data":{"hookType":"agentStop","success":true,
                "output":{"decision":"block","reason":"Record the premise each change rests on"}}}),
        ];
        std::fs::write(&p, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
        assert_eq!(turn_at(&p, hook, &[], 1 << 20), (Turn::Other, Some(hook + 12), None));
        assert_eq!(turn_at(&p, hook + 60_000, &[], 1 << 20).0, Turn::Own, "a typed turn after a quiet hook");
        assert_eq!(turn_at(&p, hook + 90_000, &[], 1 << 20).0, Turn::Own, "the hook's words came after it");
        // A short output string (the decision itself) is never matched into a prompt.
        let short = json!({"type":"hook.end","timestamp":at(hook),"data":{"hookType":"agentStop","output":{"decision":"block"}}});
        assert!(stop_hook_text(&short).is_empty());
        let other = json!({"type":"hook.end","timestamp":at(hook),"data":{"hookType":"postToolUse","output":{"reason":reason}}});
        assert!(stop_hook_text(&other).is_empty(), "only a turn-end hook's output sends a turn");
    }

    #[test]
    fn typed_message_leaves_out_what_the_tool_wrote() {
        let m = |data: Value| json!({"type":"user.message","timestamp":"2026-12-01T00:00:00Z","data":data});
        assert!(typed_message(&m(json!({"content":"go","delivery":"idle"}))).is_some());
        assert!(typed_message(&m(json!({"content":"go","delivery":"idle","source":"user"}))).is_some());
        assert!(typed_message(&m(json!({"content":"x","delivery":"idle","source":"autopilot"}))).is_none());
        assert!(typed_message(&m(json!({"content":"","delivery":"idle","transformedContent":"nudge"}))).is_none());
    }

    #[test]
    fn session_log_refuses_ids_that_are_not_plain_names() {
        let h = Path::new("/h");
        assert!(session_log(h, "ad4c0f5d-1b2c-4d5e-8f90-123456789abc").is_some());
        for bad in ["", "..", "../x", "a/b", "a\\b", "c:x"] {
            assert!(session_log(h, bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn event_id_is_stable_and_differs_by_message() {
        let t = |s: &str| Typed { delivery: "steering".into(), ts_ms: Some(1), text: s.into(), mode: None };
        assert_eq!(event_id("vscode", "s", &t("a")), event_id("vscode", "s", &t("a")));
        assert_ne!(event_id("vscode", "s", &t("a")), event_id("vscode", "s", &t("b")));
        assert_ne!(event_id("vscode", "s", &t("a")), event_id("copilot-cli", "s", &t("a")));
    }
    #[test]
    fn client_name_reads_the_top_level_line_only() {
        let yaml = "id: a\ncwd: C:\\r\nclient_name: github/autopilot\nlast_client_name: github/cli\nname: x\n";
        assert_eq!(client_name(yaml), Some("github/autopilot"));
        assert_eq!(client_name("id: a\nlast_client_name: github/cli\n"), None, "last_client_name is not the client");
        assert_eq!(client_name("client_name: 'vscode-agent-host'\n"), Some("vscode-agent-host"));
        assert_eq!(client_name("client_name:\n"), None);
    }

    #[test]
    fn session_client_reads_the_sessions_workspace_file() {
        let d = tempfile::tempdir().unwrap();
        let s = d.path().join("session-state").join("abc-1");
        std::fs::create_dir_all(&s).unwrap();
        std::fs::write(s.join("workspace.yaml"), "id: abc-1\nclient_name: github/autopilot\n").unwrap();
        assert_eq!(session_client(d.path(), "abc-1").as_deref(), Some(APP_CLIENT));
        assert_eq!(session_client(d.path(), "missing"), None);
        assert_eq!(session_client(d.path(), "../abc-1"), None, "never a path outside the session folder");
    }
}
