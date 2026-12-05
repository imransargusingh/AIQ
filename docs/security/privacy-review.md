---
id: aiq-privacy-review
title: "AIQ privacy review"
type: privacy-review
status: draft
owner: "Imran"
phase: "0-1"
tags: [privacy, linddun]
links:
  - { to: design-coaching-from-rungs, rel: documents }
  - { to: aiq-architecture, rel: documents }
  - { to: design-claude-code-skeleton, rel: documents }
review-by: 2027-01-29
summary: >-
  System-level privacy pass: what personal data AIQ holds, where it lives and flows, how long, and
  how the person exercises control. Data stays on the person's own computers; it leaves only as
  analysis and kind-label calls to the provider that already saw the task, as sync files to the
  person's other computer when they choose, and as an identifier-free update check. Brought up to
  date 2026-12-02 for sync, automatic updates, team tips and quick kind labels.
---

# Privacy Review

*System-level pass written during `/define-architecture`. Section 2 is regenerated from component
designs with `python3 docs/ai-forward-pack/scripts/docs-graph.py rollup --heading "Privacy analysis (LINDDUN-lite)" --type design` once they exist.*

**Status 2026-12-02 (checked against 0.1.73, `2f08ded`).** Rows for sync, updates, team tips and quick kind labels
were added, and the store rows now say what is built: the store is plain SQLite in a user-only folder, not
encrypted. Findings that rest on the 2026-12-01 whole-product review name its follow-up number.

## 1. Personal-data inventory
| Category | Examples | Where stored | Where it flows | Purpose | Retention | Owning design |
|---|---|---|---|---|---|---|
| Raw AI interaction content | Prompts (secrets partly removed, TR-12), agent-action summaries (live: counts; imported: tools, files, commands). Agent replies and file contents are not stored | Plain store, user-only (`%USERPROFILE%\.aiq`) | Analysis calls, only to the tool that already saw the task (ADR-0007); a new task's first prompt once for a quick kind label; sync change files to the person's other computer when sync is on | Evidence links; rung analysis; tips | Until the person deletes it (ADR-0002); see the delete gaps in section 3 | store, judge client, kind-label, sync |
| Derived signals | Re-prompt counts, Task/Job, durations | Plain store | Sync files when on | Detection, habits | Until deleted | store |
| Coaching history | Tips shown, held and why, feedback, flags, habit states, analyses | Plain store | Sync files when on | Coaching, progress, the task page's tips | Until deleted | store, task-tips |
| Sync change files | Every row the computer records, prompts included, as JSON lines | `<aiq home>/sync/<computer id>/`, plain, user-only; never pruned | The person's other computer over the Remote Desktop drive link | One history across the person's computers | Not deleted by "Delete everything" or "Delete this prompt" today (section 3) | multi-machine-sync |
| Repo metadata | Distinct author **count**, CI run counts, workflow file present | Plain store | Nowhere | Rung floor facts (F9) | Until deleted | git reader |
| Settings | Daily cap (default 5), update choice, analysis limits | Plain store | Nowhere (settings stay per computer) | Behaviour | Until changed | core |
| Update state | Versions, check times, errors, the reason a swap failed | `update.json`, `upgrade-log.txt` (user-only, outside the store) | Nowhere; the check itself sends no identifiers | Updating and undoing | Overwritten / bounded | auto-update |
| Team tips | `team-tips.toml` text; the store keeps only the entry id and a fingerprint | The file in its repo folder | Nowhere (never stored, logged, exported or sent) | "Tool to try" line | Until the folder is removed or **Stop using** | team tips |
| Credentials | The person's optional Anthropic API key (Claude Code's and Copilot's own sign-ins and Git Credential Manager's are never read) | OS keychain | API key to Anthropic API only | Analysis | Until removed | core |

