# Typed-turn library

Every shape of text that has reached AIQ as a prompt, typed by a person or not, with the answer AIQ must give.
`crates/aiq-core/tests/typed_turns.rs` runs each row through `aiq_domain::automated::not_typed`, the one decision
every reader shares, on every build (DC-164).

## A row

One JSON object per line in `corpus.jsonl`:

| Field | Meaning |
|---|---|
| `id` | Unique, short, kebab-case. Known gaps start with `gap-`. |
| `surface` | `claude-code`, `copilot-cli` or `vscode`. |
| `text` | The prompt as the hook sends it. **Made up in the shape seen, never a person's real prompt.** |
| `gap_ms` | Time since the session's last turn end, or `null` (none, or Claude Code, whose transcript decides). |
| `pasted` | The prompt was pasted (`text::Features::pasted`). |
| `agent_session` | Another session's agent started the session (rule AGENT). |
| `counted_folder` | Optional: the folder is one the person counts ("Count this folder"): rule FAST does not apply. |
| `log_says_typed` | Optional: Copilot's own log names the person as the turn's writer: rule FAST does not apply (DC-187). |
| `expect` | What AIQ answers today: `typed`, `tool`, `envelope`, `agent` or `turn-end-hook`. |
| `should` | The right answer. Differs from `expect` only on a known gap. |
| `words` | Optional: the person's words AIQ must read out of a wrapper or envelope. |
| `from` | Where the shape was seen: the defect class, the store, how many rows. |

## When a miss is found

1. Add a row for it first, with `expect` = what AIQ does today and `should` = the right answer. The test lists it as
   a known gap. Bump the count in `known_gaps_are_listed`.
2. Fix the rule in `aiq_domain::automated`. The test then fails on that row until `expect` is moved to `should`.
3. Add a hard typed case next to it: the nearest thing a person might type that the new rule must not catch.

`aiq typed-check` on a real store finds candidates: prompts counted as typed that look automated.
