---
id: design-presence
title: "Design: AIQ is here (status line, Claude Code line, tray icon)"
type: design
status: accepted
owner: "Imran"
phase: "5"
tags: [design, statusline, claude-code, copilot, tray, capture]
links:
  - { to: design-prompt-check, rel: relates-to }
  - { to: design-live-rung-trend, rel: relates-to }
review-by: 2027-06-04
summary: >-
  AIQ says it is running and connected where people work, before any tip: Copilot CLI's status line is never blank
  while the core answers, Claude Code says one line at a session's first turn end, and (next) a tray icon shows the
  same four states at a glance.
---

# AIQ is here

**Why.** Imran (2026-12-04): "in the CLI, should we provide some indication that AIQ is running (even before tips
are shown) so there isn't any guessing involved as to whether it's running/configured for that environment?" Until
now Copilot CLI's status line printed nothing when there was no tip and no open task, and Claude Code showed nothing
from AIQ until a tip came, which can be days.

**Decision.** Imran chose "Build both, CLI lines first" on the mockup card
(`/mnt/project-files/tray-icon/tray-mockup.html`, 2026-12-04 20:05Z).

## States, most important first

| State | When | Copilot status line | Colour |
| --- | --- | --- | --- |
| Prompts missing | The prompt check found a tool's prompts that never arrived, newest within 24 h | `AIQ: some prompts from Copilot didn't arrive, latest 10:42 · check: !aiq check · more: !aiq show` | orange (256-colour 208) |
| Paused | `paused` setting on | `AIQ: paused, no tips or prompts kept · turn back on: !aiq resume` | cyan |
| Update waiting | `update.json` state `waiting` | `AIQ: connected · 0.1.82 installs when you step away · more: !aiq show` (ask mode: `install: !aiq update --now`) | cyan |
| Connected | otherwise | `AIQ: connected · prompt received 4 min ago · more: !aiq show` | cyan |

A tip, the "1 tip waiting" marker, a milestone and the analysis-stuck notice always win. A fresh gap comes before the
trend line; otherwise the trend shows as before and the "AIQ is here" line takes only the blank case. Yellow stays
tips-only. Every line fits 104 characters (unit test `every_line_fits_the_status_line_and_names_a_command`).

Claude Code: at a session's first turn end that has no tip and no milestone, one `systemMessage` line:
`AIQ: connected for this session · tips show here when there's a next step · more: aiq show` (or the gap line in
orange, or the update line). Once per session; a tip or milestone at that turn end counts as the session's sign.
No new hook: it rides the Stop hook AIQ already runs, so no extra exe start.

## How "prompts missing" stays current

`aiq check` (Home's dialog and the CLI) now writes `prompt-check.json`: per tool family, the count of missed prompts
and the newest one's time. Counts and times only, never prompt text or folders. The core reruns the check every hour
(first 10 minutes after start) without reading Defender's log, and `aiq check --fix` rewrites it after its import, so
a fixed gap clears at once. The status line ignores a file older than 3 hours (the check stopped running) and a
missed prompt older than 24 hours (Home's check still lists it).

## Not covered, on purpose

- **AIQ not running / paused by flag on Copilot's line.** Both are decided in `aiq-statusline.exe` before it asks the
  core. Printing there changes that exe, which Copilot starts through cmd.exe: a fresh unsigned file on the path the
  Defender thread names as the likeliest "Risky action blocked" trigger (U5n). The tray icon covers "not running".
  Revisit when the status-line program changes for another reason, or when the exe-free status line lands.
- **VS Code.** The extension has its own surface; unchanged.

## Measurement

- Core log: `core.prompt_check` with `ms` and `missing` each hour; `presence line` with `attention` per Claude Code
  greeting.
- Status-line timing log keeps its outcome words; the presence line counts as `trend` there (no exe change).

## Next: tray icon

In `aiq-home.exe`, which Windows already starts at sign-in (`--start-core`), so no new file ships. Same four states
(teal, teal with the yellow tip dot, amber with a warning mark, grey dashed for not running), a right-click menu
(Open AIQ Home, Today's tip, Is AIQ getting your prompts?, Check for updates, Pause tips for 1 hour, Settings, Hide
this icon) and a one-time "Keep AIQ next to the clock?" ask in setup. Separate PR.