## 2. Findings (system level, LINDDUN-lite)
| Category | Finding | Control |
|---|---|---|
| Linking | Activity across three surfaces is linked into one profile | That is the purpose; profile never leaves the device |
| Identifying | Repo metadata could name colleagues | Store counts only, never names |
| Non-repudiation | Judge calls appear in the provider's own logs and a work account's admin logs | Disclosed at setup; judging can be turned off |
| Detecting | A colleague could see AIQ hooks in a repo | Hooks install at user level only (ADR-0005) |
| Disclosure | Unlimited retention grows exposure over time | Designed: encryption at rest and delete-older-than. Built: neither; user-only files (accepted-risk row below) |
| Disclosure | Sync puts the whole history, prompts included, on a second computer and keeps change files forever | Off until the person presses **Keep in sync** on the computer they reached over Remote Desktop; Settings > Your computers turns it off. Gaps: a computer that never chose can join by itself (review follow-up 12); change files are never pruned |
| Unawareness | A delete looks complete but is not (section 3) | Planned: one "forget this text" path (review follow-up 2) |
| Disclosure | A quick kind label sends a new task's first prompt before the task closes | Same tool and sealed call as the analysis; one switch (`kind-label off`); disclosed on the privacy page |
| Identifying | Update checks show GitHub that an AIQ copy runs at this address | No identifiers or cookies; every 15 minutes only while AIQ home is open; `update off` stops it |
| Disclosure | Failed-call logs can hold up to 300 characters of tool output, carried (scrubbed) into the diagnostics file | Planned: log the error code only (review follow-up 13) |
| Unawareness | The person may not know what is captured | Capture log; opt-in per surface; pause everywhere |
| Non-compliance | Monitoring tools can need works-council review in some regions (brief, Risks) | Engage legal before any rollout beyond volunteers |

### 2a. Component privacy register (generated)
*Generated with `docs-graph.py rollup` from component designs; do not edit by hand.*

