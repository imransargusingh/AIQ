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

## A busy core

The core's connection thread waits 50 ms (`RENDER_WAIT`) for the writer to render the line. Past that, or with the
writer's queue full, it used to send an empty reply, and Copilot's line went blank for that refresh (DC-172: Windows
CI on 2026-12-04, right after `aiq show`). Now a late refresh gets the line that session last showed, so nothing
flickers, or the "connected" line if it has shown none yet. Each late refresh counts `AIQ-TIP-LINE-LATE` and logs a
warning. Only Copilot's status line gets this; other surfaces keep the empty reply. The writer then logs one
`core.tip_line_timing` line for that refresh: `queue_ms` (arrival to the writer taking it), `spool_ms` (a spool drain
first), `line_ms` and `presence_ms` (the render), `total_ms`, and the command it was busy with before (`before`,
`before_ms`). Added 2026-12-17: the laptop logged 532 late refreshes in two days, up to 28% of an hour's, and 455 had no
other core line within 3 s to say why. The first timing lines (0.1.103, 2026-12-17) named the command ahead: Home's
"is a core running?" check, every 15 s, was a full `status` on the writer (78 ms to 18 s). It is now a `Ping` that the
connection thread answers without the writer (DC-220), and the writer's idle tick keeps the coaching cache and Home's
milestone record current instead. Still blank: the whole request
missing `aiq-statusline.exe`'s own 80 ms budget (core not reachable in time), which only that exe can change.

Claude Code's turn end works the other way: the Stop hook waits 55 ms in all, and the core says a line only for a
request it took within 30 ms (`STOP_WAIT_MS`). A request taken later gets no tip and no line at that turn end; the tip
stays ready and the "AIQ is here" line or a milestone note is said at the next turn end. The reply says `late`, and
the hook logs `late` in hook-timings.log (before 2026-12-12 it logged `no-card`, the same word as "nothing to say", so a
slow core could not be told apart from a silent one: main 7d5ed16, linux CI). The end-to-end tests end the turn again
only after a `late` or `stop-timeout`; any other silent turn end fails them.

## Not covered, on purpose

- **AIQ not running / paused by flag on Copilot's line.** Both are decided in `aiq-statusline.exe` before it asks the
  core. Printing there changes that exe, which Copilot starts through cmd.exe: a fresh unsigned file on the path the
  Defender thread names as the likeliest "Risky action blocked" trigger (U5n). The tray icon covers "not running".
  Revisit when the status-line program changes for another reason, or when the exe-free status line lands.
- **A refresh past the 80 ms budget.** Measured on the laptop 2026-12-12 (hook-timings, 11-12 to 12-12): 7 of 1,805
  refreshes went blank (`no-core`, 82 to 218 ms, the core reachable), at most 2 in a row, 6 right after a tip or the
  trend line. Keeping the session's last line there needs the same exe change; Imran's card 2026-12-12: bundle it with
  the two items above. Tests read through `statusline_read`, which looks again only after such a refresh.
- **VS Code.** The extension has its own surface; unchanged.

## Measurement

- Core log: `core.prompt_check` with `ms` and `missing` each hour; `presence line` with `attention` per Claude Code
  greeting.
- Status-line timing log keeps its outcome words; the presence line counts as `trend` there (no exe change).

## Tray icon

**Where it runs: the core, not AIQ home** (changed from the mockup's note after reading `upgrade.ps1`). The core is
already the one AIQ process that runs all day, and the update script already stops it before the swap and starts
it after. A tray in `aiq-home.exe` would have held that exe open all day, and `upgrade.ps1` counts any running
`aiq-home.exe` as "AIQ home is open", so AIQ would never have been idle for an automatic update. No new file ships:
the Win32 code is the `aiq-tray` crate, linked into `aiq.exe`.

**States** (shape as well as colour): teal square with white rungs (connected), plus a yellow dot (tip waiting,
unopened, last 24 h), amber with one big "!" in place of the rungs (fresh prompt gap), grey (paused). A gap
outranks paused, paused outranks a tip. The mockup's grey dashed "not running" state is gone: a core that is not
running has no icon. The icon is drawn in code at the small-icon size Windows asks for, so it is crisp at any scale.

**Tooltip** (Windows keeps 127 characters): `AIQ` / `Connected: Claude Code, Copilot` / `Last prompt 2 min ago`, or the
gap, paused or tip line with the one thing to do.

**Menu**: state lines (greyed), then Open AIQ Home (default; also a left click), Is AIQ getting your prompts? (runs
the check and answers in a Windows notification; "Run the check now" leads when amber), See today's tip (when one
waits), Check for updates / Update 0.1.82 ready (both open Home, which checks on open and holds Install now), Pause
tips / Turn tips back on, Hide this icon (AIQ keeps running), then Quit AIQ. Setting `tray_icon` (Settings > Tips,
`aiq config set tray-icon on|off`) brings it back.

**Quit** (Imran 2026-12-08, card "Stop until sign-in or Home"). Quit AIQ asks first ("Quit AIQ?": tips and analysis
stop until you sign in to Windows or open AIQ Home; your prompts are still kept). On OK the icon is removed, then the
core writes the `quit` flag, stops its writer and sync, and exits; AIQ home sees the flag within 2 s and closes. While
the flag is there a prompt's hook keeps the prompt in the spool and starts no core (`AIQ-CORE-START-QUIT`), and AIQ
home starts none either. AIQ starts again, and every core start removes the flag, at sign-in (`--start-core` clears
it first), when AIQ home opens (it clears it first), with an `aiq` command that needs the core, or early when the
spool reaches half its 1 MB (`autostart::QUIT_SPOOL_LIMIT`): the spool drops its oldest frames when full, so this is
what keeps Quit from losing a prompt. `aiq quit` does the same from a terminal (the icon may be hidden). Before
this, a core that was stopped came back at the next prompt's hook, so a Quit would not have held. Tests:
`e2e_quit_stops_the_core_until_it_is_started_again_and_keeps_the_prompts_meanwhile` (fails on the old code: the
prompt starts the core), `quit_holds_the_core_until_cleared_or_the_spool_reaches_half_its_size`, the keep-core test
(Home starts none while quit), `quit_is_last_in_every_state_and_its_question_says_how_aiq_comes_back`.

**Facts**: read every 30 s, and at once after a menu choice, from the store (read-only), `update.json`,
`prompt-check.json`, the pause flag and the tools' settings files. No process starts except AIQ home on a click.

**Not done**: Windows 11 puts a new icon behind the ^ arrow. Turning it on for the person needs an undocumented
registry value (`NotifyIconSettings\...\IsPromoted`), so it is left to a laptop test first; README says where to find it.

**Measurement**: `core.tray_start`, and `core.tray_action` with the action, outcome and time, in the core log;
`core.quit` when the core stops for Quit (`core.tray_quit_direct` if it could not be asked and ended itself); the
hook's `AIQ-CORE-START-QUIT` count for prompts kept while quit; `quit` in `home.log` when AIQ home closes for it.
