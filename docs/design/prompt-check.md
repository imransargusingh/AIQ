---
id: design-prompt-check
title: "Design: Is AIQ getting your prompts?"
type: design
status: accepted
owner: "Imran"
phase: "5"
tags: [design, capture, diagnostics, home, cli]
links:
  - { to: design-diagnostics-file, rel: relates-to }
review-by: 2027-06-04
summary: >-
  One check, in Home and as `aiq check`, that says for each connected tool whether its prompts reach AIQ and the one
  thing to do when they don't. It compares each tool's own history on this computer with what AIQ's hooks
  delivered, so "quiet since Thursday" becomes "6 prompts since Thursday never reached AIQ".
---

# Is AIQ getting your prompts?

**Why.** When prompts stop arriving, nothing in AIQ says so. The Right now card says a tool has been quiet, but quiet
can mean "not used" or "not reaching AIQ". Silent prompt loss is the top-priority bug class, and every cause so far
(a tool update that changed hooks, Windows Defender blocking `aiq.exe`, a spool race, a set-aside rule) was found by
the person, not by AIQ. Imran approved this design on 2026-12-04 from rendered mockups.

## Where it opens

Nothing appears or disappears on its own. It opens from:

- the Right now card: a "Prompts not showing?" link that is always there when no task is open, and the quiet-tool
  hint, which now says "Check where your prompts are" (it used to send people to Settings);
- the sidebar's "Connected: …" line;
- Ctrl K: "Is AIQ getting your prompts?";
- the CLI: `aiq check` (text) and `aiq check --json` (what Home reads).

## What it shows

1. **A headline** naming the one problem (paused, not running, missing prompts, a tool not connected), or green
   "Every connected tool is reaching AIQ".
2. **One row per connected tool** (Claude Code, GitHub Copilot, VS Code): a coloured state, one sentence, small facts
   (Installed, Connected, Last prompt) and at most one button.
3. **A "Not read" strip**: GitHub Copilot app, Claude on the web and phone, cloud agents. AIQ can't see these, and says
   so instead of leaving people guessing.
4. **Check again** and **Save a diagnostics file…** (the existing file).

The sentences are built once in Rust (`crates/aiq/src/check.rs`, `rows`), so Home and the CLI say the same thing.
Home adds only times in its own words.

## The history compare

Claude Code (`~/.claude/projects`) and Copilot CLI / VS Code agent mode (`~/.copilot/session-state`) keep their own
history, the files `aiq import` already reads. Over the last 7 days, a session in that history is **missed** when
it holds a typed prompt and AIQ's hooks never delivered it, counted or set aside (`Store::live_session_ids`). Left out,
because AIQ would leave them out anyway or could not have seen them:

- AIQ's own analysis sessions (`judge-sessions.txt`);
- sessions the automated rule sets aside (`import::automated`) and folders set aside now;
- prompts typed while AIQ was paused (the `paused` setting's append-only history);
- prompts from before the tool was connected (the mtime of AIQ's hook file or install record);
- the last 5 minutes (the hook's spool drains on a 30 s tick).

Only whole sessions count. A prompt missing inside a delivered session (a steering message typed while the agent
works) is filled by `aiq import` (`twins.rs`) and does not mean the connection is broken.

| Finding | Row says | Button |
|---|---|---|
| Whole sessions in the history never reached AIQ | "N prompts in its own history since <day> never reached AIQ." | Reconnect and add them (`aiq check --fix <tool>`: the tool's own install with its backup, then `aiq import`) |
| Same, and Windows Defender blocked AIQ in that time (event 1121 naming `.aiq`) | adds "Windows Defender blocked AIQ N times in that time." | Save a diagnostics file (users never change Defender settings) |
| Installed, not connected | "AIQ isn't connected to it, so its prompts don't reach AIQ." | Connect |
| Prompts arrive | "Your prompts are coming in." plus runs left out today and prompts that look automated (DC-164) | See what's not counted |
| Hook reached AIQ but the prompt couldn't be saved (API_AUTH, SPOOL_UNREADABLE, HOOK_TOO_LARGE) | headline adds "N prompts couldn't be saved; a diagnostics file shows why." | Save a diagnostics file |

## Assumptions (marked in code)

- `assume:` a tool's history holds every session its hooks would have fired for. Confirm: `aiq check` on the laptop
  shows nothing missed while prompts arrive. If false: a row says prompts are missing when they are not; the fix
  (reconnect, import) does no harm.
- `assume:` only Copilot CLI and VS Code agent mode write `~/.copilot/session-state`. If the GitHub Copilot app writes
  there too, its chats count as missed Copilot prompts.
- `assume:` a person's own account can read Defender's Operational log. If not, the Defender count stays empty and the
  row names no cause.

## Cost and limits

Reads at most 500 history files changed in the last 7 days, newest first, on each open and each "Check again". Nothing
is stored or sent. Home logs each run's time to `home.log` (`prompt_check`, `prompt_check_fix`). Follow-ups: a Home
list for the prompts that look automated (today only `aiq typed-check` lists them), and a real row for the GitHub
Copilot app if a way to read it is found.