| source | Threat | Disposition |
|---|---|---|
| [design-aiq-home-app](../design/aiq-home-app.md) | Disclosure | The app shows the person's own prompts only on Your data, on their own machine; nothing is sent |
| [design-aiq-home-app](../design/aiq-home-app.md) | Linkability | No identifiers leave the machine |
| [design-aiq-home-app](../design/aiq-home-app.md) | Unawareness | Your data says where the data lives and that it stays until deleted |
| [design-aiq-home-app](../design/aiq-home-app.md) | Non-compliance | Delete everything removes store, spool and content (existing `forget`) |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | Prompt text (may hold code, customer data, secrets) → store | D: disclosure on a shared or lost machine | mitigate + accept | User-only files; no network. Encryption at rest deferred (Imran, 2026-10-31) | Kept until the person deletes it (ADR-0002); `aiq forget --all` deletes the store and spool. Delete-one and older-than arrive in Phase 6 |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | Prompt text → card | D: card text visible on screen-share | mitigate | Card never quotes prompt text; only counts | n/a |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | Coaching history (how someone works) | L/I: could profile the person if shared | mitigate | Nothing leaves the device; no sync, no telemetry in Phase 1 (US-6) | Same as above |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | Capture while paused | U: person unaware capture continues | prevent | Pause flag checked in the hook before sending; `aiq status` shows paused | `aiq pause` / `aiq resume` |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | Installed hooks | U: person unaware AIQ is installed | mitigate | Explicit `install` with diff and consent; card shows how to pause | `aiq uninstall` |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | Tool calls and outputs | D: code and file contents | prevent (not captured) | Phase 1 subscribes only to UserPromptSubmit and Stop | n/a |
| [design-claude-code-skeleton](../design/claude-code-skeleton.md) | Logs | D: prompt text in logs | prevent | O11 log scan test | Logs rotate at 5 MB × 3 files, local only |
| [design-coaching-from-rungs](../design/coaching-from-rungs.md) | Linkability / Identifiability | Habits and task types reveal working patterns | **Mitigate**: user-only store; no team view (never); no aggregate in this slice |
| [design-coaching-from-rungs](../design/coaching-from-rungs.md) | Non-repudiation | Feedback rows prove what the person said | **Accept**: private to them; deletable with `forget` |
| [design-coaching-from-rungs](../design/coaching-from-rungs.md) | Detectability | A tip on screen shows a colleague looking over the shoulder that AIQ runs | **Accept**: same as Phase 2; Pause is one action |
| [design-coaching-from-rungs](../design/coaching-from-rungs.md) | Disclosure | Tip text visible in a shared terminal recording | **Mitigate**: no prompt text, no rung, no score in tips (Part C rules) |
| [design-coaching-from-rungs](../design/coaching-from-rungs.md) | Unawareness | The person doesn't know imports feed habits | **Mitigate**: Habits page footnote "Includes tasks AIQ imported from your history" when any are |
| [design-coaching-from-rungs](../design/coaching-from-rungs.md) | Non-compliance (retention, rights) | New tables must be covered by delete and export | **Mitigate**: `forget --all`, `forget --imported` (imported judgments' observations disappear with them) and export cover all three |

<!-- rolled up from 3 artifact(s) by docs-graph.py rollup on 2026-11-02 -->


## 3. Data-subject rights paths
Access: AIQ home (Your data, a task's page). Export: `aiq export`, the diagnostics file. Delete: one prompt
(AIQ home, Your data), imported history (`aiq forget --imported`), everything on this computer (`aiq forget --all`);
older-than is not built. **Delete gaps (2026-12-01 review, follow-up 2):** "Delete everything" leaves the sync
folder and a new store loads it back at the next start; "Delete this prompt" leaves the text in sync change files,
in the imported copy of the same session and in the analysis's own sentences; a delete that reaches a third computer
before its row leaves the text there for good.
Rectify: feedback on guidance (rung placement itself is not edited, per the rung-model spec).
Object: pause per surface, turn judging off, uninstall removes the store and keychain entries.

## 4. Telemetry alignment
No remote telemetry. Local health counters only.

## 5. Transfers and processors
The person's own AI tool for analysis and quick kind-label calls only: their Copilot CLI for Copilot tasks, their
Claude Code (or, optionally, the Anthropic API with their key) for Claude Code tasks. GitHub's public releases page
for update checks, with no identifiers. The team repo's host, through the person's own git sign-in, in builds made
with a team tips repo; nothing is sent to it. The person's other computer, when they turn on sync. AIQ operates no
processor that sees user data. Packs ship inside the binary; there is no pack CDN yet.

## 6. Accepted privacy risks
| Risk | Accepted by | Rationale |
|---|---|---|
| Lost machine loses history (ADR-0003) | Imran, 2026-10-31 | Simplicity for alpha |
| Judge calls visible to work-account admins (ADR-0007) | Imran, 2026-10-31 | Provider already saw the content; disclosed |
| Plain-text spool of recent prompts while the core is down (design-claude-code-skeleton) | Imran, 2026-10-31 | Bounded (1 MB), user-only, emptied on drain; encrypting needs the key on the hot path. Since DC-174 (2026-12-04) the same folder also holds a prompt while the core waits for its record in the tool's own log (Claude Code's transcript, Copilot's session log): seconds, or until the turn ends in a Projects session. The file is removed when the prompt is decided, also when AIQ leaves it out. It is text the tool's own log holds on the same disk. This came with the fix for prompts lost at a core restart, which Imran chose on 2026-12-04; he has not been asked about it as a separate risk |
| Prompts stored unencrypted at rest in Phase 1 (design-claude-code-skeleton) | Imran, 2026-10-31 | Encryption deferred; files are user-only; revisit whether it is needed ([note](../notes/note-20261031-encryption-deferred.md)). Since 2026-11-12 this also covers sync change files and the second computer's copy |
| A copy of the history on the person's other computer (multi-machine-sync) | Imran, 2026-11-12 | His requirement: the data is never stored on a device the person does not control; slice 1 moves files only over the Remote Desktop link the person already has, with no server or relay |

## 7. Gaps and flagged unknowns
- Sync, updates and team tips have no LINDDUN section in their own designs; their findings live in section 2 above.
- Not checked: whether the weekly accuracy re-check counts toward the daily analysis limit.
- Works-council / legal review not started.
- Third-party privacy review before launch (brief) not scheduled.
