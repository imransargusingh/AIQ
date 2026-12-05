---
id: aiq-threat-model
title: "AIQ threat model"
type: threat-model
status: draft
owner: "Imran"
phase: "0-1"
tags: [security, stride]
links:
  - { to: design-coaching-from-rungs, rel: documents }
  - { to: aiq-architecture, rel: documents }
  - { to: design-claude-code-skeleton, rel: documents }
review-by: 2027-01-29
summary: >-
  System-level STRIDE pass over AIQ's eight trust boundaries. The main assets are the person's
  prompts, code and coaching history; the main threats are other local software reading them, a
  lost device, a bad or hijacked release reaching every install, and sync folders that copy or
  bring back history the person meant to delete. Brought up to date 2026-12-02 for sync, automatic
  updates, team tips and quick kind labels.
---

# Threat Model

*System-level pass written during `/define-architecture` (no component designs exist yet). Once
designs exist, section 2 is regenerated with
`python3 docs/ai-forward-pack/scripts/docs-graph.py rollup --heading "Adversarial analysis (STRIDE-lite)" --type design`.*

**Status 2026-12-02 (checked against 0.1.73, `2f08ded`).** Boundaries B6 to B8 and rows TR-14 to TR-16 were added
for what shipped after the first pass: sync between computers, automatic updates, team tips and quick kind labels.
Rows that rest on the 2026-12-01 whole-product review name its follow-up number. "Open" means no control is built
and no one has accepted the risk yet. Section 4 now separates the controls that are built from those that are only
designed.

**Assets:** prompts and agent transcripts (may contain code, secrets, customer data); code excerpts;
derived signals and coaching history (reveal how someone works); feedback; the store key; pack
signing keys.
**Attackers considered:** other software running as the same or another OS user; a malicious or
compromised pack; a network attacker; someone holding a lost or stolen laptop; a curious colleague
or manager (social, not technical: AIQ must give them nothing to ask for).

