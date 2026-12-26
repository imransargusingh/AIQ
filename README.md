# AIQ

A private coach for how you work with AI agents. AIQ learns from how you work in Claude Code, GitHub
Copilot CLI, the GitHub Copilot app and VS Code, on your own computer. (The Copilot app's chats reach AIQ through
Copilot's own connection; chats it runs in GitHub's cloud stay out of reach.) It shows where each kind of task sits on a five-rung ladder,
which habits would move it up, and, at a natural pause, one short tip. Your prompts stay on your own computers.
What does go out (analysis calls through your own Copilot or Claude Code, and update checks to GitHub) is in
[AIQ privacy and terms](docs/privacy-and-terms.md).

Windows, private alpha. Download the latest release from
[Releases](https://github.com/imransargusingh/AIQ/releases/latest).

![AIQ home: what is happening right now, your most common rung, how many tasks agents finished, and your latest tips](docs/images/readme/home.png)

*All screenshots use made-up example data.*

## The ladder

AIQ places each task on one of five rungs, from how you and the agent worked together:

| Rung | What it looks like |
|---|---|
| **Assisted (1)** | You ask AI for answers or pieces, and you do the work. |
| **Directed (2)** | You give the agent a clear goal, the context and the limits, and check what it gives you. |
| **Delegated (3)** | You hand the agent a whole outcome with done criteria. It makes the changes; you review. |
| **Orchestrated (4)** | A written spec drives several agents or steps, with automated checks between them. |
| **Factory (5)** | A saved, versioned workflow runs the work, for you and for others. |

Tasks are grouped into kinds (writing tests, fixing a bug, writing a spec, and so on) under four jobs:
Code a change, Write a spec or doc, Ask or research, and Run or ship it. AIQ coaches a kind of task once it
has seen at least three of them in 30 days. Success is a kind of task you repeat moving up a rung.

## What you see

### AIQ home

The desktop app. It reads your own store on this computer and nothing else.

**Right now.** While you work, the card shows the open task, the rung it is heading for, and where a tip
landed. It is an estimate from what the agent did; the analyzed rung replaces it when the task ends.
With your computers in sync, a task open on the other one shows too, tagged with that computer's name; it can be a
few minutes behind. A task stays open while its agent works on by itself after your last turn (a sub-agent reporting
back, an autopilot step), marked "agent working on its own"; those turns never count as yours.

![The Right now card: a spec task heading for Directed, could reach Delegated, with a tip at turn 3](docs/images/readme/right-now.png)

When nothing is open, the card stays and lists each connected tool with **your last turn**, and the other computer's newest turn beside it, named. When an agent
worked on its own more recently (for example **Claude's own work** in a claude.ai project), that shows beside
it with its own time and isn't counted, so you can tell "nothing in progress" from "AIQ has heard nothing".
Turns you type yourself always count, on any device.

![The Right now card with nothing open: Claude Code shows your last turn and, beside it, Claude's own work, which isn't counted](docs/images/readme/right-now-not-counted.png)

**Is each kind of task moving up?** The last 30 days against the 30 before, per kind of task, with a check
that a move is more than chance. A line underneath says which habits are growing and which you use less
often lately, and links to them. **Next steps** names the one habit that would move each kind up.

![The ladder map: writing tests moved up to Delegated, a spec task moved down, and next steps for each kind](docs/images/readme/progress.png)

**Milestones.** A dated record of each step up a kind of task took. A step counts when 3 tasks of one kind
reach a rung within 30 days, or when its typical rung moves up by more than chance, so one lucky task never
counts. Milestones stay once earned. Home shows the latest one under the ladder map; before the first, the
page shows the kinds closest to one. A new milestone is also said once, where you work, when a turn ends with
no tip: a line in Claude Code, Copilot CLI's status line (until your next prompt), or a VS Code notification.
Milestones from more than a week ago stay on the page only.

![Milestones: two kinds of task reached Delegated, writing tests moved up to Delegated](docs/images/readme/milestones.png)

**Found for you.** Things you repeat across whole sessions, from your last 60 days, that you could save once:
a **skill** (a way of working you repeated in one repo, in 4 or more sessions on 3 or more days, with a draft skill
file written only from what those sessions had in particular: the commands they ran, the checks that kept failing,
the folders the work went to, what you asked for every time and what you had to say again, each with how many
sessions it comes from; steps alone are no skill), **lines for your instructions file** (a follow-up you typed 5 or
more times, or a check that failed in 3 or more sessions in one repo, with the repo and file it belongs in; a line
your instructions file already says is left out, and "commit" or "push" belongs to a skill's end, not a line), and
**your own best examples** (a kind of task you once handed over whole while most of that kind still needed steering,
with your prompt to reuse). Each says which rung it helps you reach. AIQ reads only your prompts, the agent's
recorded steps and commands, and your instructions files, never replies, calls no model for this, and changes no
files: you copy what you want to keep. **Not useful** hides a find on all your computers (Undo right after, or
**Show again** under **Hidden by you**).

![Found for you: a skill drafted from six sessions, two lines for the instructions file, and an own best example](docs/images/readme/found.png)

**Habits and tips.** Habits grouped by the rung they help you reach. A habit counts as adopted when you do it
in more than half of the tasks where it fits, over 14 days.

![Habits and tips: Directed, Delegated and Orchestrated habits, each with how often it was seen](docs/images/readme/habits-and-tips.png)

**Tasks.** Every task, its rung, why, and the next step, with your prompts kept only on your own computers. You can
delete any prompt in **Your data**. A task's page also shows the tip AIQ showed for it, where and when, and your
answer; or the tip it held back and why; or why the task got no tip. **Tip history** opens each tip's task.

**Diagnostics file.** If something looks wrong, **Your data** > **Save a diagnostics file…** saves one file
to Downloads: how AIQ ran over the last 14 days (versions, each task's kind and rung, why each tip showed or
didn't, label and analysis errors, AIQ's log warnings). It holds no prompt text unless you tick **Include my
prompts**, and never folder names, your name or the analysis's own sentences. You read it before saving, and
AIQ sends it nowhere: sharing it is up to you.

![One task: rung Directed, what went well, and the next step to Delegated](docs/images/readme/task.png)

**Settings.** Tips a day across all your tools (5, 15, 30 or your own number; default 5), where tips show and
how long they stay, which next-step tips AIQ may show, background analysis, updates and connected tools.

**More than one computer.** Use AIQ on a Devbox or another computer you reach with Remote Desktop? Open AIQ
home there and press **Keep in sync**: your work from both computers shows in one place on each. There is no
code to type and nothing to set up on the laptop. Your data goes straight between your two computers, through
the Remote Desktop connection you already have, and is stored nowhere else. Each computer analyzes its own
tasks, and tips a day and quiet times count across both. **Settings > Your computers** shows each computer and
when it was last in sync, and one switch turns sync off (each computer keeps what it has). In **Tasks**, a task
from the other computer carries that computer's name, and the **Computer** filter shows one computer's tasks.

![Settings: tips a day, the open-task estimate switch, and next-step tip options](docs/images/readme/settings-tips.png)

Home also has a one-minute tour on example data (Ctrl K, then "Take the tour"), and light, dark and
high-contrast themes.

![AIQ home in the dark theme](docs/images/readme/home-dark.png)

### Tips in your tools

At most one tip a session, at a natural pause, never more than your daily number, and 30 quiet minutes between
tips. Tips start with a yellow **AIQ tip:** label.

- **Copilot CLI**: a status line under the prompt. Between tips it shows where the open task is heading:

  ```
  AIQ: heading for Directed (2) so far · could reach Delegated (3) · turn 4
  AIQ tip: this request went round 3 times. The agent may need one new detail · more: !aiq show
  AIQ tip: Recently, steps ran unchecked. Try: "rerun the failing test after each fix" · more: !aiq show
  ```

  A tip names the exact step for the kind of task, such as the check to ask for. Type `!aiq show` at the
  Copilot prompt to see the full tip: Copilot CLI runs a line that starts with `!` as a command, without
  sending it to the model.

  With no tip and no open task, the line still says AIQ is here, so you never have to guess whether it's
  running. If some of your prompts didn't reach AIQ, it says that first, in orange:

  ```
  AIQ: connected · prompt received 4 min ago · more: !aiq show
  AIQ: some prompts from Copilot didn't arrive, latest 10:42 · check: !aiq check · more: !aiq show
  ```

  If the tool AIQ analyzes through is signed out or missing, the status line says so at each turn end, and AIQ
  home shows a banner with one button, until analysis runs again. AIQ asks Claude Code whether it is signed in once
  an hour (`claude auth status`, no analysis request), so a sign-in that runs out is said within the hour, even when
  no task is waiting:

  ```
  AIQ can't analyze your tasks: Claude Code is signed out · run claude, then /login
  ```

- **Claude Code**: a short card under Claude's reply:

  ```
  AIQ tip: this looks like fixing a bug, test or build error. The goal and limits up front help the agent.
  Try this: paste the exact error or failing test, name the files it touches, and say what must not change.
  Details: aiq show  ·  Turn off tips for now: aiq pause
  ```

  At the first turn end of each session with no tip, one line says AIQ is here:

  ```
  AIQ: connected for this session · tips show here when there's a next step · more: aiq show
  ```

- **VS Code**: a notification after a Copilot agent-mode turn, only while the window has focus, with
  **Try this**, **Helpful**, **Not helpful**, **Snooze 7 days** and **Don't show again**.

**The AIQ icon next to the clock (Windows).** It shows at a glance that AIQ is here: teal while your prompts
arrive, a yellow dot when a tip waits, amber with a "!" if some prompts didn't reach AIQ, grey while paused.
Hover for which tools are connected and when the last prompt arrived. Click to open AIQ home; right-click to run
"Is AIQ getting your prompts?", pause tips, hide the icon (Settings > Tips brings it back) or **Quit AIQ**. Quit
stops AIQ home, tips and analysis until you sign in to Windows or open AIQ home again. Prompts you type meanwhile
are still kept and counted when AIQ starts (it starts early if enough of them pile up, so none are lost). Windows
may tuck a new icon behind the **^** arrow at first.

**Team tips (optional).** A team can keep a `team-tips.toml` file that names a tool to try for a habit. When
a habit tip shows, a **Tool to try** line rides with it on Copilot CLI, VS Code and Home (not Claude Code).
In Home's **Rung guide**, each habit with a team tool carries a **Team** mark; pick it to see the tool.
Choose where it comes from in Settings > Team tips: the repo built into AIQ, another repo (an `https://` address),
or a folder on this computer. AIQ checks the repo every hour; **Refresh now** there gets it at once and says when
it last checked and whether anything changed. In a terminal: `aiq team-tips refresh`, `aiq team-tips repo <address>`,
`aiq team-tips add <folder>`, and `aiq team-tips check`, which lists the habits it covers.

## Install (Windows)

In a normal (not administrator) PowerShell window, run:

```powershell
irm https://imransargusingh.github.io/AIQ/install.ps1 | iex
```

This downloads and runs [`install.ps1`](site/install.ps1) ([as served](https://imransargusingh.github.io/AIQ/install.ps1)),
so read it first if you like. It finds the latest published release, downloads its
`aiq-<version>-windows-x64.zip` and `SHA256SUMS`, stops unless the zip's SHA-256 matches, then runs the
installer inside. The checksum shows the download is intact; it does not prove who published it. AIQ is not
code-signed, so Windows Security may stop or flag it (see [If Windows Security stops AIQ](#if-windows-security-stops-aiq)),
and a company policy that blocks scripts still applies. To install
without opening AIQ home afterwards:
`& ([scriptblock]::Create((irm https://imransargusingh.github.io/AIQ/install.ps1))) -NoLaunch`

**Or from the zip:**

1. Download `aiq-<version>-windows-x64.zip` from [Releases](https://github.com/imransargusingh/AIQ/releases/latest)
   and unzip it.
2. Double-click `install.cmd`, or run `powershell -ExecutionPolicy Bypass -File .\install.ps1` in a normal
   (not administrator) window.

The installer copies AIQ to `%USERPROFILE%\.aiq\bin`, adds it to your user PATH, adds an AIQ Start menu
shortcut, then connects every AI tool it finds (Claude Code, Copilot CLI, VS Code), adds your past sessions and
opens AIQ home. The installer never starts AIQ itself; Explorer does, so
Windows security rules that refuse programs started by scripts don't show a warning. The status bar shows what is connected, for example
**Connected: Claude Code, Copilot**.

**Updates.** AIQ checks for a new release every 15 minutes, whether or not Home is open. By default it
installs a waiting update by itself while AIQ is idle, then starts again. Change this with
`aiq config set update <auto|ask|off>` or in Settings.

**Undo.** `aiq uninstall --all` disconnects AIQ from every tool and keeps your data; `aiq forget --all`
deletes everything AIQ stored.

### If Windows Security stops AIQ

AIQ isn't code-signed, and each update brings new files Windows hasn't seen yet. So Windows Security may show
one of two messages about it. AIQ home explains whichever happened (a note on Home, or Settings > Updates); the
tray opens [the same answers on the install page](https://imransargusingh.github.io/AIQ/#windows-security).

- **"Risky action blocked".** A Windows Security rule on your computer, often set by your organization, stops new
  programs that a script or command window starts. AIQ keeps working. A stopped start can mean a tip doesn't show,
  and AIQ home tells you if a prompt goes missing. There's nothing you need to do.
- **"Unwanted software" about an AIQ file.** Windows Security's antivirus flagged an AIQ file. If it was AIQ home,
  it may not open until the file is allowed; the rest of AIQ keeps saving your prompts. Not sure? Leave it as it is.
  If you trust it, allow it in Windows Security, **Protection history** (some computers need an administrator for
  this). You can also report it to Microsoft as a mistake at
  [microsoft.com/wdsi/filesubmission](https://www.microsoft.com/wdsi/filesubmission).
- **Is AIQ safe to allow?** AIQ is open source. It keeps your prompts on your computer, and its analysis uses your
  own Claude or Copilot sign-in. Every release lists the SHA-256 of its zip (`SHA256SUMS`) and of each program in it
  (`FILES-SHA256SUMS`), and AIQ home says whether the files on your computer match them (`aiq security` too).
- **Please don't** turn off Windows Security or its rules to make AIQ work.

## Use

```
aiq status                  # what AIQ is doing, tips today, store size, hook times
aiq check                   # is AIQ getting your prompts? each tool against its own history (Home: Prompts not showing?)
aiq show [card-id]          # a tip, why it showed, and the prompts it counted (no id: the latest)
aiq progress                # each kind of task's typical rung now against before, and your milestones
aiq tips                    # each next-step tip, whether it is on, and how often it would show
aiq pause | aiq resume
aiq quit                    # stop AIQ until you sign in or open AIQ home (prompts are still kept)
aiq config set daily-cap 5  # most tips a day, all tools together (0-50)
aiq include <folder>        # count a folder again that AIQ marked automated, not counted
aiq aside <folder>          # look inside a folder AIQ marked automated: its runs' first prompts (Home: Look inside)
aiq typed-check             # prompts AIQ counted as typed that look automated (they still count)
aiq import --dry-run        # count your past Claude Code / Copilot CLI sessions; aiq import adds them
aiq export [<folder>]       # copy everything AIQ stored to plain JSON files
aiq export --diagnostics    # one file on how AIQ ran these 14 days, to share if you choose (--prompts adds them)
aiq forget --imported       # delete only what aiq import added
aiq forget --all            # delete everything AIQ stored on this computer and turn sync off here (synced computers keep their copy)
aiq install | aiq uninstall --all
aiq help                    # every command
```

**Where data lives:** `%USERPROFILE%\.aiq` on Windows; `~/.local/share/aiq` on Linux and macOS. Files are
readable only by you. Prompts are stored unencrypted for now (see
`docs/notes/note-20261031-encryption-deferred.md`). Logs never contain prompt text.

## Build

Rust 1.89 or later. No other tools are needed for the core (the store is plain SQLite, compiled in).

```
cargo build -p aiq --release      # target/release/aiq (aiq.exe on Windows)
cargo test --workspace            # unit, store, spool-replay property and end-to-end tests
```

**AIQ home** (Tauri + React, `apps/home`) needs Node 22 as well:

```
cd apps/home && npm ci
npm test && npm run build && npm run e2e   # unit, then UI end-to-end, keyboard and axe checks
npm run readme-shots                       # refresh the screenshots in this README (example data only)
npx tauri build --no-bundle                # src-tauri/target/release/aiq-home(.exe)
```

CI builds and tests on Linux and Windows (`.github/workflows/rust.yml`, `home.yml`). A version tag builds the
Windows zip and `SHA256SUMS` into a draft release (`release.yml`); nothing is public until someone presses
Publish.

`overrides` in `apps/home/package.json` holds build-tool packages one release back, because some npm mirrors
lag public npm and `npm ci` fails if the lockfile names a version the mirror lacks. Remove an override once
the mirror has the newer version.

## Layout

| Path | What |
|---|---|
| `crates/aiq-contracts` | Event, card and local-API formats, pack schema, error codes |
| `crates/aiq-domain` | Pure logic: tasks, rungs, habits, tip triggers, card text (no I/O) |
| `crates/aiq-store` | SQLite store: dimensions plus append-only facts, migrations |
| `crates/aiq-core` | The background core: hooks in, tips out, analysis, updates, team tips, bundled pack |
| `crates/aiq-home` | Read model: one snapshot of the store (read-only) for the desktop app |
| `crates/aiq-statusline` | The small Copilot CLI status-line program |
| `crates/aiq-tray` | The icon next to the Windows clock: its pictures, words, menu and Win32 loop (run by the core) |
| `crates/aiq` | The `aiq` binary: hook client, core, CLI |
| `apps/home` | AIQ home: React UI (`src`), Tauri shell (`src-tauri`), UI tests (`tests`) |
| `extensions/vscode` | The VS Code extension that shows tips after a Copilot agent turn |
| `packaging/windows` | `install.ps1`, `install.cmd`, `upgrade.ps1` |
| `site/` | The public landing page and `install.ps1`, the one-command install |
| `docs/` | Specs, architecture, ADRs, designs, privacy and terms |