## 1. System trust-boundary map
| # | Boundary | Less-trusted side | More-trusted side | Owning design |
|---|---|---|---|---|
| B1 | Local API (socket / named pipe) | Any local process, hook scripts, extensions | AIQ core | core-api (to design) |
| B2 | Pack loading and execution | Pack content (first- or third-party) | Core and store | pack-manager (to design) |
| B3 | Core → backend (pack/update pull) | Network, CDN | Core | pack-manager (to design) |
| B4 | Store at rest (plain SQLite, user-only; encryption deferred) | Disk, backups, lost device | The core | store |
| B5 | Core → person's AI provider (analysis and quick kind label, ADR-0007) | Provider and its account admin | Core | rung-judge, kind-label |
| B6 | Sync folder (`<aiq home>/sync/<computer id>/`, reached over the Remote Desktop drive link) | Any computer or process that can write the folder | This computer's store | multi-machine-sync |
| B7 | Update download and swap (GitHub release → `%USERPROFILE%\.aiq\bin`) | GitHub, the release pipeline, the network | Installed binaries and `upgrade.ps1` | auto-update |
| B8 | Team tips file (`team-tips.toml`, git with the person's own sign-in) | The team repo, any folder under the person's code folders | Tip text shown to the person | team tips (private-alpha) |

## 2. Threat register (system level, STRIDE)
| ID | Boundary | STRIDE | Threat | Mitigation | Disposition |
|---|---|---|---|---|---|
| T-B1-1 | B1 | Spoofing | Another local process pretends to be a collector and injects fake events (poisons coaching) | Socket 0600 / pipe ACL for the OS user; per-boot token in a user-only file; schema validation | Mitigate |
| T-B1-2 | B1 | Info disclosure | Another process asks the core for cards, history or evidence | API exposes no read of raw content except to AIQ home with the token; no localhost HTTP | Mitigate |
| T-B1-3 | B1 | DoS | Event flood slows the core or fills disk | Per-source rate limit; bounded queues; drop and count | Mitigate |
| T-B1-4 | B1 | Tampering | Hook script replaced by malware | Hooks live in user config the person owns; same-user malware is out of scope (it can already read everything) | Accept |
| T-B2-1 | B2 | Elevation | A pack runs code that reads the store or calls the network | WASM with no host imports for net/fs/store; CPU/mem limits | Mitigate |
| T-B2-2 | B2 | Tampering | Forged or modified pack | Ed25519 signatures, keys pinned in the binary; keep previous pack on failure | Mitigate |
| T-B2-3 | B2 | Info disclosure | A pack's tips or rules are written to exfiltrate data via a "Try this" link | Try-this actions limited to insert text / open local file / open allow-listed doc URL with no user data in the URL | Mitigate |
| T-B2-4 | B2 | Repudiation | Signing key stolen; malicious pack published | Key in an HSM / offline; two-person release; key rotation via app update | Mitigate (process) |
| T-B3-1 | B3 | Info disclosure | Update checks reveal who uses AIQ and when | Fetch from CDN with no identifiers, no cookies; fixed schedule with jitter | Mitigate |
| T-B3-2 | B3 | Tampering | MITM serves an old vulnerable pack | TLS + signature + monotonic version (no downgrade) | Mitigate |
| T-B4-1 | B4 | Info disclosure | Lost/stolen laptop exposes prompts and code | SQLCipher with key in OS keychain; raw content kept until the person deletes it (ADR-0002), so exposure grows with time: Settings show store size and offer delete-older-than; spool file encrypted or content-free | Mitigate |
| T-B4-2 | B4 | Info disclosure | Store copied into a cloud backup | Encrypted at rest; key not in the backup | Mitigate |
| T-B4-3 | B4 | Tampering | Someone edits the store to fake progress | Only matters to the person themselves (no one else sees it) | Accept |
| T-B5-1 | B5 | Info disclosure | Judge call sends a Task to a provider that had not seen it | Same-provider rule; other providers only by the person's explicit choice | Mitigate |
| T-B5-2 | B5 | Info disclosure | Work-account admin logs and retention capture judge calls | Disclosed at setup; the person can turn judging off; judge prompt carries only the Task, not history | Accept (disclosed) |
| T-B5-3 | B5 | Tampering | AIQ's own hooks observe the judge call and create a feedback loop | Claude judging goes straight to the API (no hooks involved); Copilot CLI judge calls tagged and skipped at ingest | Mitigate |
| T-B5-5 | B5 | Tampering | Prompt injection in Task content steers the judge (e.g. text telling it to rate the Task Factory) | Task content passed as quoted data in a fixed envelope; judge answers narrow facts (F1–F12) to a JSON schema; deterministic rubric places the rung; each fact asked twice and disagreement discards it | Mitigate |
| T-REPO-2 | — | Info disclosure | Reading repo metadata (git log authors, CI runs) for F9 pulls in colleagues' names | Read local git only; store counts, not names; never call hosting APIs | Mitigate |
| T-B5-4 | B5 | Elevation | Judge CLI run with tool access acts on the repo | No tools granted; run in an empty temp working directory | Mitigate |
| TR-1 | B5 | Info disclosure | A cross-surface Task sends content to a provider that never received it | Judge envelope includes only content the judge's provider already received | Mitigate |
| TR-2 | B5 | Info disclosure | The person's own edits or local diff reach the judge | F2 computed on device; own edits and diffs never put in a judge call | Mitigate |
| TR-3 | B2/B5 | Tampering | A pack shapes the judge envelope to exfiltrate data | Core alone builds the envelope; packs supply question text and schema only | Mitigate |
| TR-4 | B5 | Tampering | Malformed judge output is trusted | Schema-failing responses discarded | Mitigate |
| TR-5 | B5 | Tampering | Model-written evidence carries HTML, links or commands into a card | Rendered as plain text only | Mitigate |
| TR-6 | B5 | Elevation | A malicious `claude`/`copilot` on PATH or repo config hijacks judge calls | Judge binary resolved by absolute path at setup; run outside any repo | Mitigate |
| TR-7 | B5 | Info disclosure | AIQ handles provider credentials | AIQ never reads provider OAuth tokens: Claude judging runs the person's own `claude -p`, which holds its sign-in; the optional Anthropic API key lives only in the OS keychain, is sent only to the Anthropic API, and is never logged or exported | Mitigate |
| TR-10 | B5 | Tampering / elevation | A `claude -p` judge call loads a hostile repo's `CLAUDE.md`, hooks or tools | Empty temp folder, `--setting-sources user`, `disableAllHooks`, `--tools ""`, `AIQ_INTERNAL=1` dropped by AIQ's hook client (ADR-0007) | Mitigate |
| TR-8 | B5 | DoS (cost) | Judging burns the person's quota | Person-set daily judge budget; lazy/batched re-judging; queue when spent | Mitigate |
| TR-9 | B5 | Repudiation | No record of what was sent where | Per-call send log with version stamps, viewable locally | Mitigate |
| TR-11 | B5 | Info disclosure | Each `copilot -p` judge call saves a session folder with task content, outside AIQ's store and `aiq forget` | Delete AIQ's own judge sessions by recorded id after reading the answer; `aiq forget` removes leftovers ([review](rung-judge-review.md) S1) | Mitigate (Imran, 2026-11-02: delete by default) |
| TR-12 | B1/B4/B5/B6 | Info disclosure | Secrets pasted into prompts are stored, spooled, synced and re-sent to the judge | Redact well-known secret shapes at ingest; canary golden set ([review](rung-judge-review.md) S2). Built: `aiq_domain::secrets::redact` in the hook (before send or spool), again in the core's ingest, and in `aiq import` (prompts and commands); count in `aiq status`. **2026-12-01 review:** of 31 realistic secret shapes, 17 are kept in full (for example a SAS `sig=` value, a Basic auth header, a `--password` value, a cookie). Planned: add them and keep the 31 as a test (follow-up 13) | Partly mitigated |
| TR-13 | B5 | Info disclosure | `copilot -p` carries the judge prompt on the command line, readable by other local users on Linux/macOS | Stdin or file input if Copilot supports it; else Windows-only, capped, fail closed ([review](rung-judge-review.md) S6) | Mitigate (to build) |
| T-B1-5 | B1 | Spoofing | On Windows another OS user creates the pipe name first; hooks send prompts and the token to it | Hook client checks the pipe server's user SID before writing ([review](rung-judge-review.md) S7). Built: `ipc::connect` refuses a pipe whose server is not this user, and the hook spools | Mitigated |
| T-SOC-1 | — | Info disclosure (social) | A manager asks the person to "show their AIQ" | No views built for others; share types are fixed and previewed; nothing to export wholesale | Mitigate (design) |
| T-REPO-1 | — | Info disclosure | AIQ hooks in a repo config are seen or run by teammates | Install at user level only (ADR-0005) | Mitigate |
| TR-14 | B5 | Info disclosure | A quick kind label sends a new task's first prompt before the task is analyzed | Same tool that saw the task, same sealed call as the analysis; secrets removed (TR-12), cut to 4,000 characters, one call (two if the first answer is unsure), small model; `aiq config set kind-label off`; disclosed on the privacy page | Mitigate |
| TR-15 | B5 | Info disclosure | A failed analysis or label call writes up to 300 characters of the tool's output or the model's answer to `judge.log` or `label.log`, and the diagnostics file carries those logs (scrubbed); the README says logs never hold prompt text | Logs are user-only and bounded. Planned: write only the error code (review follow-up 13) | Open |
| TR-16 | B5 | DoS (cost) | The weekly re-check of kinds whose tips a check paused runs by itself (about 10 tasks a kind, about one call each) | Only while next-step tips are on automatic; "Keep showing" stops it for that kind; a re-check that read nothing waits a day; disclosed on the privacy page since 2026-12-02. Not checked: whether it counts toward the daily analysis limit | Mitigate |
| T-B6-1 | B6 | Info disclosure | Change files hold every synced prompt as plain JSON and are never pruned (laptop: 47.4 MB after 20 days, 2026-12-01); a lost or shared computer exposes them | User-only folder. Encryption at rest deferred (accepted-risk row below) | Accept (store row) + Open: pruning |
| T-B6-2 | B6 | Info disclosure | "Delete everything" removes the store but leaves `sync/`; the next start makes a new store, turns sync on by itself and loads every prompt back. "Delete this prompt" leaves its text in change files and in the imported copy of the same session; a delete that arrives before its row leaves the text for good | None yet. Planned: one "forget this text" path, `sync/` removed with the store, a delete kept as a standing fact (review follow-up 2) | Open |
| T-B6-3 | B6 | Spoofing / Info disclosure | With sync on, a computer writes its history into every AIQ home it can reach over the drive link, and an AIQ there with no sync setting joins by itself; nothing ties the homes to one person | None yet. Planned: ask once before joining another computer's sync (review follow-up 12) | Open |
| T-B6-4 | B6 | Tampering | A process or a compromised computer that can write a peer's change-file folder injects rows (prompts, analyses, tip answers, flags) | Rows parse into typed tables with `INSERT OR IGNORE`; rows that arrived are never sent on; a file from a newer store format is held; nothing is run from a file. No check of who wrote a file | Pending Imran |
| T-B6-5 | B6 | Tampering (integrity) | A store copied to a second computer keeps the first's identity, so one overwrites the other's change files; a change file cut again after a failed mark drops rows silently (2 of 22,044 laptop passes since 2026-11-12) | None yet. Planned: new identity on a machine mismatch, range fixed before the file is written (review follow-up 12) | Open |
| T-B7-1 | B7 | Tampering | A download altered in transit or in the cache | HTTPS; SHA-256 against the same release's SHA256SUMS at download and again before the swap; a failed swap puts back what it moved (auto-update U7) | Mitigate |
| T-B7-2 | B7 | Tampering / Elevation | A bad or hijacked release (repo account, release workflow, a moved action tag) reaches every auto-updating install within about a day | Imran publishes each draft by hand. The checksum comes from the same release, so it does not guard against a bad build; binaries are unsigned (owner rule: no signing); `release.yml` takes its actions by tag, not by commit. Planned: actions by commit (review follow-up 13) | Open |
| T-B7-3 | B7 | Elevation | The core runs an `upgrade.ps1` that is not AIQ's | The core starts only the script in `.aiq\bin` carrying `AIQ-AUTO-UPDATE: 1`, and only for a copy installed by install.ps1; the hand-off runs the staged release's script only after its zip's checksum matches (U5q). Same-user write access to `bin` is T-B1-4 | Mitigate |
| T-B7-4 | B7 | Info disclosure | Update checks tell GitHub an AIQ copy exists at this address, every 15 minutes while AIQ home is open | One HEAD of the public releases page, no identifiers or cookies; `update off` stops all checks; disclosed on the privacy page | Mitigate |
| T-B7-5 | B7 | DoS | A release whose core cannot start is not rolled back, and the update check that would fix it runs inside that core; "Go back" across a store-format change leaves an old core that refuses the newer store | Go back is manual; a release left by Go back is never reinstalled by itself. Planned: wait for the core after an install and put the previous version back, refuse Go back across a format change, a release test from the last published release (review follow-ups 3 and 9) | Open |
| T-B8-1 | B8 | Spoofing / Tampering | AIQ adopts the first parsable `team-tips.toml` one level inside common code folders with no question, so anyone who can place a folder there sets the "Tool to try" line | Tip text shows as plain text, is never stored, logged, exported or sent; never on Claude Code; Settings > Team tips shows the source and **Stop using**. Planned: ask before adopting a found folder (review follow-up 13) | Open |
| T-B8-2 | B8 | Info disclosure | The private team-repo address appears in public source or logs | The address comes only from the release secret, never from source. The 2026-12-01 review found an internal host name in two tracked files (an append-only audit-log line and a test comment) | Pending Imran (review follow-up 1) |
| T-B8-3 | B8 | Info disclosure | AIQ handles the team repo's credentials | Plain `git` through Git Credential Manager's stored sign-in; AIQ never reads it and never opens a sign-in window by itself; no sign-in means no download | Mitigate |
| T-TT-1 | — | Info disclosure | A task's page lists the tips shown for it and why one was held | No new data or egress: read from tables the store already had; team tip text read from the file when the page opens, never stored (task-tips design) | Mitigate |

### 2a. Component threat register (generated)
*Generated with `docs-graph.py rollup` from component designs; do not edit by hand.*

| source | Boundary | Threat | Disposition |
|---|---|---|---|
| [design-aiq-home-app](../design/aiq-home-app.md) | WebView → Tauri commands | **E**: injected script calls commands | Strict CSP (`default-src 'self'`), no remote content, no `dangerouslySetInnerHTML`; capability file allows only the four commands; no fs/shell plugins |
| [design-aiq-home-app](../design/aiq-home-app.md) | WebView → network | **I**: prompts leak out | CSP `connect-src ipc: http://ipc.localhost` only; no update checker in this slice |
| [design-aiq-home-app](../design/aiq-home-app.md) | App → store | **T**: app corrupts store | Read-only open + `query_only`; writes only via core |
| [design-aiq-home-app](../design/aiq-home-app.md) | App → core | **S**: spoofed core | Same named-pipe + per-boot token as the CLI |
| [design-aiq-home-app](../design/aiq-home-app.md) | Delete everything | **R/T**: accidental delete | Typed `forget`, checked in the command too, not only in the UI |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B1 hook client → core (local socket / pipe) | S: another local process or OS user sends frames | mitigate | Socket in a user-only directory (0700) / pipe with a DACL for the current user only; per-boot token in a user-only file; core checks the peer's user id where the OS gives it | Frame without token → closed, nothing stored; another OS user cannot connect (Linux CI with a second user; Windows via spike S1) |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B1 | T: tampered frames inject fake prompts to trigger cards | accept | Needs the same OS user and the token; such a process can already read everything the person can. Residual: none beyond existing user compromise | — |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B1 | I: another process reads frames or the token | mitigate | User-only permissions on socket dir, token file, spool and pause file | Permission tests on created files (mode 0600 / DACL) |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B1 | D: flood the core | mitigate | Bounded channel, frame size cap (256 KB), one frame per connection | Flood test: hook latency stays within budget |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B1 | E: frame triggers code execution | prevent | Frames are data parsed by serde into typed structs; no eval, no paths from frames are opened | Fuzz frames |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B2 Claude Code → hook stdin | T: hostile prompt text (e.g. control characters) echoed into the card | mitigate | The card never echoes prompt text; `aiq show` strips terminal control sequences before printing | `Show_PromptWithAnsiEscapes_PrintsSanitised` |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B2 | E: AIQ alters the agent's behaviour | prevent | Hook never writes `additionalContext`, `decision` or `continue`; output only `systemMessage` on Stop | Contract test: hook stdout is empty or exactly `{"systemMessage": string}` |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B3 store at rest | I: stolen disk or backup reads prompts | accept (was mitigate) | **Encryption deferred by Imran, 2026-10-31** ([note](../notes/note-20261031-encryption-deferred.md)): plain SQLite in a 0700 directory, files 0600 (Windows: per-user `%USERPROFILE%\.aiq` ACL). Residual: anyone with the disk, a backup or admin rights reads prompts | `store_file_is_owner_only`, `spool_file_is_owner_only` (file modes) |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B3 | I: spool holds plain text while the core is down; since DC-174 also a prompt the core holds for its record in the tool's own log, until it is decided | mitigate + accept | Spool is user-only, ≤ 1 MB, removed on drain; a held prompt's file is user-only and removed when the prompt is decided, whether it is recorded or left out. Residual: plain text on disk briefly (the store is also plain text now; see row above) | File-mode tests; spool empty after drain; `a_decided_prompt_leaves_nothing_beside_the_spool` |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B4 settings file (`~/.claude/settings.json`) | T: install corrupts the person's settings | mitigate | Parse, merge only AIQ entries, write to a temp file and rename, keep a backup, refuse on invalid JSON | Golden tests on settings files with other hooks; invalid JSON untouched |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B4 | R: person cannot tell what AIQ changed | mitigate | `install` shows the diff and asks; `uninstall` restores only AIQ entries | Round-trip test install → uninstall → byte-identical file |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B4 | E: repo-level hooks run AIQ for teammates | prevent | AIQ never writes to a repo's `.claude/` (ADR-0005) | Test: install never touches the working directory |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | B5 local logs | I: prompts leak into logs | prevent | Logs carry ids, counts and codes only; never prompt text (O11) | Log scan test with a canary prompt string |
| [design-coaching-from-rungs](../design/coaching-from-rungs.md) | B-J | **Tampering:** injected content steers the task type or facts to fake a move or a habit | **Mitigate**: type is an enum from the pack (strict parse rejects others); moves come from guardrails over two merged runs; tips carry pack text only, so injection cannot write a card | `judge_v2_rejects_unknown_task_type`; `card_text_never_contains_model_text` |
| [design-coaching-from-rungs](../design/coaching-from-rungs.md) | B-J | **Info disclosure:** a tip quotes another task's prompt | **Prevent**: cards and `aiq show` evidence list time, tool and type only; `type_guess.neighbours` stores ids, not text | `show_evidence_has_no_prompt_text` |
| [design-coaching-from-rungs](../design/coaching-from-rungs.md) | B-H | **Spoofing/Tampering:** forged first prompt frames raise tips | **Accept** (existing accepted risk: software running as the user can forge frames); worst case is a tip | — |
| [design-coaching-from-rungs](../design/coaching-from-rungs.md) | B-U | **Repudiation:** "I never turned that tip off" | **Mitigate**: `tip_feedback` and `guidance_flag` rows carry time and surface; Settings lists them | Store test |
| [design-coaching-from-rungs](../design/coaching-from-rungs.md) | B-U | **Elevation:** a flag or feedback changes a rung | **Prevent**: no write path touches `judgment`; tested by an attempted update (append-only trigger) | `flag_never_changes_rung` |
| [design-coaching-from-rungs](../design/coaching-from-rungs.md) | All | **Denial of service:** flood of first prompts | **Mitigate**: guess runs only on a task start (idle gap), at most one card per session, daily cap | Existing budget tests |
| [design-copilot-vscode-slice](../design/copilot-vscode-slice.md) | B1 hook / status line / extension → core | S: another user's process | mitigate | Phase 1 pipe DACL + token; extension reads the same user-only token file | frame without token closed |
| [design-copilot-vscode-slice](../design/copilot-vscode-slice.md) | B2 Copilot → hook stdin | T: hostile prompt text echoed into the status line | mitigate | Tip line never echoes prompt text; control characters stripped from any text printed | `tip_line_never_contains_prompt_text` |
| [design-copilot-vscode-slice](../design/copilot-vscode-slice.md) | B2 | E: AIQ alters the agent | prevent | Copilot hook prints nothing, always exits 0 | stdout/stderr empty contract test |
| [design-copilot-vscode-slice](../design/copilot-vscode-slice.md) | B4 `~/.copilot/settings.json` | T/R: install corrupts config or hides changes | mitigate | Diff + consent + backup + rename; uninstall removes only AIQ's entries | round-trip install → uninstall byte-identical |
| [design-copilot-vscode-slice](../design/copilot-vscode-slice.md) | B4 | E: teammates run AIQ | prevent | Never writes `.github/hooks/` or a repo's settings | test install never touches cwd |
| [design-copilot-vscode-slice](../design/copilot-vscode-slice.md) | B6 extension | E: extension runs commands from frames | prevent | Extension only renders card fields as text; no command URIs from core data | unit test: markdown/command links in card text shown literally |

<!-- rolled up from 4 artifact(s) by docs-graph.py rollup on 2026-11-02 -->


## 3. Accepted-risk register
| Boundary / threat | Accepted by | Rationale | Residual risk | Revisit when |
|---|---|---|---|---|
| T-B1-4 | Pending Imran | Malware running as the same user can already read every file AIQ reads | Full local compromise exposes AIQ data too | If AIQ ever stores data the user's own tools do not already hold |
| T-B5-2 | Imran (ADR-0007) | Judging through the person's own account is the chosen design | Admin of a work account can see judge calls | If an on-device judge becomes good enough |
| T-B4-3 | Pending Imran | Data is private to the person; tampering only fools themselves | None to others | If aggregates or sharing use these values (then sign shares) |
| Phase 1 B1-T: forged frames from the same OS user (design-claude-code-skeleton) | Imran, 2026-10-31 | Needs the same user and the per-boot token; that process can already read everything | None beyond existing user compromise | If frames ever carry other people's data |
| Phase 1 B3-I: plain-text spool while the core is down (design-claude-code-skeleton) | Imran, 2026-10-31 | Encrypting it needs the store key on the hook's hot path (ADR-0005) | Up to 1 MB of recent prompts in a user-only file until the core drains it. Since DC-174 (2026-12-04) also a prompt while the core waits for its record in the tool's own log (Claude Code's transcript, Copilot's session log), in the same folder, until it is decided (came with the restart fix; not asked of Imran as a separate risk) | If a spike shows keychain reads fit the hook budget |
| Phase 1 B3-I: store not encrypted at rest (design-claude-code-skeleton; supersedes T-B4-1's SQLCipher control for now) | Imran, 2026-10-31 | Encryption deferred; revisit whether AIQ needs it at all ([note](../notes/note-20261031-encryption-deferred.md)) | Anyone with the disk, an unencrypted backup or admin rights can read stored prompts; exposure grows until the person runs `aiq forget --all` | Before any alpha user other than Imran installs AIQ, or a managed-device requirement names encryption at rest |
| Rung-judge review T2: Claude subscription (`claude -p`) as judge default for other users | Imran, 2026-11-02 | AIQ runs the person's unmodified Claude Code on their own sign-in and never handles a token; applies to Claude Code tasks only, and target users are mostly on Copilot | Anthropic may read background judge calls as a developer routing requests through plan credentials and act on the user's account ([review](rung-judge-review.md) T2) | Anthropic's legal page or Consumer Terms change |

## 4. Cross-cutting controls
**Built (0.1.73):** OS user isolation (a user-only `%USERPROFILE%\.aiq`; the hook checks the pipe server's user
SID); the per-boot token; secret redaction at ingest (partial, TR-12); sealed analysis calls (no tools, no plugins,
no project instructions, an empty folder); SHA-256 checksums on updates; user-level-only hook install; logs with
ids, counts and codes (except TR-15).

**Designed, not built:** SQLCipher store encryption with a keychain key (deferred, accepted-risk row above); Ed25519
pack signing with pinned keys and the WASM pack sandbox (packs ship inside the binary today, so B2 has no
third-party input yet); signed app updates (owner rule: no code signing). Rows T-B2-x, T-B4-1, T-B4-2 and T-B3-2
describe these designed controls.

## 5. Gaps and flagged unknowns
- Sync (B6), updates (B7) and team tips (B8) have no STRIDE section in their own designs; their rows live in
  section 2 above until those designs get one.
- Open rows on 2026-12-02: TR-15, T-B6-2, T-B6-3, T-B6-5, T-B7-2, T-B7-5, T-B8-1; pending Imran: T-B6-4, T-B8-2.
- Independent judge review (2026-11-01): [rung-judge-review.md](rung-judge-review.md) — terms findings T1–T5, security S1–S13.
- The judge path (B5) gets its full threat review in the rung-model thread (docs/specs/rung-model.md); rows TR-1 to TR-9 come from that review; the T-B5 rows are the system-level cross-check.
- No component designs yet; every boundary needs its own STRIDE-lite in `/design-slice`.
- Windows named-pipe ACL and macOS keychain prompts need a spike.
