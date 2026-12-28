---
id: defect-classes
title: "Defect-class register"
type: doc
status: accepted
owner: "Imran"
tags: [lessons, defect-classes, continuous-improvement]
links:
  - { to: aiq-architecture, rel: relates-to }
review-by: 2027-01-29
summary: >-
  The project's register of defect classes: the recurring shapes of things that go wrong here, what each
  survives, and the control that now fails when the shape recurs. Read at grounding; appended to on every
  defect, correction or falsified assumption.
---

# Defect-class register

*Governed by `continuous-improvement.md` (CI1–CI12). One entry per class, not per bug.*

**What a check holds this register to** (DC-179). `docs/tools/register_check.py` runs on every pull request
(`.github/workflows/register.yml`) and fails when:

- an entry has no Signature, no "Why it survives" or no Control, or an id heads two entries;
- a Control names a test or a file that is no longer in the repository;
- a sentence says that something is knowingly left open ("not covered", "left as is", "not measured" and the
  other wordings the check lists) and no marker follows it.

The three markers, each written in back-ticks after the sentence it belongs to:

- `open(P-n)`: still open. Row P-n of the table below says what is open and when it would matter.
- `closed(DC-n)` or `closed(#pr)`: a later entry or pull request closed it.
- `accepted(reason)`: a limit that stays, with the reason in a few words.

To close a row: do the work, change its markers to `closed(...)` and delete the row. The check fails on a row that
no entry points at, on a marker that names no row, and on a row whose Entry cell and markers differ. Before work in
an area, read its rows here: they are what earlier work knew and left.

## Open promises

| Row | Entry | What is open | It matters when |
|---|---|---|---|
| P-1 | DC-014 | The model named for a Copilot analysis call is the first key of Copilot's `modelMetrics` map. The shape of its entries was never recorded (`judge.rs`, `main_model`). | Copilot lists a second model beside the one that did the work: reports can name the helper. |
| P-2 | DC-019 | The log facts are read from lists of names: edits from `EDIT_TOOLS` and checks from `CHECK_PROGRAMS` (`rung.rs`), sub-agents from two tool names (`agent_actions.rs`). | Claude Code or Copilot renames or adds an edit, check or sub-agent tool: the analysis is told "none" for work that was done. |
| P-3 | DC-028 | Copilot counts as present when the `~/.copilot` folder exists (`tools.rs`). The Copilot app makes that folder too, and any tool could. | A computer has the folder and no Copilot that reads AIQ's hook file: AIQ says Copilot is connected and nothing arrives. |
| P-4 | DC-031 | The path after `--record` is first used after the paid calls, in `aiq analyze --eval` and `aiq label --eval --golden`. A path that cannot be written loses the answers, and `aiq analyze --eval` still exits 0. | An eval is recorded to a wrong or read-only path: the calls are paid and nothing is kept. |
| P-5 | DC-034 | A turn end that finds the core's command channel full (1,024 deep) gets "no tip", is not stored, and no counter moves (`server.rs`, `Request::TakeCard`). | The core's writer is slow long enough to fill the channel: turn ends and their tips are lost with no trace. |
| P-6 | DC-043, DC-192 | Import's rule RC sets aside a whole imported Claude Code session that a Projects session marks (`import.rs`, `automated`). The live rule decides turn by turn. | A person imports history that holds desktop sessions they typed in: those turns are not counted. |
| P-7 | DC-044 | The Rung guide and the landing page were not swept for copy that restates a number the code computes (a window, a cap, a count). | A cap or a window changes: those two places can still say the old number. |
| P-8 | DC-051 | A Rust log (`aiq.log`, `label.log`, `judge.log`, `hook-errors.log`) that another program holds loses the line: there is no held file as the install scripts have (`logging::open_rotating`, `paths::bounded_append`). How often is not measured. | A watcher or a scanner holds one of those logs while AIQ writes: that line is gone. |
| P-9 | DC-055, DC-067, DC-068 | Claude Code's program for analysis calls is the first `claude` on PATH (`judge::find_exe`): no check that it answers, no kept pick and no report of a stand-in, where Copilot's finder has all three (`find_copilot`). | A stand-in `claude` is first on a PATH: every Claude Code analysis call fails, as Copilot's did in DC-055. |
| P-10 | DC-066 | The VS Code extension does not say that analysis is stuck (a tool signed out or not found). AIQ home's banner and the Copilot CLI status line do. | A person works only in VS Code with AIQ home closed: analysis stops and nothing tells them. |
| P-11 | DC-069 | A log line held while `upgrade-log.txt` was busy comes back with the next line written. When it was a run's last line, it waits in `upgrade-log-held.txt` for the next run. | Someone reads the log right after an update for the run's last line: it is only in the held file. |
| P-13 | DC-080 | A tip at a task's start is decided before any analysis exists, so it cannot know that the task is a progress check or a release notice. | A task that AIQ later gives no rung of its own opens with a prompt that reads like real work: a tip can show on it. |
| P-14 | DC-081 | The analysis gate asks that every recorded answer parses (`replay_gate`, `answered == calls` for each case). The label gate pins the count instead. | A new recording holds one answer that does not parse: it cannot pass until the gate pins the count the same way. |
| P-15 | DC-082 | No gate compares the README screenshots with what AIQ home renders from the test data. | Names or numbers on those screens change: the README pictures go out of date and nothing fails. |
| P-16 | DC-092 | Claude Code's history reader has no version key (`import.rs` has `COPILOT_READER` only), so nothing reads past Claude Code sessions again after a fix to that reader. | A fix to how Claude Code transcripts are read: it reaches new sessions only. |
| P-17 | DC-093 | Only `aiq import` refuses an argument it does not know. Every other command runs: `aiq pause --hlep` paused AIQ and exited 0 (2026-12-05). | A flag is mistyped on a command that writes or spends (`pause`, `resume`, `analyze`, `include`): it runs as if the flag were not there. |
| P-18 | DC-100 | The guide, the README, the landing page and AIQ home (`format.ts`) say Directed means you "check what it gives you", while the rule assumes the check. No check reopens a spec past its review date (four specs on 2026-12-05). | A person reads what Directed means and expects AIQ to have seen their check; a spec past its date is read as current. |
| P-20 | DC-120 | A steering message read from Copilot's log is taken as the hook's copy of a stored prompt when the words match within 10 s (`HOOK_COPY_WINDOW_MS`, an `assume:` in `service.rs`). | A hook's time and the log's time for one message are more than 10 s apart: that message is stored twice. |
| P-21 | DC-123 | The memory of decided events (`Service::decided`, the newest 4,096 ids) is in the core's process. | A copy of an event that AIQ left out arrives after a core restart: it is decided again as new. |
| P-22 | DC-130 | On a computer that receives a delete through sync, the core's in-memory detector keeps the deleted words until the core restarts (a local delete rebuilds it at once). Text a provider kept from an analysis call is outside AIQ. | A person deletes a prompt on one computer: on the others its words stay in the core's memory, never on disk or on screen, until the next restart. |
| P-23 | DC-161 | The reason an update failed stays on that computer, in `upgrade-log.txt` and its diagnostics file. Sync carries analysis health only (`computer.json`). | A computer nobody sits at fails its updates: no other computer can say why. |
| P-24 | DC-163 | An analysis that ran while a turn-end hook's message counted as the person's prompt keeps its result until the task is analyzed again. | Tasks analyzed before the fix on a computer with such a hook: their rung and next step can rest on a prompt nobody typed. |
| P-25 | DC-163 | The rule that reads a turn-end hook's output from Copilot's log (`copilot_log::stop_hook_text`) was built from a record written by hand. No real session with a blocking turn-end hook has been read (an `assume:` in `copilot_log.rs`). | Copilot writes that record another way: such a hook's message counts as typed again when the hook runs longer than 15 s. |
| P-26 | DC-164 | The typed-turn check (`aiq_home::typed_check`) reads counted live prompts only, not imported ones. | An automated prompt of a shape no rule knows sits in imported history: it counts as typed and the check does not flag it. |
| P-27 | DC-165 | The live per-turn estimate (`trend`) does not read modes (plan, fleet, goal). Checks that `/fleet` sub-agents run do not reach the parent task. | A task is run through `/fleet` or plan mode: the status line's estimate ignores the mode, and checks the sub-agents ran are not counted for the task. |
| P-28 | DC-167, DC-168 | Not measured: that the Copilot app's own program answers an analysis call with the person's sign-in, and how an app version after 1.1.35 behaves. Chats the app runs in GitHub's cloud leave nothing on the computer. | A person has the Copilot app and no Copilot CLI: analysis may not run for them, and their cloud chats are not counted. |
| P-29 | DC-170 | Defender's antivirus flagged one user's `aiq-home.exe` 0.1.71 as unwanted software (2026-12-01). That class has no entry and no control. | Another release's AIQ home is flagged on a user's computer: AIQ home does not start, and AIQ cannot say why. |
| P-30 | DC-170 | The Copilot status line is started by `cmd.exe` (`aiq-statusline.exe`). The script check does not cover that start; it needs a design first. | A computer whose Defender rule refuses that start: the status line stays blank, or the person sees "Risky action blocked". |
| P-31 | DC-171 | `one_fact.rs` does not reach the analysis queue (in the `aiq` program), what the UI combines itself, the text the `aiq` commands print, the VS Code and Claude Code readers, or a day's edge in a time zone other than UTC. | Two of those readers come to say different things about one fact: no test fails. |
| P-32 | DC-173 | The VS Code extension does not confirm that it drew a tip, so one it received and never drew counts as shown, and so does a reply queued in the instant the poll gives up. A tip that waited while AIQ was paused reads `expired`. One tip a session means little in VS Code, where each turn is a session. | A VS Code window reloads as a tip arrives, or AIQ is paused while a tip waits: the tip's record names an end that did not happen. |
| P-33 | DC-174 | A prompt in a frame the core has read from the pipe and not yet handled (milliseconds; longer behind a slow command), or in the loop turn in which it starts to wait, is not yet in the held-prompt file. | The core is killed in that instant: that prompt is lost. |
| P-34 | DC-175 | AIQ home's "waiting" counts only tasks with no analysis (`aiq_home::analysis_state`), so a task sent back for a new analysis never shows as waiting. The second-pass test sees a rule keyed on a time only while that time is ahead. | A version change sends many tasks back: AIQ home shows nothing waiting while calls are spent. |
| P-35 | DC-176 | A sync pass's own error codes reach the log and `sync-status.json` only. Nothing in AIQ home reads them. | A computer cannot cut or copy its change files: sync stops for it and no screen says so. |
| P-36 | DC-181 | A store put back from an older copy does not get back the rows only it held. The convergence test (`sync_converge.rs`) does not generate a store copied with its identity, a computer wiped without "Delete everything", one imported session read on two computers, or "Forget imported history" racing rows still on their way. | Any of these happens on a person's computers: rows can differ between computers and no test would show it. Each needs the owner to say which end state is right first. |
| P-37 | DC-173 | The random-history test (`tip_conservation.rs`) does not walk events that arrive late or out of order, a clock or time zone that moves back, or tips shown on another computer. | A tip or a prompt is lost only under one of those: the test stays green. |
| P-38 | DC-173 | Four tip behaviours the random-history test showed and nobody chose: a tip decided after its turn's end can show up to four hours later; an older held tip of a task that has a newer one is not decided again; the VS Code poll gets nothing when its first candidate is dropped; after a core restart the Copilot CLI status line can take a VS Code tip until the extension asks. | A person sees a tip hours after the task it is about, or a held tip never comes back. Each is the owner's call. |
| P-39 | DC-030 | F9 (a saved workflow that others run) is never read from the log (`rung.rs`), so AIQ cannot be sure of Factory for any task, and the Factory step is on hold: no habit toward it shows or is coached (DC-196). | A person reaches Orchestrated: AIQ cannot see the step after it. |
| P-40 | DC-178 | No test derives the path lists of `home.yml` and `site.yml`: they were read by hand on 2026-12-05. The search behind the Rust list does not see a path built from one-word pieces, or a walk of the whole repository: the test names those by hand. | A Home or site check starts to read a file outside its list, or a Rust test reads a file in a way the search does not see: the check skips the pull request that breaks it. |
| P-41 | DC-182 | The build tools (Rust `stable`, `windows-latest`, Node 22) can move between a pull request's run and the release run. The draft now waits for the same commit's rust and home runs on main, but the release run builds the zip again with the tools of its own day. Pinning them needs the owner to choose how often they move. | A tool update between the push to main and the release run changes the built exe: the zip's own smoke jobs are then the only test of it. |
| P-42 | DC-179 | The code's own `assume:` lines (57 on 2026-12-05) and `simplify:` lines (35) are promises of the same kind, and the register check does not read them. | An assumption written beside the code stops being true: nothing fails. |
| P-44 | DC-180 | The accuracy check's reader asks Claude Code for `opus`, a name that can move to a newer model by itself, and it has no recording to compare with. (Analysis `sonnet` and label `haiku` are compared since DC-212.) | The check's reader moves to a newer model: its verdicts on analyses change and nothing says so. |
| P-45 | DC-180, DC-171 | The start bar of a new computer (`START_BARS`: a "Code a change" label coaches from 0.5) was measured with the label-1 prompt, and the prompt is label-5 (`evals/label/measured.json`; review R5-9). | A new computer coaches from a label at 0.5, a bar today's prompt was never measured against. To measure again needs a signed-in computer; to drop the bar changes when tips show, which is the owner's decision. |
| P-46 | DC-183 | The hard store (`seed::hard`) does not hold: a Kind whose tips AIQ paused after an accuracy check, a team tool, a tool that keeps failing (it holds a signed-out one), a store that cannot be read, a refresh that fails. The loop draws light at 1280 px and dark at 720 px, not high contrast. The UI still runs on the TypeScript stand-in for the shell (review R9-3). | One of these states meets a screen nobody drew it on: the person is the first to see it, as with DC-083 to DC-086. |
| P-47 | DC-184 | The old-store fixtures hold no analyses, labels, tips, deleted prompts or rows from a second computer, so an update step that loses only those passes. AIQ home reading a store before the core has updated it fails on formats before 13 (it shows an error until the core is up; how long was not measured). | A release changes a step that touches those rows, or a person opens AIQ home on an old store while the core cannot start. |
| P-48 | DC-187 | Rule FAST (`automated::sent_by_turn_end_hook`) is still the guess where Copilot's log gives no answer: a session with no log in Copilot's folder, and a message Copilot writes more than 5 s after the prompt hook started (`copilot_log::MATCH_AFTER_MS`; 3 of 257 person messages on one computer, 2026-12-05, where other hooks on the event ran long). There a message of 150 characters or more that was not pasted and reaches the hook within 15 s of the session's turn end is left out, and a message the person queued while the agent worked has that shape (2 of 2 queued messages reached the hook under 5 s after the turn end). Whether a client with no log queues messages, and how often a late message is also long, is not measured. | A person sends a long follow-up while the agent works, in a session with no log or whose message Copilot writes late: the prompt is not stored, no screen shows it and no tip follows it. |
| P-51 | DC-186, DC-190 | The real recordings are ten cuts of one computer's Copilot logs (2026-12-05, cleaned there by `evals/capture/tools/survey.py`): eight from after AIQ stored its first prompt, which go through every reader, and two from before it (`before_aiq`), which only the history import reads. No Claude Code log is recorded: one computer's Claude Code transcripts were only counted (2026-12-05, `survey.py claude`, 123 transcripts, row P-52). No real log holds rule FAST's shape (0 of 273 turns a person's message opens), a core restart or records out of order, and a message sent into a running turn is in one cut from after AIQ (`evals/capture/recordings/copilot/real-7`). Where a log does not record its hooks, the replay takes the hook's time from a measured window (`hook_windows_ms` in `evals/capture/fields.json`); no real cut needs it today. Sessions of sub-agents, rule AGENT and the text the analysis is sent are outside the replay. | A tool writes a turn another way than the recordings say: the replay passes on a shape no tool writes, and the real shape is proven by nothing. |
| P-52 | DC-190 | A person's message handed to a running Claude Code turn is read by the fields Claude Code 2.1.337's code writes for it (`origin.kind = "human"`). No real transcript holds one: on the laptop (2026-12-05, 123 transcripts) all 180 such messages were Claude's relays, task notices or its own notes. That the prompt hook runs for such a message is read from the same code and from one laptop turn (2026-11-09). How many of the person's turn ends a relay or a task notice set aside before DC-190 has no count. After a core restart in the middle of a turn, the hook's copy of a message handed to that turn can still take the running turn's record, since the records already matched are kept in memory only (`rc_matched`). | Claude Code writes the person's mid-turn message with other fields: it is read as unmarked, so it counts outside a Projects session and is left out inside one. The core restarts during a turn and a relay is handed to that turn within a minute of the turn's record: the relay counts as the person's. |
| P-53 | DC-191 | A Copilot sub-agent session already open when AIQ is updated was stored as the person's before rule NOLOG; Home leaves it out once its first turn end reads `no_log`, but until then it can show on the Right now card. | AIQ updates while a `/fleet` run is going: its sub-agents may show as open tasks for one turn. |
| P-54 | DC-192 | The history readers (`projects::TranscriptTurns`, `copilot_log::LogTurns`) apply what the live core decides from a turn's own record and its words. What only the live core knows is not applied to history: rule AGENT (a session that another session the store holds started), a project message a later session was handed again (counted once live), and rule FAST (a log read whole names each turn's writer, so it never runs there). A session imported before a folder was counted ("Count this folder") is read again only when it was set aside. | A history holds a sub-agent session whose brief names its parent's session, or a project message handed to two sessions: the import counts it as the person's. |
| P-57 | DC-198 | AIQ home's open still does one job the core never does: connecting a tool installed after setup (`connect_new_tools`, `aiq install --new --yes`). A computer whose person never opens Home never connects Copilot or Claude Code installed later. | A person installs a second AI tool after setup and works without opening AIQ home: that tool's prompts are not collected. |
| P-58 | DC-201 | Not yet seen on the laptop: that a core a Claude desktop app prompt starts through Explorer runs outside the Claude app (its "core started" line says `app_package=none`). AIQ home started from inside an app package still starts the core directly (`autostart::spawn_core`). | The next laptop core started by a Claude app prompt logs a Claude `app_package`, or a Claude app update closes the core again. |
| P-59 | DC-202 | Two rung rules wait for a prompt change. Directed and Delegated are told apart by the model's F4 and F13, which it answers alike in 87 of 96 recorded answers; 7 of 10 golden cases labelled Directed are placed Delegated. And "not checked" is one answer, so a "no" that only means no check was visible fails a rung at 0.6: the review asks for three answers (shown checked, shown used unchecked, not shown) and to count only "shown used unchecked". Both need new recordings from a signed-in computer. | A person whose work is Directed is shown Delegated and coached toward Orchestrated, or a task is dropped to Assisted for a check AIQ could not see. |
| P-60 | DC-203 | The milestone replay still compares tasks read under different rules: r4, r5 and j10 were read into the last 60 days only, so a kind whose work never changed can show a move across the line where the re-read stopped. The hold rule and the dated record keep such a move from being backdated or said on one day's luck, but a move that holds 10 days across that line is still awarded. Carrying the rule versions on each task and never comparing across them is not built. | AIQ changes how it reads a kind of task and re-reads only the newest tasks: that kind can show "moved up" with no change in the work. |
| P-62 | DC-208 | The sync folder is plain JSON and never pruned: 47.4 MB on the laptop after 20 days, where the design expected about 0.2 MB a day. A computer that joins late reads every file from the first. | A long-used computer's disk fills, or a computer that joins after months takes hours to catch up. |
| P-64 | DC-220 | A status-line refresh after a turn end can still rebuild the coaching cache itself (the milestone note reads it), 1.5 to 4.7 s on the writer: about 12 times in two days on the laptop, and once (1,818 ms) in the first timing lines. Fixing it changes when a milestone note is said. | A milestone lands while Copilot runs: the line stays the last one for a few seconds and the hooks spool. |
| P-65 | DC-223 | That SJZWD's parent session ran on sub-agents' notices after 12-25 03:50Z is read from the laptop's synced rows and the code, not from the Devbox (its own log is out of reach). After the release, the laptop's `agent_activity` rows from a Devbox `/fleet` run will show it. A turn the agent runs on its own with no notice at all (a long autopilot turn, W9KK9 from 12-23) still ends the task at `RUNNING_TURN_MAX_MS`. | A Devbox run shows "nothing in progress" again with no `agent_activity` rows from that computer. |
| P-67 | DC-224 | That Remote Desktop's drive link answers a listing about one file per trip is inferred from the laptop's file times (the passes grew after DC-195 took the per-file lookups out), not timed on a Devbox, whose log the laptop cannot read; nothing on the laptop shows a Devbox's pass time. After the release, the Devboxes' change files should reach the laptop about a minute apart while they work. | A Devbox's files still arrive many minutes apart with sync.listed 0 on its passes: the cost is elsewhere. |

---

### DC-001 — A classification rule that compares against its own earlier outputs drifts
- **Signature:** a detector keeps a window of "what the request looks like" and adds every accepted item to
  it, including items accepted for a *different* reason (here: a cue-only "try again" joined the word window,
  so the next "try again" matched it as *similar* and scored 1.0 instead of 0.5).
- **Why it survives:** happy-path tests use content prompts only; the mixed case looks plausible in review.
- **Instances:** 2026-10-31, `aiq-domain::reprompt` (first implementation).
- **Sweep:** other windows in the domain: none (Task grouping uses only timestamps).
- **Control:** automated test `observe_cue_only_run_scores_half` (seen red), plus mutation testing on
  `aiq-domain` with 0 survivors. Rung: automated control.

### DC-002 — A test harness ignores pipe semantics, so a correct early exit looks like a failure (or a flake)
- **Signature:** the child stops reading stdin at a cap and exits; the parent's `write_all` races it and gets
  `EPIPE`, sometimes. In production the host (Claude Code) is the writer and may log or surface the error.
- **Why it survives:** passes when the child is slower than the writer, so the first few runs are green.
- **Instances:** 2026-10-31, `e2e_random_bytes_never_print_always_exit_zero` (passed 3 runs, failed 6/6 later).
- **Sweep:** the hook is the only reader with a cap.
- **Control:** the hook drains stdin up to 16 MB after its 256 KB cap (`hook::MAX_DRAIN`); the e2e test writes
  300 KB and unwraps the write, so a regression fails deterministically. Every e2e change is run at least 8×.

### DC-003 — "Reset at midnight" rules that key on the current date re-open budgets when the clock moves back
- **Signature:** a cap counted as "deliveries whose local date equals today" (or an "effective day") lets the
  clock or time zone move backwards and grant a fresh budget, or count deliveries against a day they are not
  stamped with.
- **Why it survives:** example tests move time forward only.
- **Instances:** 2026-10-31, caught in reasoning before code during `/implement` (first candidate rule allowed
  unbounded deliveries while the clock was behind).
- **Control:** single definition `aiq_domain::clock::deliveries_counted_today` (local day ≥ today) and the
  property test `cap_never_exceeded_for_any_clock_moves`; the store returns raw (utc, offset) pairs so no
  second definition exists in SQL.

### DC-004 — A detached child inherits the parent's stdio pipes on Windows, so the host never sees EOF
- **Signature:** a short-lived process (the hook) starts a long-lived one (the core) with null stdio, but
  Windows `CreateProcess` with handle inheritance passes every inheritable handle, including the hook's own
  stdout/stderr pipes from its host. The host's read never ends while the core lives.
- **Why it survives:** Linux closes nothing it doesn't need to (fds 0–2 are replaced by `/dev/null`), so the
  Linux suite is green; the Windows spike's harness did not read the hook's stdout to EOF.
- **Instances:** 2026-10-31, PR #9 Windows CI: `e2e_core_down_prompt_starts_core_once_core_survives_and_drains_spool`
  hung until the 40-minute job timeout.
- **Sweep:** `spawn::core_detached` is the only place AIQ starts a long-lived process (hook and CLI share it).
- **Control:** `core_detached` clears `HANDLE_FLAG_INHERIT` on the std handles before spawning; the e2e test
  reads the hook's stdout to EOF on the Windows CI job, so a regression hangs and fails the job (timeout
  lowered to 25 minutes).

### DC-005 — An address derived from process environment instead of the value passed in
- **Signature:** `Paths::pipe_name` read `AIQ_HOME` from the environment, while every other path came from
  the `Paths` value. A caller holding a `Paths` for another directory reached a different pipe.
- **Why it survives:** on Linux the socket is a file inside the `Paths` directory, so the bug exists only on
  Windows.
- **Instances:** 2026-10-31, PR #9 Windows CI: `e2e_wrong_token_frame_closed_nothing_stored` (NotFound).
- **Control:** the pipe name is a hash of `Paths::runtime`; the e2e test builds `Paths::at(dir)` with no
  environment override, so a regression fails on the Windows job.

### DC-006 — A restore point taken from a state the tool itself already changed
- **Signature:** `aiq install` took a fresh backup on every run. Run again after the binary moved, the
  "backup" held the first install's AIQ hooks, and `uninstall` restored it byte for byte, leaving hooks
  that point at the old path while printing "Removed AIQ's hooks."
- **Why it survives:** every test installed once from one binary. Reinstalling from a new path only
  happens on a real machine, when a build moves out of a temp folder.
- **Instances:** 2026-11-01, Windows laptop check: hooks installed from `%TEMP%\aiq-pr9\...`, and the
  plan to move them to `%LOCALAPPDATA%\AIQ\bin` exposed it. Found in review before it ran.
- **Sweep:** the only other restore point is the spool drain, which renames the file aside and never
  restores it. No other instance.
- **Control:** reinstall over an untouched install keeps the first record's backup; uninstall never
  restores a backup that still holds AIQ entries and strips instead. Tests:
  `e2e_reinstall_from_moved_binary_then_uninstall_restores_original` and
  `e2e_reinstall_after_edit_then_uninstall_strips_all_aiq` (both red without the fix).

### DC-007 — A per-user path that the OS silently virtualizes for some callers
- **Signature:** AIQ's Windows home was `%LOCALAPPDATA%\AIQ`. Hooks started by the Claude desktop app
  (a packaged MSIX app) had those writes redirected to a private copy; hooks started from a terminal used
  the real folder. Same path string, so the same pipe name, but two tokens: terminal hooks were refused
  with `AIQ-API-AUTH` and their events spooled where no core drained them.
- **Why it survives:** every test sets `AIQ_HOME`, and CI never runs a hook from inside a packaged app.
  The path looks identical from both sides; only the file contents differ.
- **Instances:** 2026-11-01, Imran's laptop: core started from the desktop app's Code session; terminal
  `claude` test produced 8 refused connections and no card. Same root cause hid a copied `aiq.exe` earlier.
- **Sweep:** every default path AIQ derives (`Paths::from_env`, install's backup and record, the copy of
  the binary). Settings live in `%USERPROFILE%\.claude`, which is not redirected. No other AppData use.
- **Control:** the Windows default is `%USERPROFILE%\.aiq` via `windows_home`; unit test
  `windows_home_is_in_the_profile_not_appdata` and Windows-only `windows_default_paths_use_the_profile_home`.
  `aiq status` names the home and explains an `AIQ-API-AUTH` count, so a split is visible, not silent.

### DC-008 — Non-ASCII in the CLI's own output turns to mojibake in Windows PowerShell 5.1
- **Signature:** `aiq judge --check-report` printed "52–79%"; Imran's PowerShell 5.1 showed "52ΓÇô79%".
  The binary writes UTF-8, and the console decodes it with the OEM code page. The program can't choose that page.
- **Why it survives:** Linux CI and the cloud terminal are UTF-8, and tests compare Rust strings, never
  what a Windows console shows.
- **Instances:** 2026-11-02, laptop accuracy-check run (en dash in every interval). Sweep found the same in
  `aiq --help` (em dash), the tip feedback line (middle dot) and the judge's consent text (arrows).
- **Sweep:** every non-test, non-comment line of `crates/aiq/src/*.rs` and `aiq-domain/src/check.rs`.
  Tip lines rendered by Claude Code or Copilot are not in scope: those hosts render UTF-8.
- **Control:** `crates/aiq/tests/ascii_output.rs` fails on any non-ASCII character in that code. It was
  seen failing red on the old help text.
- **Recurrence note (2026-12-04):** `aiq typed-check` printed U+2026 after each opening. The control read each file
  only up to its first test module, and this line sits below it (DC-177). Fixed: three plain dots, and the scan
  reads the whole file.

### DC-009 — A comparison between two answer vocabularies that can never match
- **Signature:** the accuracy check compared the judge's stored job `unclassified` with the grader's
  `other`. These are two names for "no pack job", so every no-job task counted as a miss: job agreement was
  20 of 30, but it was 30 of 30 wherever the vocabularies overlapped.
- **Why it survives:** the unit tests built both sides from the same vocabulary. Only real data has
  stored `unclassified` rows.
- **Instances:** 2026-11-02, run 01a19ca2 on Imran's laptop.
- **Sweep:** the judge's eval (`judge.rs`, which maps `unclassified` to `other`) already did this. The
  check's `judge_view` did not. No other place compares stored judgments with a model answer.
- **Control:** `judge_view` maps the stored value. Domain test
  `no_job_agrees_with_other_and_records_what_the_grader_picked` and the `judge_view` asserts in
  `an_earlier_versions_analysis_stays_only_with_a_kind_on_todays_list` cover it, and the report prints what the
  second reader said for no-job tasks.

### DC-010 — An `Option` serialised to JSON loses the difference between "absent" and "null"
- **Signature:** `FeatureRecord.experimental_before` is `Some(Null)` for "the key was absent" and `None` for
  "AIQ did not change it". serde writes both as `null` and reads `null` back as `None`, so after a Copilot
  install on settings without `experimental`, uninstall left `experimental: true` switched on.
- **Why it survives:** the in-memory round-trip test passes; only the path through the record file loses it,
  and the e2e tests started from settings that already had `experimental`.
- **Instances:** 2026-11-02, `aiq install|uninstall copilot` (found in PR #26, carried to current main).
- **Sweep:** other `Option<Value>` / `Option<Option<_>>` fields written to disk: none (`grep Option<Value>`
  in `crates/`: only this one).
- **Control:** the record file now carries `experimental_absent`; unit test
  `feature_record_keeps_absent_through_its_file`. Records written before the fix read as before, so they
  never remove a setting AIQ did not add. Rung: automated control.

### DC-011 — A liveness signal written once and read as "still alive"
- **Signature:** `judge.lock` was written when a run started and never touched again; the run was taken for
  dead once the file was 30 minutes old. With the judge cap raised to 500 a day, runs went longer, the core's
  kicker started a second and third `aiq judge --auto`, each deleted the "stale" lock, and the first run's
  Drop then deleted the second's. 114 tasks were judged twice (measured from judge.log, 2026-11-02).
- **Why it survives:** runs were short while the cap was 50–100; no test held a lock past its stale age.
- **Instances:** 2026-11-02, `judge.rs` `Lock` and `start_background`.
- **Sweep:** other cross-process locks: `core.lock` already uses an OS lock (`File::try_lock`);
  `core-start.lock` likewise (paths.rs). No other file-age liveness check in `crates/` (`grep modified()`:
  only import's source mtime, which is change detection, not liveness).
- **Control:** the judge lock is now an OS lock released by the OS when the run ends or dies, the pattern
  `core.lock` uses. Test `one_run_holds_the_lock_however_long_it_runs_and_frees_it_when_it_ends` ages the
  file an hour and still sees the run hold it. A killed run's leftovers in `judge-work` (prompt text) are
  swept when the next run takes the lock (`sweep_removes_what_an_interrupted_call_left_and_respects_keep`).

### DC-012 — A "subset" rate counted on a wider base than the rate it narrows
- **Signature:** the check report printed kind 14 of 17 and "confident judgments only" kind 14 of 18. A
  subset can't have the larger base. Kind was counted only where the job matched; confident kind also
  counted confident tasks whose job differed, as kind misses.
- **Why it survives:** each count had its own `if`, and the unit test had no confident task with a job miss.
  It shows only when two numbers from the same report are read side by side.
- **Instances:** 2026-11-02, check run 01a19ce8 (`check::agreement`).
- **Sweep:** the other subset pairs in `agreement`: confident job / job and confident rung / rung use the
  same condition plus `!uncertain` (fine). `by_kind` counts every task where the judge named a kind,
  including job misses, on purpose: it answers "when the judge says this kind, how often is it right", not
  "where the job matched".
- **Control:** confident kind now uses the same condition as kind. Test
  `confident_kind_uses_the_same_denominator_as_kind` asserts confident n is never above kind n. Rung:
  automated control.

### DC-013 — A test fixture copied from rendered output instead of the file's bytes
- **Signature:** PR #73 taught `aiq status` to read the laptop swapper's `swapped aiq.exe` lines, and its
  test passed, but on the laptop the line still said "no upgrade recorded". The test line came from the
  console paste; the real file is UTF-16 LE with a BOM (Windows PowerShell 5.1 `Tee-Object -Append`), and
  `read_to_string` rejected it, which `.ok()` turned into "not recorded".
- **Why it survives:** a terminal shows UTF-16 and UTF-8 the same, and the degrade-to-"not recorded" rule
  hides the read error.
- **Instances:** 2026-11-02, `cli.rs` status reading `bin\upgrade-log.txt` (measured on the laptop: starts
  FF FE, 66,974 of 134,022 bytes zero).
- **Sweep:** other files AIQ reads that PowerShell writes: the release `upgrade.ps1` writes its log with
  `Add-Content` (ANSI code page; its lines are ASCII, so read as UTF-8) and `update.json` with
  `Set-Content -Encoding UTF8` (a BOM, already stripped by `update::strip_bom`). `hook-timings` is AIQ's own.
- **Control:** `decode_log` reads UTF-16 LE/BE and UTF-8 with or without a BOM. Test
  `upgrade_logs_are_read_in_the_encodings_powershell_writes` builds the bytes PowerShell writes. Rule: a
  parser of a file another program writes is tested on that program's bytes, not on a pasted line.

### DC-014 — The first key of a JSON map taken as the one that matters
- **Signature:** a sealed `claude -p --model sonnet` judge call recorded its model as `claude-haiku-5-5`.
  Claude Code adds a small helper call on another model, so `modelUsage` lists two models, and
  `serde_json`'s map sorts keys, so `keys().next()` named the helper.
- **Why it survives:** with one model in the map the first key is right; a short probe call lists one model,
  only a real judge-sized call lists two. Nothing reads the recorded model back against the setting.
- **Instances:** 2026-11-03, found by the first `aiq judge --eval` run in the cloud (report showed
  claude-haiku-5-5; replayed by hand: haiku 19 output tokens $0.0001, sonnet 77 tokens $0.017).
  `judge.rs` Claude path, and the same code on Copilot's `modelMetrics`.
- **Sweep:** `grep -rn "keys().next()" crates`: the two judge sites only.
- **Control:** `main_model` picks the entry that cost most, else wrote most; test
  `the_judge_model_is_the_one_that_did_the_work_not_the_first_key`. Copilot's entry shape is not recorded,
  so there it still keeps the first key (marked `assume:` in the code). `open(P-1)` Rule: never read meaning
  from a JSON map's key order.

### DC-015 — A fact the judge always hedges, read as unknown, demotes the rungs it should support
- **Signature:** golden g1 cases h02, h11, h20: every run said F6 (output checked) yes at 0.5 to 0.55, under
  the 0.6 fact bar, so F6 was unknown; Directed and Delegated both need F6, so one unsure fact took a
  Directed or Delegated task to Assisted and Uncertain.
- **Why it survives:** one bar for every model fact (D10) hides that some facts sit partly off the transcript,
  where an honest model hedges. Unit tests build facts at 0.9; nothing scored placement against expected
  rungs until the judge eval (PR #90).
- **Instances:** 2026-11-03, `aiq judge --eval` replay: rung exact 20/32; 3 of the 12 rung misses were this.
- **Sweep:** replay table of every case's facts vs expected rung: h06 is the same shape at 0.4 (left alone,
  under the hedged bar); no other fact sat yes at 0.5 to 0.6 on a demoted case.
- **Control:** rubric r2 `hedged_review` (F6 yes in every run at 0.5 or more plus a re-prompt in the log);
  test `a_hedged_yes_on_output_checked_counts_when_the_person_came_back_after_the_output`; the replay gate
  pins h02, h11, h20 placements. Rule: a guardrail's fact bar is tuned per fact from eval data, and a lower
  bar needs a log fact to corroborate it.

### DC-016 — Background work scheduled only on idle, starved by steady traffic
- **Signature:** `e2e_copilot_tip_in_chat_off_leaves_it_to_the_status_line` failed once on the Windows
  runner: one prompt's 20 ms send missed, the hook spooled it, and the core drains the spool only when its
  command channel stays idle for 30 s. The test polls `aiq status` every 10 ms, so the idle tick never fired
  and the prompt never arrived within the 10 s wait.
- **Why it survives:** the idle tick looks like "every 30 s", and on a quiet laptop it is. Only steady traffic
  (a poller, a busy session, a test) shows it is "30 s after the last command". A spool is rare, so the gap
  only shows on a slow shared runner.
- **Instances:** 2026-11-03, Windows CI, found by the Copilot capture thread (passed on re-run).
- **Sweep:** `grep -n "recv_timeout(TICK)" crates`: the writer loop is the only idle-scheduled work; its tick
  also prunes and expires stale cards (harmless to delay; left on the tick then). Since then a stale tip is also
  expired wherever a tip is decided or handed over (the callers of `Service::expire_stale`); the prune is still on
  the tick alone.
- **Control:** the writer loop drains a non-empty spool before any command; test
  `e2e_spooled_frame_goes_in_at_the_next_command_not_the_idle_tick` (red without the fix). Rule: work that
  must happen soon is triggered by the event that makes it needed, never only by an idle timeout.

### DC-017 — A desktop app that any launcher can open twice
- **Signature:** 2026-11-03 02:11Z, two AIQ home windows open on the owner's laptop; he started neither the
  second nor (knowingly) the first. Each launch of `aiq-home.exe` opened its own window, with its own reads
  of the store and its own update button.
- **Why it survives:** several launchers start AIQ home (install.ps1 first run, upgrade.ps1 `-Relaunch`
  three times, the Start-menu shortcut, dev swap scripts) and each is right on its own. Nothing owned "is one
  already open?", and a single tester rarely double-launches.
- **Instances:** 2026-11-03, laptop, after the 21st dev build install (launcher of the second still being
  traced on the laptop).
- **Sweep:** `grep -rn "aiq-home.exe" packaging crates apps`: every launcher above goes through the exe, so one
  guard in the exe covers them all.
- **Control:** `tauri-plugin-single-instance`, registered first in `main()`: a second launch shows the open
  window and exits, and the open window writes `second_launch cwd=...` to home.log. Test
  `single_instance_guard_is_the_first_plugin`; CI's Windows job launches the exe twice and fails on two
  processes. Rule: a per-user desktop app enforces one instance in the exe, never in each launcher.

### DC-018 — One record reached by two capture paths, counted once per path
- **Signature:** 2026-11-03, Imran's store: a session captured live by the hooks (`event`) and again by
  `aiq import` (`import_event`) showed as two tasks, prompts 2–3 s apart. Both copies were judged (two premium
  requests) and sometimes got different kinds. Measured read-only: 7 sessions held both ways, 805 tasks where
  there were 785; 10 sessions' tasks judged twice.
- **Why it survives:** each path is right on its own and keys its rows its own way (`event_id` vs
  `import:<tool>:<session>:<seq>`), so no key collides. The overlap only exists once a person both runs the
  hooks and imports history, and VS Code's live surface (`vscode`) differs from the file's tool
  (`copilot-cli`), so even a session-id join by surface misses it.
- **Instances:** 2026-11-02 reinstall + import (noted then; fixed by this entry's control); measured 2026-11-03
  by the intent-sessions thread.
- **Sweep:** every reader of `import_event`/`import_session` (`grep -rn "FROM import_" crates`): only the task
  list builds tasks; the judge, task detail and kind label read prompts by the task list's member ids. Data-tab
  counts (`imported_sessions`, `imported_events`) count stored rows, which is what they say.
- **Control:** the task list joins the copies (`crates/aiq-home/src/twins.rs`): same session id across the
  tool family, twins (within 30 s with the same text, or within 3 s) are one prompt, the rest are the union. Tests
  `a_session_captured_live_and_imported_is_one_task` and
  `a_session_held_live_and_imported_is_judged_once_with_every_prompt` (red without the fix). Rule: when a
  second capture path writes the same thing, the one read model that builds the unit joins the paths before
  counting; never count per path.

### DC-019 — A device fact that under-reads, labelled "trust this over the text", overrules what the text shows
- **Signature:** golden g1 h16, h17, a04, r03: the agent ran `lychee` + `markdownlint`, `scripts/check_brief.py`,
  `scripts/verify_refresh.py`, `scripts/rerun.sh <test>`. The check detector knew none of them, so the envelope
  said "checks run by: nobody". GPT Sol trusted it (as told), set F6 no at 0.86 to 0.98 and placed rung 1.
- **Why it survives:** the detector is an allow-list tested on the commands its author thought of; Claude Sonnet
  weighed the quoted commands and hid the gap, so only a second model exposed it. The spec's F3 already named
  linters and evals.
- **Instances:** 2026-11-03, Copilot eval on the laptop (68 premium requests): 4 of 6 rung misses.
- **Sweep:** every command in golden g1 (`jq` over `steps[].command`): r04's `pre-commit run` was missed too
  (added); r02's `sha256sum -c` is still not a check (left: the model placed r02 right from the text). Same class
  elsewhere: any log fact rendered as trusted (`agent edited files`, `sub-agents`, `spec named`) is an allow-list
  too. `open(P-2)`
- **Control:** fact set fs2 (linters, script names, test-name arguments); test
  `checks_are_read_as_command_lines_not_substrings` holds the four g1 commands and six near-misses; the Copilot
  eval runs on both providers before a fact-set change ships. Rule: a "trusted" device fact must say what it
  could not see, or be tested against every command in the golden set.

### DC-020 — A device fact read from turns AIQ never recorded, shown as "no"
- **Signature:** 78 of 541 judgments on Imran's store (2026-11-03) were made with no agent actions in any turn,
  and the envelope said "agent edited files: no, checks run by: nobody (trust these over the quoted text)". The
  log path treated a turn with no stop row, or a live prompt with no match in the transcript, the same as a turn
  the agent spent doing nothing.
- **Why it survives:** `None` (not recorded) and "read, no tool calls" collapsed into one value; a single
  `actions_known` flag per task hid per-turn gaps; the golden set always has every turn recorded.
- **Instances:** 2 imported tasks with no stop rows and 2 live tasks with no matching transcript prompt among
  the 78 (measured read-only on the laptop, `docs/investigations/no-actions/`). The other 74 really had no tool
  calls inside their prompts' windows, except 2 prompts below.
- **Sweep:** the Copilot import reader closes a turn at the first `assistant.turn_end`; 2 prompts lost 248 tool
  calls that came after it, and 1 prompt's 314 sub-agent calls (and its `subagent.started`) are not counted.
  Same family (an under-read stated as fact); its own change, not this one. `closed(DC-021)`
- **Control:** fact set fs3: `log_facts` keeps a yes seen in recorded turns and makes every no unknown when a turn
  is not recorded; the envelope says "not recorded" and how many prompts. Tests
  `a_turn_not_recorded_makes_a_no_unknown_and_never_none`,
  `the_envelope_says_not_recorded_never_none_for_turns_aiq_did_not_record`,
  `an_imported_turn_without_a_stop_row_is_not_recorded_and_one_with_an_empty_stop_is_none`. Rule: a device
  fact is a no only when every input it covers was read.

### DC-021 — A reader that ends a turn at an event the tool writes more than once per turn
- **Signature:** the Copilot import reader closed a prompt's turn at the first main-line `assistant.turn_end`.
  Copilot writes one after each model round, so every tool call after the first round was dropped until the next
  prompt. Measured 2026-11-03 on Imran's store (DC-020's sweep): 2 prompts lost 248 tool calls.
- **Why it survives:** the fixture wrote one `turn_end` per prompt, the shape its author expected; the live reader
  resets at each prompt and never read `turn_end`, so the two paths disagreed silently. And a reader fix alone
  reaches nothing already imported: unchanged files are never read again.
- **Instances:** `read_copilot` since `aiq import` was built; also the judge's live-task path, which reads the
  same function.
- **Sweep:** every reader that ends a unit on a tool's marker (`grep -rn "turn_end\|turn_start" crates`): only
  `read_copilot`. Claude's reader ends at the next prompt or end of file, as does the live reader.
- **Control:** a turn runs to the next prompt or the end of the file; test
  `copilot_reader_keeps_every_round_of_a_prompt_past_its_first_turn_end` (several rounds, a sub-agent's own
  turn end, red on the old reader). `COPILOT_READER` is stored in the settings: a run with a different version
  reads every Copilot session again once (`a_new_copilot_reader_reads_unchanged_sessions_again_once`). Rule: a
  turn ends where the person acts, never at a marker the tool may repeat; any change to what a reader stores
  raises its reader version.

### DC-022 — A tip handed over on a deadline the hook has already passed, recorded as shown
- **Signature:** `e2e_claude_code_card_then_copilot_run_held_by_quiet_period` failed once on the Windows runner
  (PR #112, 2026-11-03): the Claude Code Stop hook printed no card. Reproduced on a loaded 4-core Linux box
  (suite run 150 times beside 16 busy loops): 16 runs missed the card at the first turn end. Hook outcome
  `no-card` 13 (the core's 30 ms window had passed; the card stayed show-ready) and `stop-timeout` 3 (the hook's
  55 ms wait ran out). In 1 of those 3 the core had already recorded the card as shown: the tip was lost, but it
  still counts against the daily cap and starts the quiet period. With the test fixed to retry a safe miss, 10
  of a further 150 loaded runs hit the lost case.
- **Why it survives:** the hook and the core each keep their own clock. The core starts its 30 ms when it reads
  the frame; the hook starts its 55 ms before it connects. A slow connect or a slow reply moves the core's window
  past the hook's deadline, and nothing tells the core the hook gave up. On a quiet laptop both finish in a few
  ms. The tests asserted the card at the first turn end, a timing property, so a safe miss and a lost card
  failed the same way.
- **Instances:** the Claude Code Stop hook and the Copilot CLI agentStop hook (same `TakeCard` path). For
  Copilot CLI the status line still shows a card marked shown, so a lost chat line is softer there.
- **Sweep:** every hook-side wait on a core reply (`grep -n "ipc::request(" crates/aiq/src`): only `TakeCard`
  records state when it replies; ingests send no reply; status-line `TipLine` is the same shape but a missed
  refresh is retried by Copilot about once a second (handled in DC-016's test).
- **Control (tests):** `Env::stop_until_card` in `crates/aiq/tests/e2e_copilot.rs` ends the turn again after a
  miss, as the product does, and fails if a miss left the card anything but show-ready; its failure message
  carries `aiq status` and `hook-timings.log`, so the next CI failure names the hook outcome. A lost card still
  fails.
  Sweep miss (2026-11-08, Windows CI on PR #203): `e2e_reword_three_times_one_card_second_run_held` in
  `crates/aiq/tests/e2e.rs` and `e2e_no_color_card_is_plain_text` still asserted the card at the first Claude Code Stop; that file now has
  its own `Env::stop_until_card`, used by both. Sweep: `grep -n 'expect("a card' crates/aiq/tests`.
- **Control (product):** a tip handed to a turn-end hook is held in the core (`Service::hand_over`) and counts as
  shown only when the hook sends `Shown` after printing it (`card_shown`). A hook that never confirms within
  `HANDOVER_CONFIRM_MS` (5 s), or whose reply the core could not pass back (`hand_back`), leaves the tip ready for
  the next turn end, counted as `AIQ-CARD-UNCONFIRMED`. While a tip is being printed, it counts as shown for the
  budget, both at hand-out and at the decision. No store change. Tests: `a_tip_the_hook_never_confirms_is_ready_
  again_and_never_counted` and three others in `crates/aiq-core/tests/service.rs`;
  `e2e_a_tip_no_hook_says_it_printed_is_not_counted_and_comes_back` (red on the old code). Measured with
  `loaded-repro.sh`, 150 loaded runs: 0 lost tips (was 10). Card-printing Stop hook, 40 unloaded runs: p95
  1.43 ms before, 1.78 ms after. Rule: a hand-over across two processes is complete only when the receiver says
  so; a sender's own record of "sent" is a reservation.

### DC-023 — An unauthenticated GitHub API call on the product's normal path, sharing a per-address limit
- **Signature:** 2026-11-04 00:13Z, Imran's laptop: `aiq update --now` reported "check failed (403) Forbidden".
  Measured by the alpha thread: `api.github.com` answered 403 with `X-RateLimit-Limit 60`, `X-RateLimit-Remaining
  0`, reset 00:58:43Z, for the laptop's address; the repo is public and its release downloads worked. The 60
  unauthenticated calls an hour are counted per public address, so everyone behind one office NAT shares them.
- **Why it survives:** on a home connection or a CI runner the limit is never near, so every test passed. The
  failure needs many people on one address, which no test had.
- **Instances:** `packaging/windows/upgrade.ps1` `Latest-Release` (the only `api.github.com` call in the repo:
  checked with `grep -rn api.github.com` over `*.rs *.ts *.tsx *.ps1 *.yml`). The core and AIQ home start this
  script and make no GitHub call of their own.
- **Control (product):** the tag comes from the `github.com/<repo>/releases/latest` redirect (HEAD, 302 to
  `.../releases/tag/<tag>`) and the assets from `releases/download/<tag>/`, neither under the API limit; the API
  is asked only when the redirect names no tag. A 403/429 from the API records `retry_at` (from
  `X-RateLimit-Reset` or `Retry-After`) and the core checks again then, not in an hour or a day
  (`check_due`, `kick_sleep`).
- **Control (tests):** `packaging/windows/tests/upgrade-network.ps1` on the Windows runner (release.yml) runs the
  script against a local stand-in: redirect path makes no API call; no tag falls back to the API; a rate-limited
  API leaves `retry_at` at the reset. `a_rate_limited_check_waits_for_the_reset_not_the_hour` and
  `the_kicker_wakes_a_minute_after_a_reset_that_comes_before_the_hour` in `crates/aiq-core/src/update.rs`.
- **Rule:** a call the product makes by itself on every install never uses an unauthenticated API with a
  per-address quota when an unmetered route exists; if it must, it reads the quota headers and waits for the reset.

### DC-024 — A second install path that leaves the first path's pending state behind
- **Signature:** 2026-11-04, Imran's laptop: 0.1.1's `aiq update --now` staged 0.1.2 (update.json `state
  waiting`, `staged aiq-0.1.2-windows-x64.zip`, `blocked AIQ home is open`). He then installed 0.1.2 with
  install.cmd. update.json still said waiting, so `aiq update` offered 0.1.2 "when AIQ is idle" and auto-update
  could swap 0.1.2 in over itself.
- **Why it survives:** install.ps1 and upgrade.ps1 both put exes in `.aiq\bin`, but only upgrade.ps1 knew about
  update.json. Each path's tests started from a clean state.
- **Control (product):** install.ps1 drops `available`/`staged`/`blocked`, sets `state current` and removes
  `.aiq\update` when the waiting release is this version or older (`AIQ-INSTALL-CLEARED-WAITING` in
  upgrade-log.txt); a newer waiting release stays.
- **Control (tests):** release.yml step "install.ps1 drops a waiting update of the same version, keeps a newer
  one" on the Windows runner.
- **Rule:** every path that changes the installed version reconciles the state the other paths keep about it.
- **Recurrence (2026-11-04 04:17:03Z, laptop):** before #120 shipped, Home still offered the stale 0.1.2 and
  Imran's **Install now** ran `upgrade.ps1 -Apply` on it: a same-for-same swap that overwrote the `.old` copies
  (the way back to 0.1.1 was lost). A second path, same class: `-Apply` trusted `state waiting` without checking
  the installed version. **Control:** `-Apply` drops a staged release that is not newer than the installed one
  (`AIQ-UPDATE-NOT-NEWER`) before anything is stopped; `-Check`'s up-to-date branch also clears `staged` and
  `blocked`. Test: release.yml auto-update step, "a waiting release that is not newer is dropped" (the `.old`
  copy's hash must not change).

### DC-025 — A process stopped to replace its exe and never started again
- **Signature:** 2026-11-04 04:17:03Z, laptop: `upgrade.ps1 -Apply` (Home's Install now) stopped `aiq.exe` and
  `aiq-home.exe`, swapped, and relaunched only Home (`-Relaunch`). home.log showed `core=false` until a hook
  started the core at 04:22:53Z; Home said "AIQ isn't running" for almost six minutes.
- **Why it survives:** the CI smoke test checked the exes and update.json after the swap, never what was
  running. A hook restarts the core sooner or later, so it looks like a delay, not a fault.
- **Control (product):** `Stop-Aiq` records whether an `aiq.exe` was running; `-Apply` (success and put-back
  paths) and `-Rollback` start `aiq core` hidden again when one was (`AIQ-UPDATE-CORE`). A second core exits at
  once (`CORE_ALREADY_RUNNING`). `Stop-Aiq` now waits for the processes to end before the swap.
- **Control (tests):** release.yml auto-update step starts a core before the idle apply and fails unless an
  `aiq.exe core` from the bin folder is running afterwards.
- **Rule:** whatever an update stops, it starts again, and the test asserts the running set, not only the files.

### DC-026 — One log, two writers, two caps
- **Signature:** 2026-11-04, laptop on 0.1.2: `hook-timings.log` was 15.5 KB / 323 lines, oldest line 2026-11-03
  14:17Z, though the hooks' cap is 128 KiB. The Copilot CLI status-line command appends to the same file with its
  own 32 KiB cap, so `bounded_append` emptied the hooks' log every time it passed 32 KiB. The hook-budget window
  (runs since the last upgrade) lost its runs each time.
- **Why it survives:** each writer is right on its own; the cap is an argument at every call site, and no test
  reads two writers together. A plain truncate also empties the log at every fill, so a short log looks normal.
- **Control (product):** `hook::append_timing` is the only writer of the timing log (hooks and status line);
  a full log rotates to `hook-timings.1.log` (`paths::rotating_append`) and `aiq status` reads both.
- **Control (tests):** `hook::tests::the_timing_log_has_one_writer` fails when another file names the timing log
  and appends (red on the old statusline.rs); `paths::tests::rotating_append_keeps_the_previous_fill`.
- **Sweep:** `judge.log` and `label.log` have several writers, all with their file's one `LOG_MAX`; `hook-errors.log`
  has one writer.
- **Rule:** a shared file has one writer function that owns its cap; callers pass only the line.

### DC-027 — A gate figure that applies an older, coarser rule than the product view it measures
- **Signature:** 2026-11-04, laptop on 0.1.2: 34 hook runs since the install, `aiq status` said "no hook runs since
  then yet" for G1. The figure left out every run in a set-aside folder (7 Copilot runs in foresight, template
  rule), while since PR #87 the task list counts a person's session there (two or more prompts).
- **Why it survives:** PR #87 changed the task list and the judge; the hook figures read the same folder list
  through a separate path (`split_hook_runs`) that nobody re-read. The figure was empty, not wrong-looking.
- **Control (product):** the timing log carries a session tag (`s=`, a hash, never the id); `cli::SetAside` splits
  folders like the task list: `projects` and `aiq-check` leave out every run, other set-aside folders leave out
  only runs whose session has fewer than two prompt runs.
- **Control (tests):** `cli::tests::hook_budget_counts_a_persons_session_in_a_template_folder_like_tasks_do`
  (shaped like the laptop: foresight, the AIQ repo, an aiq-check folder, a pre-0.1.4 line, an automated run).
- **Sweep:** other readers of the folder list: `aiq status`'s folder listing (display only) and `aiq_home::tasks`
  (already per session). None else.
- **Rule:** when a set-aside rule changes, grep every reader of the folder list, not only the one in the change.

### DC-028 — A tool counted as installed because a folder with its name exists
- **Signature:** 2026-11-05, an alpha user on 0.1.4 who never installed Claude Code: setup said "Claude Code ·
  connected". `tools::found_at` set `present` when `~/.claude` existed, so first-run setup ran
  `aiq install claude-code --yes`, created `~/.claude/settings.json` with AIQ's hooks, and "connected" (hooks in the
  file) was then true of a tool that isn't there. Reproduced in a container: an empty `~/.claude` and no `claude`
  program → `aiq install --yes` wrote the file. What created that user's folder is not known (skills, CLAUDE.md or
  another tool's Claude support all can).
- **Why it survives:** on every developer machine the folder and the tool go together, and the tests built a
  "present" tool by making its folder, so the proxy was never tested against the thing it stood for.
- **Control (product):** Claude Code counts as installed only when its `claude` program is on PATH or in its own
  install folder (`~/.local/bin`, `<config>/local`), or its config folder holds session transcripts (`projects/<x>`).
  Setup, Settings and the side panel say "connected" only for hooked **and** installed; hooks without the tool are
  "not installed" and can be removed. `aiq install --new` (core start, Home open) connects a tool installed after
  setup once; tools already seen (so one the person disconnected) are left alone (`tools-seen.json`).
- **Control (tests):** `tools::tests::a_bare_claude_folder_is_not_claude_code` ;
  `e2e_install_with_no_tool_connects_every_tool_found_and_names_the_undo` (bare folder → nothing written; red on 0.1.4, as the container repro showed);
  `e2e_hooks_left_in_a_claude_folder_without_claude_code_are_not_called_connected`;
  `e2e_install_new_connects_a_tool_installed_after_setup_once`; Home e2e "a tool that isn't installed says so".
- **Sweep:** Copilot still counts as present when `~/.copilot` exists; Copilot CLI and VS Code agent mode both
  create it and both read the hook file AIQ writes there, so the folder is the right signal (assume: no other tool
  creates `~/.copilot`; if one does, the same symptom appears for Copilot). `open(P-3)` `import` and `judge` read
  tool folders only to find transcripts, so a bare folder gives them nothing to do.
- **Rule:** detect a tool by the tool (its program or the files only it writes), never by a folder others can make.

### DC-029 — Background work whose start, progress and failure reason never reach the screen
- **Signature:** 2026-11-05, first outside user on 0.1.4 (Copilot only, 221 imported tasks). Home said "Not judged
  yet" and "AIQ judges your finished tasks in the background" with no progress, no "nothing to do", and no reason.
  Read from the code: analysis ran only from the core's kicker, the core started only from a hook (so nothing ran
  until the first prompt after setup), and a missing or signed-out Copilot CLI was written to `judge.log` only.
- **Why it survives:** every piece was correct on its own (cap, back-off, lock, failure outcome in `judge_call`);
  no view read them together, and the developer's laptop always had a running core and a signed-in tool.
- **Control (product):** `aiq_home::Analysis` (state, waiting, analyzed, today, daily, finish day, blocked tool and
  why) read from the same task list as the chart and from each provider's newest call; Home's card and Getting
  started read only it. Home starts `aiq judge --auto` itself when work waits and no call ran for 10 minutes.
- **Control (tests):** `aiq_home::analysis_tests` (fresh install, used-up share, signed-out tool, give-up, off and
  paused) and the e2e "first-run analysis" test (working, today done, blocked with its one action).
- **Sweep:** other background work with a silent failure: the kind label (`kind_label` calls, shown in Settings),
  the update check (`check_error` shown in Settings > Updates). Both already surface a reason.
- **Rule:** background work ships with a state the person can see: what it is doing, how far, what (if anything)
  they must do, and why it stopped.

### DC-030 — A coverage test that checks a step has some move, not that each failing fact has one
- **Signature:** 2026-11-05, Imran asked how users move from Directed to Delegated. Reading `rung::delegated` against
  the pack showed a doc written in the chat, or a doc, question or run steered one step at a time (F12), had no
  next step, so its kind read "AIQ isn't sure yet". 11 job × step × fact gaps in all (docs F1/F12/F3, questions
  F12/F3, runs F12/F3, every job F9).
- **Why it survives:** `bundled_moves_…` asserted only that each job had *a* move at steps 1 to 3. One move per
  step passed while the other facts of that step's guardrail had none, and step 4 had no check at all.
- **Control (tests):** `pack::tests::every_guardrail_fact_a_job_can_fail_has_a_move` fails each fact the next
  rung's guardrail reads, for each job and step 1 to 4, on a task that can sit at that step, and asserts a move
  of that step and job names it. Red on bundled-8 with the 11 gaps; green on bundled-9.
- **Sweep:** the guardrails are the only source of moves (`coach::moves_for`), so the test covers every way a
  move is chosen. F9 is unknown until it is read from the log, so the Factory step is on hold (DC-196).
  `open(P-39)`
- **Rule:** test coverage against the rule's own inputs (each fact it reads), never against a count per group.

### DC-031 — A usage guard that runs after the paid work it guards
- **Signature:** 2026-11-05, one-call study: `aiq analyze --eval --runs 8 --cases … --record f` made 272 Claude
  calls ($4.51), then printed "--record needs every case (drop --cases)" and threw the answers away. The check sat
  after the run loop, next to the write it protects.
- **Why it survives:** the guard is correct and tested by reading the code; nobody runs the bad flag mix, so the
  cost of checking late is never seen.
- **Control:** `parse_opts` refuses `--record` with `--cases` before any call;
  `judge_eval::tests::record_with_cases_is_refused_before_any_call`.
- **Sweep:** no other flag check sits after the paid loop in `judge_eval.rs` (read). `aiq label --eval` and
  `aiq analyze --check` were read on 2026-12-05: `check_cli` refuses a bad `--sample`, `--kind` or `--job`,
  `eval_cli` a bad `--only` and `golden_cli` a bad `--with`, each before any call, and none checks a flag after its
  calls. One sibling is open: the path after `--record` is first used after the paid calls, in `aiq analyze --eval`
  and in `aiq label --eval --golden`. A path that cannot be written loses the answers, and `aiq analyze --eval`
  still exits 0. `open(P-4)`
- **Rule:** validate every argument before the first paid or slow call, never beside the step that uses it.

### DC-032 — An accessibility check that reads colours while a theme change is still fading in
- **Signature:** 2026-11-05, PR #150 CI: "coaching: every page … (dark)" failed once with a color-contrast hit on
  the Settings nav link (`#5cc8c2` on `#ffffff`, 2:1), then passed on a re-run. The e2e `open()` set `data-theme`
  after load and ran axe at once; nav links and buttons fade their background over 100 ms, so axe sometimes read the
  new dark ink on the old light background. Reproduced 5 of 60 runs locally; real dark contrast is fine.
- **Why it survives:** most runs finish the fade before axe reads, so it looks like a one-off flake and a re-run
  turns it green.
- **Control:** `tests/e2e.mjs` `settle()` waits for every running animation and transition to finish after a theme
  switch (in `open()` and the Theme test) before axe runs: 0 of 60 locally, e2e 67/67 three times.
- **Sweep:** `open()` is the only place a test changes `data-theme`. The Theme test's switch by click ran axe
  straight after it, so it now settles too. No other test changes theme mid-page (`emulateMedia` in the Theme test
  runs no axe after it).
- **Rule:** after any change that restyles the page, wait for transitions to finish before measuring colours.

### DC-033 — A best-effort step after the real work, with no error handling, in a script that stops on any error
- **Signature:** 2026-11-05 23:22Z, Imran's laptop, Update from 0.1.7 to 0.1.8: the swap worked, then Microsoft
  Defender's ASR rule C1DB55AB (event 1121, set by IT) refused upgrade.ps1's start of the new `aiq.exe` and
  `aiq-home.exe`. `Start-Core` caught its error; the `-Relaunch` `Start-Process` had no `try`, so under
  `$ErrorActionPreference = 'Stop'` it ended the script with no log line. AIQ home stayed closed.
- **Why it survives:** CI never passed `-Relaunch` and Windows never refused a start on the runner, so the
  unguarded line only ran on the person's machine, and only failed there when Defender stepped in.
- **Sweep:** `Start-Process` in packaging/windows: upgrade.ps1's five `-Relaunch` lines (now `Start-Home`) and its
  core start; install.ps1 lines 137–138 start the import and AIQ home as the last step of a manual install the
  person watches, so an error there is shown to them; left as is. `closed(DC-170)`
- **Control (product):** `Start-Again` in upgrade.ps1: never throws, tries again after 1, 2, 4 and 8 s, skips a
  process already up, tries AIQ home through Explorer, and logs one `AIQ-UPDATE-CORE` / `AIQ-UPDATE-HOME` line for
  every outcome.
- **Control (tests):** release.yml auto-update step runs `-Apply -Relaunch -FailLaunches 2` (core started on the
  third try, AIQ home reopened) and `-Rollback -Relaunch -FailLaunches 99` with a hook-like core start (no second
  core; AIQ home refusal logged; exit 0).
- **Rule:** a step that runs after the work is done (restart, reopen, tidy-up) is guarded and logged on every
  path; its failure must never hide the work's outcome or end the script silently.
- **Recurrence (2026-11-07, release build of 0.1.15, main 9cfa689):** `Log`'s own `Add-Content` threw "Stream was
  not readable" right after "Rolled back to AIQ" (the test's stand-in hook was reading the log), and the rollback
  exited non-zero. Same class: the log write is best-effort too. **Control:** `Log` tries 5 times, 100 ms apart, and
  never throws; release.yml runs a `-Apply` with the log held open and wants exit 0. install.ps1's two log lines are
  left: the person watches that run. `closed(DC-051)`

### DC-034 — A send that gives up on a timer and drops the frame without knowing whether it went out
- **Signature:** 2026-11-08, Imran's laptop on 0.1.18: a Copilot CLI prompt (04:20:57Z) and a Claude Code prompt
  (03:28:10Z) had no stop event stored, and `aiq status` showed `AIQ-HOOK-STOP-TIMEOUT` 11 with Stop 7 and
  agentStop 15 runs in 24 h. The Stop hook waits 55 ms for connect, write and the core's reply on a helper
  thread. On a timeout it counted the code and returned; the process then exited and ended the helper thread.
  If that thread was still connecting or writing, the turn end never reached the core and was not spooled.
  The Right-now card and live trend then saw the agent as still busy.
- **Why it survives:** on Linux CI a local-socket connect and write finish in microseconds, so the timeout only
  fires after the frame is written; the lost case needs a slow Windows pipe connect (peer check, Defender, a
  loaded machine). The timeout and the "frame stored" cases shared one outcome label, so the log could not
  tell them apart.
- **Sweep:** every `ipc::request` caller in crates/aiq: the prompt and Copilot ingest paths already spool on any
  error, timeout included (a duplicate is ignored by event id); `Shown` counts `AIQ-HOOK-SHOWN-UNSENT` and the
  tip stays deliverable; only the Stop path dropped the frame. Core side: `dispatch` drops a `TakeCard` when its
  1024-deep channel is full, with no counter; noted, not changed (never seen full). `open(P-5)`
- **Control (product):** `ipc::request_tracked` reports whether the whole frame was written. On a timeout the
  hook spools an unwritten stop (`stop-timeout-spooled`) and keeps `stop-timeout` for a written one, so the
  timing log now measures which case happens.
- **Control (tests):** `ipc::tests::request_tracked_*` (no core: not written; late reply: written and read by the
  core); `hook::tests::a_timed_out_stop_that_never_left_goes_to_the_spool`.
- **Rule:** a sender that gives up on a timer must know whether its message left. If it may not have, keep it
  (spool, retry) before the process ends; an idempotent receiver makes keeping it safe.

### DC-035 — A rule that settles later than the first event it governs, which was already acted on
- **Signature:** 2026-11-08 03:28Z, Imran's laptop: one of Claude's own Remote Control sessions. At its first
  prompt rule RC read the transcript head and found it not yet written (`rc.check projects=false
  settled=false`), so the prompt was stored as the person's. At 03:31Z the head settled as Projects and every
  later event was set aside. The first prompt stayed behind as a one-prompt task with no turn end. Measured
  over 30 days: 6 of 9 Claude Code sessions were such one-prompt, no-stop tasks, and all 6 were analysed
  (14 analysis rows, 12 uncertain).
- **Why it survives:** the re-read on later events (from the 11-02 fix) only governs events after it settles;
  nothing looked back at what was recorded before. Tests used a missing transcript and expected the prompt
  stored at once, which was the defect.
- **Sweep:** the other live gates (`guard` H ≥ 2, folder rules, AIQ check folders) decide from data present at
  the first prompt and already hold a first prompt back (`held`) when unsure; rule RC was the only gate that
  recorded while undecided.
- **Control (product):** `Service::rc_held`: a Claude Code prompt that arrives while rule RC is unsettled
  waits in memory; the session's next event that is not held (its Stop at the latest) records it first, unless
  the head then shows a Projects session, which drops it. Held events are not counted as set aside.
- **Control (tests):** `an_unwritten_transcript_head_is_read_again_until_it_settles_rule_rc` (Projects
  session: 0 prompts kept; terminal session: the prompt is recorded at its Stop, before the stop); e2e
  harness writes a real terminal transcript head.
- **Rule:** a rule that may settle after the first event must not let that event through while undecided:
  hold it until the rule decides, with a bounded release.

### DC-036 — A self-check that switches a feature off and, by doing so, stops measuring itself
(DC-035 is PR #181.)
- **Signature:** 2026-11-08, Imran's laptop, measured read-only. The kind-label self-check reached 6 right of 10
  on 2026-11-04 16:02Z and fell under the 8-in-10 bar. From then on the core asked for no labels, so no new
  label was ever checked, and the check could not recover. Word matching found a kind for 4 tasks in a week,
  so no tip was decided on any surface for four days across 91 coachable prompts. The switch-off logged
  nothing, because the warning fired only when words and labels were both off. The count was all-time, so old
  misses and labels from an older prompt or model would have held the tips forever.
- **Why it survives:** the unit test asserted the behaviour itself ("labels 7 of 10: AIQ stops asking"). No test
  asked whether the check could ever turn the feature back on, and no signal showed that tips had stopped.
- **Sweep:** the word-guess self-check had the same shape (`guess` was only computed while words were on): fixed
  the same way. Home Settings computed one check over words and labels together while the core kept two: now
  both use `check_guesses` per method. The accuracy pause (K6b) reads separate `aiq analyze --check` runs that
  keep running while it pauses, so it does not have this shape. `judge.rs` N3 is an all-time report line, not a
  switch: left as is. `accepted(a report line, not a switch)`
- **Control (product):** while a check holds tips, the core still makes and stores word guesses and still asks for
  labels; only the tip is held. The hold is logged once per core run (`AIQ-COACH-GUESS-LOW`, with the counts).
  `check_guesses` counts only the newest `2 × guess_check_min` checked guesses.
- **Control (tests):** `next_rung::labels_have_their_own_self_check_hold_tips_below_eight_in_ten_and_keep_being_checked`
  (still asks, stores the label, shows no tip, and label tips return after ten newer right labels);
  `next_rung::self_check_holds_tips_at_seven_of_ten_keeps_guessing_and_on_brings_them_back`;
  `coach::tests::self_check_counts_only_the_newest_twenty_so_old_misses_leave`.
- **Rule:** a guard that switches something off must keep measuring the thing it guards, so it can switch it back
  on, and it must say when it switches. A test for such a guard proves the way back, not only the switch-off.

### DC-037 — A stop in the product that only a log line can see
- **Signature:** 2026-11-04 16:02Z to 11-08, Imran's laptop. No tip was decided on any surface for four days (see
  DC-036). Every number that would have shown it existed in the store or the log, but nothing put "tasks in,
  tips out" side by side, so nobody saw it until a person asked why tips had stopped. Of 20 new tasks that reached
  the tip step since 11-04, 15 ended with no kind; that count had to be rebuilt by hand from log lines.
- **Why it survives:** each hold is correct on its own and is unit-tested on its own (cap, quiet, cooldown, accuracy
  pause, self-check). No test or surface asks the end-to-end question: of the tasks that could have had a tip,
  how many did, and where did the rest stop?
- **Sweep:** next-step tips had eleven silent exits (no word match, label failed / unsure / late / never back, label
  or words held, kind held by its state, tips off, a late first prompt). Reprompt tips record a card decision for
  every outcome, so they were already countable. Ready tips that expire were countable (`card_decision`
  `expired`) but shown nowhere.
- **Control (product):** store v11 `tip_path`: every exit of the path writes its step. `aiq status` and Home count new
  tasks → kind known → tip ready → shown → opened, with every reason, and name any working day with no tip shown.
- **Control (tests):** `next_rung::every_new_task_ends_its_tip_path_at_a_counted_step`,
  `next_rung::held_self_checks_are_counted_as_their_own_steps`,
  `next_rung::status_carries_the_funnel_and_a_dry_working_day_warns`,
  `service::a_rescued_first_prompt_is_counted_on_the_tip_path`, `funnel::tests::*` (every step and hold reason has
  words, dry-day rules), the Home e2e "tip funnel" tests.
- **Rule:** a feature whose job is to act on a moment counts, per period, the moments it saw and the ones it acted
  on, and each way a moment was passed over gets its own code. A new early return without a step is a defect.

### DC-038 — A test reads, at one instant, a value the product is allowed to reach later or more than once
- **Signature:** 2026-11-08, two CI flakes. (1) Windows rust job on #185: `e2e_a_tip_no_hook_says_it_printed_is_not_counted_and_comes_back`
  found `AIQ-CARD-UNCONFIRMED 2`, expected 1. The test retries the turn end because a loaded runner can miss the
  hook's 30 ms + 35 ms wait (STOP_WAIT_MS, ADR-0005), but a retry whose hook gave up after the core took the tip
  is a real hand-over and is counted too (`hand_back` or expiry). (2) Linux ui job on main 69ad8fe: the tour test
  read focus the moment `#tourhd` existed; the tour moves focus to Next one animation frame later, by design
  (tour.tsx, so a closing palette can't take focus back), and focus was still on the page.
- **Why it survives:** both pass on a fast machine every time; the window is a frame or a few ms wide, so a local
  run never sees it. The product behaviour is right in both: the tip is not lost (it is ready again), and focus
  does land on Next.
- **Sweep:** e2e.rs asserts `AIQ-CARD-UNCONFIRMED` only here; e2e_copilot.rs already bounds its retries
  (`stop_until_card`). Home's other `requestAnimationFrame` focus moves (App.tsx end of tour, Projects, Data) are
  read with `waitForFunction` or not read right after; the skip-link focus read is native, not deferred.
- **Second instance (2026-12-05, Windows rust job on #372; the same shape on main on 2026-11-14):** the same
  test found `AIQ-CARD-UNCONFIRMED 2` with "missed retries 0". The first control read the hooks' outcomes in
  `hook-timings.log` and allowed one more per retry that ended `stop-timeout`, `card-unprinted` or `card-unsent`.
  There is one more way to miss, and the hook cannot see it: the core's dispatcher waits `wait_ms` (30 ms) for
  the writer and then answers "no tip", while the writer, which read the request as fresh just inside that time,
  has taken the tip and hands it back (`hand_back`, counted). That hook's outcome is a plain `no-card` (32 ms and
  38 ms in the two logs, beside 2 ms for a `no-card` the writer answered). The product is right here too: the tip
  is ready again and prints at the next turn end. The list of ways to miss had to be complete and was not; it was
  read from the consumer's record (what each hook saw), not from a record of the thing counted (a hand-over).
- **Sweep (second instance):** no other test takes an allowance from the hooks' outcomes: `stop_until_card`
  (e2e.rs, e2e_copilot.rs) asserts `show-ready` after every miss and only prints the outcomes; the other exact
  counts of a core code in those files (`AIQ-HOOK-FOREIGN-HOST 1`, `AIQ-API-AUTH 1`) follow one step that is
  never retried.
- **Control (tests):** the unconfirmed count is bounded by the hand-overs the core logged (`handed_over` in
  `aiq.log`, written by the one function that starts a hand-over): at least 1 (the gone hook) and at most the
  hand-overs nobody confirmed, because a hand-over ends confirmed, counted unconfirmed, or still inside its five
  seconds. Shown on demand with a planted 40 ms delay in the writer: the old bound fails with the CI message
  (`Stop 33460 no-card`, "unconfirmed 2, missed retries 0") and the new one passes; with a planted double count
  the new one fails ("unconfirmed 2, hand-overs 2"). The tour test waits up to 2 s for focus on Next before
  asserting it.
- **Rule:** when the product defers a step (a frame, a retry, a window) the test waits for that step with a bound,
  and when a test retries, its exact counts allow what each retry may legitimately add, read from the product's
  own record of the retry, never a looser guess. *(Sharpened by the second instance:)* that record is the
  product's record of the thing counted, where one exists, not a list of the ways its consumer can miss it: a
  list has to be complete, a record does not.

### DC-039 — A classifier scored against a different question than the one it is asked
- **Signature:** 2026-11-08, Imran's laptop: the kind label reads only a task's first prompt; its self-check
  scores it against the analysis of the whole task. 6 of 10 right, so label tips stopped on 11-04 for 4 days.
  The offline check before launch (11-03) gave 11 of 12 because it was scored on a different sample, and
  nothing re-ran it. Most misses were problem reports labelled `troubleshoot` whose task went on to a fix.
- **Why it survives:** the label is right about the prompt and wrong about the task, so reading the prompt
  never shows the bug; only the score against later outcomes does, and no test held that score.
- **Sweep:** other first-prompt decisions checked against the whole task: the word guess (4 of 4, too few to
  say) and the Right-now card (reads the live session, not checked against analysis). `closed(DC-171)` Copilot
  labels used Copilot's own model pick when no model was set while analysis used AIQ's default: fixed
  (`copilot_models`).
- **Control (product):** `label::EARN_JOBS` (a question label coaches only once its own labels cleared the bar; its
  first form, a list named NOT_COACHED, kept troubleshoot labels from coaching); labels use the analysis models.
- **Control (tests):** `label_replay_gate` (synthetic set, prompt pinned by `PROMPT_VERSION` and text, 8-in-10
  floor, coverage floor, injection), `measured_labels_clear_the_bar` (real measured labels, no text),
  `accept_needs_a_pack_job_at_its_bar_and_keeps_the_kind_only_when_sure`; `aiq label --eval` exits 3 under the bar.
- **Rule:** when a model predicts something checked later against a fuller reading, measure it against that
  reading on real data before it acts, keep the measurement as a replayed fixture, and fail CI when it drops.
- **Recurrence (same day):** the first fix (troubleshoot labels only) was chosen on 10 confident labels and
  read 8 of 10; 60 fresh tasks gave 13 of 29. A rule fitted and scored on the same small sample is a guess.
  Control: `measured.json` now holds both runs (78 rows), so a rule must clear the bar on data it was not
  fitted to; any later rule change adds a fresh laptop run to it before merging.

### DC-040 — A deferred action waits for a condition the person may never reach, and nothing escalates
- **Signature:** 2026-11-08, laptop: the updater installs only "when AIQ is idle", and idle required AIQ home to be
  closed. Imran keeps Home open (PID 44988 since 04:09:55Z), so 0.1.19, 0.1.20 and 0.1.21 were each downloaded and
  replaced in turn over about 3 hours and none installed; 0.1.18 still ran at 07:04Z. `blocked` said "AIQ home is
  open" the whole time; the box offered Update, which was not pressed. A second instance on the same path: a run
  that AIQ home closed itself for exited without reopening Home when another update run held `update.lock`.
- **Why it survives:** every test opens or closes Home on purpose, so "Home stays open for days" is never a case;
  each part is correct alone (the script must not swap exes under a running Home), and the waiting state looks
  like progress (a download, a box, a log line) while nothing ever completes.
- **Sweep:** other waits on a person's state: tips (30-min quiet, cap; already counted by the tip funnel, DC-037),
  the analysis queue (paused shows why and how many wait), Copilot turn end on an open permission prompt (stop
  events thread; a missed confirm keeps the tip, no loss). The update path was the only one with no way forward
  but the person's press. Every exit of upgrade.ps1 after AIQ home closed itself now reaches `Start-Home`.
- **Control (tests):** `update::tests::home_installs_a_waiting_update_when_away_only_under_auto_and_not_every_minute`,
  `an_away_install_records_its_try_and_the_next_open_is_minimised_once`, `updateNow.test.ts` awayInstallDue, the Home
  e2e away-install case (fake clock), release.yml smoke "lock held: AIQ home opened again".
- **Rule:** an action deferred until "the person is not using X" names the longest it may wait and what makes it
  happen then (here: 10 minutes in the background), and every exit of a step that closed something the person had
  open puts it back.

### DC-041 — A freshly installed, unsigned exe started by a script host on a machine with Defender's ransomware rule
- **Signature:** 2026-11-07/08: Windows showed "Risky action blocked … Use advanced protection against ransomware …
  cmd.exe … .aiq\bin\aiq.exe" to an alpha user, and Imran's laptop logged event 1121 (rule C1DB55AB) 17 times for
  AIQ's exes since 11-05: every one a start by cmd.exe or powershell.exe within about an hour of an update.
- **Why it survives:** CI runners and home PCs do not run that IT-set rule, and the block needs a file only minutes
  old. Each release writes new exes, so the window reopens on every update.
- **Sweep:** every place AIQ starts its own exe from a script host: upgrade.ps1 (core and AIQ home after a swap:
  PR #170 starts them through Explorer first), the Copilot status line (cmd.exe; this fix), install.ps1's last
  step (starts the import and AIQ home while the person watches; left `closed(DC-170)`). Hooks are started by the tools directly;
  the tip pop-up starts powershell.exe itself, not an AIQ exe.
- **Control (product):** `aiq-statusline.exe`, the same file across releases (U5n); upgrade.ps1 starts through
  Explorer (U5m).
- **Control (tests):** release.yml reuses the previous release's `aiq-statusline.exe` while its version is
  unchanged and fails when `crates/aiq-statusline` changed without a version bump;
  `crates/aiq/tests/statusline_contract.rs` fails if its paths or request differ from the core's.
- **Rule:** on Windows, an AIQ exe that a script host starts again and again must be a file that does not change
  with every release; anything else starts AIQ directly or through Explorer.


### DC-042 — A one-shot decision made from the first input, never revisited when a better input arrives
- **Signature:** 2026-11-08, Imran's laptop: a VS Code task opened with a 15-character prompt. Its kind label came
  back at 0.78 / 0.74, under the 0.8 bar, so the task ended at `label_unsure` and got no tip, although the next
  prompts of the same task said plainly what it was. The tip path read only the first prompt of a task.
- **Why it survives:** each step is right on its own input (a vague prompt should not be labelled with
  confidence), and every test fed a first prompt that already named the task. No test opened a task with
  "hi".
- **Sweep:** other first-prompt-only decisions: the word guess (runs once at the first prompt; a sure word guess
  needs no retry, and an unmatched one falls to the label, which now retries); the Right-now card (reads the live
  session each time, not one-shot); the label's question rule (`NOT_COACHED` then, `EARN_JOBS` today; a sure
  answer, not a vague one: left).
- **Control (product):** one second label try per task from the next prompt with at least 4 content words
  (`RETRY_MIN_WORDS`), at most two labels per task (`MAX_LABELS_PER_TASK`), counted as funnel step `label_retry`.
- **Control (tests):** `next_rung::a_hi_then_a_real_ask_labels_the_real_ask_once_and_the_tip_shows` (one tip, one
  decision, no third label), `next_rung::a_real_ask_sent_before_the_first_label_is_back_is_labelled_when_it_comes_back_unsure`,
  `next_rung::the_second_try_is_the_last_and_a_sure_first_label_never_retries`,
  `label::tests::a_second_try_labels_the_later_prompt_once_and_never_a_third_time`.
- **Rule:** a decision that may be made only once per item, from the item's first input, says what happens when
  that input is too thin to decide on, and gives the next input one bounded chance before the item is passed over.

### DC-043 — A rule that sets aside a whole unit because of a marker that is true of only some of its parts
- **Signature:** 2026-11-08 22:59Z, Imran's laptop, measured read-only. Home's Right now card read "Nothing in
  progress" and "Claude Code last activity Yesterday" while he typed to Claude Code all evening, on the laptop and
  from the phone app. Hooks ran (153 runs that day, all sent); the core set every event aside as rule RC
  (`event set aside reason=projects`). Since 11-03, 268 of 269 Claude Code prompts were set aside. Rule RC tested
  one marker on the session's head (the desktop app's `turnOrigin=system` record), and every desktop session has
  it. In the Thatcher session, 33 of 40 typed records were his own (`turnOrigin=human`, `projectsUserTurn=true`;
  29 from the laptop, 4 from iOS) and 7 were relayed briefs. Across his transcripts, 191 of 192 of his typed turns
  carried the marker.
- **Why it survives:** the rule was measured on 14 Projects sessions against terminal and headless ones, never
  against a desktop session typed by hand. Tests fed a head marker and no typed records, so "the whole session is
  Claude's" was the expected result. The card took its last-activity time from counted events only, so it called a
  busy tool idle and never showed the loss.
- **Sweep:** import's rule RC (`import::automated`, `"RC"`) still sets aside a whole imported session: same shape,
  not changed here (past sessions only; a follow-up). `open(P-6)` The folder rules (`template`, `burst`, `folder`) set aside a
  folder, but H ≥ 2 keeps a session where a person sends a second prompt, and the card now names their activity.
  The `aiq-check` rule is folder-only on purpose (AIQ's own test folders).
- **Control (product):** rule RC decides per turn. A prompt counts when its own transcript record is the person's
  (`projects::turn_at`, `is_own`); a relayed or peer record does not; a prompt whose record is not written yet waits
  and is decided at the next event (its Stop at the latest). A Stop goes with its turn's prompt. The core notes each
  tool's newest set-aside activity (`aside.<surface>`), and the card shows it as "automated, not counted" with the
  reason, so set-aside work is never shown as idle. `rc.turn` log lines give the per-turn verdict and read time.
- **Control (tests):** `a_persons_own_turns_in_a_remote_control_session_count_and_relayed_ones_do_not` (red on main:
  0 of 1 kept), `projects::tests::a_persons_typed_turn_is_told_from_a_relayed_one_by_its_own_record`,
  `set_aside_activity_reaches_the_card`, `rightnow.test.ts` set-aside case, e2e "a tool whose newest activity was set
  aside says so".
- **Sweep, second pass (2026-11-09, 829 transcripts):** sessions with no Projects marker were never read per turn,
  so 1 scheduled run (`turnOrigin=scheduled`, `scheduled-trigger`) and 14 desktop-app turns (`turnOrigin=sdk`) were
  counted as the person's. The per-turn rule now runs in every Claude Code session: only `turnOrigin=human` counts
  (reason `not-typed` otherwise). A missing record outside Projects sessions still counts after 10 s or at the Stop,
  so a slow write never loses a person's turn. Held prompts are re-read every 300 ms (`held_wait`, `recheck_held`):
  on 0.1.27 the first read missed the record 2 of 2 times. Nothing alarmed while 269 prompts were left out over five
  days: `aside.<surface>` now carries today's left-out count, and Home's card (every state) and `aiq status` say so
  when at least 10 and 90% of a tool's prompts today were left out (`AsideNow::mostly_left_out`).
- **Sweep, third pass (2026-11-09 14:12Z, laptop on 0.1.29):** a relayed brief queued during a busy turn ran the
  prompt hook but wrote no record of its own. `turn_at` took the newest typed record, which was Imran's record from
  the turn before, so the brief counted as his task. Each record now matches one prompt: the core keeps the records
  a session's recent prompts matched (`rc_matched`, out-of-order safe), and a record stamped before the hook wins
  over a later one (the core can read the transcript after the next turn is written). Test: step 5 of
  `a_persons_own_turns_in_a_remote_control_session_count_and_relayed_ones_do_not` (red on main: 4 kept, not 3) and
  the `taken` / "core read late" cases in `projects::tests`.
- **Sweep, fourth pass (2026-11-09 20:46Z, 848 transcripts):** a Remote Control session started later is handed an
  older project message again, as a person record (`turnOrigin=human`, `projectsUserTurn`). 3 pairs, always across
  sessions, up to 6.5 h apart and across a core update; one message gave 4 counted turns. No structured field links the
  two records (`turnAttributionKey` and `promptId` are each record's own); the only shared value is the wake envelope's
  `<message id="cmsg_…">`. `textNotTyped` is no signal: a genuine typed Projects turn carries it too. Each project
  message now counts once (`projects::delivered_id`, hashes kept in the `rc.delivered` setting, so a restart keeps
  them; a replay of the same event is not a second delivery). A held prompt past `TURN_WAIT_MS` is re-read every 5 s,
  not ~3 times a second (one brief: 2,256 reads in 12 minutes). Tests:
  `a_project_message_handed_to_a_second_session_counts_once` (red with the rule off),
  `a_held_prompt_past_its_wait_is_re_read_slowly`, `projects::tests::the_delivered_message_is_the_triggering_one…`.
- **Sweep, fifth pass (2026-11-10 14:43Z, laptop on 0.1.32):** a seeded session start counted Imran's message again
  and no `rc.delivered` row was written. The envelope's attributes are `trigger, from, trust, author-id, id, sent-at,
  mention`; `delivered_id` split on `id="` and took `author-id`'s value, which is not a `cmsg_` id, so it found none.
  The tests' envelope was written by hand with `id` before `author-id`, so they passed. Control: `delivered_id` matches
  the whole attribute name, and both tests use the measured attribute order. Lesson: a parser of a measured shape is
  tested against the measured shape (attribute order included), never a hand-written one.
- **Rule:** a rule that leaves out a person's activity must decide at the grain where the marker is true (a turn, not
  a session or a surface), and every left-out activity must still show where the person looks for it, with a count
  that alarms when most of it is left out.

### DC-044 — Explanatory copy that restates a number or a list the app computes elsewhere
- **Signature:** 2026-11-08, audit of the Home tour (`apps/home/src/tour.tsx`) against 0.1.27. The "Tasks, by kind"
  step said "its 14-day trend" after #202 moved the trend to 30 days against 30; the tips step said "Up to 5 a day"
  after tips a day became a setting (5/15/30/Custom) and named only Copilot CLI and VS Code though Claude Code shows
  tips too. Home's "Automated, not counted" section (#205) had no step, and the example data had no growing habit, so
  the habit-change line and chips #202 added never appeared in the tour.
- **Why it survives:** the tour's text is a typed copy of facts that live in the read model and Settings. The tests
  checked the step count and word length, not what the words claim, and the e2e only checked that each spotlight
  found its element.
- **Sweep:** the tour's nine steps (all rewritten). Other copy that restates a window already reads it from the
  snapshot (`Tasks` header `progress_days`, Tips `daily_cap`, Home `shift_days`). Not swept: the Rung guide and the
  landing page. `open(P-7)`
- **Control:** tour bodies are functions of the snapshot; `tour.test.ts` sets odd values (47, 23, 19) and fails if
  any step types a digit or misses one, and checks the tips step names every tool that shows tips. The e2e asserts the
  example data fills what each step names (a growing habit under the ladder map and on Habits, a set-aside folder
  with Count this folder).

### DC-045 — Two timers started together on the same period race for one lock, and the loser gives up
- **Signature:** 2026-11-09 02:52:28Z, laptop on 0.1.28 with 0.1.29 waiting: AIQ home's check (`check_if_due`) and
  its away install (`install_if_away`) ran from two `setInterval`s of 60 s started in the same mount, so they fire
  within milliseconds. When a check was due the two started 18 ms apart; the check took `update.lock`, the install
  logged "Another AIQ update is running. Nothing changed.", Home reopened, and the recorded try held the next one
  back 30 minutes. Measured by the alpha thread from upgrade-log.txt and home.log.
- **Why it survives:** each path is correct alone and each test runs one of them; the lock is correct; "gave up,
  nothing changed" looks like a designed hold, and the state stays `waiting` with no error.
- **Sweep:** other paths that start upgrade.ps1: the core's kicker (`Check -Apply`, no Home involved, giving up is
  harmless: it retries hourly), Install now and Go back (Home closed itself, so they now wait for the lock too), the
  Settings check (a check: giving up is harmless). Other paired Home timers: the snapshot refresh and the
  starting-core retry only read; neither starts a run.
- **Control (tests):** `update::tests::home_minute_starts_an_away_install_or_a_check_never_both` (one minute's ask
  starts one run), `updateNow.test.ts` minuteAsk (Home sends one ask a minute), release.yml smoke
  "AIQ-UPDATE-LOCK" (an install AIQ home closed itself for waits for a held lock and goes on; one that outlasts the
  wait reopens Home).
- **Rule:** work that takes a shared lock is started from one scheduler, and a run that already closed something
  the person had open waits for the lock (bounded) rather than giving up.

### DC-046 — A funnel stage counted from a different population than the stages above it
- **Signature:** 2026-11-09, Imran's Tips page: "0 of 6 new tasks had a tip ready this week" over bars Tip ready 0,
  Shown 1. New tasks → Kind known → Tip ready counted tasks from `tip_path` (recorded only since #184, 11-08);
  Shown and Opened counted every card first decided in the 7 days. The one shown card (11-03 15:19Z, Copilot CLI)
  belonged to a task with no `tip_path` row. Measured read-only on a copy of the laptop's aiq.db.
- **Why it survives:** each count was right on its own, the code comment even said "Shown can pass Tip found", and
  the fixtures had more ready tips than shown ones, so no test saw a bar grow.
- **Sweep:** `aiq status` prints the same funnel: it now names `tip shown` (same tasks) beside the all-tips counts.
  The drought check uses deliveries on purpose (any tip shown that day clears it). The progress ladder and habit
  counts don't stack stages.
- **Control (tests):** `funnel::tests::shown_and_opened_follow_the_same_tasks_so_they_never_pass_tip_ready` (the
  laptop case), `next_rung.rs` status test (the store links a shown tip to its task through `signal`),
  `funnel.test.ts` (every bar ≤ the one above), and the e2e checks the rendered bars never grow.
- **Rule:** in a funnel, each stage is a subset of the one above, drawn from the same rows; anything else is named
  on its own line, never as a bar.

### DC-047 — One setting offered by two screens, each with its own copy of the choices
- **Signature:** 2026-11-09, Imran's screenshot of first-run setup: "How many tips a day?" offered 1 / 3 / 5 (default)
  and "At most one per session, shown when the agent pauses" after the earlier change moved Settings to
  5 / 15 / 30 / Custom (Imran, 2026-11-07). Setup and Settings each held a literal list; the specs even recorded
  the split ("1, 3 or 5 at setup; 5, 15, 30 … in Settings") instead of flagging it.
- **Why it survives:** the change was asked for on one screen, and the other screen's tests pinned the old buttons
  ("3", "5 (default)"), so they stayed green. DC-044 covered copy that restates a computed fact, not a control.
- **Sweep:** first-run setup against Settings and the core, every step. Tips step: same picker now, rules line from
  the core's budget (one a session, 30-min quiet, 72 h same tip). Tools step: Copilot CLI tips also show in the
  conversation (`copilot_tip_in_chat`, default on). Analysis step already reads `judge_daily_tasks`; Privacy and
  Your history steps match current behaviour. Specs D3 and H9 updated. Not changed: the signed-off mockup
  (`docs/mockups/aiq-home.html`), a historical record. `accepted(a signed-off mockup is a record of that day)`
- **Control:** `apps/home/src/tipsCap.tsx` is the only place the choices (`CAPS`, `MAX_CAP`) and the rules line
  (`TIP_RULES`) live; Settings and Setup both render `TipsCap`. The setup e2e asserts the setup group's buttons are
  exactly 5 / 15 / 30 / Custom, Custom sets 8, and the stale sentence is gone.
- **Rule:** a setting shown on more than one screen is one component with one list of choices; a second screen
  never types its own.

### DC-048 — A reader that renames and deletes a file another process still has open for append
- **Signature:** 2026-11-09, Windows CI on PR #219: `e2e_reword_three_times_one_card_second_run_held` stored 7 of 8
  prompts after 5 s; status showed `AIQ-HOOK-SPOOLED 1`, no "Queued while the core was down" line and no spool file.
  The hook had opened `spool.jsonl` for append; the core's drain renamed it to `spool.draining.jsonl`, read it
  (empty), and deleted it; the hook then wrote its frame into the deleted file. No bad line, no error, nothing left.
  Passed on re-run.
- **Why it survives:** each half is correct alone. Append is safe between writers, and rename-then-read is a safe
  snapshot, but only if no writer holds the file open across the rename. The window is the microseconds between
  the hook's open and its write, so it only shows on a slow shared runner. Measured on the laptop (0.1.31,
  11-03 to 11-09): 66 frames spooled, 67 lines drained, 12 of 12 timed frames drained within 13 s; none lost.
- **Sweep:** every `append(true)` and every `fs::rename` in `crates`. Only the spool is read-then-deleted; the logs
  (`logging.rs`, `paths::rotating_append`, the status-line log) rename to a kept `prev` file, so a late write lands
  in `prev` and survives. Store and judge appends are never renamed.
- **Control:** the hook writes one file per frame in `spool.d/`, under a temporary name, then renames it into
  place (`spool::append_frame`); the core takes only renamed `*.jsonl` files (`spool::take_frames`). Test
  `a_drain_between_the_hooks_open_and_write_loses_nothing` shows the old file losing the frame and the new one
  keeping it. The old single file is still drained, for frames an older hook wrote.
- **Rule:** a file that one process writes and another consumes is handed over whole by an atomic rename; the
  consumer never renames or deletes a file a writer may still hold open.

### DC-049 — A gate that needs two confidences when only one of them decides the outcome
- **Signature:** 2026-11-10, Imran: "something is clearly broken with the logic that determines when tips are
  shown." On a copy of the laptop's aiq.db, 0 of 15 new tasks since 11-08 reached a tip. 11 stopped at "label
  unsure", because the job and the kind both had to reach 0.8. Yet every habit is defined per job, so the kind only
  worded the tip. Sure jobs matched the analysis 17 of 21 times, sure jobs and kinds 9 of 13. The 2 tips that were
  ready were then dropped, because the row (gap on most tasks over 30 days) and the habit (Adopted over 14 days)
  were two definitions of whether the person already does it.
- **Why it survives:** each gate is right alone, and each was tuned on its own measured misses. The kind was in
  the row key, so it looked load-bearing. The tests pinned "both at 0.8", and no test asked what a tip needs.
- **Sweep:** every input to the tip decision against what it decides. The kind was needed for wording only, so it
  now words the tip and no longer stops it. The Adopted state of a habit now feeds the rows (`coach::adopted`),
  so the row and the live drop agree. The self-check answer key needed a sure analysis (`ANSWER_KEY_MIN`). The
  word guess keeps the kind: its neighbours are matched by kind, and the kind is its output. The accuracy pause
  keeps per-kind scopes.
- **Control (tests):** `a_sure_job_with_an_unsure_kind_still_gives_the_jobs_tip`,
  `an_adopted_habit_is_not_coached_and_the_next_move_is`,
  `a_job_row_coaches_across_kinds_too_few_to_coach_alone`, and
  `measured_labels_clear_the_bar_under_the_live_per_job_rule` (the real laptop labels).
- **Rule:** a gate holds only on the inputs its outcome depends on. One fact, such as "already does this", has one
  definition that every reader shares.


### DC-050 — A failure whose cause is written nowhere the person can hand over
- **Signature:** 2026-11-10, the devbox install: 15 of 15 new Copilot CLI tasks ended at "Kind label failed".
  `kind_label` stores only the outcome (`error`), and label.log wrote `label <task> copilot-cli error -/-` with no
  message. The tool's own words were dropped right after the call. The machine is not reachable from here, so the
  cause could not be found without asking the person to run commands.
- **Why it survives:** judge.log kept the message for analysis calls, so the gap looked closed. The label path was
  copied from the judge path without its log line. Tests checked the stored outcome, which was right.
- **Sweep:** every external call AIQ makes and where its failure text goes. Analysis calls go to judge.log (kept).
  Label calls now write `why <task> <message>` to label.log (a cause word since DC-110). Update checks keep `check_error` in the updater
  state. Hook errors go to hook-errors.log. A person can now hand all of these over in one scrubbed file
  (design diagnostics-file).
- **Control (tests):** `a_failed_call_writes_only_a_cause_word_to_label_log_and_nothing_to_the_store` and
  `a_failed_label_carries_only_its_cause_word`. The second proves the cause reaches the diagnostics file. Both were
  renamed with DC-110: the log line holds a cause word and never the tool's own words.
- **Rule:** a failure that happens on someone else's machine is recorded with its cause, and the person can hand it
  over in one step, with nothing private in it.

### DC-051 — A record writer that gives up quietly when another process holds its file
- **Signature:** 2026-11-11, the laptop's 0.1.38 install. The check (04:52:50Z), the install (04:53:53Z) and later
  checks (05:09:01Z, 05:25:01Z) wrote `update.json` but not one line to `upgrade-log.txt`. Measured on the laptop: a
  Git Bash `tail -n 0 -F` on the log (our own watcher, started 04:51:35Z) held the file; an exclusive open failed
  with "being used by another process". `upgrade.ps1`'s `Log` tried 5 times, 100 ms apart, then dropped the line
  with no trace. `install.ps1` had the opposite fault: its `Add-Content` would have thrown and ended the install
  after the exes were copied.
- **Why it survives:** "never throws" was the control for DC-033's held log (0.1.15), and it was tested: the CI
  step held the log and checked the run finished. Nothing checked that the line survived. The state file is
  written another way (temp file, then rename), so the update looked fully recorded.
- **Sweep:** every append-only record a script or AIQ writes. `upgrade.ps1` and `install.ps1` now share the rule.
  The Rust logs (`aiq.log`, `label.log`, `judge.log`, `hook-errors.log`) open with Rust's default share mode and
  are appended by AIQ only; a held file there makes the write fail into `tracing`, unmeasured (no report so far).
  `open(P-8)`
- **Control (CI, release.yml):** with the log held, the `AIQ-UPDATE-NOT-NEWER` line must be in
  `upgrade-log-held.txt` with "could not be written: <reason>"; the next run must bring it back into
  `upgrade-log.txt` and remove the held file.
- **Rule:** a record that can't be written goes somewhere with its reason, never nowhere.

### DC-052 — File times copied from a zip, which keeps them without a time zone
- **Signature:** 2026-11-11, the laptop (UTC-8): 0.1.38's files in `.aiq\bin` said modified 11:43–11:49Z, 8 h
  in the future. Measured: the release zip stores DOS times 03:43–03:49 with no zone field (build runner in
  UTC); `Expand-Archive` reads them as local time, and `Copy-Item` keeps them.
- **Why it survives:** CI runs in UTC, where the two readings agree. Nothing compared an installed file's time.
- **Sweep:** `upgrade.ps1 -Apply` and `install.ps1` copy exes, `upgrade.ps1`, `aiq.vsix` and
  `aiq-statusline.exe`; each copy now sets the file's time to the install time. The `.old` copies keep the time
  they were installed with. Nothing in AIQ reads `bin` file times (checked: no `LastWriteTime`/`modified()` on
  them).
- **Control (CI, release.yml):** after install and after `-Apply`, `aiq.exe`, `aiq-home.exe` and `upgrade.ps1`
  must carry a time between the step's start and now. The zip was built minutes earlier, so a kept zip time fails.
- **Rule:** an installer stamps what it installs; it never trusts a time an archive carried.

### DC-053 — A view gains a section and the tour's example data never fills it
- **Signature:** 2026-11-11, audit of the Home tour against 0.1.39. Habits and tips gained "Tips this week" (#216,
  #219), but the tour's example store (`seed::tour`) never seeded tip steps, so on the tour the card read "No new
  tasks this week yet" with five zero bars right above a Tip history full of tips. The milestone note (#230) was
  said nowhere in the tour, and the Milestones intro left out the typical-rung rule the core counts (`MovedUp`), the
  very kind the tour's example shows.
- **Why it survives:** DC-044's control checks what each step's words claim and that each spotlight finds its
  element. A new section on a page the tour visits is neither: nothing asserted it carried data on the example.
- **Sweep:** every empty list in the old `tour.json`: `tip_funnel` (this one), `aside` and `starting` (Right now's
  idle and starting states, which the tour's open task replaces by design), `accuracy_paused` and `droughts`
  (shown only when something is wrong). Steps 1, 7 and 9 also read on the rendered tour. Not covered: Rung guide and
  Your data, which the tour does not visit. `accepted(the tour does not visit these two pages)`
- **Control:** the tips step spotlights Tips this week, and the e2e asserts its "Why tasks had no tip" list on the
  example, so the card can't go back to empty unnoticed.
- **Rule:** a section added to a page the tour visits extends `seed::tour` in the same PR.

### DC-054 — A throttled note never fires on a path or a day its tests never reach
- **Signature:** 2026-11-11, laptop on 0.1.39. Home's Right now card said "Claude Code last activity Yesterday 21:28 ·
  automated, not counted" at 14:22 PST, though this project's Remote Control sessions ran at 16:15Z and 22:22Z.
  `setting_change` had no `aside.claude-code` row from 05:28Z to 22:24Z, and the 22:24Z row said 0 left out today.
  Two causes. (1) `note_aside` resets `at` to `i64::MIN` on a new local day, then computes `now - at`: in the release
  build that wraps negative, so the 5-minute throttle skipped every note after local midnight until the core
  restarted. (2) A relayed brief whose record lands only by its Stop is dropped in `typed_gate`'s held loop with no
  `note_aside` and no "event set aside" line, so the brief that starts each Remote Control session never moved the
  time or the count.
- **Why it survives:** the tests never crossed local midnight with a warm `aside_noted` (a debug build would have
  panicked on the overflow), and the RC tests asserted counts, not the note, on the held-at-Stop path.
- **Sweep:** every `i64::MIN` sentinel in non-test code (only `note_aside`); every place `typed_gate` decides a held
  prompt (own → ingested; unknown outside Projects → ingested as own; everything else → now noted).
- **Control:** `set_aside_activity_is_noted_for_a_brief_decided_at_its_stop_and_after_midnight` fails on either
  hole, in debug and release.
- **Rule:** a sentinel time is subtracted with `saturating_sub`; every branch that leaves an event out notes it.

### DC-055 — A tool that can't run is filed as a task failure, and the task page can't say which
- **Signature:** 2026-11-11, second install (devbox) on 0.1.39. A Copilot CLI task page said "Not analyzed yet" more
  than 3 hours after the task ended. Its diagnostics file: 0 of 214 tasks ever analyzed in 14 days; 2,100 of 2,100
  analysis calls and 60 of 60 label calls failed in about 0.1 s, each answered "GitHub Copilot CLI was not found. Run
  copilot in a terminal to install it". The `copilot` first on that PATH is a stand-in, not the CLI that fires AIQ's
  hooks. Three causes. (1) `find_exe` took the first `copilot` on PATH and never checked it ran. (2) The reply was
  filed as a plain `error`, so Home never showed "Copilot CLI not found", and each task burnt its tries and was given
  up (133 of them). (3) The back-off was indexed by failed calls, and a try makes two, so the first wait was 6 hours,
  never the designed 1. The task page showed one sentence for queued, waiting out a retry, given up and blocked.
- **Why it survives:** the laptop has one `copilot` on PATH, so every measured call ran the real CLI; the queue tests
  built one failed call per try; no test asked what the task page says for a task that isn't analyzed.
- **Sweep:** every `find_exe` caller (Claude Code `claude`: no stand-in seen, left as is `open(P-9)`; Copilot: now
  `find_copilot`); every outcome the Copilot and Claude Code providers can return (only `missing` and
  `not_signed_in` block a tool, and now neither counts against a task); every reader of the back-off and give-up rules
  (the judge queue, Home's waiting count, the task page: now one `aiq_home::retries`).
- **Control:** `a_failed_try_waits_one_hour_and_a_missing_tool_never_gives_a_task_up`,
  `a_stand_in_copilot_that_says_not_found_is_missing`, `every_copilot_is_a_candidate_and_the_first_that_works_wins`,
  `a_failed_first_try_waits_one_hour_and_the_page_says_when_and_why`, `a_missing_tool_blocks_without_counting_against_the_task`,
  and the e2e "task detail: each analysis state says where the task stands" in three themes.

### DC-056 — Locating a tool by guessing where it lives, when the tool itself tells us
- **Signature:** 2026-11-12, devbox on 0.1.42 (with DC-055's fix). Home said "Analysis can't run: Copilot CLI not
  found" while Copilot CLI ran AIQ's hooks there all day; Copilot turns also showed "AIQ found no log for it". The
  DC-055 fix searched PATH plus guessed install folders (npm, WinGet) for a `copilot` that answers `--version`; the
  real one was in none of them. Every Copilot CLI hook already runs with `COPILOT_LOADER_PID` and `COPILOT_HOOK_DIR`
  set (laptop probe 2026-11-01), naming the exact program and home that work for the person.
- **Why it survives:** the laptop's only `copilot` is first on PATH, so any search order finds it; the DC-055 fix
  was written from the diagnostics file, which recorded the failure but not where the working Copilot was.
- **Sweep:** every place AIQ locates Copilot: analysis and label calls (`find_copilot`: now the hook's program
  first), session logs (`copilot_seen::log_home` for the core), imported history (`import::tool_home`: unchanged,
  `COPILOT_HOME` or `~/.copilot`; the diagnostics file now shows whether that home has session folders).
- **Control:** `a_copilot_cli_hook_records_the_program_and_home_that_run_it`, `copilot_seen` unit tests, and the
  diagnostics file's `copilot` block (hook_saw, on_path, log_home, session folders), which makes the next miss
  visible from one file.
- **Rule:** when the tool runs our code, ask that run where the tool is; search only as a fallback.

### DC-057 — A stored answer shown on one page and left off the page that explains it
- **Signature:** 2026-11-12, laptop. A task opened with "diagnose this error…" showed "Job: Ask or research" and no
  kind on its task page, so it read as unclassified and looked like a missing kind. The store had the kind twice:
  the label said Finding the cause of a problem at 0.99 and both analysis runs said it at 0.92 and 0.91. The Tasks
  list showed it ("Ask or research · Finding the cause of a problem"); the task page never rendered
  `task_type_label`.
- **Why it survives:** the task page was built before kinds existed, and the e2e fixture's task had no kind, so no
  test asked what the page shows when one is named.
- **Sweep:** every Home reader of `task_type_label`: Tasks list (shown), day view and rung mix (shown or "No kind
  yet"), task page (was missing, now a "Kind:" chip). Kind pages are keyed by kind, so they cannot miss it.
- **Control:** e2e "task detail: the kind shows beside the job when the analysis named one" (and no chip when none).
- **Rule:** when a field is added to a judgment, list every page that shows the judgment and check each one.

### DC-058 — Text a hook sends through the person's prompt counted as a typed turn
- **Signature:** 2026-11-12, laptop. A VS Code task showed 5 prompts; 2 began "tacit: before you stop…", sent by a
  Stop hook in the person's own repo to keep the agent going. Over the store, 25 such prompts in 2 sessions, each
  394 characters, 24 of them 1.3 to 4.6 s after the session's Stop. They counted as the person's turns, padded
  prompt counts and could start a task of their own.
- **Why it survives:** the per-turn "who typed it" rule (DC-043) reads Claude Code's transcript record; VS Code
  and Copilot CLI hooks name no transcript and their Stop says nothing of a hook (`stop_hook_active` false on all
  159 VS Code Stops), so nothing looked at those tools' turns.
- **Sweep:** every tool whose hook names no transcript (VS Code, Copilot CLI): now rule FAST. Claude Code keeps
  its record-based rule. Imported history: not covered (import reads the tools' own logs, which mark turns
  differently); left as a next step. `closed(DC-164)`
- **Control:** `a_long_prompt_just_after_a_turn_end_was_sent_by_a_hook` (domain bounds) and
  `a_long_prompt_a_turn_end_hook_sends_is_left_out_with_its_stop` (core: the hook prompt and its Stop left out;
  short, pasted and 5-second prompts kept).
- **Rule:** a turn counts as typed only on evidence a person could have typed it; time since the turn end is
  evidence when the tool gives no record.

### DC-059 — A copy of an event reaches the rules before the store drops it
- **Signature:** 2026-11-12, Windows CI on PR #248 (job 130972821379),
  `e2e_reword_three_times_one_card_second_run_held`: 7 of 8 prompts stored after 5 s, `AIQ-HOOK-SPOOLED 2`,
  prompt send p95 51.9 ms against a 20 ms budget. Passed on re-run. Same test and symptom as DC-048 on 11-09.
- **Cause:** a prompt hook whose send runs out spools the frame (DC-034 allows this: "ingest dedupes by event id"),
  but its send thread can still finish writing, so the core gets the event by socket and by spool. The store keeps
  one row, but only at `record`, after rule RC per turn (DC-043) had matched the copy against the transcript. The
  copy's own record was taken, so it took the next prompt's record (or waited and took it later). That prompt then
  found no record and waited 10 s (`TURN_WAIT_MS`), past the test's 5 s. On a real machine the prompt is late and
  held only in memory, and inside a Projects session a stolen record can decide the wrong person's turn.
  Reproduced in `a_prompt_delivered_twice_never_takes_the_next_prompts_transcript_record` (red: 2 of 3 stored).
- **Why it survives:** dedupe lived in one place, the store insert, and every rule added before it (RC per turn,
  rescue, held prompts) assumed it saw each event once. The spool tests replay duplicates, but with no transcript.
- **Measured:** 2 of 535 Windows test jobs since 11-02 lost a prompt this way (11-09, 11-12); 1 of 53 since the
  DC-048 fix (#222). The 11-09 case may have been this class rather than DC-048 (no core log was kept to tell).
- **Sweep:** every caller of `ingest_inner`: spool drain, socket ingest, `take_card`, held re-reads (`recheck_held`,
  `typed_gate`, RC release) and Copilot mid-turn messages. Held events leave `rc_held` before they are ingested
  again, so the check skips only true copies. Not covered: a copy of a first prompt the automation guard holds
  (`held`, not stored yet) still reaches the guard a second time; not measured, left as a next step.
  `closed(DC-123)`
- **Control:** `ingest_inner` drops an event already stored or already waiting, before any rule; the core test above.
- **Rule:** dedupe at the door, before any rule that keeps state, not only where the row is written.

### DC-060 — A long-lived thread keeps the store open, so Windows can't delete it
- **Signature:** 2026-11-12, PR #252 CI on Windows. `e2e_forget_all_deletes_store_and_spool` failed with
  "Could not delete everything: The process cannot access the file because it is being used by another process.
  (os error 32)". The new sync thread opened its own store connection at start and held it for the life of the
  core. `forget --all` stops the writer and then deletes the store, but nothing stopped the sync thread. Linux
  passed because it lets a program delete an open file.
- **Why it survives:** every other store reader in the core and Home opens a connection per call and drops it.
  A new thread followed the "own connection" note without the shutdown half. Only the Windows job runs the
  delete against a live core.
- **Sweep:** `Store::open`/`open_read_only` in `aiq-core`, `aiq-home` and the Home app. Only `sync::run` held a
  connection across calls; the rest are per call (`control.rs`, `update.rs`, `aiq-home` lib/detail/diagnostics).
- **Control (tests):** the Windows `e2e_forget_all_deletes_store_and_spool` (already there; it caught this), and
  `once_the_core_deletes_everything_the_sync_thread_never_opens_the_store_again` in `aiq-core/tests/sync.rs`. That
  test proves a stopped sync thread can't create the store again after the delete.
- **Rule:** a background thread opens the store only for one unit of work. Deleting everything first stops every
  thread that can open the store.

### DC-061 — One step that fails on a real drive link hides everything that comes after it
- **Signature:** 2026-11-12, Imran's laptop and Devbox on 0.1.46, the first real sync. The Devbox copied
  `00000001.jsonl` (07:47:22Z) and `00000002.jsonl` (07:49:24Z) into the laptop's `.aiq\sync\<devbox id>\`. Then
  `00000003.part` (873 bytes, whole: 3 lines, header `rows:2`) was rewritten every minute and never renamed. The
  Devbox wrote its `computer.json` only after every file had copied, so the laptop never saw the Devbox: no peer,
  no switch, setting still `unset`. The OS error was not recorded anywhere; only the code `AIQ-SYNC-WRITE` was.
- **Why it survives:** the tests used two local temp folders, where a rename never fails. The pass chained the
  entry after the copy (`mirror(..).is_err() || write_whole(computer.json)`), so a failed copy also skipped the
  entry. And the log kept the code without the error text, so the cause could only be inferred.
- **Sweep:** every write `sync.rs` makes across the link: change files, `computer.json` (both now go through one
  `write_whole` that retries the rename and then writes in place), and the status file (local). The reader already
  rejects a file whose line count doesn't match its header, so writing in place is safe. The cause of the refused
  rename (a scanner holding the fresh file is the leading guess) is still **not measured**. `closed(DC-091)` The new
  `sync rename refused` warning in `aiq.log` records the OS error text the next time it happens (it did, four times
  on 2026-11-15: OS error 5, a file the other computer held open; DC-091).
- **Control (tests):** `a_file_that_will_not_copy_to_the_laptop_still_lets_the_laptop_see_the_devbox` (red before
  the fix), `a_rename_the_drive_refuses_still_leaves_the_whole_file_and_no_part`, and
  `a_rename_that_works_on_a_later_try_is_used`.
- **Rule:** across a link we don't control, write the "I'm here" record first and keep it separate from the
  copies. Log the OS error text for every failed write, not just the code.

### DC-062 — Prompts an agent or the tool wrote are counted as the person's tasks
- **Signature:** 2026-11-12, Imran's Devbox (Copilot CLI, multi-agent fleet runs), read on the laptop after sync.
  138 Devbox tasks, 105 on Assisted. 104 sessions' first prompts were sub-agent briefs the parent agent wrote; each
  named the parent's session id. 11 more tasks opened with `<system_notification> Agent … has finished` or
  `[Scheduled prompt #N]`. AIQ counted all of them as typed. The analysis saw a one-prompt task with no recorded
  agent actions (a sub-agent has no session log of its own: 95 of 95 such sessions `no_log`) and placed it low.
- **Why it survives:** the automated rules look at folders, bursts, templates and turn-end timing. A sub-agent's brief
  is long, varied, in the person's own folder, and arrives minutes after the parent's prompt, so none of them fired.
- **Sweep:** ingest (`service::automated`, now rules TOOL and AGENT before rule FAST, all surfaces) and every reader
  of live prompts that builds tasks (`aiq_home::task_list`, which also feeds the analysis queue through `own_tasks`).
  Imported sessions keep the import's own rule. Not covered: a tool's hook text such as `tacit:` (35 rows), which
  rule FAST only catches inside 5 s. `closed(DC-163)`
- **Control (tests):** `a_sub_agents_brief_and_tool_written_prompts_are_not_counted` (core),
  `sub_agent_briefs_and_tool_written_prompts_are_not_tasks` (Home, rows already stored or synced),
  `tool_written_openings_are_not_typed`, `a_brief_naming_another_session_lists_that_id_once` (domain).
- **Rule:** a prompt that names another live session, or opens with a mark only the tool writes, was not typed. Apply
  each automated rule on both sides: at ingest, and when reading rows stored before the rule.
### DC-063 — One fact AIQ couldn't tell lowers a task two rungs
- **Signature:** 2026-11-12, Imran's laptop and Devbox. Nine current judgments (of 1,033) had the model at Delegated
  and the agent's edits in the log, but showed Assisted. Their notes read "Not Delegated: AIQ couldn't tell whether
  the output was checked" and then the same words for Directed.
- **Why it survives:** each rung's guardrail was tested on its own. Delegated and Directed both need F6, and the
  lowering loop re-tested the same unknown fact at every rung, so a fact that was only *unknown* cost as much as one
  that was confidently missing at two rungs.
- **Sweep:** `place` is the only loop that lowers by guardrail; `missing` lists needs for coaching and does not
  lower. Kept judgments whose notes show one fact untold at two rungs are judged again (`rubric_changes`, r3).
- **Control (tests):** `a_fact_aiq_could_not_tell_lowers_the_rung_once`,
  `kept_judgments_with_one_fact_untold_at_two_rungs_are_judged_again`; the replay gate shows no golden-set move.
- **Rule:** an unknown fact lowers the rung once and marks the task Uncertain; only a confident "no" lowers each
  rung that needs it.

### DC-064 — A quoted program path hides the check it runs
- **Signature:** 2026-11-12, Imran's laptop, 76 recent Copilot CLI session logs. 1,888 of 5,050 shell commands had
  a segment that started with a quoted program (`& 'C:\…\.venv\Scripts\python.exe' -B -m unittest -q …`, the
  usual PowerShell form). The check reader dropped every quoted string, so it saw no program and F3 read
  "nobody" on runs where the agent ran its tests (163 `-m unittest` runs alone). `python -B -m` also missed, because
  only `python -m` was skipped as a wrapper.
- **Why it survives:** every test case named its program bare (`pytest`, `C:\tools\pytest.exe`). Quotes were dropped
  on purpose, so `echo 'run cargo test'` is not a check, and nothing tested a quoted program in command position.
- **Sweep:** `strip_quoted` is the only place quotes are handled for checks; `script_run` already reads an
  interpreter's script argument; `npm`/build-tool paths read the program token, which a quoted path now fills.
- **Control (tests):** new yes and no cases in `checks_are_read_as_command_lines_not_substrings` (quoted interpreter
  with `-B -m unittest`, quoted path with spaces, `"$VENV/bin/pytest"`, quoted `Test-*.ps1`; still no for
  `python -`, `python -c`, a quoted data script, `echo '<path>'`). Fact set fs4; the replay gate shows no golden move.
- **Rule:** test the command reader against the shell forms the person's own OS uses (PowerShell call operator,
  quoted paths with spaces), not only bare program names.

### DC-065 — A prompt wrapped in an envelope is shown and analyzed as markup
- **Signature:** 2026-11-12, Imran's laptop. 25 Claude Code prompts start with a `<wake reason=…>` envelope that
  carries the person's own message (`from="human"`). AIQ counted them as his turns (correct) but stored, titled,
  showed and analyzed the whole XML. 13 more envelopes (`<relay`, `<task-notification`, `<scheduled-task`, a project
  brief) carry no message from him at all and were still counted as typed turns.
- **Why it survives:** `text::own_words` already unwrapped envelopes, but only the label and tip funnel called it.
  The store, task list, task page and analysis each read the raw text, and no test seeded an envelope through them.
- **Sweep:** one helper, `automated::person_words`, now feeds every reader: the core's record path (stored text and
  length), the TOOL rule (no human words = not typed), Home's task list, the task page, and the analysis turns.
  Rows stored before the fix are unwrapped at read time. Not covered yet: `session_events` (live trend) and
  `prompts_for_rebuild` read raw text; `tacit:` hook text and mid-session agent messages are not envelopes.
  `accepted(rows stored since this fix hold the person's own words, and the two readers look back a week at most)`
  The hook text became DC-163 and the messages between sessions DC-166. `closed(DC-163)` `closed(DC-166)`
- **Control (tests):** `an_envelope_counts_only_the_persons_own_words` (domain),
  `an_envelope_is_stored_as_the_persons_words_and_one_without_them_is_not_typed` (core),
  `an_envelope_shows_the_persons_words_and_one_without_them_is_not_a_task` (Home snapshot + task page).
- **Rule:** when a text-normalising helper exists, every reader of that text goes through it; grep the readers, not
  only the feature that found the bug.
### DC-066 — Analysis stops and the only sign is a grey line nobody reads
- **Signature:** 2026-11-12, Imran's laptop. The Claude Code sign-in expired at 15:10Z. From then on, 47 analysis
  calls failed `not_signed_in` (AIQ-JUDGE-SIGNIN). Nobody noticed for about 7 hours, until a release check read
  judge.log. Home had 848 tasks, so the first-run "Analysis can't run" card (#140) was not shown. The only signal was
  one grey line under the rung. Nothing appeared on other pages, on the Copilot CLI status line or in VS Code.
- **Why it survives:** the blocked state was designed and tested for the first run only. Its card sits in a slot that
  a settled install fills with numbers, and no test opened a settled Home with a stuck tool. Synced `judge_call` rows
  from another computer also fed "is this tool working here", so one computer's failure could show on, or hide from,
  another.
- **Sweep:** every reader of a tool's newest call (`newest_judge_call_per_provider`, new `tools_down`) is now limited to
  this computer's rows. Home's banner (`Banners`, every page) and the status line (`Service::quiet_line`) both read
  the same store query. Not covered: Claude Code's own conversation (signed out, Claude Code says so itself) and
  VS Code notifications. `open(P-10)` Seen, not fixed here: `judge_calls_since` (Home's "today" count) also counts
  synced rows. `closed(DC-075)`
- **Control (tests):** `a_tool_is_down_from_the_first_of_its_unbroken_signed_out_calls_and_up_after_one_good_call`
  (store), `copilot_status_line_says_analysis_is_stuck_until_the_tool_is_signed_in_again` (core), e2e "an expired
  sign-in shows on every page of a settled install, with since when and the one button".
- **Rule:** a state that stops analysis or tips must show on every page and where the person works, with since when
  and the one thing to do. It must also be tested on a settled install, not only a fresh one.
### DC-067 — One hook from another program makes AIQ forget the Copilot that worked
- **Signature:** 2026-11-13, Imran's Devbox (0.1.52), read on the laptop after sync. On 11-12, 120 Copilot analysis
  calls were answered, the last at 21:15Z. From 00:48Z, every call failed `missing` in about 110 ms, which is the
  stand-in `copilot` on PATH (DC-055) again. Copilot CLI was running hooks the whole time. Home's new banner said
  "AIQ can't find Copilot CLI".
- **Why it survives:** `copilot-seen.json` held only the newest hook's loader program. A hook from a loader that
  isn't `copilot` (a Node runtime, or a Copilot that moved after updating itself) replaced the good path. With it
  gone, the only candidate was the PATH stand-in, and `pick_working` returned a lone candidate without checking it.
  Inferred from the code; the Devbox's file was not read.
  `accepted(the fix checks every pick and keeps every program that worked, whatever that file held)`
- **Sweep:** every reader of the hook-seen path (`find_copilot`, the only caller of `copilot_exe`); every place a
  pick is kept (`copilot-exe.txt`, written only by `find_copilot`). The Claude Code finder (`find_exe("claude")`) keeps
  no pick and has no stand-in reported. `open(P-9)`
- **Control (tests):** `a_hook_from_another_loader_never_erases_the_copilot_that_worked` (core),
  `analysis_keeps_calling_the_copilot_a_hook_ran_from_and_never_keeps_a_broken_pick`, and the updated
  `pick_working` cases.
- **Rule:** keep every program that is known to work, and let only a newer working one move it down the list. Check
  every pick, even a lone one, and never keep a pick that failed its check.
### DC-068 — Copilot updates itself and AIQ loses it
- **Signature:** 2026-11-13, Imran's Devbox diagnostics (0.1.54). The hook saw
  `%USERPROFILE%\.copilot-cli\1.0.108\copilot.exe.old-40784-1794526599041` at 23:36:51Z. The suffix's time is
  23:36:39Z, which is Copilot CLI renaming its running program during a self-update. AIQ refused that name because it
  isn't `copilot`. The only `copilot` files on PATH were VS Code's `copilot-shim` stand-ins. Every analysis call from
  00:48Z failed `missing`. DC-067's fix (#272) shipped too late to have kept the old path.
- **Why it survives:** the tests used tidy names. Nobody had looked at what a self-updating program's path is while
  it runs.
- **Sweep:** every reader of a hook-seen path (`copilot_exe`, `copilot_programs`, `record`) undoes the rename.
  `find_copilot` also looks in Copilot CLI's own `~/.copilot-cli/<version>/` folders, newest first. Claude Code's
  finder reads PATH only and has no such report. `open(P-9)`
- **Control (tests):** `a_hook_from_another_loader_never_erases_the_copilot_that_worked` (rename undone, versions
  newest first); every candidate check is logged to judge.log (`copilot-check …`), so the next case is measured.
- **Rule:** a path read from a running process can be mid-update. Map it back to the program's stable name, and also
  look where the tool installs itself.

### DC-069 — A test that watches a log blocks the writes it is waiting for
- **Signature:** 2026-11-13, release run 43359642603 (0.1.55), Windows auto-update smoke step: "core that came back
  by itself was not seen". upgrade.ps1 printed "Rolled back to AIQ" at 03:41:08.39Z. The test's stand-in hook, which
  polls upgrade-log.txt every 200 ms, started its core only at 03:41:24.63Z. That is 0.18 s after upgrade.ps1's next
  log line (03:41:24.45Z) and 0.18 s too late. The next line is the one that brings a held line back
  (AIQ-UPDATE-LOG-HELD, #237). So the rollback line could not be appended while the hook was reading the file, waited
  in upgrade-log-held.txt, and reached upgrade-log.txt 16 s late. The same step failed the same way on 2026-11-07
  ("Stream was not readable" right after a rollback, 0.1.15), which is why Log retries. The re-run passed. 1 of the
  last 40 release runs failed.
- **Why it survives:** the hook read the log with `Select-String`, whose open in Windows PowerShell can conflict with
  `Add-Content`. Each collision is short, so it fails rarely. A delayed line is correct product behaviour (nothing is
  lost), so only a watcher with a deadline notices. Inferred, not measured: exactly which open denies which; the
  timing above is measured. `accepted(the hook now opens the log with full sharing, whichever open it was)`
- **Sweep:** release.yml and packaging/windows/tests: the hook is the only reader of a log while upgrade.ps1 is still
  running. Every other check reads after the run has exited. Product readers (`aiq status`, scanners, a tail) can
  delay a line the same way. The line is held, not lost, but a held line that is a run's last line waits for the
  next run's first line. Not changed here. `open(P-11)`
- **Control (test):** the hook now reads with share Read+Write+Delete through `IO.File.Open`, reads
  upgrade-log-held.txt too, and records where it saw the line and how many reads failed. On failure the step prints
  the log's last lines with their write times and the held file, so the next failure is measured.
- **Rule:** a watcher must never be able to block the writer it watches. Read with full sharing, and read every place
  the writer can put the record (here, the held file too).

### DC-070 — Two surfaces read two states and contradict each other
- **Signature:** 2026-11-13, Imran's Devbox (0.1.54). The banner said "AIQ can't find Copilot CLI, so it can't
  analyze your tasks" while the sidebar said "Connected: Copilot, VS Code" with a green dot. Both were true: the
  sidebar read the hooks (`setup.tools`), the banner read analysis (`home.analysis.blocked`). Side by side they read
  as a contradiction, and "can't find" was wrong for a tool that was plainly running.
- **Why it survives:** each surface was tested alone. No test put the two states side by side.
- **Sweep:** surfaces that show a tool's state: sidebar foot, banner, Settings tool rows, task page, Getting started.
  The sidebar, banner and Settings now read one helper (`stuck()` in `ui.tsx`); the task page wording matches.
  Getting started shows connection only, and its analysis line already reads `home.analysis`.
- **Control (test):** e2e "an expired sign-in shows on every page…" asserts the amber dot, the sidebar line and the
  Settings rows for the affected tools, all from one blocked state, and that working or paused shows none of them.
- **Rule:** when two surfaces describe the same tool, derive both from one reader, and say on each what the other
  one knows.
- **Class control (2026-12-05):** `crates/aiq-home/tests/one_fact.rs` reads one store through the core's readers and
  AIQ home's, fact by fact. See DC-171.

### DC-071 — An install that copies over a running exe, and a failure that says no reason
- **Signature:** 2026-11-13, Imran's Devbox. Four installs failed in upgrade-log.txt with `AIQ-UPGRADE-SWAP: ...
  The process cannot access the file ...\.aiq\bin\aiq.exe because it is being used by another process`: 0.1.54 at
  02:30:02Z and 02:40:40Z, 0.1.55 at 04:08:25Z and 04:09:35Z, each 3 to 6 s after "downloaded and checked". 0.1.54
  went in on a third try and logged "from 0.1.53 to unknown". Home said only "An update didn't install (installing
  v0.1.55 failed, so AIQ kept 0.1.54); AIQ 0.1.54 kept. It tries again tomorrow.": no reason, the kept version twice,
  and "tomorrow" untrue (the next check downloads again, within 15 minutes while Home is open). The diagnostics file
  held neither upgrade-log.txt nor update.json, so none of this could be read without copying files by hand. What
  held aiq.exe was not logged; a hook that started after Stop-Aiq is inferred, not measured.
  `accepted(the install now renames a held file aside whatever holds it, and logs the holders)`
- **Why it survives:** `-Apply` stopped AIQ, then copied the new exe over the old one. Any process that starts or
  survives between the stop and the copy makes Windows refuse the overwrite. The CI runner has no hooks firing, so
  the race never happened there. The failed copy also overwrote `.old` with the current version first, so "Go back"
  was lost after a failure. update.json kept only "installing X failed"; the error lived in the log alone.
- **Sweep:** every place that writes an exe into bin: upgrade.ps1 `-Apply` (fixed), install.ps1 (fixed, same
  rename), `-Rollback` `Swap-Old` (already renames), `aiq-statusline.exe` copy (keeps the one in place on failure,
  by design). Every reader of update.json's failure: AIQ home's line and `aiq update` (both now read `reason` and say
  "it tries again at the next check"). The diagnostics file now carries update.json, upgrade-log.txt and
  upgrade-log-held.txt. Everything that restarts a stopped core: hooks (`maybe_start_core`) now wait while
  `update-swapping` is there; AIQ home can't run during `-Apply` (Busy-Reason); Stop-Aiq now finds processes the same
  two ways Busy-Reason does and logs what it couldn't stop.
- **Control (tests):** release.yml Windows smoke "an install goes through while a process AIQ didn't stop runs
  aiq.exe" (`-SparePid` keeps a core running `bin\aiq.exe`; the old copy-over fails it; a second install while the
  core runs `aiq.exe.old` leaves a `.del` that the next run deletes; a broken zip fails with `reason`, puts nothing
  changed, and logs `AIQ-UPGRADE-HOLDERS`; no `update-swapping` left).
  `e2e_core_down_prompt_during_an_update_swap_starts_no_core_then_does_after` (red without the marker check),
  `a_swap_marker_holds_core_starts_for_two_minutes_at_most`. `a_failed_update_is_diagnosable_from_the_file_alone` (diagnostics),
  `a_failed_install_carries_its_reason_and_an_old_message_loses_the_kept_version` (update.rs),
  `a_failed_install_says_why_and_that_the_next_check_tries_again` (cli), `failedLine` unit tests and the Home e2e
  failed line.
- **Rule:** never overwrite a file that another process may run; rename it aside and write the new one beside it.
  A failure record carries the error's own words where the person reads it, and the diagnostics file carries every
  record a diagnosis needs.

### DC-072 — An updater fix that ships inside the update the faulty updater must install
- **Signature:** 2026-11-13. #279 (in 0.1.56) fixed upgrade.ps1's copy-over failure on a held aiq.exe. The laptop
  installed 0.1.56 first try. The Devbox stayed on 0.1.54: every try ran the installed 0.1.54 upgrade.ps1, which hit the
  same held aiq.exe, so the fix could never arrive. Imran was asked for a manual install.
- **Why it survives:** `-Apply` always ran the script already in bin, and a new script reached bin only by a successful
  install. Every earlier `-Apply` fix had the same one-release lag (noted in U5l, U5o, U5p), but those old scripts still
  worked, so the lag never stranded a machine.
- **Sweep:** what runs an install: upgrade.ps1 `-Apply` (fixed: hands off), `-Zip` (already runs the release's own
  install.ps1), install.ps1 (the person runs the new one). `-Rollback` swaps back to the `.old` exes; the script that
  runs it is the newer one, which is what a rollback wants.
- **Control (test):** release.yml Windows smoke: a staged release whose upgrade.ps1 differs installs with that script
  (`-Handoff` proof line, AIQ-UPDATE-HANDOFF), puts it in bin, cleans its temp copy; the same script again does not hand
  off; the handoff back to this build's script works.
- **Rule:** the code that installs a release must be the release's own, verified like the rest of it. A fix to an
  installer must not depend on the old installer working. Honest limit: this only helps machines whose bin script
  already hands off; a machine stuck before that still needs one install by other means.
  `accepted(an installed script cannot be changed from here; the one-command install is the other means)`

### DC-073 — A task boundary that counts the person's silence while the agent works
- **Signature:** 2026-11-13. Imran: "why are no tasks being classified as orchestrated?" Of 1,090 analyzed tasks on
  the laptop, 1 was Orchestrated. A task ended 30 minutes after the person's last prompt, so a plan handed to a Fleet
  of sub-agents became one task and "keep going" two hours later another, analyzed without the plan. In the imported
  history 547 prompts started a new task by the gap; for 177 of them the agent itself had worked over 30 minutes.
- **Why it survives:** the idle gap was written for chat-style turns, where the person's prompt is the only activity.
  Long agent runs make the person's silence normal, and nothing measured the agent's side.
- **Sweep:** every place that splits tasks: `split_tasks` (Home, judge queue, task pages), the live `Engine` (tips,
  re-prompt signal; its `prune` dropped a task while its agent still worked), `prompts_for_rebuild`, the Right-now
  `open_task`. All now count the agent's turn end (`stop`) as activity. A task that grew after it was analyzed is
  analyzed again (`grew`, judge queue).
- **Control (tests):** `a_long_agent_run_keeps_its_task_open`, `engine_agent_stop_keeps_the_live_task_open`, the
  `split_tasks_matches_engine_task_ids` property with turn ends mixed in.
- **Rule:** a boundary in activity is measured from the last activity of anyone in it, not only the person.
- **Second instance (2026-12-05, test-gap review; tip loss):** the live side still lost a task that the read views
  keep. Measured on one computer, 2026-11-15 to 12-04: 30 follow-up prompts came within 30 minutes after the end of
  an agent run that had gone on more than 30 minutes past its last typed prompt. The Tasks list keeps all 30 in the
  run's task; the tip side started 13 of them as a new task. Three roads.
  (1) `Engine::prune` kept a task only while its agent worked on a typed prompt. A long run has several turn ends
  (the tool starts turns of its own, with no typed prompt), so 30 minutes after one of them the task was dropped, at
  the core's next idle tick. 12 of the 13 had this shape.
  (2) The core's replay at start (`Service::rebuild`) read only sessions with a prompt or a turn end in the last 30
  minutes. A core restarted (an update) while an agent had worked longer did not know the run, and a VS Code task
  that had moved to a new session came back under that session's first prompt.
  (3) The replay read its rows by event id. A message typed while the agent works is read from Copilot's log and has
  a hash for an id (`copilot_log::event_id`; 50 of 1,163 stored prompts), so it was replayed before or after every
  other prompt, and the task could come back under another id.
  On each road the run's next turn end found no task, or another one: a tip held for the task was never decided
  again (`redecide_held`), and the follow-up got a tip path and a label request of its own. Every one of these turn
  ends had reached the core within 5 seconds of its own time, so no frame was late.
  **Why it survived:** the 2026-11-13 fix made `prune` wait for a working agent and went no further. The property
  `split_tasks_matches_engine_task_ids` compared the two sides and never called `prune` or restarted the core, the
  two operations that make the live side forget. `prune` runs only at an idle tick (30 seconds with no command), so
  other traffic decided the outcome: 11 more follow-ups of the same shape did not split. Every restart test
  restarted within minutes of the last prompt, and with ids that carry their time.
  **Fix:** the live side knows a task for `TASK_MEMORY_MS` (a week) after its last activity. `prune`, `agent_stop`
  and the replay at start read that one constant, and the replay sorts as the read views do (time, a prompt before a
  turn end, id). Read views stay as they were, so no task and no analysis changes. The replay now reads a week, not 30
  minutes: 165 ms for four times the busiest week measured (2,012 prompts of 1,907 characters, release build). The
  core logs its rows, tasks and time at each start ("live tasks replayed from the store").
  **Sweep:** every reader of the live task goes through `Engine::task_id`: `redecide_held`, `later_prompt`,
  `expire_other_tasks`, `on_kind_label`. The last one changes with the fix: a label that comes back more than 30
  minutes after its task's last activity now decides the tip, where it was recorded as late. Two differences are
  left in place, each pinned by a test that fails when either side changes. Past `TASK_MEMORY_MS` the live side lets
  a task go and the read views do not (`past_a_week_the_live_side_lets_a_task_go`; the longest wait measured before
  a turn end that kept its task open is 23.4 hours, four computers, 2026-12-04). An event that reaches the core
  after a later one is split by arrival on the live side and by time in the read views, until the next core start
  (`a_turn_end_that_arrives_after_the_follow_up_splits_the_live_task_until_the_next_start`; 8 of 2,226 stored events
  on one computer).
  **Not changed here:** `open_task` (the Right now card) and the analysis queue treat a task as finished 30 minutes
  after its last activity, also while its agent still works on it. All read views agree on that, so it is no
  difference between readers; whether such a task should show as open is the owner's decision. `closed(DC-197)` (Right now) `closed(DC-204)` (the analysis queue)
  **Class control:** crates/aiq-core/tests/service.rs
  `the_live_task_is_the_read_views_task_through_idle_ticks_and_core_restarts`. After every step of a random history
  of prompts (a third with hash ids), turn ends, waits, idle ticks and core restarts, on two Copilot CLI sessions and
  two VS Code sessions, the live task of each session is the task `split_tasks` gives it. Seen red on each road
  (the old code, the old replay window alone, the old sort order alone); 3,000 histories pass. Named tests, each red
  before:
  `engine_keeps_the_task_through_a_quiet_stretch_after_a_turn_end`, the `split_tasks_matches_engine_task_ids`
  property with an idle tick before every event, crates/aiq-core/tests/next_rung.rs
  `a_held_tip_shows_at_a_turn_end_that_comes_hours_after_the_one_before`,
  `a_core_restart_during_a_long_run_keeps_the_task_and_its_held_tip`,
  `a_new_vs_code_chat_is_a_new_task_and_a_restart_keeps_both` (rule changed by DC-206), and service.rs
  `a_core_restart_replays_prompts_by_their_time_not_by_their_id`.
  **Rule, added:** a check that two sides agree drives every operation that makes one side forget (a tick, a
  restart), at any moment, and uses ids as real clients mint them.

### DC-074 — A log fact that says "no" when the log can only ever see "yes"
- **Signature:** 2026-11-13. The envelope said "spec, brief or design doc read or named: no" and told the model to
  trust log facts over the quoted text. The path match knew spec, ADR and design paths, not plan files. A Fleet launch
  naming `…IMPLEMENTATION_PLAN.md`, with 3 sub-agents and agent-run tests, was placed Directed: "Your device logs do
  not establish a written brief". 44 of the 46 tasks with sub-agents and agent-run checks were marked "no brief".
- **Why it survives:** DC-020 turned a log fact AIQ could not read into unknown, but kept "no" where every turn was
  read. A path match can see a brief; it can never rule one out (a brief can be pasted or named in words).
- **Sweep:** log facts that are "no" when all turns are read: F1 edits, F8, F14, F15 and F3 read the agent's own
  actions, so a "no" there is a real observation. F7 was the only one that reads for a thing the log cannot cover.
- **Control (tests):** `a_brief_the_log_cannot_see_is_unknown_never_no`, `a_plan_file_is_a_brief`,
  `brief_may_change_only_where_the_brief_is_the_last_need`; fact set fs5.
- **Rule:** a log fact may say "no" only when the log could have seen every way to say "yes".

### DC-075 — Another computer's analysis calls counted as this computer's
- **Signature:** 2026-11-13, after 0.1.58. `aiq judge --versions` on the laptop: 132 outdated analyses "not queued".
  Each of them had exactly 6 failed calls (AIQ-JUDGE-ERROR) made by the Devbox, synced in: 2,136 Devbox failures
  on 391 laptop task ids, 11-09 to 11-12. The laptop's retry rule counted them, so it "gave up" on its own tasks and
  they stayed on the old task cut and fact set.
- **Why it survives:** sync (#252) brought `judge_call` rows from other computers; `tools_down` and
  `newest_judge_call_per_provider` were scoped to `computer IS NULL`, `judge_calls_since` was not.
- **Sweep:** every `judge_calls_since` reader: the analysis queue's retries and give-up, the daily budget
  (`tasks_today`), Home's "analysis today" counts and back-off state, `aiq judge --versions`. All now read this
  computer's calls only.
- **Control (test):** `another_computers_calls_never_count_against_this_computers_tasks` (store).
- **Rule:** a synced row describes the computer that wrote it; a rule about this computer reads only its own rows.

### DC-076 — A run summary that leaves out the work done without a model call
- **Signature:** 2026-11-13, after 0.1.59. judge.log said `run judged=24 ... waiting=0` while about 70 more outdated
  tasks had left the queue. Alpha could not tell whether AIQ would release them later or they no longer qualified.
  They were restamped (log facts unchanged, no model call), which the line never counted.
- **Why it survives:** the run line names the Report's fields one at a time, and no test compared the line with
  the fields. A path that counted into a field the line does not name left no trace, and the line still read as a
  full account of the run.
- **Sweep:** the Report fields not in the run line: `restamped`, `skipped_no_text`. Both added.
- **Control (test):** `the_run_line_says_how_many_were_restamped_or_had_no_text`.
- **Rule:** a summary line accounts for every item that left the queue, by the path it took.

### DC-077 — An ordinal written like a count, beside counts
- **Signature:** 2026-11-13, Imran on Home: "Your most common rung: Assisted (1) · 286 of 287 tasks analyzed" over a
  ladder "Assisted (1) … Factory (5)". He read the bracketed numbers as tasks per rung and asked why they disagreed
  with the Kinds view (9 kinds Directed) and All tasks (many Directed). They were ladder positions.
- **Why it survives:** spec H4 "names first, numbers second" chose `Directed (2)` for one rung in a sentence; the
  same helper (`rungLabel`) was reused on screens that also show counts, where "(n)" is the common count notation.
- **Sweep:** every `rungLabel` reader in Home (strip, Right now, Day view, Kind chart axis, Tasks, Kinds, chips).
  On screen the number is now a badge before the name (`RungNo`, `Rung`); text (aria labels, titles) uses the
  name alone. Not swept: the terminal status line and `aiq progress` text (no counts beside the rung there);
  follow-up if they confuse. `accepted(no count stands beside the rung in those two texts)`
- **Control (test):** `rungno.test.ts` fails if any Home source writes a rung name followed by "(1)"–"(5)" or the
  old template; e2e "rung numbers are badges, never \"(n)\" beside counts" reads the rendered Home, Tasks and Day
  text and checks the ladder's per-rung counts against the snapshot.
- **Rule:** never write a position in the notation the same screen uses for counts; show it as a mark (badge).

### DC-078 — Two reads on one card, scoped to different computers
- **Signature:** 2026-11-14, Imran on the laptop: Right now said "Nothing in progress" beside a green "Copilot · your
  last turn 15 min ago" while his Copilot session ran on the Devbox. Measured in his store: the laptop's last Copilot
  event was over 6 hours old; the 15-minute turn was the Devbox's (stop 05:09:21Z, applied by sync 05:12:55Z).
- **Why it survives:** sync (#252) scoped the open-task read to `computer IS NULL` and left the per-tool newest
  (`Snapshot::seen`) on every computer, so the same card answered two questions about two different sets of rows.
- **Sweep:** every Home read of `event` for the live card (`live`, `seen`, `starting`). All three now carry the
  computer; the card names the other computer on each. Not changed (deliberately local): judge calls and their
  finder (`judge_call ... computer IS NULL`), `aiq show` with no id, `latest_session`, tip offers.
  `accepted(each of these is about this computer only)`
- **Control (test):** `right_now_shows_every_computers_open_task_and_names_the_computer` (a real sync change file;
  red with the old filter); e2e "nothing open: the other computer's newer turn is named"; unit "keeps this
  computer's last turn and names the other computer's".
- **Rule:** reads that sit together on one surface share one scope, or each says its scope on screen.
- **Class control (2026-12-05):** `crates/aiq-home/tests/one_fact.rs` seeds another computer's task by a real change
  file and reads it on Home's analysis card and on the task's page. See DC-171.

### DC-079 — A design proven with two parties that silently assumes two
- **Signature:** 2026-11-14, Imran connected a third computer (a second Devbox). Measured on the laptop: it synced
  fine, because both Devboxes open the laptop. Read in the code: each computer copied only its own change files and
  never passed on rows it applied, so a computer reached only through another one (a Devbox opened from a Devbox)
  would reach that one computer and never the laptop, with no error anywhere.
- **Why it survives:** every sync test had exactly two computers, and with two, "send your own files" and "send
  everything" are the same thing.
- **Sweep:** the sync pass (`pass`, `mirror`, apply order) and every per-computer read. The reads compare "this
  computer" with "every other one" (`computer IS NULL`, peers named by id), so they hold for any number. The offer
  card names only the first home it reaches (`remote.first()`), which is about Windows user folders, not computers.
- **Control (test):** `a_computer_reached_only_through_another_one_still_reaches_everyone_and_gets_everything`
  (three computers in a chain; red before the fix) and
  `a_change_file_cut_short_is_never_passed_on_and_a_copy_cut_short_is_replaced`.
- **Rule:** a feature that joins parties is tested with three, in the worst shape the transport allows.

### DC-080 — A new answer the analysis may give re-opens a decision an older rule already took
- **Signature:** 2026-11-14, building the re-cut kinds list (design kinds-recut). The list gives progress checks a
  kind of their own, "Checking on progress". #294, merged the same day, took progress checks off the ladder by the
  words of the first prompt. With the new kind and the rule unchanged, a Home snapshot test showed the kind's row
  reading "coach": three such tasks in 30 days would be coached and counted as Assisted, which #294 took out. Found
  on the branch, before the merge.
- **Why it survives:** the rule read words because words were the only signal when it was written. The list change
  added a second signal for the same thing, and nothing ties a kind to the rules about what it names.
- **Sweep:** every new or widened kind against every rule that keeps a task off the ladder or out of coaching.
  `progress`: fixed here. `run_ship/release`: the release-notice decision (kinds-recut K10) has the same shape and is
  not built yet (built since: `NoRung::ReleaseNotice`). `closed(DC-083)` `review`, `plan`, `deck`,
  `source_control`: no such rule. Not covered: a tip at task start is decided before any analysis exists, so it
  reads neither signal (kinds-recut, "Gaps that stay open"). `open(P-13)`
- **Control (tests):** `a_task_the_analysis_names_checking_on_progress_is_a_progress_check_whatever_its_words`
  (domain); `a_progress_check_has_no_rung_of_its_own_on_home` (Home snapshot; red with the kind ignored: the row
  read `("progress", "coach")`).
- **Rule:** when the analysis gains an answer for something a rule already handles, the rule reads that answer in
  the same change.

### DC-081 — A gate on a recording that only a clean sample can pass
- **Signature:** 2026-11-14. The `label-3` recording held 1 answer in 134 that the strict parse refuses (a kind from
  another job's list). `label_replay_gate` asserted that every recorded answer parses, so the honest recording was
  red. The only ways to green were to record again until no such answer showed, or to drop the assert.
- **Why it survives:** the assert was written to catch a parser change that breaks recorded answers. It also
  demanded that the model never give such an answer, which no recording can promise. Live, that answer is a lost
  label.
- **Sweep:** both replay gates. Label: the assert is now a floor (19 in 20 parse) and the recorded totals pin the
  exact count, so a parser change still fails. Analysis (`replay_gate`): the same demand (`answered == calls` for
  each case). Its `j7` recording holds no such answer (84 of 84 parse), so it is unchanged. If a recording ever
  holds one, pin it the same way there. `open(P-14)`
- **Control (gate):** `label_replay_gate`: the totals are equal, and `answered * 20 >= sent * 19`.
- **Rule:** a gate on recorded answers pins what was measured. It never asks the sample to be clean.

### DC-082 — A rename swept as text misses the pictures made from the data
- **Signature:** 2026-11-14, the kinds re-cut. The sweep for old kind names covered every text file and the Home
  test data. The README's screenshots are made from that test data (`npm run readme-shots`) and still read
  "Adding a feature" and "Fixing a bug or failing test". Found after the pull request was opened, by reading the
  script. The images were also four versions old (taken at 0.1.59).
- **Why it survives:** a text search cannot read a picture, and no gate compares the README images with what Home
  renders from the test data.
- **Sweep:** every committed image: the nine README screenshots (six changed when retaken) and the app icons (no
  text). The landing page holds no kind name, old or new; its one tip example names none.
- **Control:** none automated yet. The change surfaces in design kinds-recut name the README screenshots. A gate
  would save each shot's visible text beside it and have the screen tests compare it with today's render; that
  makes every text change on those screens retake images, so it is a decision of its own and is not built here.
  `open(P-15)`
- **Rule:** after a change to names people read, run the scripts that make pictures from the data, and open the
  pictures.

### DC-083 — A flag that takes a value off the screen, honoured only on the screens its author opened
- **Signature:** 2026-11-14, preparing the release-notice rule (design kinds-recut K10, K11). #294 gave a progress
  check "no rung of its own" with a yes-or-no flag. The rung, the next rung and the next step the analysis gave
  stay in the record beside it. Home's counts, the task list and the task page's chip read the flag. The Day view
  did not: it drew each progress check as an Assisted block, with "Assisted · could be Directed" on hover and
  "Assisted" for a screen reader. The task page printed "Next step (Assisted → Directed)" under "AIQ won't coach on
  it". Found by reading every reader of the rung before adding a second reason.
- **Why it survives:** the record carries both the flag and the fields it is meant to hide, so each screen must
  remember to ask. #294's tests asserted the read model. No test rendered a flagged task, so a screen that never
  asked passed.
- **Sweep:** every reader of a task's analyzed rung, next rung or next step. Right already: Home's ladder card and
  split (the core's counts) with every project shown, the rung mix (`mix.ts`), the Day view's summaries (`day.ts`),
  the task list cell, the task page's chip. Fixed here: the Day view's block, hover text and label, and the task
  page's next step. A kind's page lists only the tasks the core gives it, and the core gives it none without a rung
  (the Home snapshot test holds that). Outside Home, a stored rung is read only by the analysis's own log line and
  the second-reader check, which report the analysis itself. This sweep opened each screen with every project
  shown. With the Project picker on one project, Home's count was wrong: DC-084.
- **Control (test):** e2e "a task with no rung of its own shows no rung on any screen" (three themes), on a fixture
  the Rust read model writes (`no-rung`) whose tasks carry a rung, a next rung and a next step from the analysis. It
  asserts the reason, and that no rung name shows, on Home, the task list, the Day view (block, hover text, label,
  key) and the task page. Red before the fix, on the Day view. The flag is now one field that names the reason
  (`no_rung`), so a second reason cannot be honoured on one screen and missed on another.
- **Rule:** when a flag hides a field, keep a record that holds both in the test data, render it on every screen
  that shows the field, and assert the field's words are absent.

### DC-084 — A count added to the whole record, and not to the part that replaces it under a filter
- **Signature:** 2026-11-14, drafting the count of release notices (design kinds-recut K12). #294 added the count
  of progress checks to Home's numbers and to the split. Each project carries its own split, and did not carry
  this number of Home's. The Project picker (`scoped`) builds one project's Home from every project's Home and
  swaps in the numbers the project has: a number the project lacks stays every project's. Home on a project with
  no progress check read "4 tasks analyzed in 30 days · 2 progress checks, not on a rung", above a split that
  named none. Its analyzed tasks did not add up: 4 on a rung and 2 with no rung, of 4.
- **Why it survives:** the swap starts from the whole and overrides what it knows, so a missing number shows a
  plausible wrong one, never an error. The test data held progress checks in one project only, and no test opened
  Home on the other. The sweep for DC-083 opened every screen, with every project shown.
- **Sweep:** each number of Home against what the picker swaps. Swapped: tasks, analyzed, unsure, per rung, most
  common rung, imported, weeks, by tool. Every project's on purpose: tips today and Automated, not counted (the
  screen says "Tips and Automated, not counted cover all projects"), and whether analysis is on, which is one
  setting. The line that says how far analysis has got shows only with every project. Missed: this one count.
- **Control (build):** the read model takes its tally apart in full, for Home and for each project (`read_in_tx`,
  `coaching`), so a count added to the tally does not build until both carry it. The tasks with no rung are one
  count by reason (`NoRungCounts`) wherever the unsure count is, so a second reason adds no number to forget.
- **Control (tests):** `project.test.ts`: the picker swaps in every number a project carries under one of Home's
  names (read from the fixture the Rust read model writes), and each project's analyzed tasks add up: on a rung,
  unsure, or with no rung. Home snapshot `a_project_counts_its_own_tasks_with_no_rung`. e2e "one project's Home
  counts only its own tasks with no rung". Red before the fix: the unit test read 6 against 4 analyzed, the
  screen test read "2 progress checks" on the project with none.
- **Rule:** a view built by overriding the whole with a part's numbers must fail when the part lacks one. Sweep
  each screen under each filter, not only each screen.

### DC-085 — A line that grows with the data sets a column's width, and the picture beside it is cut
- **Signature:** 2026-11-14, wording the count of release notices for Home (design kinds-recut K13). Home's ladder
  card was a grid whose label column took the width of its longest line, and the ladder got what was left. #294
  added ", N progress checks, not on a rung" to the analysis line. Measured on the built app
  (a script that opens Home at several widths and reads each box): at 1280 px with the test data the label took
  499 px and the ladder 421, and the last rung ended past the card in every window 1180 px wide or narrower. With
  the longest analysis line at a month's counts the label took 600 px, the ladder 320, and the last rung ended
  70 px past the card at 1280 px. At 1000 px Orchestrated and Factory were out of view. A second reason on the same
  line left the ladder 266 px at 1280 px.
- **Why it survives:** nothing fails. `main` clips what passes its edge, so the checks that ask "does the page
  scroll sideways" say no. Every screen test opened Home at 1280 px with counts of one or two digits.
- **Sweep:** every grid in the stylesheet with a column sized by its content. Only this one held text that grows
  with the data beside a picture. The others hold fixed words (a chart's rung names), a fixed set of weeks, or a
  short number or button (read from the markup, not rendered one by one).
- **Control (test):** e2e "Home's ladder keeps all five rungs in view at every window width, however long the
  lines beside it": at 1280, 1100, 1000 and 760 px, with a month's counts and the longest analysis line, each
  rung and the label end inside the card and `main` does not scroll sideways. Red before the fix, at 1280 px.
- **Fix:** the tasks left out get one short line of their own ("Not on a rung: 12 unsure · 64 progress checks");
  the label has a widest width and wraps inside it; the ladder sits beside the label while both fit and drops
  below it when they don't.
- **Rule:** text that grows with the data wraps inside its own box. Test a picture's edges against its card, at
  several widths, with counts of real size: "the page does not scroll" does not see a clipped picture.

### DC-086 — Hover text inside a scrolling box, cut off by the box
- **Number:** recorded as DC-080 in #297 (audit al-01M7E2HE8B6CGRFVCYHFD4RGXQ). #296 had taken DC-080 to DC-085
  first, on its own branch, so this entry became DC-086 when #296 took main in.
- **Signature:** 2026-11-14, measured on the built app at 1280 px with the repo's fixtures: in the Tasks Day view,
  every hover text lost its third line (the rung) on a one-session day, and blocks near the right edge lost up to
  94 of 219 px. The Day view box has `overflow-x:auto` so the chart scrolls on a narrow window, and a scrolling box
  clips everything inside it, including absolutely placed hover text.
- **Why it survives:** the screen test read the hover text's words (`innerText`), which are all there when clipped.
- **Sweep:** every `.tip` in Home. The Day view's row and block tips now sit `position:fixed`, placed against the
  window (below, else above; pulled in from the right edge), with no `filter` on the anchor (a filter would make
  it the containing block and clip again) and `pointer-events:none` so a tip never traps the mouse. The Home
  weekly column tip has no scrolling ancestor (`.wk-plot` is a plain grid), so it is not affected.
- **Control (test):** e2e "Tasks Day view: every hover text is shown whole" over 4 cases (one-session and tour
  days, 1280 and 720 px, light, dark, contrast), by focus and by mouse: the tip's rectangle sits inside the window
  and the tip is the topmost element at its corners and centre. Red on all 4 before the fix.
- **Rule:** a check that something is shown reads pixels (rectangles, hit tests), never only text.

### DC-087 — A "main reason" shown without its share reads as the reason for everything
- **Signature:** 2026-11-15, Imran: Home said "No tips on Fri 13 Nov across 18 tasks. Main reason: kind label says
  it's a question". Measured read-only on the laptop's synced store: that reason covered 6 of the 18 tasks (5 of
  them Devbox questions the full analysis agreed with). 5 more had a tip ready that the 72-hour same-tip rule
  dropped, and their reason code (`decided`) had no words, so it would have read "other" had it led.
- **Why it survives:** each unit test checked the top reason's code; none checked that the sentence carried how
  many tasks it covers.
- **Sweep:** every place a top reason is shown. Home's weekly line already gave "(n)"; `aiq status` gave
  "(n tasks)"; the Home dry-day note gave none. The note and `aiq status` now both say "Most common reason
  (6 of 18)". Every step code a dry day can end on now has words (`decided`: "a tip was ready but held back").
- **Control (test):** `funnel.test.ts` and the e2e dry-day check require "(n of N)"; `a_dry_day_of_ready_but_held_tips_says_so`
  checks the `decided` words. The same-tip rule is gone (Imran 2026-11-15); `the_same_tip_shows_again_after_the_quiet_period`
  keeps it gone and checks the daily cap still holds.
- **Rule:** a summary reason always carries its count and the total it is out of.

### DC-088 — Two names for one kind of work, scored as a disagreement
- **Signature:** 2026-11-15, Imran reviewing the readings behind the paused Kinds (`paused_review.py`). The
  accuracy check had paused "Getting something running again" at 0 of 5: the blind second reading called all five
  "Running an app, script or pipeline", whose line j7 had widened to cover start and stop. Of the 14 readings he
  marked, he judged AIQ wrong once; where AIQ and the reader differed he said both Kinds fit 6 times. The pause rule
  counted every one of those as AIQ's error.
- **Why it survives:** the check compares one Kind with one Kind, so it cannot tell "wrong" from "a neighbour that
  also fits". Each Kind was reviewed alone when the list was cut; nobody read two lines side by side for overlap.
- **Sweep:** the two paused Kinds, "Looking up a fact" (4 of 9) and this one. `restart_fix` and `run_job` were confused
  on all 5 checked tasks and the person called them "essentially identical". Other overlaps (`compare`/`research`,
  `fix_bug`/`refactor`) are real but partial, so they stay two Kinds and the check now asks.
- **Control (build):** `restart_fix` is retired into `run_job` (analysis `j8`, `RETIRED_TASK_TYPES`), so a stored
  one is analyzed again once. The check (`c2`) asks the blind reader which other Kinds of the same job also fit
  (`task_types_also_fit`, at most 3, validated against the job's list), and one function decides a Kind hit for
  the report and the pause rule (`check::kind_agrees`).
- **Control (tests):** `a_reader_that_says_the_judges_kind_also_fits_agrees`, `the_pause_rule_counts_also_fits_the_same_way`,
  `also_fit_must_be_other_kinds_of_the_same_job`, `an_answer_stored_before_c2_still_reads`, and the eval
  `aiq analyze --eval --check`, which scores the reader's Kinds on the golden set, overlap cases and hedging apart.
- **Rule:** an agreement score over categories that overlap must let the reader say a second category fits, or
  it measures the list's overlap, not the analysis. Ask the person who knows the work before pausing on it.
- **Recurrence (2026-11-15, after c2 shipped in 0.1.67):** a check of 30 "Looking up a fact" tasks on the laptop still
  agreed on the Kind 14 times; "also fits" saved only 3. A counts-only probe (`find_overlap.py`) split the misses:
  7 read as `progress`, every one a short status question, and 8 as `research`, 7 of them long asks that gather many
  items from mail, meetings or chats. So the overlap was in the wording, not only in the scoring: `find` said "one
  fact" and nothing about status or round-ups. Control: analysis `j9` says where each of the three ends, a stored
  `find` from an older version is analyzed again once (`rung::KINDS_REWORDED`), and golden cases k09 to k14 (label
  g-k09 to g-k14) pin the boundary. A Kind that loses tasks to a reworded neighbour is listed there, so its past
  analyses are not kept by mistake.

### DC-089 — A record that says who sent a turn, read by a reader that never looks
- **Signature:** 2026-11-15, measured on Imran's laptop (`copilot_launch_signs.py`). His local app runs Copilot
  in autopilot mode; autopilot adds follow-up turns itself and marks each `isAutopilotContinuation: true`. AIQ's
  `typed_message` counted them as typed, so the app's 29 one-prompt sessions read as multi-prompt work and the
  set-aside rule (at most one typed prompt and a second sign) never looked at them. His own autopilot sessions held
  55 more such turns, each counted as a prompt he typed.
- **Why it survives:** the real-shaped fixture `copilot-2.jsonl` held two of these messages from 2026-11-09, and
  its expected count (5 typed) was read from the file's shape, not from who sent each line. Every hand-built test
  record had only `content` and `delivery`.
- **Sweep:** every reader of a tool's log that decides "typed": Copilot `typed_message` (import and live
  steering) now skips the flag. Claude Code reads its transcript's own markers (`isMeta`, sidechains, entrypoint).
  Copilot's live hook prompt has no such field; whether autopilot fires it is measured (`copilot_continuations.py`).
  **Measured 2026-11-23** (`live_autopilot.py`, laptop, matched by text): of 41 live Copilot sessions, 0 live
  prompts AIQ counted were autopilot turns (25 Copilot CLI and 243 VS Code prompts matched a typed record). The
  autopilot records there (7 in 3 sessions) have empty text and never reached AIQ live. The 11-15 "1 of 4" was a
  3-second nearness proxy, not a text match. A live check against the log was built and dropped: no leak to stop,
  and 8 of 33 Copilot CLI prompts (2 of 245 VS Code) found no record, so each would have waited 10 s. Lesson: a
  nearness proxy is a lead, never the count; match on the record's own content before building a fix.
- **Control (build):** `COPILOT_READER` 3 re-reads every Copilot file once, so past sessions are counted again.
- **Control (tests):** `autopilot_continuations_are_not_typed_turns`, `an_apps_autopilot_sessions_are_set_aside_and_imported_ones_are_read_again`,
  and in `copilot_shapes.rs` `autopilots_own_follow_ups_are_never_typed` on the real-shaped fixture (red before).
- **Rule:** when a real record has a field that says who or what sent it, the test asserts on it. A count
  "read from the fixture" must be read by meaning, not by shape.

### DC-090 — A read-only open that skips the newest rows
- **Signature:** 2026-11-15, the first paused-Kinds review page on Imran's laptop showed none of his paused
  readings. Its script opened the store `mode=ro&immutable=1`. `immutable` tells SQLite the file never changes, so
  it ignores the write-ahead log, where AIQ's newest rows sit until a checkpoint. Proven with a probe: 3 rows in
  the log, 0 seen through `immutable`.
- **Why it survives:** on an idle store the log is checkpointed and the two opens agree, so the scripts gave right
  answers most of the time. Seven investigation scripts had copied the same line.
- **Sweep:** every `sqlite3.connect` under `docs/investigations/`: six more scripts fixed to `mode=ro` with
  `PRAGMA query_only = ON`, as `Store::open_read_only` does.
- **Control (test):** `crates/aiq-store/tests/read_only_scripts.rs` fails on any investigation script that opens
  the store `immutable=1` (red on the old `rung_groups.py`).
- **Rule:** a reader of a live SQLite store in WAL mode never opens it `immutable`. Read-only is `mode=ro`.

### DC-091 — A file rewritten every pass, and a state that only looks one way
- **Signature:** 2026-11-15, Imran's laptop on 0.1.67. (a) `sync rename refused; writing in place`
  (`AIQ-SYNC-WRITE`, os error 5) four times in 41 minutes while sync said ok. Each pass rewrote `computer.json` and
  `sync-status.json` only to move a time stamp. Windows refuses a rename over a file another program holds open
  without delete sharing, and the Devbox reads both files through Remote Desktop's drive link every minute. Which
  file was refused is Inferred: the warning did not name it. (b) The second Devbox, still on 0.1.61 (store format
  12), showed "ok" on the laptop for 28 h. It could not take the laptop's format-13 files, and only the computer
  holding the newer files could tell.
- **Why it survives:** tests run on Linux, where a rename over an open file always works. Format skew was tested
  only from the side that receives newer files (`update`), never from the side that sends them.
- **Sweep:** every `write_whole` in `sync.rs`. Change files are new names (written once); relayed copies of
  `computer.json` were already written only when newer. Both every-pass rewrites now go through `write_if_changed`.
  Peer states: `known_peers` (out of reach) keeps `away`; only reached computers can be compared.
- **Control (tests):** `a_pass_with_nothing_new_rewrites_neither_computer_json_nor_the_status_file`,
  `a_computer_on_an_older_store_format_shows_behind_until_it_updates` (both red before),
  `a_file_written_in_place_is_named_on_the_pass_line_and_not_warned_about`,
  `computer_json_is_rewritten_only_when_what_it_says_changes`, and the Settings e2e line for an older AIQ.
- **Rule:** a file another computer reads is written only when its meaning changes. A version or format check
  looks both ways: "they are newer" and "they are older".

### DC-092 — A reader fix that waits for a command nobody runs
- **Signature:** 2026-11-15, Imran's laptop on 0.1.67 (`scheduled_marks.py`, read-only). The store still said
  `import.copilot_reader = 2` and the newest import run finished on 11-04. The autopilot fix of 0.1.66 (reader 3,
  DC-089) had reached none of the history: 6 of the 8 scheduled round-ups the accuracy check read as research still
  counted their autopilot follow-ups as typed, so the one-prompt set-aside rule never looked at them. The 0.1.66
  forecast (173 tasks with new ids) assumed a re-read that only `aiq import` by hand starts.
- **Why it survives:** the reader-change test ran `import::run` directly, so it proved what a re-read does, never
  that anything starts one. Every other version in AIQ (analysis, facts, rubric, label, check) is picked up by the
  background pass or the next check; this one alone had no trigger.
- **Sweep:** the versions AIQ stores: `JUDGE_VERSION`, `FACT_SET_VERSION`, `RUBRIC_VERSION` (background pass,
  `current_version`), label `PROMPT_VERSION` (new labels), `CHECK_VERSION` (next check, weekly re-check),
  `COPILOT_READER` (this one). Claude Code's reader has no version key: a change there reaches only new sessions.
  `open(P-16)`
- **Control (build):** `import::catch_up` runs in the background analysis pass, before analysis, when the person
  imported history once and a reader changed since; it reads past sessions again like `aiq import`, logs one line
  to judge.log, and a try that could not finish waits a day (`import.catch_up_ms`).
- **Control (tests):** `past_sessions_are_read_again_by_aiq_itself_when_a_reader_changed`.
- **Rule:** a version bump is not a fix until something AIQ runs by itself picks it up. Test the trigger, not only
  the effect.

### DC-093 — A flag the command never reads, taken as "go ahead"
- **Signature:** 2026-11-15, Imran's laptop on 0.1.68. To read the options before a dry run, `aiq import --help` was
  run. `import::cli` looked only for `--dry-run` and ignored every other argument, so it ran a real import (twice).
  The import was one he had approved, so no harm followed, but the dry run he expected never happened.
- **Why it survives:** each command reads the flags it knows with `args.contains(..)` and drops the rest, and
  `main` matches commands with a trailing `..`. Help existed only as `aiq --help`, so no test ever passed `--help`
  to a command.
- **Sweep:** every command in `main.rs` with a trailing `..` or `rest @ ..` passed `--help` on to the command.
  Measured: `import` wrote `aiq.db`. Read from the code (Inferred, not run): `analyze` and `analyze --check` would
  run analysis and spend requests, `pause` / `resume` would switch AIQ, `core` would start the core, `include` would
  count the folder. `install --help` fell through to the general help (exit 2), and `uninstall` / `forget` ask first.
- **Control (build):** `main` answers `--help` / `-h` after any command (except `hook`) with that command's help
  lines and exits 0 before dispatch. `aiq import` refuses any argument other than `--dry-run` with exit 2 before it
  opens the store. Only `import` refuses: every other command still runs when it is given a flag it does not know
  (`aiq pause --hlep` paused AIQ and exited 0, run on 2026-12-05). `open(P-17)`
- **Control (tests):** `tests/help_runs_nothing.rs`: `every_command_given_help_prints_its_usage_and_writes_nothing`
  (19 commands, both spellings, an empty home stays empty), `help_for_one_command_shows_only_its_lines`,
  `import_refuses_an_argument_it_does_not_know_before_reading_anything`. Red first: the 0.1.69 binary wrote
  `aiq.db` on `aiq import --help`.
- **Rule:** a command that writes or spends must refuse what it does not understand. Help is answered before any
  command runs, never left to each command.

### DC-094 — A verdict kept alive by the readings a re-analysis has not reached yet
- **Signature:** 2026-11-15, Imran's laptop on 0.1.68 (`pause_window.py`, read-only). In the morning a check of
  "Looking up a fact" read 30 tasks and agreed on 14. Then 0.1.68's rewording (j9, `KINDS_REWORDED`) and the
  history re-read had 25 of those 30 analyzed again. Their readings dropped out, as the pause rule intends. The
  pause then rested on the 5 tasks not yet redone (all j5, all disagreeing), and Home said "agreed only 0 of 5
  times". 52 find analyses from j3 to j5 were still waiting to be redone.
- **Why it survives:** the pause rule dropped a reading only once its task had been judged again. A task *waiting*
  to be judged again still counted. While a re-analysis runs, the readings left are the tasks it has not reached
  yet, so the leftover is a biased remainder, not a sample. The check sampler had the same gap: it could spend a
  request on an analysis about to be replaced.
- **Sweep:** everything that reads current judgments as evidence about a kind: `coaching::readings` (pause rule),
  `judge::check_candidates` (check and weekly re-check sampling). Coaching tips themselves read the current analysis
  and are refreshed by the re-analysis; they are not evidence about accuracy.
- **Control (build):** `rung::kind_outdated` (moved from judge.rs `list_outdated`) names every reason an analysis
  will be redone because its kind may change. The background queue, the pause rule and the check sampler all call
  the same function, so they can't disagree.
- **Control (tests):** `readings_of_analyses_waiting_to_be_redone_do_not_pause_a_kind` (red first: the old rule
  paused on 0 of 5 j8 readings) and the DC-094 lines in `check_reads_judged_tasks_blind_stores_each_reading_and_reports_agreement`.
- **Rule:** evidence about an analysis expires when the analysis is *due* to change, not only once it has changed.
  One function says what is due, and every reader asks it.

### DC-095 — Two computers that each think a copied session is theirs
- **Signature:** 2026-11-15, Imran's laptop and Devbox CPC-imran-SJZWD (`kinds_after.py`, `doubles_trace.py`,
  read-only). 33 tasks had two j7 analyses. The Devbox wrote each one first, and the laptop wrote it again 10 to 60
  minutes later. They came from 25 Copilot sessions present on both computers, with the same folder and the same
  file time to the millisecond (a copied profile). That cost about 66 extra premium requests.
- **Why it survives:** an imported task's id is `import:<tool>:<session>:<seq>`, the same on every computer that
  imports the file. Sync's `INSERT OR IGNORE` drops the other computer's copy of a session this computer already
  holds, so each store sees the session as its own (`computer IS NULL`). "Only the computer that saw a task
  analyzes it" was checked by `computer`, which can't tell "only here" from "here too".
- **Sweep:** every reader that decides "this computer analyzes it": the judge queue (background pass, `aiq analyze`,
  `aiq analyze --dry-run` and `--versions`). Home's "waiting" count counts only tasks with no analysis at all, so it
  is not affected. Accuracy checks are each computer's own and are not synced.
- **Control (build):** `Store::analyzed_elsewhere` lists the tasks whose newest analysis another computer wrote,
  while that computer still syncs. `judge::queue_here` leaves those tasks to it, unless the task grew here (DC-222; the other
  copy can't see the new prompts). A computer silent for 14 days (`ELSEWHERE_HEARD_WITHIN_MS`) hands its tasks
  back. After one sync both stores agree on the newest analysis, so a version change is redone by one computer.
- **Not covered:** two computers that analyze the same new task before either syncs still both pay once. Neither
  can know of the other until a file arrives. `accepted(neither computer can know of the other before a file arrives)`
- **Control (tests):** `a_task_another_computer_analyzed_last_is_left_to_it` (red with the guard off: "the Devbox
  redoes it").
- **Rule:** when two copies can share one id, "who owns it" must be decided from data both sides end up holding,
  never from where each side first saw it.

### DC-096 — A coach that falls silent once the current rung's habits are done
- **Signature:** 2026-12-01, Imran's laptop store (read-only replay of `coaching::Cache`). No next-step tip was decided
  after 23 Nov. Since 21 Nov, 15 code and doc tasks had a known kind but every row was "not sure": every step-1 and
  step-2 code habit was Adopted (written brief 15 of 16, test output 9 of 12, whole task handed over 13 of 19), so
  `rate` found no move at today's rung and stopped. The rung stayed at Assisted mostly because the check fact was
  unknown (99 of 138 rung-1 code tasks), which no habit can move. Another 16 tasks were progress checks, which
  get no rung by design, counted as lost question tips.
- **Why it survives:** the row rule looked only at moves of today's rung, and only through `moves_for`, which needs
  a confident "no" at the next rung's gate. A person who has done everything at that rung, or whose gate AIQ can't
  read, got nothing. The goal (help people climb) was not encoded as a rule, only implied by the move table.
- **Sweep:** kind rows and job rows (both through `rate`); a row whose tasks are all Uncertain (no rung at all) took
  the same early return. The live tip, Home's "could reach" and the reach split all read these rows. The funnel and
  dry-day note read `tip_path` steps, where progress checks fell into `label_not_coached`.
- **Control (build):** `coach::next_habits` (named next_habit_row at first): when no move clears the majority, coach the habit these tasks show
  least, from the lowest step at or above today with one not adopted, not flagged, and missing on most of at least
  `recurring_min` tasks where AIQ could see it (Uncertain tasks included, through `observe_seen`). A sure
  `ask_research`/`progress` label records `Step::ProgressCheck`, which leaves the funnel's tasks, lost list and dry days.
- **Control (tests):** `with_every_habit_at_the_rung_adopted_the_next_rungs_habit_is_coached`,
  `tasks_uncertain_because_the_check_is_unknown_still_get_the_next_habit` (both red before: "not_sure"),
  `progress_checks_need_no_tip_and_never_make_a_day_dry`, `a_sure_progress_check_label_needs_no_tip_and_leaves_the_counts`.
- **Rule:** a coach must always have a next step while the person has a habit left to learn. "Nothing at this rung"
  means look one rung up, never silence.

### DC-097 — A rung gate that needs evidence the logs can't show
- **Signature:** 2026-12-01, Imran's laptop store (read-only probe, 30 days). 99 of 137 sure rung-1 code tasks were
  held at Assisted only because AIQ couldn't tell whether the output was checked. Of 122 such tasks, 93 had no
  prompt after the agent's first reply: the check happens in the editor or the terminal, off the transcript. The
  analysis prompt said the same ("not 2 if output is used unchecked"), so the model's own rung was also 1 on most.
  Imran: "I think we should assume that the user does this."
- **Why it survives:** an unknown fact and a confident "no" both failed the gate, and r3 only stopped the same
  unknown from lowering twice. The rule asked for proof of a habit AIQ has no way to see on most surfaces.
- **Sweep:** the F6 need in `directed`, `delegated` and `missing` (rungs 2 and 3; 4 reads 3); the Directed line of
  `SYSTEM`, which the check reader shares through `check_system`. F4, F13 and F1 are read from the prompt or the
  logs, so they can be seen; F9 is always unknown and gates Factory only (parked, see aiq-rung-habits-proposal).
- **Control (build):** r4 `rung::checked`: an F6 with no dispute counts unless it is a confident no. j10 tells the
  model to assume the check. `check_assumed_may_change` plus judge.rs `check_assumed` analyze again, once, the tasks
  from the last 60 days whose F6 was not told; older ones keep their analysis (r3 and j9 are kept).
- **Control (tests):** `a_check_aiq_could_not_see_is_assumed_and_a_confident_no_still_counts`,
  `the_prompt_assumes_the_check_at_directed`, `only_untold_checks_from_before_j10_are_read_again`, the queue window
  in `an_earlier_versions_analysis_stays_only_with_a_kind_on_todays_list`, and the re-recorded golden replay.
- **Rule:** a gate may only ask for a fact AIQ can observe. When the evidence lives off the transcript, assume the
  common case and fail only on a confident sign of the opposite.

### DC-098 — A version bump re-runs a "read again once" rule meant for an older change
- **Signature:** 2026-12-01, 0.1.72 on Imran's laptop. The re-analysis for j10 (assume the check, DC-097) was forecast at
  about 106 tasks and queued about 186. Measured on a store copy with the real queue: of the 89 tasks redone in the
  first hours, 64 were j9 analyses with no job or the kind `other`, and 60 more waited, from any age. j10 changed
  only the Directed line; those tasks had already been read against today's kinds list.
- **Why it survives:** `kind_outdated` keyed the Kinds re-cut rule (11-14: a task with no job, `other` or no kind is
  read again once) on "any version that is not today's". Each bump of `JUDGE_VERSION` turned the last version into a
  kept one and re-armed the rule. The test encoded it: it took the newest kept version as an example of "outdated".
  The forecast read the F6 rule alone, so it could not see the second rule.
- **Sweep:** `kind_outdated` (no job, `other`, no kind; a retired kind and `KINDS_REWORDED` were already keyed to
  versions that existed when the list changed). Latent sibling: `brief_may_change` in judge.rs is keyed on "fact set
  is not today's", so a future fs6 would read fs5 analyses again for a brief fs5 already read; key it to fs5 when fs6
  is cut. Rubric changes are keyed on r1 and on the placement text, not on the version.
- **Control (build):** `rung::KINDS_LIST_VERSION` (j9): an unnamed kind is read again only when its analysis is
  older than the list. Bump it only with a list or job-line change.
- **Control (tests):** `unnamed_kinds_are_read_again_only_from_before_todays_list` (red before: j9 `other` was
  outdated under j10); judge.rs version test now uses j8 as its kept-but-older example.
- **Rule:** a "read again once" rule names the version of the change that motivated it. Before any version bump,
  forecast the queue with the real `queue` on a store copy, not with one rule's own predicate.
- **Recurrence note (r5, 2026-12-01):** the same signature had a second cause in DC-097's own control: runs that
  disagree on F6 still counted as "couldn't tell". After the j10 re-analysis the two Copilot runs (Sol, then Luna)
  split on F6 for 80 of 243 tasks, the two Claude runs for 2 of 63. Imran: "assume the user checked - unless there is
  clear evidence to the contrary". r5 `checked` fails only on a confident no; `split_check_may_change` re-reads the
  held-down ones in the 60-day window (measured with the real queue on a laptop copy: 22 tasks). Test:
  `only_judgments_held_down_by_a_split_check_are_read_again`.
- **Recurrence note (fs6, 2026-12-04):** the latent sibling this sweep names shipped when fs6 was cut, and
  `split_check_may_change` had the same shape waiting for r6. Both are fixed in DC-175, with a test that runs the
  queue twice.

### DC-099 — A private name written where the public can read it
- **Signature:** 2026-12-01, the whole-product review. The team tips repo's address is private: by option B
  (2026-11-08) it ships inside the program and is never written in this repo. A search of the tracked files found
  its host name twice, in a logged prompt in the audit log and in a test comment in `team_tips.rs`. Both came from
  the change that built option B. That change's pull request description names the host and the repo too.
- **Why it survives:** the rule was prose only (a comment, `docs/team-tips/README.md`, project memory), and nothing
  ran it. A repo check cannot name what the repo must not hold, so no grep rule was written. The session that knew
  the address wrote the audit entry, the comment and the description, and an audit entry stores its prompt word
  for word (AL4: redact before logging).
- **Sweep (measured 2026-12-02, counts only, no name printed):** tracked files: 2 lines, the host only; the owner
  and repo names are in none. Git history over every branch, tag and pull request head (1,025 commits): one change
  brought the host in, as a squash and its branch commit; it is still in the same two files at 45 of 74 tags, 84 of
  241 branches and 116 of 325 pull request heads. No commit message, tag message or ref name holds a part. Issue
  and pull request text and comments (326 and 13): one description. Release notes: none. Release zips: `aiq.exe`
  holds the address by design (option B): present in the first release after the change and in the latest, absent
  in the one before.
- **Control (CI):** `.github/workflows/private-names.yml` runs `.github/scripts/private_names.py` on every pull
  request and every push to main, with no path filter. It reads the address from the secret the release uses, so
  the repo still holds no private name. It fails when any part (host, owner, repo, in any letter case) is in a
  tracked file's content or path, in the pull request's title or description, in the message of a commit the pull
  request adds, or in a pushed commit message. A name in a pull request's commit message is caught there, before a
  merge takes it into main's history; for that the job checks out the whole history, and a run that cannot read
  the pull request's commits fails. It prints a path and a line number, never the text it found. A run that should
  have the address and does not fails; a pull request from a fork cannot read the secret and is not checked.
  `accepted(a fork's run has no secret; the push to main after its merge is checked)`
- **Control (tests):** `.github/scripts/test_private_names.py` runs in the same workflow before the check: a name
  planted in a logged prompt, a comment, a UTF-16 file, a path, a pull request description, a commit message of
  the pull request and a pushed commit message each fail, and no output holds the planted name. Red before the
  fix: on main the check found both lines.
- **Instances:** the test comment now says "the team's git host". In the logged prompt the name is now
  `[REDACTED:internal-host]`: an agent's edit of a past audit entry was stopped, the owner approved it on
  2026-12-02, and a new audit entry records the edit (AL4, AL6). The description of the pull request that brought
  the name in was edited the same day; its old text stays in that pull request's edit history until the owner
  deletes the revision there.
- **Not covered:** a branch that has no pull request yet (nothing runs until one opens); Actions logs; a fork. Old
  commits, tags and release files are unchanged: rewriting history is the owner's decision.
  `accepted(a check on the server runs after the push; the rule for agents below is the control before it)`
- **Rule:** a rule about a name that must never be written needs a check that reads the secret itself. An agent
  that knows a private name writes "the team's git host", never the name: in code, logs, commit messages and pull
  request text.

### DC-100 — A generated doc whose hand-written rule prose is not tied to the rules it restates
- **Signature:** 2026-12-01 whole-product review of 0.1.73. `docs/rungs-and-habits.md` is generated, and its CI
  check (#324) went green while two of its sentences were false: #325 changed the F6 rule (a split counts as
  checked) three hours after #324 landed and touched neither the doc nor its generator. The same review found seven
  more plan statements that differ from the code: Delegated does not re-test Directed's needs; a check AIQ can't
  see can count against you; "Always a next habit" fails after Don't show again, Snooze or a flag; the rung-model
  accuracy bar is applied nowhere; the coaching spec promises encryption at rest, three platforms, an on-device
  model and "nothing leaves the device"; the privacy page says the accuracy check runs only when you run it and the
  update check runs once a day.
- **Why it survives:** the generator reads the pack, the Kinds and the rung words from code, but its rung and
  coaching sentences are hand-written strings, and `docs.yml` ran only when the pack, the Kinds, the rung words or
  the generator changed. A rule change in `rung.rs` or `coach.rs` could not fail any check. The specs, the privacy
  page and the threat model have no check at all; they were written before the feature and not reopened when the
  behaviour moved (r4, r5, sync, the weekly re-check, the 15-minute Home check).
- **Sweep:** the nine statements above (fixed in this change); `README.md` repeated "a daily update check" (fixed);
  the threat model and privacy review listed SQLCipher, signed packs, the WASM sandbox and signed updates as
  controls and had no rows for sync, updates, team tips or kind labels (brought up to date). Not swept here: the
  guide, README and landing page say Directed means you "check what it gives you" while the rule assumes the check
  (review "Plans", three meanings of Directed); four specs and five ADRs past their review date. `open(P-18)`
- **Control (build):** the generator fingerprints the bodies of the rule functions its prose restates
  (`RULE_SOURCES`: `checked`, `directed`, `delegated`, `place`, `rate`, `next_habits`, `moves_for`, `tip_pref`
  and others, plus `FACT_THRESHOLD`) into the doc. `--check` fails with "a rung or coaching rule changed" when one
  of them changes and the doc was not regenerated, and fails when a listed function is renamed or removed.
  `docs.yml` now runs on `rung.rs` and `coach.rs`. It cannot read the prose: it forces a look at the sentences, not
  a correct one.
- **Control (tests):** red first, run locally: putting back the pre-r5 `checked` rule fails `--check` with the
  rule message; renaming `delegated` fails with "not found"; a test-only line appended to `coach.rs` stays green.
- **Rule:** a generated doc's hand-written prose is tied by a fingerprint to the code it restates, and a spec or
  privacy statement about behaviour is re-checked in the same PR that changes the behaviour.

### DC-101 — A release tested only against itself, never from what people already have
- **Signature:** 2026-12-01 whole-product review, finding U. Every release step installed the new build over itself
  under a made-up higher number (`v99.0.0`), on a store that held a handful of test rows. No step started from the
  release people actually run, with a store that had real rows in it. A store-format change, or a core that cannot
  start on real data, would first be seen on people's computers, and updates install by themselves.
- **Why it survives:** the self-update tests prove the update *machinery* (checksum, waiting, swap, put back) and pass
  every time, so the gap looks covered. The design gate G4 ("upgrade from the previous release keeps the store")
  stayed "Not run" in `docs/design/private-alpha.md` since the alpha started.
- **Sweep:** release.yml steps (all over-itself or stand-in zips); `packaging/windows/tests/*` (network stand-ins);
  `aiq-store` tests migrate stores built by this build's own earlier migrations (`Store::open_with(.., &MIGRATIONS[..n])`
  in tests/store.rs and tests/sync.rs), never a store a released build wrote. Not covered still: going back across
  a store-format change (finding U, a separate fix). `closed(DC-207)`
- **Control (CI gate):** the release workflow's `upgrade-from-published` job
  (`packaging/windows/tests/upgrade-from-published.ps1`): installs the newest published release older than the build
  with its own install.ps1, seeds the store through that release's `aiq import`, hooks and settings, updates with that
  release's `upgrade.ps1 -Check -Apply` from a stand-in feed offering this build, then fails unless the updated core
  runs and answers, the store's format number equals this build's migration count, no table lost rows, the seeded
  prompt text is still there and a new prompt is stored. `draft-release` needs it, so no draft without it. It also
  runs on any PR that touches `crates/aiq-store/**`.
- **Rule:** a release test starts from what people have (the last published build and a store it wrote), not from
  the build under test.

### DC-110 — A privacy promise held by a short list nobody measured against real shapes
- **Signature:** 2026-12-01 whole-product review of 0.1.73, finding X. The landing page says prompts are kept "with
  secrets removed". Of 31 realistic secret shapes run through the shipped `secrets::redact`, 17 were kept in full
  and then stored, synced and sent in analysis calls: an Azure SAS `sig=`, an HTTP Basic header, an Azure DevOps PAT
  (52 and 84 characters), an API Management subscription key, a `--password` flag, a PGP private key block, a
  `Cookie:` header, Stripe and Hugging Face keys, a SendGrid key, Slack and Discord webhooks, an Azure Functions
  `code=`, a Google OAuth `ya29.` token, a .netrc `password`, an Entra client secret. The README also says "Logs
  never contain prompt text", while a failed analysis or label call wrote up to 300 characters of the tool's
  output or the model's answer to judge.log / label.log, the diagnostics file carried them, and Home showed them.
- **Why it survives:** the canary set was written with the list (15 shapes the scanner already knew), so it could
  only prove the list against itself. Nothing measured the promise from the outside. The log line was added for a
  real diagnostic need (DC-055) and "the tool's words" read as the tool's, not as the task's: a model answer that
  fails the schema, or an error that echoes its input, quotes the prompt.
- **Sweep:** every place that writes text from outside AIQ to a file: judge.log `failed` lines and label.log `why`
  lines (fixed); copilot-check lines hold `--version` output only (no task text, kept); upgrade logs hold installer
  output (no task text). Every reader of those lines: Home's Task page (`judge_log_reply`), the diagnostics file
  (`tail`, `label_why`), both now map old lines through the same word list, so text written before the fix never
  leaves the computer.
- **Control (build):** `redact` knows the 17 shapes (webhooks, Basic, SendGrid, bare DevOps/Entra tokens, cookies,
  flag and .netrc values, PGP blocks, `sig`/`code` with a 20-character floor). `aiq_contracts::judge::why_code`
  turns a failure detail into one word from `WHY_CODES`; the logs and the diagnostics file carry only that word;
  Home says it in plain words ("It asked AIQ to slow down").
- **Control (tests):** `crates/aiq-domain/tests/secret_shapes.rs` (the 31 shapes, each in its usual setting; red
  before: 17 of 31 kept). False-hit and linear-time guards in `secrets.rs` (`code=200`, `cookie: it expires`,
  `--password flag`, `Basic usage`, a git sha). `why_code_names_the_cause_and_never_returns_the_text`;
  judge.rs `failures_wait_out…` and label.rs `a_failed_call_writes_only_a_cause_word…` assert the task's words are
  absent; diagnostics `a_failed_label_carries_only_its_cause_word` reads a pre-fix line.
- **Rule:** a privacy promise ships with an outside test set built from the world's shapes, not from the code's
  list. A log never takes text from a tool or a model; it takes a code from a fixed list.
- **Sibling (same review, 2026-12-02):** the privacy page says team tips exist "only in builds made with a team
  tips repo", yet AIQ adopted the first valid `team-tips.toml` one level inside common code folders, with no
  question, and showed its lines as "Tool to try". Imran chose to stop looking: only the download or a folder the
  person picks counts, and a clone an older AIQ found is forgotten at the first search. Test:
  `a_file_in_a_code_folder_is_never_used_by_itself_and_the_persons_choice_or_off_wins`.

### DC-111 — A release build that takes its tools by a tag that can move
- **Signature:** 2026-12-01 review, finding X. `release.yml` took `actions/checkout`, `dtolnay/rust-toolchain`,
  `Swatinem/rust-cache`, `actions/setup-node` and the artifact actions by tag or branch, while installs default to
  automatic updates. The checksum is made in the same run, so it cannot catch a bad build. A risk, not a defect.
- **Why it survives:** tags read as versions, and nothing in CI looks at `uses:` lines.
- **Sweep:** every workflow (`uses:` lines: 30 at first, 33 after #327 and #333 landed; the test caught the 2 new loose ones), all now pinned to the commit
  their tag named on 2026-12-02 (`git ls-remote`), with the tag kept as a comment. `dtolnay/rust-toolchain` reads
  its toolchain from the ref, so each use now says `toolchain: stable`.
- **Control (test):** `crates/aiq/tests/workflows_pinned.rs` fails on any `uses:` that is not a 40-character
  commit (red on the old workflows); rust.yml now runs on any workflow change.
- **Rule:** a workflow takes an action by commit, tag as a comment; an update is a reviewed one-line change.

### DC-120 — A copy check that matches words, not the moment, drops a message typed twice
- **Signature:** review K (2026-12-01, 0.1.73). A Copilot message typed into a running turn (`steering`, read from
  Copilot's log because no hook fires for it) was skipped when its words matched any stored prompt of the session,
  for example "try again". Measured: 3 stored of 4 typed.
- **Why it survives:** the check guarded a copy the hook might also send, and every test used distinct words.
- **Sweep:** `prompt_text_seen` was the only text-equality match in the store; the import path dedupes by id. The
  counting line after the ingest used the same text check and is now `has_event` on the message's own id.
- **Control (build):** `Store::prompt_text_near` matches the hook's copy by text **and** time (10 s,
  `HOOK_COPY_WINDOW_MS`, with an `assume:` on the window). `open(P-20)`
- **Control (test):** `a_steering_message_that_repeats_an_earlier_prompt_is_still_stored` (red: 2 of 4 stored).
- **Rule:** a copy is the same event at the same moment. Never dedupe a person's words by text alone.

### DC-121 — A size cap applied before parsing turns "cut the prompt" into "lose the prompt"
- **Signature:** review K. The hook read 256 KiB of the payload, so a paste past it left cut JSON that did not
  parse: `AIQ-HOOK-PARSE`, nothing sent, nothing spooled (measured: a 315,967-byte payload). AIQ keeps 64 KiB of a
  prompt, so a cut copy was the intent.
- **Why it survives:** the cap protected the hook's time; the random-bytes test only checked exit 0 and no output,
  and no test sent a valid payload over the cap.
- **Sweep:** the status-line reader caps at 64 KiB, but its payload holds no prompt (a cut one shows no line; nothing
  is stored). The core's log readers already store "not recorded: too_large" instead of guessing.
- **Control (build):** the hook reads up to 16 MiB (`MAX_STDIN`), parses, then cuts the prompt (first to 4x the kept
  size before secret removal, then to 64 KiB). Past 16 MiB it counts `AIQ-HOOK-TOO-LARGE`, so the residual is never
  silent. Measured with a debug build: 315 KB 22 ms, 4 MB 36 ms, 16 MB 110 ms.
- **Control (tests):** `e2e_a_very_large_paste_is_kept_cut_not_lost` (red: no prompt stored),
  `a_huge_prompt_is_cut_to_the_kept_size_and_marked`; the random-bytes test now writes 17 MiB, so the drain past the
  bound stays covered (DC-002).
- **Rule:** bound the input you parse generously and cut the field you keep; never cut structured input to the size
  of one of its fields.

### DC-122 — A drain that removes each item as it reads drops the ones it took when a later one fails
- **Signature:** review K. `take_frames` read and removed spool files one by one and returned an error at the first
  file it could not read; the core logged a warning and the frames already taken were gone (measured: two prompts).
  A scanner holding a file on Windows is the likely cause.
- **Why it survives:** spool tests used readable files only.
- **Sweep:** the legacy single-file `spool::take` has the same shape, but only hooks before #222 (2026-11-09) write
  that file. The team-tips, export and judge caches remove derived files, not the only copy of a prompt.
- **Control (build):** `take_frames` reads without removing and counts an unreadable file (`AIQ-SPOOL-UNREADABLE`);
  `drain_spool` removes the files only after their frames are ingested. A file that cannot be removed is read again
  next time and dropped as a copy (DC-123).
- **Control (tests):** `one_unreadable_spool_file_loses_no_prompt` (red: 0 of 4 stored),
  `one_unreadable_frame_file_loses_no_frame`.
- **Rule:** remove the only copy of an item after the item is safe, and let one bad item fail alone.

### DC-123 — A copy check that only looks at what was stored lets a left-out event in on its second try
- **Signature:** review K. When the hook's send runs late, the event also waits in the spool (DC-059). The core
  dropped a copy only if it was stored or held, so a copy of an event it had **left out** was decided again as new.
  Measured: a scheduled Claude Code turn (the first copy took its transcript record, so past the 10 s wait the copy
  counted as typed) and a held first prompt (the copy looked like the person's second prompt and rescued it).
- **Why it survives:** DC-059's control covered stored and held events; left-out ones leave no row by design.
- **Sweep:** every outcome of `ingest_inner` (stored, any skip, the per-turn rule's decision for a held prompt).
  Held events (`rc-pending`) are not decided yet and are re-ingested by id, so they are not remembered until decided.
  Not covered: a copy that arrives after a core restart (the memory is in process; copies arrive within seconds).
  `open(P-21)`
- **Control (build):** `Service::decided`, the newest 4,096 decided event ids, checked before any rule.
- **Control (tests):** `a_second_copy_of_a_scheduled_turn_is_not_stored`,
  `a_second_copy_of_a_held_first_prompt_does_not_rescue_it` (both red before).
- **Rule:** at-least-once delivery needs a memory of every decision, not only of the rows a decision wrote.

### DC-130 — A delete that clears one copy of data AIQ keeps in several places
- **Signature:** 2026-12-01 whole-product review of 0.1.73, finding D. "Delete everything" removed the store and left
  `sync/` (Imran's laptop: 2,330 change files, 47.4 MB, every synced prompt as plain JSON); the next store found
  another computer's folder there, joined sync by itself and loaded everything back. "Delete this prompt" cleared
  one `content` row and left the words in the imported copy of the same session (the usual case: 51 of 67 live
  prompts had one, twins.rs), in the analysis's sentences, and in the change files on every computer. A third
  computer that applied the delete before the prompt row kept the text for good.
- **Why it survives:** each delete was written when its data lived in one place (#23, schema v1). Import (v4),
  analyses (v5) and sync (v12) each added a copy and none reopened the deletes. The tests of each delete used a
  store with no imported copy, no analysis and no sync folder, and a delete was an event applied once, not a fact.
- **Sweep:** `forget_content` and the sync `apply_delete` now run one function (`aiq_store::forget`); `forget
  --all` (`server::forget_files`, also the core-down path) now removes `sync/`. Checked and left: `forget_imported`
  clears every imported table and travels already; `event` rows keep no text; `judge_call`, `kind_label`,
  `type_guess`, `signal` and `turn_action` hold no prompt text; `aiq export` reads the store and so follows it. Not
  swept: the core's in-memory detector on a computer that receives a delete keeps the text until the next restart
  (the local delete rebuilds it); text a provider kept from an analysis call is outside AIQ. `open(P-22)`
- **Control (build):** the delete is a standing fact. `sync_apply`, `put_import_session` and the change-file sweep
  (`sync::scrub`) pass every row through `Forgotten::redact`, so a copy that arrives after its delete is cleared
  before it is stored. The core sweeps the standing deletes once at start. "Delete everything" writes
  `sync-left.json`; the next store starts with sync off and never keeps the old identity's files; other computers
  write nothing into a home whose status says sync is off.
- **Control (tests):** `crates/aiq-store/tests/forget.rs` (imported copy, analysis of either copy, re-import, two
  and three computers with the delete first, a change file cleared at the same length that still applies, the
  sweep); `crates/aiq-core/tests/sync.rs` `delete_everything_on_a_synced_computer_…`,
  `delete_everything_on_a_computer_that_never_synced_…`, `deleting_a_prompt_clears_it_from_the_change_files_…`.
  Red first, run locally: without `sync::leave` in `forget_files` both delete-everything tests fail.
- **Rule:** a delete names every place its data is copied to (store tables, files on disk, other computers) and has
  a test with each copy present; a feature that adds a copy reopens the deletes in the same PR.
### DC-140 — One answer, hold or outage that silences every later tip of its kind
- **Signature:** 2026-12-01 whole-product review (section T, probes on 0.1.73). After "Don't show again" on one tip,
  0 tips on 4 later tasks whose analyses supported three other habits (snooze: the same for 7 days). A flag on one
  kind silenced every kind of its job coached through the job's row. A tip held at the first prompt for the quiet
  time was gone for the whole task (held at minute 26, turn ended at minute 46, no tip). A Claude Code tip waiting
  from a short first turn printed at the end of a later, unrelated task and held that task's own tip. A tool at a
  usage limit was called for every waiting task, three rounds, then every task was given up (stand-in tools: 30
  calls, 0 analyses, Home "done"). The next-habit path (DC-096) counted a "no" below the move's confidence floor.
- **Why it survives:** each rule was written for the single tip in front of it ("drop this tip"), and the tests
  asserted that drop. Nothing asked what happens to the next task: a per-tip answer was stored on the row, a hold was
  a final decision, and a per-task retry rule had no notion of a tool that fails for everyone.
- **Sweep:** kind rows and job rows (`coach::rate`, both paths); the live decision (`decide_kind`); every hold reason
  of the trigger engine (budget holds vs tip holds); the ready rule in the store; the session's waiting tip at a new
  task; the judge run loop and the check run loop (the check loop keeps its own two stops: it samples, so a streak there
  costs few calls; next step if checks grow `accepted(the check samples, so a streak of failures there costs few calls)`);
  Home's analysis state, banner, sidebar, task page and the status-line note.
- **Control (build):** `coach::skipped` folds tips turned off or snoozed into the skip set with adopted habits; a
  flagged move is skipped, never the row's end (`TypeRow.flagged` keeps Home's Undo); rows carry ranked `candidates`
  and the live tip takes the first the person has not answered, skipping a move flagged for the task's own kind only;
  `job_rows` reads no flags. `next_habits` uses `observe_floored`. A budget hold (quiet time, another tip waiting, daily
  cap, one a session) is decided again at each turn end of its open task (`redecide_held`, counter
  `AIQ-CARD-REDECIDED`); ready now means "newest decision is show_ready". A new task expires the session's earlier
  waiting tip. `Store::tools_down` reports a tool whose newest calls failed on `FAILING_TASKS` (3) tasks in a row as
  "failing"; the judge run stops calling it at that count, and later runs try one task at most hourly.
- **Control (tests):** `a_tip_turned_off_or_snoozed_is_skipped_and_the_next_move_coached`,
  `a_flagged_move_is_never_coached_and_undo_restores_it`, `the_next_habit_path_applies_each_moves_confidence_floor`,
  `a_flag_stays_on_its_own_kind_when_the_jobs_row_coaches`, `a_tip_held_for_the_quiet_time_shows_at_a_later_turn_end_of_its_task`,
  `a_new_task_expires_the_earlier_tasks_waiting_tip_and_gets_its_own`,
  `a_tool_failing_task_after_task_is_stopped_without_spending_the_queues_tries`, and the changed
  `off_snooze_and_quiet_period_hold_the_tip`, `flagged_type_and_setting_off_raise_no_card`,
  `every_new_task_ends_its_tip_path_at_a_counted_step`; Home e2e for the Undo line and the "keeps failing" banner. Each
  new core test was run red against the code without its fix.
- **Rule:** a person's answer, a hold or a failure applies to the thing it was about, never to everything after it.
  When a rule drops or holds, a test must show what the next task gets.

### DC-150 — A status that collapses every failure into "nothing there", so the fix button never appears
- **Signature:** 2026-12-02, found while building Settings > Team tips > Another repo. Settings has a **Sign in**
  state (`sign_in`, from outcome `no_access`) and a **Git** state (`no_git`, from `git_missing`), but the core's
  search returned `"none"` whenever no copy existed, whatever the download said. So a person who had never
  downloaded the team's file (the only person who needs Sign in) always saw "No team tool suggestions", and the
  Sign in button could not appear. Measured by reading `search` at main 2f08ded (`(None, _) => "none"` came first).
- **Why it survives:** the download test always had a good copy before it went offline, so every `no_access` it
  checked came with a copy. No test started from nothing and failed.
- **Sweep:** `search` (fixed); `last_outcome` readers: Home `TeamTips::read` (maps `no_access` and `git_missing`
  only with no copy, now reachable), `aiq team-tips` `source_line` (same). `git_timeout` now also reaches Home and
  reads as "none" there (no button applies).
- **Control (test):** `downloads_the_teams_file_keeps_it_current_and_keeps_it_when_offline` now ends with a
  changed repo AIQ can't reach: no copy, outcome `no_access`, so Settings offers Sign in.
- **Rule:** a state a screen offers a button for needs a test that reaches it from an empty start.

### DC-151 — A long first run that reports only when it ends, so the screen looks empty, not busy
- **Signature:** 2026-12-02, Imran: a new Devbox (CPC-imran-J4TX3) "doesn't display much" right after joining sync.
  Measured read-only on the laptop: it joined 15:26Z with 2,362 files (46k rows) to apply. One pass applied them all
  and wrote `sync-status.json` only at its end, and Settings read "In sync" from the first file. Nothing said history
  was still arriving, so a sparse Home read as "AIQ has little to show".
- **Why it survives:** every sync test used a handful of files, so a pass always finished at once.
- **Sweep:** sync first pass (fixed). Other long first runs: analysis of imported history already shows "N of M
  analyzed" (first-run-analysis); history import is per session and Home shows what arrives. No other work
  writes its status only at the end.
- **Control (tests):** `a_computer_that_just_joined_shows_the_history_still_to_arrive_and_catches_up_pass_by_pass`,
  `a_file_that_will_not_apply_is_not_counted_as_catching_up`; Home e2e "sync: a computer that just joined says its
  history is still arriving".
- **Rule:** work that can run longer than a refresh reports progress as it goes, and a test drives it with a budget
  small enough to stop partway.

### DC-160 — A tip that names the habit but not the step, or a step the analysis cannot credit
- **Signature:** 2026-12-02, Imran's Copilot CLI status line: "AIQ tip: this looks like writing a spec or PRD. A
  check between steps would let agents run it alone · aiq show". He could not tell what to do. Measured: all 28
  habits' status lines were the `noticed` sentence only, so 0 of 28 named an action; `aiq show` said "a test or
  check" and `<check>`. The line was 110 characters (the pack test allowed 125, the project rule is about 104). Typed at
  the Copilot prompt, `aiq show` is a request to the model. A first rewrite for the spec tip ("check each section
  against the requirements") would have coached a step the analysis never counts for that habit (F8 needs the agent
  to run a test, lint or check command, `rung::check_rule`).
- **Why it survives:** the habit text was written once per habit, for every kind of task, so it could only name the
  habit. The length test measured the old sentence, not what a person reads. Nothing tied the coached action to the
  rule that credits it.
- **Sweep:** all 28 moves (status line, Try this, Starter); every kind, retired kinds and the job fallbacks; the
  waiting marker; Home's Rung guide and each kind's next step (`aiq-home`, which read the pack text directly and first
  showed `{run}` raw, caught by the fixture contract); README and the landing page examples; `docs/rungs-and-habits.md`.
- **Control (build):** each move has a `status` line ("Recently, …. Try: …"); the pack has a check per kind
  (`checks."job.kind"`, else `job`) with `review` (proof for the person, F6) and `run` (a check the agent runs, F3 and
  F8); `compose_move` fills `{review}` / `{run}` in the status line, Try this and the Starter. The line ends
  `· more: !aiq show` (Copilot CLI runs a `!` line in the shell).
- **Control (tests):** `every_status_line_names_its_step_and_fits_for_every_kind` (every move × every kind ≤ 104
  characters through the real composer and renderer, no unfilled slot), and
  `every_kind_has_a_check_and_every_run_check_is_one_the_analysis_counts` (F3/F8 moves use `{run}`, F6 moves use
  `{review}`, every `run` names a counted check word), `home_shows_every_habit_with_its_check_filled_never_a_slot`
  (run red without the Home fix); `PackV1::validate` requires a "Recently, " status per move.
- **Rule:** a tip names the step the person takes, in words they can paste, for their kind of task, and only a step
  the analysis would credit.

### DC-161 — A computer's failure whose reason stays on that computer, so no other computer can say why
- **Signature:** 2026-12-02/03. Devbox CPC-imran-J4TX3 failed all 72 analysis calls and both label calls from
  11-10 to 12-02, each in 0.7 to 1 s, through Copilot CLI. The laptop's synced copy showed only `outcome=error
  code=AIQ-JUDGE-ERROR`. The cause word was in J4TX3's own `judge.log`, which no other computer and no cloud session
  can read, so three weeks of failures could not be explained from the laptop.
- **Why it survives:** sync carries the facts (each call's outcome and code) but not the diagnosis. Each log was built
  for "this computer's diagnostics file", and a computer that is reached only now and then over Remote Desktop has no
  one reading its files.
- **Sweep:** analysis calls (fixed: cause word and shape per tool, Copilot version). Label calls write the shape to
  label.log (on that computer only; they share the tool, so the analysis note covers the tool's health). Sync's own
  errors are already in each computer's status. Update failures stay in that computer's `upgrade-log.txt`: the next
  instance of this class if a Devbox's updates fail (not seen yet: J4TX3 installs each release within minutes).
  `open(P-23)`
- **Control (build):** `analysis_health` keeps the newest outcome per tool (cause word, `exit=… out=… err=…`, calls
  failed in a row) and the picked Copilot version in `analysis-health.json`; sync writes it into `computer.json`, and
  every computer's `sync-status.json` lists it per peer. Never the tool's words (DC-110): `cause_and_shape` lets only a
  cause word, an exit code and byte counts through the diagnostics file.
- **Control (tests):** `why_analysis_fails_on_the_devbox_reaches_the_laptop`,
  `a_copilot_that_fails_at_once_gives_its_shape_and_cause_word`, `a_cause_keeps_its_shape_and_nothing_else`,
  `failures_wait_out_a_back_off_and_a_missing_tool_stops_its_provider` (health file, no tool words).
- **Rule:** when one computer can fail in a way only it can see, the reason travels with the data it already syncs.

### DC-162 — A tool's own turn read as the person's, because the hook sends the text the model gets
- **Signature:** 2026-12-04. Imran found two prompts in a Copilot CLI task shown as his that Copilot wrote: autopilot's
  "You have not yet marked the task as complete using the task_complete tool…" nudge, and `/fleet`'s instructions
  ("You are now in fleet mode…") around his request. The laptop store held 21 nudges, 40 fleet prompts and 5 plan-mode
  prompts ("[[PLAN]] I want to create an implementation plan… My request: …") as typed. Copilot's
  `userPromptSubmitted` hook sends the text the model gets, which can be the tool's own words; AIQ read only that text.
- **Why it survives:** AIQ's per-turn "who typed this" rule read Claude Code's transcript only. Copilot's own log says
  who wrote each turn (`data.source`, `isAutopilotContinuation`) and keeps what the person typed apart
  (`data.content`, beside `transformedContent`), but the live core never asked it; import already read `content`.
  Each text rule (TOOL, WRAP) listed openings seen so far, so every new nudge or mode was a new miss.
- **Sweep:** Copilot CLI and VS Code live prompts (fixed: read from the session log, `copilot_log::turn_at`). Import
  (already `content`; `typed_message` now also leaves out any message with a `source` or no words of the person's).
  Rows stored before this or synced from an older AIQ: Home, analysis, labels and tips read them through
  `text::own_words` (`MODE_WRAPPERS`) and rule TOOL (the nudge's opening). Not covered: a Stop hook's text that
  Copilot logs as a queued message with no source (a Devbox hook's lines; rule FAST catches those sent within 5 s).
  `closed(DC-163)`
- **Control (build):** `copilot_log::turn_at` matches a live prompt to the main-line message Copilot stamps 0 to 66 ms
  after its hook (memory messages and steering messages never match); `Other` when the tool wrote it, the person's
  `content` stored when the hook sent a wrapper. A prompt whose message is not written yet waits, like Claude Code's
  (`typed_gate`), and counts as the person's after `TURN_WAIT_MS`: a typed turn is never lost to a slow write.
- **Control (tests):** `copilot_turns_the_tool_wrote_are_read_from_its_log_and_left_out`,
  `copilot_prompts_with_no_log_are_counted_at_once`, `turn_at_reads_who_wrote_the_turn_near_the_hook`,
  `typed_message_leaves_out_what_the_tool_wrote`, `own_words_takes_the_request_out_of_a_copilot_mode_wrapper`,
  `a_copilot_fleet_task_shows_the_request_and_not_the_tools_nudge`.
- **Measured (laptop, 2026-12-04, 307 live Copilot prompts):** 274 the person's (6 now stored as his words without
  plan mode's wrapper), 5 the tool's (all autopilot nudges), 0 typed prompts left out; 3 hook prompts whose message
  came 5 to 23 s late wait 10 s, then count.
- **Rule:** when a tool's own record says who wrote a turn, read it there; a list of known texts is only the backstop
  for rows stored before.

### DC-163 — A turn-end hook's message read as the person's, because its hook ran past a fixed time window
- **Signature:** 2026-12-04. Imran found two prompts in a Copilot CLI task (Devbox) shown as his that his own ledger
  tool's Stop hook sent: "Tacit: this turn made assumption-bearing edits … Record the premise each change rests on…"
  (670 characters). The hook blocks the turn end with a reason, and Copilot sends the reason to the agent as the next
  turn, through the prompt hook, with no `source` in its log. It arrived 5.3 and 6.6 s after the turn end; rule FAST
  only knew a hook's text within 5 s (the same hook's earlier, shorter text came 1.6 to 3.4 s after, and was caught).
- **Why it survives:** DC-162 read who wrote a turn from Copilot's log, but a hook-sent turn carries no mark there, so
  the timing guess was the only check, and a hook's running time is the hook's own, not a constant.
- **Sweep:** Copilot CLI live prompts (fixed: the log's `hook.end` record of the turn-end hook holds its output, and a
  message holding that output word for word is the hook's, `copilot_log::stop_hook_text`). VS Code and Copilot runs
  with no log read: rule FAST widened to 15 s. Rows stored before this, on any computer: Home applies rule FAST to
  stored rows against stored turn ends (`not_typed_out`). Import: reads only `idle` and `steering` messages, so a
  `queued` hook message was never imported. Claude Code: its transcript says who typed each turn (not affected).
  Not covered: analysis already run on such a turn keeps its result until the task is analyzed again. `open(P-24)`
- **Control (tests):** `turn_at_reads_a_turn_end_hooks_reason_as_the_hooks`,
  `a_long_prompt_a_turn_end_hook_sends_is_left_out_with_its_stop` (6.6 s now left out, 15 s counts),
  `a_long_prompt_just_after_a_turn_end_was_sent_by_a_hook` (domain unit), `a_stored_turn_end_hook_prompt_is_not_the_persons`.
- **Measured (laptop store with synced Devbox rows, 2026-12-04, Copilot CLI and VS Code):** 7 prompts of 150+
  characters came 5 to 15 s after a turn end, none typed by the person (the 2 hook texts, an autopilot nudge, a
  scheduled prompt, a shell notification, 2 messages between agents). The log rule cannot be measured on the laptop:
  no Copilot CLI session there has a blocking turn-end hook (one `hook.end` with `"output":{}`). `open(P-25)`
- **Rule:** a hook's running time is not a constant; when the tool logs what a hook said, match the turn to it, and
  keep any time window as a measured backstop only.

### DC-164 — Every not-typed rule found by the person, because nothing checks what was counted
- **Signature:** 2026-12-04. Imran, after DC-163: "we've had to make several similar fixes previously which points to some
  sort of systemic issue/gap in validation". Six classes in a month were one family: DC-058, DC-062, DC-065, DC-089,
  DC-162, DC-163 (and the autopilot fix in #302). Each was found by the person reading a task list.
- **Why it survives:** a prompt counts as typed unless a rule knows its shape, and each rule is written from the one
  case found. Nothing reads the prompts that *were* counted for automated signs, so a new shape stays counted until
  someone happens to see it. DC-162 even listed DC-163's case as "not covered", in prose only.
- **Sweep:** the counted live prompts of every tool (`aiq_home::counted_live`, shared by the task list and the check).
  Imported prompts: not checked (import reads Copilot's `content` and Claude Code's typed records only). `open(P-26)`
- **Control (alarm):** `aiq_home::typed_check` flags counted prompts with an automated sign: the same 40-character
  opening on 3 or more prompts of 150+ characters, or a long unpasted prompt 15 to 60 s after its session's turn end
  (tools with no transcript). It changes nothing. `aiq status` gives the count, `aiq typed-check` lists the groups,
  the diagnostics file carries counts (openings only with prompts chosen).
- **Control (tests):** `a_long_opening_seen_three_times_is_flagged_and_two_times_is_not`,
  `a_long_prompt_soon_after_a_turn_end_is_flagged_on_tools_with_no_transcript`, `nothing_flagged_on_typed_prompts`,
  `the_check_reads_counted_prompts_and_their_turn_ends`, `the_typed_check_carries_counts_and_shows_openings_only_with_prompts`,
  `the_typed_check_shows_in_status_and_lists_its_groups`.
- **Measured (laptop store with synced Devbox rows, 2026-12-04, 30 days, current rules approximated in a read-only
  script):** 933 prompts counted; repeat sign 72 prompts in 8 openings (16 "[Message from <session>]" messages between
  Copilot sessions, 4 runs of an app, two requests repeated inside `/fleet` runs that only the person can place); soon
  sign 18 prompts, nearly all status messages from other agents. **Corrected by DC-166:** the script left rule AGENT
  out. With it: 603 counted, soon 2; once "[Message from <session>]" is rule TOOL, 583 counted and repeat 53 prompts
  in 5 openings.
- **Control (one decision):** `aiq_domain::automated::not_typed` is the one answer to "who typed this" (rules TOOL,
  WRAP, AGENT, FAST in that order). The live core (`not_typed_gate`) and Home (`typed_mask`, for stored live rows
  and, new, imported rows) call it with what each knows (turn ends, sessions), so a rule added there reaches every
  reader. Before, the core and Home each had a copy, and imported history went through none: 546 imported prompts
  the tool wrote ("[Scheduled prompt #N]" 539, `<task-notification>`/`<scheduled-task>` 7; 359 in the last 30 days)
  counted as the person's. Tests: `not_typed_applies_the_rules_in_order`, `imported_prompts_the_tool_wrote_are_not_tasks`.
- **Control (library):** `evals/typed-turns/corpus.jsonl`, run by `crates/aiq-core/tests/typed_turns.rs` on every
  build: 27 made-up rows in the shape of every class seen (DC-058, 062, 065, 162, 163, 164), 14 typed cases, and
  the 2 known gaps the check found ("[Message from <session>]" between Copilot sessions; agent status messages 15 to
  60 s after a turn end; DC-166 closed the first and found the second was rule AGENT's), each held as `expect` vs
  `should` so closing or opening a gap fails the build. Tests:
  `every_row_gets_the_answer_it_expects`, `rows_are_well_formed_and_cover_every_rule`, `known_gaps_are_listed`.
- **Rule:** a filter that decides what counts needs a check on what it let through, one definition every reader
  calls, and a library of every shape seen; a "not covered" line is a library row, not a note.

### DC-165 — A mode the person chose was dropped with the tool's wrapper text, so the analysis could not credit it
- **Signature:** 2026-12-04. Imran asked whether AIQ credits Copilot CLI plan mode followed by running the plan,
  `/fleet` in Copilot CLI and `/goal` in Claude Code. No rule read any of them. DC-162 (0.1.79) unwraps Copilot's
  wrapper text to the person's own words at ingest and in the analysis, and the wrapper was the only sign of the
  mode: a new plan-mode task reached the analysis as "fix it", with nothing saying a plan was written first.
  Laptop store: 41 `/fleet` prompts (Devbox) and 5 plan-mode prompts, all analyzed before 0.1.79 with the wrapper visible.
- **Why it survives:** unwrapping kept *who* wrote the words and threw away *how* the person asked. The mode lives in
  the tool's own log (`agentMode`), in the hook's text, or in a slash command, and nothing carried it to the reader.
- **Sweep:** Copilot CLI live and imported (log field `agentMode = plan`, measured over 250 laptop sessions: 7 plan,
  971 autopilot, 2 interactive; `/fleet` from the typed command or the hook's wrapper, kept on the event as
  `payload_meta.mode`). Claude Code `/goal` live (the prompt hook gets `/goal <condition>`, measured) and imported (the
  transcript keeps a `<command-name>/goal</command-name>` record, now read as typed). Autopilot is left out: it is the
  default way of working on the laptop, so it says nothing about the task. Not covered: the live per-turn estimate
  (`trend`) does not read modes; tasks already analyzed keep their analysis (j10 and fs5 kept); `/fleet` sub-agents'
  own checks still don't reach the parent task (measured next). `open(P-27)`
- **Control (tests):** `plan_mode_and_fleet_reach_the_analysis` (imported plan mode from Copilot's log, a plan carried
  out reads as a written plan, a dropped one does not, live `/fleet` from the stored wrapper and from `payload_meta`),
  `mode_of_reads_a_wrapper_or_a_typed_fleet_command`, `goal_is_a_mode_only_with_a_condition_typed_or_as_the_transcript_keeps_it`,
  `mode_keeps_plan_and_a_typed_fleet_and_not_autopilot`, and golden cases m01 (plan then carry out), m02 (`/fleet`),
  m03 (`/goal`) in the recorded replay.
- **Rule:** when text is unwrapped or cleaned for display, keep anything it said about *how* the person worked as a
  fact beside the words, and show it to every reader that judges the work.

### DC-166 — A measurement that re-implemented the rules left one out, so a gap was counted that did not exist
- **Signature:** 2026-12-04, while building rules for DC-164's two known gaps. DC-164's numbers came from a read-only
  script on the laptop's store copy that applied rules TOOL, WRAP and FAST but not AGENT. It counted 933 prompts as
  typed and 18 long prompts 15 to 60 s after a turn end, "nearly all status messages from other agents", and the
  library held that as a gap. With rule AGENT applied (as `aiq_home::typed_mask` does): 603 counted, and 10 of the 11
  agent status messages sit in worker sessions rule AGENT already leaves out. One remains (a worker whose brief names
  no session id). A rule widening FAST to 60 s, built on the first count, would also have left out a person's own
  follow-up typed 30 s after a turn end (VS Code, in the same store).
- **Why it survives:** the rules run in Rust inside AIQ; the store copy sits on the person's computer, where Claude
  runs Python but not AIQ, so measurements re-implement the rules by hand. A rule missing from the copy is silent: the
  numbers still look plausible. The same shape as DC-164's own cause (a rule duplicated per reader), moved into the
  measurement.
- **Sweep:** every number in DC-162 to DC-164 and `typed_check`'s docs. DC-163's conclusion stands: none of the 7
  prompts 5 to 15 s after a turn end was typed, whichever rule takes each. `typed_check`'s module docs and DC-164
  corrected.
- **Fix (the gap that was real):** rule TOOL also reads `[Message from <session id>]` (`automated::MESSAGE_FROM_SESSION`),
  the opening a message between Copilot sessions arrives with: 33 prompts all time in 11 sessions, all agents' words;
  20 counted as typed in the last 30 days. A name in the bracket ("[Message from Dana]") is still typed.
- **Control:** `a_message_from_another_session_is_the_tools` (the opening, and the typed look-alikes);
  `a_sub_agents_brief_and_tool_written_prompts_are_not_counted` (the live core); `the_check_reads_counted_prompts_and_their_turn_ends`
  now seeds a worker session's status message and a message between sessions, so the shipped check must leave both to
  their rules (red without the rule: 6 counted, 2 flagged). Library rows `copilot-message-from-session`,
  `typed-message-from-a-person`, `agent-status-in-agent-session`, `typed-follow-up-30s-after-turn-end`, and the one known
  gap `gap-agent-status-brief-names-no-session`.
- **Rule:** a number about counting comes from the shipped decision (`aiq typed-check`), or the script lists every rule
  it applies beside the number and is checked against a rule list (`not_typed`'s order: TOOL, WRAP, AGENT, FAST). Next
  release, the alpha run of `aiq typed-check` replaces these script numbers.

### DC-167 — Analysis tied to one install of a tool, so a person with another program of the same tool gets none
- **Signature:** 2026-12-04, found while fixing DC-168. AIQ analyzes Copilot tasks by calling a `copilot` program with
  `-p`. It looks for one where AIQ's hooks ran from, in Copilot CLI's `~/.copilot-cli`, on PATH and in install folders.
  A person with only the GitHub Copilot app has none of those, so Home would say "can't run Copilot CLI" and analyze
  nothing. Measured on the laptop: the app downloads complete Copilot programs to
  `%LOCALAPPDATA%\github-copilot-sdk\cli\<version>\copilot.exe` (seven folders, each marked `.copilot-cli.ok`), and
  its newest folder holds a `copilot-runtime.exe` launcher beside `copilot.exe`.
- **Why it survives:** the candidate list names the places one installer uses. A new program on the same runtime adds
  no error, only an empty list on a computer that doesn't have the old installer.
- **Sweep:** every place that picks a Copilot program to call: `judge::find_copilot` (analysis and labels), and
  `copilot_seen::Seen::copilot_programs` (programs hooks ran from, which kept only files named `copilot` and so dropped
  the app's launcher).
- **Control:** `copilot_seen::app_versions` adds the app's complete folders, newest first, after Copilot CLI's own.
  A hook run from `copilot-runtime` points at the `copilot` beside it. `pick_working` still checks each candidate, so
  one that doesn't answer is never kept.
- **Control (tests):** `the_copilot_apps_own_program_is_called`.
- **Not covered:** that the app's `copilot.exe` answers `-p` with the person's sign-in. This is unmeasured: AIQ can't
  run programs on the laptop from here. `open(P-28)` `pick_working` logs each check (`copilot-check … works=`) in
  `judge.log`.
- **Rule:** find a tool's program by every way the tool reaches the computer, and check each one before you call it.

### DC-168 — A surface that runs through another surface's hooks, read with that surface's name and text shape
- **Signature:** 2026-12-04. Users of the GitHub Copilot app reported that AIQ did not seem to count their work.
  Measured on the laptop (app 1.1.35, 2026-11-10): the app runs the Copilot runtime, which fires `~/.copilot/hooks`, so
  AIQ did store its chat, but as **Copilot CLI**, and the prompt it stored was the app's context blocks
  (`<copilot_tauri_workspace>` and three more, 2,032 characters of branch names, paths and instructions) with the
  person's 250-character request last. The prompt counted as pasted with 11 file mentions, the analysis read the
  blocks as the request, and Home never named the app.
- **Why it survives:** a collector is named by the hook that fires, not by the program the person used. A new app on a
  shared runtime raises no error: its turns arrive, are counted under the old name, and carry its own wrapper. Every
  wrapper rule so far (DC-062 envelopes, DC-162 Copilot modes) was written for one shape after the person saw it.
- **Sweep:** every reader of prompt text: live ingest (stored text, length, pasted, file mentions: `text::own_words`
  via `person_words`), the live template rule (it read the hook's raw text: every app session opens the same way, so
  eleven app sessions in one folder in a day would set the folder aside), Home's display of stored rows (its unwrap
  loop only replaced envelope copies, so a wrapper's slice was shown whole), the analysis (reads through
  `person_words`), import (reads Copilot's `data.content`: already the person's words). Clients: every Copilot session
  names its client in `workspace.yaml` (`client_name`): 6,202 `github/cli`, 150 `vscode-agent-host`,
  60 `github/autopilot`, 1 `vscode` of 6,725 on the laptop.
- **Control (data):** schema v14 records the client on `surface_session` (live, read once from `workspace.yaml`) and
  `import_session` (`aiq import`, reader 4, which re-reads every Copilot session once). Home carries it on each task
  (`TaskRow.client`) and names the app from it (`taskTool`): "Copilot app".
- **Control (tests):** `own_words_takes_the_request_out_of_the_copilot_apps_blocks`,
  `copilot_app_prompts_are_stored_as_the_persons_words_with_their_client` (red without the unwrap, and red without the
  template rule reading the person's words), `copilot_sessions_record_the_client_that_ran_them`,
  `a_copilot_app_task_shows_the_request_and_names_its_client`,
  `app_tasks_analyzed_with_the_apps_blocks_are_analyzed_again_once`, `client_name_reads_the_top_level_line_only`,
  `session_client_reads_the_sessions_workspace_file`, and Home's `taskTool` unit test.
- **Not covered:** chats the app runs in GitHub's cloud leave nothing on the computer. Analysis still runs through
  Copilot CLI: a person with only the app sees "can't run Copilot CLI". `closed(DC-167)` The current app version is
  unmeasured (the laptop last ran 1.1.35). `open(P-28)`
- **Rule:** name a surface by the client the tool records, not by the hook that fired; read every tool's text through
  the one `own_words`, rules included.

### DC-169 — The typed-turn check flagged the person's own reused requests, and read old rows' mode wrapper as words
- **Signature:** 2026-12-04. Imran confirmed the two requests DC-164's check flagged as repeats ("Review the plan that we
  were implementing…", "Resume implementation in …") are his: he reuses them in `/fleet` runs. On the laptop store they
  were 49 of the 54 prompts the check flagged, so `aiq status` would have told him most of his own prompts "may be
  automated". Also: the check read a row stored before DC-162 with Copilot's `/fleet` wrapper still in it, because
  `counted_live` takes off only an envelope (`not_typed_out` keeps a `Cow::Owned` and `own_words` returns a mode's
  request borrowed), so the same request grouped apart with and without the wrapper.
- **Why it survives:** a repeat is the strongest automated sign, and a person's reused request is the one typed shape
  that repeats. The check had no fact the person chose: the mode was dropped at ingest from DC-162 to DC-165.
- **Sweep:** both signs (`Repeat`, `SoonAfterTurnEnd`); every reader of stored text that relies on `not_typed_out` to
  take a mode's wrapper off: the check (fixed: reads `own_words`); the analysis reads the wrapper on purpose (DC-165);
  Home's task list still showed an old row's wrapper text then (unchanged in that change; today `not_typed_out` takes
  a mode's wrapper off a stored row as well).
- **Fix:** `typed_check` never flags an opening the person sent through a mode at least once (`payload_meta.mode` since
  DC-165, or `text::mode_of` on an older row's wrapper), and counts those prompts as `through_mode`; `aiq typed-check`
  names the count. Measured: 54 flagged before, 8 after.
- **Control:** `an_opening_the_person_sent_through_a_mode_is_theirs_and_never_flagged`,
  `requests_the_person_sent_through_fleet_are_never_flagged` (old wrapper, stored mode, and a row with neither; red
  without reading modes: 6 flagged, not 3), `the_typed_check_shows_in_status_and_lists_its_groups`; library row
  `typed-reused-fleet-request`.
- **Rule:** an alarm over the person's prompts needs the facts the person chose (a mode, a command) beside the text, or
  it flags their own habits; and a check reads the person's words through the one definition (`own_words`), never
  through a reader's side effect.

### DC-170 — A sweep that listed every instance of a class but fixed only some, leaving "left as is" lines live
- **Signature:** 2026-12-04, an alpha user on Windows with Defender's ransomware ASR rule (C1DB55AB, set by IT) saw
  "Risky action blocked" again, after #170 and #182. Their upgrade-log.txt, measured: 18:16:16Z "the new aiq.exe did
  not answer 'version'". upgrade.ps1 started the just-swapped `aiq.exe` from PowerShell to learn its version, which is
  the start that DC-041 names. install.ps1 did the same twice (`aiq.exe version`, `aiq.exe install --yes`) on every
  install and update, and its first-run starts (`aiq import`, AIQ home) were marked "left as is". On 1 Dec, Defender's
  antivirus also flagged that user's `aiq-home.exe` 0.1.71 ("virus or potentially unwanted software"). AIQ home has not
  started since, and the person kept opening an old 0.1.70 copy from outside `bin`, which says "wasn't installed from a
  release". That second failure is a different class, followed up separately. `open(P-29)`
- **Why it survives:** on Imran's laptop the same rule never refused these starts in 70 updates (no failed install
  step and no "unknown" version), so the measurement that closed DC-041 saw nothing. The rule judges cloud
  reputation, and each release ships new exe files, so whether a start is refused depends on the machine and the
  hour. The version check was added on 11-13, after DC-041's sweep, and no control stopped it.
- **Sweep:** every start of an AIQ exe in packaging/windows/*.ps1, install.cmd and site/install.ps1 (the check below
  lists them). Changed: both version reads (now the exe's own version details, which `crates/aiq/build.rs` embeds),
  install.ps1's connect step (an update leaves it to the core's next start, `aiq install --new`, which also stops
  updates reconnecting a tool the person disconnected; a first install leaves it to AIQ home's setup), and the first-run
  starts (through Explorer; AIQ home's windowless `--first-import` starts the core and the import). Marked
  `script-start-ok`: a first install with -NoLaunch, upgrade.ps1's direct fallbacks (tried only after two rounds
  through Explorer), and the version question to an aiq.exe from before 0.1.82. Not covered here: the Copilot status
  line (cmd.exe starts `aiq-statusline.exe`), which needs a design first. `open(P-30)`
- **Control (tests):** `crates/aiq/tests/scripts_start_no_aiq_exe.rs` fails when a script line starts an AIQ exe other
  than through Explorer and carries no `script-start-ok:` reason (plus planted shapes). release.yml's install smoke
  test checks that aiq.exe's version details equal the release version and that install.ps1 recorded that version.
- **Rule:** a sweep's "left as is" is a decision with a reason written where the code is, and a check fails on the
  next instance. A list in a register stops nothing.

### DC-171 — One task's kind named from two sources on two screens, so Home contradicts itself
- **Signature:** 2026-12-04, Imran: the Tasks list showed "what time is it?" (a Copilot app chat, 21:35Z) as "Not
  classified yet" while Home's Right now card named the same open task "Looking up a fact", heading for Assisted. Read
  in the code, not a data fault: the card names an open task from its first-prompt label (`kind_label`, through
  `live_trend::label`), and the list named it only from the analysis (`judgment`), which runs after the task ends (an
  idle gap of 30 minutes). Every labelled open task showed both names until then.
- **Why it survives:** each screen's tests check that screen against its own source. No test opened the same task on
  both, and the label was added after the list, for the card only.
- **Sweep:** every place Home names a task's job or kind: the Right now card (label), the Tasks list's job column, kind
  text and job filter, the Day view's filter (all through `jobOf`; now label until analyzed), the Task page (shows no
  kind until analyzed, so it does not contradict), the Kind page and coaching counts (analyzed tasks only: they count,
  they do not name an open task).
- **Control (tests):** `the_tasks_list_names_an_open_task_as_the_right_now_card_does` (crates/aiq-home/tests/snapshot.rs)
  opens one task on both and fails when they differ; both read labels through one rule (`live_trend::kept` then, `live_trend::kind_known` since the fourth instance below). format.test.ts
  checks that the analysis's job wins once it exists.
- **Rule:** when two screens name the same thing, they read it through one function, and a test opens one record on
  both.
- **Second instance (2026-12-04, test-gap review; read in the code, not seen in the field):** "an update is
  waiting". AIQ home, `aiq update` and `aiq status` leave out a waiting release that is this build or an older one
  (`update::view`, after the 2026-11-04 offer of 0.1.2 to a running 0.1.2). The status line and the icon next to
  the clock asked `presence::waiting_update`, which had no such rule, so in that state they said the release was
  ready while Home said nothing. The state is rare and short: install.ps1 drops such a release
  (`AIQ-INSTALL-CLEARED-WAITING`), and so does the update script at its next check, or when it goes to install it
  (`AIQ-UPDATE-NOT-NEWER`).
  Both readers now ask `update::worth_offering`. Test: `a_waiting_release_is_said_only_where_aiq_home_offers_it`
  (crates/aiq-core/src/presence.rs) puts one update state before both (red before: a 0.1.83 build said "0.1.83").
- **Class control (2026-12-05, test-gap review, finding 1):** each instance here, and DC-070 and DC-078 before it,
  got a test that opens that one fact on both screens. Nothing looked for the next pair.
  `crates/aiq-home/tests/one_fact.rs` now writes one store the way a running AIQ writes it (prompts and turn ends
  through the core's `ingest`, Copilot's session log, labels and analyses as `aiq label` and `aiq analyze` store them,
  another computer's task by a real change file) and reads it in the same test through the core's readers
  (`aiq status`, the status line, the coaching cache) and AIQ home's (the snapshot and a task's page). Read this way:
  an open task's kind, its rung and its estimate, a kind's row and its milestone, the tasks waiting for analysis, a
  task's prompt count, the prompts left out today, paused, tips today, the daily limit and the tip counts.
  Running it found twelve reader pairs that answer differently today. Each is a line in the file's `KNOWN` list, with
  what each reader says. They are the owner's decisions, not faults fixed here: an open task's kind on the card and
  the list against the tip path (three label cases); a progress check's rung; "could reach", a kind's row and a
  milestone the status line announced, for a kind with a task Home leaves out; another computer's task "queued" on its
  page; a turn-end hook's prompt that the card counts and the list does not (two cases); and paused, which Home reads
  from the file and the core from its setting (two cases, and in one the core stores nothing while Home says AIQ is
  running). A difference nobody listed fails, and a listed one that has gone fails until its line is deleted (DC-170's
  rule). Red first: sixteen planted faults, twelve in a reader and four in the list, each failed the intended test.
  A new reader of one of these facts, or a new fact shown in two places, is added to that file.
  Paused (two lines) fixed by DC-185: the core reads the pause file too.
  Not covered: the analysis queue (inside the `aiq` program), what the UI combines itself, the text the `aiq`
  commands print, the VS Code and Claude Code readers, and a day's edge in a time zone other than UTC. `open(P-31)`
- **Instance (2026-12-05, one_fact "kind known"; Imran chose "One measured rule everywhere"):** the Right now card
  and the Tasks list named an open task's Kind at fixed bars (0.7 job, 0.7 kind, `live_trend::kept`), while the tip
  path used the measured rule (`label::accept` at the job's own bar, questions only once earned, the kind from 0.8).
  A kind 0.7 to 0.8 sure, or a question, was named on the card while the page said AIQ wasn't sure; a code change
  under 0.7 on its job got a tip worded by a Kind the card did not name. Now every reader asks
  `live_trend::kind_known` with the bars of `coaching::label_bars` (the coaching cache's own, over the one task list):
  a Kind is named exactly when a tip could be worded by it, and a sure check on running work names its Kind. Test:
  `an_open_tasks_kind_reads_alike_on_the_card_the_list_and_the_tip_path` (its three `KNOWN` lines are gone; `KNOWN`
  is empty). The code-change start bar 0.5 was measured on the first label prompt. `open(P-45)`
- **Third instance (2026-12-05, one_fact "waiting for analysis"):** another computer's finished task with no
  analysis said "queued" on its page and counted as ahead of this computer's tasks, while Home's analysis card counts
  this computer's tasks only (`own_tasks`) and this computer never analyzes the other one's. `task_analysis`
  (crates/aiq-home/src/detail.rs) now gives such a task the state "elsewhere" ("Devbox analyzes this task. It ran
  there, so its analysis comes from there and arrives here by itself."), and counts only this computer's tasks as
  ahead. Tests: `a_task_waits_for_analysis_on_its_page_when_homes_card_counts_it` (its `KNOWN` line is gone) and the
  task page's analysis-state check in tests/e2e.mjs.
- **Instance (2026-12-05, one_fact "rung of its own"):** for a sure "only checks on running work" label the tip
  path said the task has no rung of its own and needs no tip, while the Right now card and the status line drew a
  rung for it ("is the migration still running?" read "heading for Assisted"). All three now ask one test,
  `coach::label_checks_running_work`; such an open task carries `checks_running_work` and no rung, the card says "A
  check on running work. It needs no rung of its own." and the status line "AIQ: checking on running work, no rung
  needed". Tests: `an_open_tasks_estimate_reads_alike_on_the_card_and_the_status_line` (its `KNOWN` line is gone)
  and the card's check in tests/e2e.mjs.
- **Instance (2026-12-05, one_fact "kind row", "estimate", "milestone"; the 12-01 review's finding C):** the core
  coached from every stored analysis (`coaching::judged_tasks`) and Home from its Tasks list, which leaves out a
  one-prompt task in a folder set aside later. A Kind could have one task more in the core: the status line said
  "could reach" a rung the card did not, and named a milestone Home's list did not have. The core now coaches from
  the same list: the `aiq` program hands it `aiq_home::tasks` (`aiq::cli::task_list`, `coaching::TaskList`), and
  `coaching::Cache::build` keeps only analyses of those tasks. A new folder rule rebuilds the cache
  (`coach_fingerprint` reads `folder_rule`). A list that cannot be read falls back to every analysis and logs
  `coach.task_list could not be read`; each rebuild logs `coach.task_list_ms`. Test:
  `the_core_and_home_coach_from_one_set_of_analyzed_tasks` and the estimate test (their three `KNOWN` lines are
  gone). A milestone the status line said before the folder was set aside stays said.
- **Instance (2026-12-05, one_fact "prompts"):** rule FAST (a prompt a turn-end hook sends seconds after a turn)
  read the session's last turn end from the core's memory only, so after a core start the core stored the hook's
  prompt and the Right now card counted it, while the Tasks list and the task's page left it out. In a folder the
  person counts, the core stored such prompts on purpose and the list and page had no such exception. Now the core
  falls back to the newest stored turn end (`Store::last_stop_ms`), and "Count this folder" is a fact of the one
  rule (`automated::PromptFacts::counted_folder`), passed by the core and by Home (`counted_folders`). Test:
  `an_open_tasks_prompts_are_counted_alike_on_the_card_the_list_and_its_page` (its two `KNOWN` lines are gone). A
  turn the rule left out stores no turn end, so after a core start in the middle of a chain of hook turns the stored
  turn end is the person's own, older one, and the next hook prompt can count as typed on both screens alike.
  `accepted(both screens read the same stored rows, so they agree; the miss is one prompt per core start)`

### DC-172 — A promise of "never blank" kept only on the fast path, so a slow answer still shows nothing
- **Signature:** 2026-12-04, 0.1.82 bump PR #363, Windows release run: `e2e_copilot_tip_stays_until_opened_setting`
  got `""` from the Copilot status line right after `aiq show` opened the tip, where #361 promised "AIQ: connected".
  Passed on main, on Linux and in the other Windows run. Read in the code: the core's connection thread waits 50 ms
  (`RENDER_WAIT`) for the writer, then replied with an empty `TipLineReply` (and also when the queue was full), so the
  status line printed nothing. Reproduced with a writer that answers after 200 ms (red test). Why the Windows writer
  passed 50 ms on that refresh is Inferred, not measured (likeliest: a store write or a first build on a loaded runner).
  `accepted(the fix holds for any late writer, whatever made this one late)`
  Second instance, 2026-12-05, the Windows release run of PR #379 (test-only, it touches none of this): the same test
  failed with the tip's line on the left and "AIQ: connected" on the right. The fix above changed what a late refresh
  shows, from a blank to the session's last line. The test helper `tip_line` still looked again only on a blank, so
  the one late refresh of a session that had shown no line yet was taken as the answer. Reproduced: with a core's
  first refresh answered as late, three tests fail, this one with the same two lines. The test also never said that
  its first read was the tip, only that a later read equalled it: with a status line that never shows the tip it passed.
- **Why it survives:** #361 changed what the writer renders when nothing else shows, but the fallback for a late writer
  sat one layer out, in `dispatch`, and still meant "blank". Before #361 the tests expected `""` there, so a late reply
  and a correct one looked the same. Second instance: the fix's sweep read the renderers that wait on the writer and
  none of the tests that read them. A wait written for the old sign of "late" stayed, and nothing fails when a wait
  can no longer fire.
- **Sweep:** every renderer that waits on the writer for `RENDER_WAIT`: the status line (fixed: last line, else
  "connected"); VS Code's `take_card_any` poll (a late reply means "no tip this poll", the next poll gets it; it promises
  no line); `take_card` at Stop (the card stays ready for the next Stop, by design). `aiq-statusline.exe`'s own 80 ms
  budget still prints nothing (that exe must not change, design U5n); written down in docs/design/presence.md.
  Second instance: every test that reads the Copilot status line where a tip is expected goes through the one helper
  (four tests). The other loop on an empty answer reads a turn-end hook's output, where a late answer is still empty.
- **Control (tests):** crates/aiq-core/tests/tip_line_late.rs: a writer later than the wait, or a full queue, still gets
  "connected" or the session's last line, counted as `AIQ-TIP-LINE-LATE`; other surfaces unchanged. The e2e tests now
  fail on any blank read while the line settles after a tip goes, and print the status line's own timings.
  Second instance: `tip_line` in crates/aiq/tests/e2e_copilot.rs looks again on a blank and on "connected", for up to
  3 s, and `e2e_copilot_tip_stays_until_opened_setting` asserts that its first read is the tip. Proven by two plants:
  a core's first refresh answered as late (3 tests red before, all 23 pass now), and a status line that never shows
  the tip (3 of the 4 tip tests red before, all 4 now).
- **Rule:** a "never X" promise is tested on the slow and failure paths too, not only on the path that renders it.
  When a fix changes the sign of a state, every reader of the old sign changes with it, the tests' waits included.

### DC-173 — A tip's record written before the step happened, or decided from what was true at another moment
- **Signature:** 2026-12-04, test-gap review (finding 2, "nothing follows a tip from its start to its end"). Four ways
  a decided tip was lost or shown wrongly, each reproduced by a probe test on main 4d4c69b; none came from a field
  report. (1) The VS Code poll: the writer recorded the tip as shown, then sent the reply. The connection thread waits
  50 ms (`RENDER_WAIT`), so a slower handler left a tip recorded as shown, counted against the day, that nothing drew.
  (2) A Claude Code tip whose turn ended inside another tip's quiet time was refused at that Stop, stayed ready, and
  was dropped as `expired` 30 minutes later. The task's next turn end got nothing, and the record named the wrong
  reason. (3) "Don't show again" on a tip while the same tip was held or ready for another task: it showed once more.
  The turn-end rule read the answers the core had loaded earlier, and the hand-out re-checked the budget but not the
  answer. (4) A tip held for a VS Code task was looked up by the session of the turn that ended. VS Code can start a
  new session mid-task, so the tip was never found and never decided again. On Imran's laptop store (counts,
  2026-12-04) 3 tips read `expired`, none with another tip in the hour before: case 2 had not happened there.
- **Why it survives:** every tip test stops at the decision or at one hand-out and asserts that step. No test follows
  one tip to its end across a slow reply, a second tool, an answer given in between, or a new session, so each rule
  could be right alone and wrong in sequence. DC-022 fixed case 1's shape for the hooks only, and DC-140 fixed case
  2's shape for a tip held at the first prompt only: both fixed the instance in front of them.
- **Sweep:** every hand-out: the turn-end hooks confirm with `card_shown` (DC-022, unchanged); the VS Code poll
  (fixed: `offer_card_any`, counted as shown only when the reply was handed to the waiting poll, else ready again and
  counted as `AIQ-CARD-UNCONFIRMED`); the Copilot status line still records in the writer before its reply, and a late
  reply there heals itself (the next draw shows the recorded tip while it stays, read in `tip_line_inner`); VS Code
  notes are given back on a failed send already. Every place a waiting tip ends: the clock (`expire_stale`) and a new
  task in the session (`expire_other_tasks`) now share one rule (`end_wait`); the turn-end rule (`redecide_held`) reads
  answers from the store and finds the tip by task; every hand-out drops a tip turned off or snoozed since
  (`may_hand_out`). The first decision already read answers fresh (`on_signal`, `coach_cache`). DC-172's sweep line
  for this poll ("a late reply means no tip this poll, the next poll gets it") was untrue when the delay fell inside
  the handler; it is true now.
- **Not covered:** a reply queued in the instant the poll gives up still counts as shown; the extension does not
  confirm that it drew the tip as the hooks do, so a tip it received and never drew (a window reload) counts as shown;
  a tip that waited while AIQ was paused reads `expired`; one tip a session means little in VS Code, where each turn
  is a session. `open(P-32)` The class-level control, a test that follows every decided tip to exactly one recorded end under
  random orders of events, came on 2026-12-05 (below).
- **Control (tests):** crates/aiq-core/tests/service.rs:
  `a_vscode_tip_whose_reply_could_not_be_sent_is_not_shown_and_is_offered_again`,
  `a_tip_the_quiet_time_kept_back_at_its_turn_end_shows_at_the_tasks_next_turn_end`,
  `a_tip_the_quiet_time_kept_back_is_recorded_as_held_for_it_not_as_expired`,
  `a_tip_the_days_limit_kept_back_is_recorded_as_held_for_it_not_as_expired`,
  `a_tip_whose_turn_has_not_ended_waits_past_four_hours_and_shows_at_its_end` (rule changed by DC-189),
  `a_tip_shown_after_a_wait_was_over_did_not_keep_that_tip_back`; crates/aiq-core/tests/next_rung.rs:
  `a_tip_turned_off_while_it_is_held_for_another_task_is_dropped_not_shown`,
  `a_tip_turned_off_while_it_is_ready_for_another_task_is_dropped_not_shown`,
  `a_waiting_tip_the_quiet_time_kept_back_is_recorded_as_held_for_it_when_a_new_task_starts`,
  `a_tip_held_for_a_vscode_chat_is_decided_at_its_own_turn_end_when_another_chat_started` (rule changed by DC-206). Each was run red against the
  code without its fix.
- **Rule:** a tip's record is written when the step it names has happened, by the code that saw it happen. A rule
  that decides a waiting tip reads the person's answers and the budget from the store at that moment, and finds the
  tip by its task. The reason on a tip's last row is the thing that stopped it.
- **Second instance (2026-12-05, found by the class control below; no field report):** case 2's wrong reason, for a
  tip decided after its turn had ended. A label that comes back after a short turn's end decides the tip then
  (`on_kind_label`), and the status line or the VS Code poll can take it from that moment with no further turn end.
  `kept_back_by` asked what kept a tip back only for the time after a turn's end. With no turn end after the
  decision it answered "nothing", so a tip that another tip's quiet time or the day's limit had refused at the
  status line or the poll ended as `expired`, four hours later or when a new task started in its session.
  Measured on one computer's store (31 days to 2026-12-04, counts only): of the 5 tips that ended `expired`, none
  had this shape and 2 had case 2's.
  **Why it survived:** case 2's sweep listed every place a wait ends. It did not ask where a wait begins, and the
  rule assumed a wait begins at a turn's end.
  **Fix:** `Store::turn_over_at` says whether the session's turn was over when the tip was decided. If it was and no
  turn end followed, the wait `kept_back_by` reads is the time the tip waited (from its decision, at most
  `READY_TURN_MAX_MS`). The tip is then recorded as held for the quiet time or the limit, and when its task goes on,
  the next turn end decides it again. A tip decided while its agent worked, whose turn never ended, still expires.
  **Tests:** crates/aiq-core/tests/next_rung.rs
  `a_tip_decided_after_its_turn_ended_and_refused_for_the_quiet_time_is_held_not_expired` (red before);
  crates/aiq-store/tests/store.rs `turn_over_at_reads_the_sessions_latest_event_as_it_stood_then`.
- **Class control (2026-12-05):** crates/aiq-core/tests/tip_conservation.rs
  `tips_and_prompts_are_conserved_in_any_history`. Random histories of what a person and their tools do (prompts,
  whole turns, turn ends, each renderer asking and then printing, giving the tip back or dying with it, labels,
  answers, a pause, a new daily limit, new sessions, events sent again, core restarts, idle ticks, waits from a second
  to a day), on a computer with or without the VS Code extension, with Copilot CLI's chat tip on or off, and with a
  local day that turns early or late. The test keeps its own record of what each renderer printed and checks the core
  against it after every step. Every prompt and turn end is stored once. Shown is what was printed. Nothing is handed
  out while AIQ is paused, inside the quiet time, twice in a session, past the day's limit, while another tip is
  being printed, after the person turned the tip off or snoozed it, while its agent works, after its wait ran out, or
  twice. Every refusal is explained by the test's own count. A tip the quiet time or the limit refused never ends
  `expired`. At the end of every history nothing still waits or stays held for the budget.
  `the_histories_walk_every_road` runs 200 fixed histories of the same kind and fails when they stop reaching one of
  the 19 states the checks stand on. It exists because the first version of the property passed while two of those
  states were never reached, and a later version passed while one rule (the status line leaves VS Code's tips to a
  running extension) was never in play.
  Proven by planting bugs, one at a time, in the core: each of 18 turns the fixed histories red. They are cases 1 to
  3 of this entry, this entry's second instance, DC-022's hook that records a tip as shown at the hand-out, a held
  tip never decided again (DC-140), a wait that never ends, a printed tip not recorded, a tip given back that stays
  taken, a missing check for each of the quiet time, one tip a session, the day's limit and the pause, a tip shown
  mid-turn by the poll and by the status line, the status line taking VS Code's tip from a running extension, the
  chat tip shown though it is turned off, and events captured during a pause. A nineteenth is not caught here and
  need not be: a copy of a stored event handled as new is stopped at `insert_event`, and what a copy does to the
  rules for typed turns is DC-059's and DC-123's.
  Beyond the fixed set, 34,000 random histories (2026-12-05, `PROPTEST_CASES`) found nothing further.
  Not walked: events that arrive late or out of order (the live task under those is DC-073's class control), a clock
  or time zone that moves back, tips shown on another computer. `open(P-37)`
  Found on the way and left as they are, each the owner's call: a tip decided after its turn's end can be shown up to
  four hours later (`READY_TURN_MAX_MS`), where a task is finished 30 minutes after its last activity;
  `Store::held_card` reads a task's newest tip only, so an older held tip of the same task is not decided again (the
  test's last check uses the same lookup); `offer_card_any` gives the VS Code poll nothing when its first candidate
  is dropped, and the next poll gets the next one; after a core restart the Copilot CLI status line can take a
  VS Code tip until the extension has asked once (that memory is in the core's process). `open(P-38)`
- **Rule, added:** a random test is proven twice: by what it reaches (count the states its checks stand on, and fail
  when one is never reached) and by what it catches (plant each known bug and see it fail). A sweep asks where a
  state begins as well as where it ends.

### DC-174 — A prompt the hook has handed over, held only in memory, lost when the core is stopped
- **Signature:** 2026-12-04, test-gap review (finding 2). A prompt waits in the core's memory for its record in the
  tool's own log (`rc_held`; Claude Code's transcript, Copilot's session log): a Claude Code record is written at most
  2.1 s after the hook (measured 2026-11-08), the wait ends after 10 s outside a Projects session, and at the turn's
  end inside one. The prompt hook has exited with success by then, so the frame is in no spool. A core stopped in
  that time lost the prompt. Probe test on main 4d4c69b: prompt held, service restarted, record arrives: 0 prompts
  stored, also after the Stop. Through the real binary (this fix's e2e test with the keep step taken out): prompt
  hook, core killed, core started: `aiq status` says "No activity yet". An update ends the core with
  `Stop-Process -Force` (packaging/windows/upgrade.ps1 `Stop-Aiq`, install.ps1), and the design lists a graceful
  drain under "Not built". Not counted on a real computer: a lost prompt leaves no row.
- **Why it survives:** every restart test restarts the service between events, when nothing waits. The spool tests
  cover the hook's side (the core is down), not what the core has taken and not yet decided. The bound on waiting
  sessions (`MAX_HELD`) let every waiting prompt go with `clear()` and no count.
- **Sweep:** what the core holds in memory after a hand-over. `rc_held`: fixed, each waiting prompt is kept as
  `spool.d/<event id>.held` and handed back to the spool by the next core (`server::HeldKeep`). `held` (the first
  prompt of a session the automated rule set aside, kept for a later rescue): left in memory on purpose, its contract
  is "never written to disk unless that happens"; a core stop costs such a session its first prompt, as the bound
  already did. `handovers` (a tip a hook is printing): a stop leaves the tip ready, and the hook's late confirmation
  is still recorded. `label_wait`: a stop forgets the second label try (docs/design/kind-label.md, item 7). The rule
  memories (`decided`, `rc_own`, `rc_matched`, `rc_checked`) hold no prompt: a prompt decided after a stop is matched
  without them, as every prompt replayed from the spool already is.
- **Not covered:** frames the core has read from the pipe and not yet handled (milliseconds; longer behind a slow
  command) and the same loop turn in which a prompt starts to wait; the set-aside first prompt above. `open(P-33)` A decided
  prompt whose file could not be removed (`AIQ-INGEST-HELD-KEEP`, tried again at each step) is read again at the
  next start: a stored one is dropped as a copy, a left-out one is decided again from its transcript.
- **Privacy:** the file holds the frame as the hook sent it (secrets already removed), user-only, in the spool's
  folder, and is removed when the prompt is decided, also when AIQ leaves the turn out. `forget --all` removes the
  folder. Recorded in docs/security/privacy-review.md and threat-model.md beside the spool's accepted risk.
- **Control (tests):** crates/aiq/tests/e2e.rs `e2e_a_prompt_waiting_for_its_transcript_record_survives_a_killed_core`
  (kills the real core); crates/aiq-core/tests/service.rs
  `a_prompt_waiting_for_its_transcript_record_survives_a_core_stop`,
  `a_decided_prompt_leaves_nothing_beside_the_spool`, `waiting_prompts_let_go_at_the_bound_are_counted`; spool.rs
  `a_held_frame_is_no_spool_frame_until_it_is_handed_back`, `held_frame_is_owner_only`. The first two were run red
  with the keep step taken out. Counters: `AIQ-INGEST-HELD-RESTORED`, `AIQ-INGEST-HELD-KEEP`,
  `AIQ-INGEST-HELD-DROPPED`. `aiq status` reports the first in plain words ("Prompts kept through the core's last
  restart: n"), not under "Core errors", where the other two go; the e2e test reads that line (seen red: the count
  stood under "Core errors").
- **Rule:** once a hook has handed something over, the core owns it: it is on disk before the core can be stopped
  without losing it, or the loss is counted. A restart test stops the core between the hand-over and the decision,
  not only between events.

### DC-175 — An "analyze again, once" rule whose "once" nobody ran: it read "not today's version", or a time still ahead
- **Signature:** 2026-12-04, test-gap review (finding 3). Two rules sent analyses back to the model with no reason
  to. (1) `brief_may_change` read "the fact set is not today's". It was written at fs5, for analyses from before
  fs5 (DC-074). fs6 came that day (#354), and the rule then named fs5 analyses too: one missing only the brief went
  back to the model, though the note on `FACT_SET_VERSIONS_KEPT` says an fs5 analysis stays current. Probe on main
  4d4c69b: `current_version` was false for such an fs5 row. Imran's laptop store (counts, 23:05Z): of 127 tasks
  analyzed since 21:00Z, 42 had an fs5 analysis before, 27 of them with the brief read as "no"; 130 fs5 analyses
  whose brief was not "yes" is the upper bound of what the rule could still send. DC-098's sweep names this very
  line as a latent sibling, "key it to fs5 when fs6 is cut", and fs6 was cut without it. (2) `read_app_blocks`
  (DC-168, #356, 0.1.81) names a GitHub Copilot app task whose analysis was stamped before 2026-12-05 00:00 UTC.
  Until that time each new analysis was stamped before it too, so every 10-minute pass analyzed the same tasks
  again: on the laptop 3 tasks, 5 analyses each in 40 minutes (30 calls), and one task's rung read 2, 2, 3, 3, 3. It
  stopped by itself when the time passed.
- **Why it survives:** each rule's test writes both rows by hand: the old analysis the rule should name, and a
  "new" one with the version or stamp the test chose. No test put a rule's own output through the rule again, and
  none ran the queue twice. Rule 1 was also right when it was written: at fs5, "not today's" and "before fs5" were
  the same set, and nothing made the next fact set say what each kept one does. DC-098 fixed the kinds rule in
  front of it and left this one as a line of prose (DC-170).
- **Sweep:** every rule that sends a stored analysis back (judge.rs; now one function, `analyzed_again`), by what
  ends it. `brief_may_change`: fixed, names fs5 (`rung::version_before`, which now reads every kind of version).
  `split_check_may_change` read "not today's rubric": the same shape, not yet widened because r5 is today's; fixed,
  names r5. Already naming their version: `check_assumed_may_change` (j10) and `kind_outdated`
  (`KINDS_LIST_VERSION`, and each reworded kind's version; DC-098). `rubric_changes` names r1, and placement text
  that r3 and later never write. `fact_set_may_change` reads every kept fact set on purpose (a log fact stored as
  "no", or checks by nobody or by the person): where the task's log reads the same today it ends in a new stamp
  with no call (`restamp`), else in one call, and the new analysis carries today's fact set. `grew` ends when the
  analysis has read every prompt. `read_app_blocks` ends at its time, now past: left as it is. The readers of
  these rules: the background queue and `--task` (the task page's "Try now") each spelled the four parts out, and
  `--task` lacked `read_app_blocks`, so "Try now" did nothing for a task the next pass then analyzed again. Both
  now call `analyzed_again`.
- **Not covered:** the analyses the two rules already redid stay as they are; each is a real analysis (Imran's
  card, 2026-12-04: old analyses are not redone). `accepted(the owner's card of 2026-12-04: old analyses are not redone)`
  A rule keyed on a time is still allowed, and the second-pass test sees one only while its time is ahead on the day
  the test runs. Home's "waiting" counts tasks with no analysis at all (`aiq_home::analysis_state`), so work these
  rules send back never shows there; only "analyzed today" moves. `open(P-34)`
- **Control (tests):** crates/aiq/src/judge.rs: `a_second_pass_asks_nothing` (one stored analysis per rule; a first
  pass through the real run, so each new analysis carries the stamps a real one gets; then a second pass, and the
  queue up to 400 days later, ask nothing. Red before on the fs5 row, and red with a rule changed to name its own
  output); `each_kept_fact_set_says_whether_an_analysis_missing_only_the_brief_goes_back` and the table in
  `only_judgments_held_down_by_a_split_check_are_read_again` (one row per kept version, compared with the kept
  list, so a version cannot be kept without saying what its rows do);
  `try_now_asks_about_a_task_exactly_when_the_background_pass_would` (red before on the app task). crates/aiq-domain:
  `brief_may_change_only_where_the_brief_is_the_last_need`, `a_version_is_older_only_than_a_later_one_of_its_own_kind`.
- **Rule:** a rule that sends work back "once" is tested by running the real path twice: the second run does
  nothing. It names the version or fact it began at, never "not today's". A version joins a kept list only with a
  table row that says what its rows do.

### DC-176 — A change file cut again under its number, after another computer had applied the first one
- **Signature:** 2026-12-04, test-gap review (finding 7). `Store::sync_export` read the queue, handed the file over
  to be written, and marked it sent, in one transaction that began as a read. SQLite refuses to turn such a read
  into a write once another connection has committed, and the core records events on its own connection all the
  time. The mark then failed (`AIQ-STORE-WRITE`) with the file whole on disk. The same pass copies whole files to
  the other computer, which applies file n. The next pass cut file n again from the queue, now with the rows
  recorded since. The other computer had applied n and answered "already", so the added rows never arrived there,
  and both sides said "In sync". A core stopped between the file and its mark leaves the same state (an update
  ends the core with `Stop-Process -Force`). Probe test on main 4d4c69b with two connections: the first computer
  held 2 prompts, the second 1, and a third cut had nothing left to send. Imran's laptop (counts, 2026-12-04): all
  16,616 lines in the three other computers' change files, 15 tables, compared with the store: none missing but
  168 of 5,072 rows of imported history from one Devbox, likely replaced by a later re-read of those sessions
  (Inferred). The path is proven; no loss was seen in the field.
- **Why it survives:** every sync test used one connection per store and let each cut finish, so no read met a
  commit and no file was left unmarked. The tests check what each step returns; none compares what two computers
  hold after a step was cut short. `mirror` rests on "a whole change file never changes" (same size, same file),
  and no test held the exporter to that.
- **Sweep:** steps that write outside the store and then record it there. `sync_export`: fixed. The read ends
  before the file is written, and the mark is a transaction of its own that takes the write lock at once, so a
  commit in between no longer fails it. A whole file the store has not marked is never written again: each pass
  looks for one first (`sync::settle_unmarked`), the store skips past its number (`sync_skip_to`), and the next
  file carries everything not marked, that file's rows too (rows arrive with `INSERT OR IGNORE` and deletes
  repeat, so a second copy changes nothing). An unmarked file that is not whole was applied nowhere, because every
  reader checks the row count in its header: it is removed, and the next file takes its number. One that cannot be
  read or listed now stops the cut for that pass (`AIQ-SYNC-WRITE`); nothing is removed or skipped on a guess.
  `sync_apply` marks a file in the transaction of its rows, so a failure there is undone whole and tried again (it
  reads the standing deletes before its first write, so a commit in between can fail it the same way, with no
  loss). `scrub` rewrites a change file at the same length and can run again. The spool and the held-prompt files
  go the other way round: the store has the row before the file is removed, and a file read twice is dropped as a
  copy or decided again (DC-122, DC-123, DC-174).
- **Not covered:** a leftover of the old code: a file applied elsewhere while whole, then left cut short by a
  second write in place that stopped, is removed and its number used again (three things at once; not seen).
  `accepted(three faults at once, in files only the old code wrote)` A
  store put back from an older copy keeps its folder's numbers, but rows only the lost store held are gone on this
  computer; the others hold them and never send rows back. After a skipped number the next file sends that file's
  rows a second time. A pass's own error codes reach the log and `sync-status.json` only: nothing in AIQ home
  reads them, so a computer that cannot cut or copy says nothing on screen. `open(P-35)` What several computers
  hold after random passes, stops and failures is compared by the convergence test of DC-181. `closed(DC-181)`
- **Control (tests):** crates/aiq-store/tests/sync.rs:
  `a_commit_while_the_file_is_written_neither_fails_the_cut_nor_loses_rows` (red before: `AIQ-STORE-WRITE`),
  `an_unmarked_files_number_is_never_cut_again_and_its_rows_go_in_the_next_file`. crates/aiq-core/tests/sync.rs:
  `a_change_file_the_store_never_marked_keeps_its_number_and_no_prompt_is_lost` (two computers; red before: file 2
  was cut again with 6 rows). crates/aiq-core/src/sync.rs:
  `an_unmarked_file_that_cannot_be_read_is_left_and_stops_the_cut` (red when a failed read counts as "cut short").
  The pass logs `sync.unmarked`, with the number and the count of rows, each time it finds such a file.
- **Rule:** what is written under a number another computer may have seen never changes: the number is used once.
  Where a step writes outside the store and then records it, the code says what happens when it stops between the
  two, and a test stops it there.

### DC-177 — A check that reads source and stops early without saying so: its green covers less than its rule
- **Signature:** 2026-12-04, test-gap review (finding 9: a register promise kept by a narrower check than its
  words). DC-008's control promises "every non-test, non-comment line" of the 18 files that build CLI text, and
  stopped reading each file at its first `#[cfg(test)]`. Two files have code after that point: cli.rs (three test
  modules; 397 lines of code after the first) and label.rs (139). One of those lines printed U+2026:
  `aiq typed-check` (#350, 2026-12-04) ends each opening with it, 407 lines below cli.rs's first test module. In
  Windows PowerShell 5.1 it shows as wrong characters, as DC-008 measured for the en dash (read in the code; not
  seen on a console).
- **Why it survives:** "stop at the marker" equals "skip the tests" only while a file's one test module is its
  last item. Nothing in the check says how much it read, so a file that gained code below a test module kept the
  check green, and the check had no test of its own.
- **Sweep:** every test that reads source, script or manifest text. `ascii_output.rs` was the only one keyed on a
  test marker (searched for `cfg(test)` and `mod tests` in tests, scripts and workflows). `architecture.rs` (the
  domain crate depends only on contracts) read the `[dependencies]` table alone, so a dependency under a build or
  target table would have passed: no such table exists, and the test now names every dependency table (seen red
  with one planted). `scripts_start_no_aiq_exe.rs`, `workflows_pinned.rs` and `read_only_scripts.rs` read every
  line of every file they list; the workflow check passes over local actions (`./`), and the repo has none.
- **Control (tests):** `the_scan_goes_on_after_each_test_only_item` (crates/aiq/tests/ascii_output.rs) plants
  non-ASCII after a test module, after a test-only constant and after a test-only function, and inside each, and
  expects exactly the lines outside. `cli_output_source_is_ascii` was red on cli.rs:1363 before the fix, and
  `the_typed_check_shows_in_status_and_lists_its_groups` pins the three dots. `domain_dependencies_only_contracts`
  (crates/aiq-domain/tests/architecture.rs) lists the manifest's dependency tables.
- **Rule:** a check that skips part of what it reads has a test of the skip itself: planted cases on both sides
  of every kind of thing it skips.

### DC-178 — A workflow that runs only for listed paths, and a list narrower than what its checks read
- **Signature:** 2026-12-04, test-gap review (finding R8-5), then a sweep of every path list. The release
  workflow runs its install, update and start tests on a pull request only when the pull request changes a
  listed path, and the list named single files. A change to the Copilot wrapper, to AIQ home's updater, to
  `crates/aiq/build.rs` (the version details that `install.ps1` reads) or to the version itself reached those
  tests only in the release run: the 0.1.81 version change touched no listed path. The Rust workflow missed
  three reads of its own tests: the scripts under `docs/investigations`
  (`read_only_scripts_never_open_the_store_immutable`, DC-090), the two files under `docs/team-tips`, and a
  team tips file in any folder (`team_tips_files_stay_out_of_the_repo` walks the whole repository). Found by
  reading. No escape is known.
- **Why it survives:** a path list is written once, for the files the checks read that day. A check that
  starts to read another file does not change the list, and a run that was skipped looks the same on a pull
  request as a run that passed: no red mark and no line. `private-names.yml` (DC-099) had the answer already,
  no list at all, and nothing carried it to the other workflows.
- **Sweep:** every workflow with a path list on pull requests. `rust.yml`: the three reads added, and the docs
  generator, which the new test reads. `release.yml`: the list is now everything that ships or decides how it
  installs (any file in a crate, in AIQ home, in the VS Code extension and in the packaging folder, the
  one-command installer, the workspace manifest and lock file). That is one more run of about 11 minutes on a
  pull request that changes code (measured on #372's head: 10 min 10 s and 43 s), beside the Rust workflow's
  own Windows job. `docs.yml`: its list already held every file its generator reads, and a test now holds it
  there. `home.yml` and `site.yml`: read by hand, complete today (Home's tests read only `apps/home` and
  `crates`). `private-names.yml` and the new `register.yml` take no list. `docs.yml` and `site.yml` also list
  paths for a push to main, and the tests read the pull request lists only.
  `accepted(a change reaches main through a pull request, where the list is tested)`
- **Not covered:** no test derives the lists of `home.yml` and `site.yml`. The search for what the Rust tests
  read sees a path written as one literal with a slash; a path built from one-word pieces and a walk of the
  whole repository are named by hand in the test. `open(P-40)` The rest of finding R8-5, the release run's
  own gate, is DC-182's. `closed(DC-182)`
- **Control (tests):** `crates/aiq/tests/workflows_pinned.rs`.
  `the_rust_workflow_runs_for_every_file_its_tests_read` finds the files the Rust tests read (`include_str!`,
  and paths joined to the manifest folder or to the repository's root) and fails when a change to one would
  not start the Rust workflow; it also fails when its search loses one known read of each shape.
  `the_docs_workflow_runs_for_every_file_its_generator_reads`,
  `the_release_workflow_runs_for_everything_that_ships` and `whole_repository_checks_take_no_path_list` hold
  the other lists. `the_path_matcher_reads_githubs_examples` and `the_pull_request_block_is_read_to_its_end`
  test the two readers the others stand on. Red first: main's `rust.yml` failed on seven changes and main's
  `release.yml` on six of eleven; seven more plants (a list entry taken out of `rust.yml` three times, out of
  `docs.yml` and `release.yml` once each, and a path list added to `register.yml` and to `private-names.yml`)
  each turned one test red.
- **Rule:** a path list holds every file its workflow's checks read, and a test derives the list from the
  checks where it can. A check that reads the whole repository takes no path list.

### DC-179 — A register whose promises are prose: nothing reads them, so they go untrue in silence
- **Signature:** 2026-12-04, test-gap review (finding R1-1). The register says what is known and left open
  (in words such as "not covered", "left as is" and "not measured"), and it names the tests that hold each
  class. Nothing read either. Eight open lines had already come true as defects that a person or the owner's
  own measurement met, 0 to 29 days after they were written: DC-058's imported history became DC-164's 546
  prompts counted as typed, and the install starts that DC-033 and DC-041 left became DC-170's blocked
  install. The first run of the check on the register found 74 things: 66 sentences with no mark, 7 names in
  Control fields that the code no longer had (DC-009, DC-039 twice, DC-050 twice, DC-096, DC-100) and one
  entry with no "Why it survives" (DC-076). Read one by one against the code, the pass wrote 15 `closed` marks
  (later work had closed them and no entry said so: DC-061's refused rename was measured by DC-091), 17
  `accepted` marks for limits that stay, and 39 rows for what was open. One of the rows: `aiq pause --hlep`
  pauses AIQ, because an unknown flag still runs the command (DC-093). The head's "Status counts" line was
  untrue as well.
- **Why it survives:** an entry is written once, in the session that fixed its defect, and is never read as
  data after. A sentence about what was left has no owner once that session ends. A Control names its test in
  prose, so a rename of the test leaves the old name behind and the entry still reads as covered.
- **Sweep:** all 129 entries, every field. Each marked sentence was checked against the code as it is on
  2026-12-05, never against the entry's own words. Other prose that later work relies on: the design docs
  carry a review date in their front matter, and the rows say which are past it (P-18).
- **Not covered:** the code's `assume:` lines and `simplify:` lines are promises of the same kind, and this
  check does not read them. `open(P-42)` The check knows a promise by its wording. It holds 22 wordings, and
  two of them ("not walked", "only for now") were added during the first pass; a sentence that says the same
  in other words passes. `accepted(a check cannot read meaning; a wording that escaped is added to its list)`
  A marker counts for every wording up to 350 characters before it in its field, so one marker can stand for
  two sentences. `accepted(one marker for a short run of sentences is how the entries are written)`
- **Control (CI):** `.github/workflows/register.yml` runs `docs/tools/register_check.py` on every pull request
  and every push to main, with no path list (DC-178). It fails on an id that heads two entries; an entry with
  no Signature, no "Why it survives" or no Control; a Control that names a test, a constant or a file the
  repository does not have; a wording with no marker after it; a marker that names no row or no entry; a row
  that no marker names; a row whose Entry cell and markers differ; and a read of less than a whole register.
- **Control (tests):** `docs/tools/test_register_check.py`, 18 tests: each rule on a small register, clean and
  with one fault planted.
- **Rule:** a promise in a register is data. It carries a marker, an open one has a row that says when it
  would matter, and what a Control names must exist. Work in an area starts at its rows.

### DC-180 — A recording tied to version names kept by hand: the text it stands for can change, and the gate stays green
- **Signature:** 2026-12-04, test-gap review (finding R5-1). The analysis gate (`replay_gate`) replays recorded
  model answers, and it asked only that four version names in the recording equal four constants in the code
  (`j11`, `fs6`, `r5`, `g5`). An edit to the system text, to the answer schema, to a golden case's message or
  to the wording Copilot gets them in, with no change of a constant, kept the gate green on answers that came
  from another text. Commit 6f3136d (#325) changed the recording's rubric name from `r4` to `r5` by hand:
  right for a rule change, and the same edit of the prompt's name would have passed. The Copilot wording was
  in no recording. The label gate held its system text whole in its recording, and not its answer schema or
  its cases' messages. No escape is known: the code as it was at each recording (8b462a8 for the analysis,
  d8c7b65 for the label) was built again on 2026-12-05 and gives the same hashes as today's code, so the text
  has not moved under either recording.
- **Why it survives:** a version name is a constant that someone has to remember to change, and the gate
  compared names with names. The prompt went from j5 to j11 in a month, six changes, each one a chance to
  forget.
- **Sweep:** every gate on recorded model answers. `replay_gate` (analysis): pinned, see Control.
  `label_replay_gate`: its schema and messages are pinned the same way. The Copilot wording is one function
  for every Copilot call (`copilot_prompt`), and its hash is in the analysis recording. The accuracy check's
  reader (`opus`) has no recording, so no gate stands on one. `evals/label/measured.json` holds real labels
  from the label-1 prompt and says so; the tests on it check the acceptance rule and tie the start bar to the
  file, and nothing ties the file to today's prompt. `open(P-45)`
- **Not covered:** the pin holds the text. It does not hold the numbers or the model. A bless still takes any
  drop on the recorded answers. `closed(#412)` (each provider's floors and ceilings in `evals/judge/floors.json`, which a bless never writes, checked by `replay_gate` through `floor_breaches`) Copilot's answers on today's prompt are recorded too
  (`evals/judge/replay-copilot.json`, gpt-6.1-sol, 2026-12-11, its own floors). `closed(#412)` Nothing compares the model that answers on a person's computer
  with the recording's. `open(P-44)`
- **Control (tests):** `prompt_pin` in `crates/aiq/src/judge_eval.rs` hashes the system text, the answer
  schema, every golden case's user message (built with the fixed fence `PIN_FENCE`) and the Copilot wording.
  `evals/judge/replay.json` carries the four hashes, and `replay_gate` compares them with today's before it
  reads `AIQ_EVAL_BLESS`. `prompt_pin` in `crates/aiq/src/label.rs` does the same for the label's schema and
  messages, in `evals/label/replay.json` and `label_replay_gate`. Red first: eight plants, each one text
  changed with no version change (the system text, the envelope's wording, the schema, a golden case, the
  label's message, schema and golden case, and the Copilot wording). Each turned its own gate red at the pin
  and left the other green. With a bless set, each gate still failed on its plant and its recording was not
  rewritten.
- **Rule:** a gate on a recording compares the recorded input itself, or its hash, with today's, never only a
  name for it. A bless takes a change of rules, never a change of what the model was sent.

### DC-181 — A queue that names a row by its number: the number is used again, and the queue sends the new row early
- **Signature:** 2026-12-05, review gap R7 (the convergence test). The sync queue (`sync_outbox`) holds the table
  and the row number of each row to send, filled by insert triggers. "Delete this prompt" removes the prompt's
  words (`content`), and SQLite gives the freed number to the next words stored if they were the newest. The old
  queue entry then named the new words, and the export sent them at the old entry's place, ahead of their prompt.
  Every other computer refused that file (`AIQ-SYNC-APPLY`, a foreign key) and tried again every pass, so no later
  file from that computer reached them: its prompts, tips and analyses stopped arriving for good, while Home
  showed the other computer as in error with no reason a person could act on. Found by the first run of
  `sync_converges_for_any_number_of_computers` (four computers, 20 steps: a prompt deleted before it was sent,
  then a new prompt). The trigger needs a delete of the newest prompt before the next pass, then a new prompt. On
  Imran's laptop it cannot have happened by 2026-12-04: that store copy holds no deleted prompts (review lead
  notes). Not measured on the Devboxes. `accepted(a field count reads a Devbox store; the fix ships either way)`
- **Why it survives:** each sync test deletes a prompt that was sent already, or sends nothing after it. No test
  compared what several computers hold after random steps, so the order of lines in a file was never under test,
  and a refused file says only "error" (finding R7-2).
- **Sweep:** every queue or list that names a row by `rowid`. `sync_outbox` is the only one (the other tables
  name rows by their own keys). Every synced table can lose a row while its queue entry waits: `content` (a
  deleted prompt), `import_session` and `import_event` (a session read again, or "Forget imported history").
  The fix covers all of them in one place: the export sends a row only at the newest entry that names its number.
  A row that is gone is still skipped, as before. Files an older AIQ already cut with this fault sit at the other
  computers: `sync_apply` now checks foreign keys when the whole file is in, so such a file applies and the
  computers held behind it catch up after the update. A file whose rows still point at nothing once all of it is
  in is refused as before.
- **Not covered:** see row P-36: the cases the convergence test does not generate. `open(P-36)`
- **Control (tests):** crates/aiq-core/tests/sync_converge.rs: `sync_converges_for_any_number_of_computers`
  (3 to 5 computers, a chain in one history of four, 20 to 60 steps: prompts, deletes, tips handed over,
  sessions read again, sync off and on, late joins, computers out of reach, short passes, a copy cut short at
  the hub, a file left unmarked, a prompt committed while a file is cut). At the end every synced table holds the
  same rows from each computer on every computer, no row carries its own computer's id, no deleted words are in
  any table or file, every computer lists every other as "ok" with nothing left, and every copy of a file has
  the same bytes. `the_sync_histories_walk_every_road` runs 120 fixed histories and fails when one of its twelve
  roads is never reached. crates/aiq-store/tests/sync.rs:
  `a_deleted_prompt_whose_row_number_is_used_again_never_sends_the_new_words_before_their_prompt` and
  `a_file_already_cut_with_words_before_their_prompt_still_applies`. Red first: both store tests failed before the
  fix, and the convergence test failed on its first random cases. Planted bugs, each red on the 120 fixed
  histories: an unmarked file left alone (DC-176), a delete not repeated, a cut-short copy kept, an older
  imported session kept, and this fault with both halves undone. Removing the `Gap` answer stays green: a pass
  asks for each file by its number, so `Gap` is a backstop no pass reaches. `accepted(no pass reaches it)`
- **Rule:** a row's place in a queue is the newest entry that names it; a file applies or fails as a whole, never
  on the order of its lines.

### DC-182 — A release tested with the person's path switched off: the default first install was asserted nowhere
- **Signature:** 2026-12-04, test-gap review (findings R8-1 and R8-5). Every install in CI passed `-NoLaunch`
  (release.yml, `upgrade-from-published.ps1`, `bootstrap.ps1`). With it, install.ps1 connects the tools itself.
  Without it, the path every new person takes, install.ps1 asks Explorer to run `aiq-home.exe --first-import`
  and exits 0, and that program starts the core, connects the tools, starts the import and opens AIQ home, each
  result written to `home.log` only. So "AIQ is installed" could print with nothing running, and no test would
  fail. The path was rewritten on 2026-12-04 (#358). The release run's own gate was narrower than the release:
  the draft job waited only for the zip's own two jobs and took a commit from any branch, so a draft could come
  from a commit whose Rust or Home tests were red. The step that reuses the published status-line program read
  any `gh` error as "no published release" and shipped a rebuilt file under an unchanged version (DC-170 keeps
  that file the same). `bootstrap.ps1` passed with its PowerShell 7 runs skipped when `pwsh.exe` was missing.
  Nobody read what `config set update off` answered, so a failed switch let the installed core reach the real release
  feed during a test. No escape is known.
- **Why it survives:** `-NoLaunch` was added so CI need not open a window, and then every new install test
  copied it. A check that a step "ran" (exit code 0) stood in for a check of what the person ends with. The
  gate's jobs were all in one file, and what they did not wait for was outside it.
- **Sweep:** every install and update a release run does. The default first install: tested now, on its own
  runner (see Control). An update: `upgrade-from-published.ps1` already asserts a running core that answers and a
  stored prompt; the release job asserts the core starts again after an apply and a rollback. The manual
  `upgrade.ps1 -Zip` path starts no core by design (the person runs it by hand and starts AIQ after). The draft
  job, the status-line reuse, the PowerShell 7 runs and the update switch: fixed here. The moving build tools
  stay open. `open(P-41)`
- **Control (tests):** `packaging/windows/tests/first-install.ps1`, run by release.yml's `first-install` job on
  a fresh Windows runner: install.cmd from the zip with no `-NoLaunch`, Mark-of-the-Web on and RemoteSigned as
  on a laptop; within bounds, home.log records the three first-run steps done (connect exit 0, import started,
  AIQ home opened), one core from `.aiq\bin` answers, AIQ home stays open 10 s, Copilot is connected, setup is
  marked done, a prompt sent through a hook is stored, and no `core-error`. The draft job needs it, checks that
  the commit is on main (`compare/main...`), and waits for that commit's rust and home runs on main to pass.
  `crates/aiq/tests/workflows_pinned.rs`: `a_draft_waits_for_the_default_first_install_and_for_main_green`
  (red when the draft stops waiting for the first install, or when the script passes `-NoLaunch`). The gate's
  script was run against the real repository: green on main 6057ab5 and d0caf1c, red on a branch commit
  ("not on main") and on main 59f2290 (its rust run failed).
- **Rule:** a release test runs the path the person runs, with nothing switched off that the person has on;
  a draft is made only from what main's own tests passed.

### DC-183 — A hard state drawn on the one screen its author opened, from a hand edit of a small fixture
- **Signature:** 2026-12-04, test-gap review (finding R9-2). AIQ home's UI tests drew each hard state on the screen
  its author had open: a second computer, a signed-out analysis tool, an update waiting and an accuracy pause came
  from JavaScript edits of a 7-task fixture (80 `edit:` options in `e2e.mjs`), and the "every page" loops held 7
  of the 11 screens. No test drew six open tasks, a prompt typed in a mode, more stored prompts than Your data
  lists, or an analysis blocked, at all. A fixture defect showed what that costs: `tour.json` said the core ran
  (`core`) and had failed (`core_state`), so every test that opened it drew "AIQ couldn't start." and passed.
  DC-083 to DC-086 were each found by the person on a screen no test had drawn the state on.
- **Why it survives:** a test is written for the screen being changed, and a hand edit is the quickest way to the
  state it needs. Nothing asked for the other screens, and nothing compared the banners drawn with the ones the
  data calls for.
- **Sweep:** every fixture the fixture writer makes. `tour.json`: `core_state` now says running, and the README
  picture no longer patches around it. The tour itself shows the person's own status (`exampleSnapshot`), so no
  person saw that banner. The other fixtures set both fields together. On the CI runner's wider font the hard store
  found one more: the project picker took the width of the longest project name, so Home scrolled sideways by
  11 px at 720 px. The picker now shrinks with the window and cuts the name (`styles.css` `.projpick`).
- **Not covered:** the states and themes the hard store does not hold, listed in row P-46. `open(P-46)`
- **Control (tests):** `crates/aiq-home/tests/support/seed.rs` `hard`, written by `crates/aiq-home/examples/fixture.rs`
  as `apps/home/tests/fixtures/hard.json` and `hard-tasks.json` (the page of each of seven marked tasks), all
  through the store and the read model, no hand edit. The fixture writer fails when the store loses one of its
  states (six open tasks, the 500 cap passed, analysis blocked, a task from another computer), and the contract
  step of `home.yml` fails when the committed files differ from what it writes. `apps/home/tests/e2e.mjs`:
  "hard: every screen and every marked task's page" draws the eleven screens (Home, the three Tasks views, a
  Kind's page, Milestones, Rung guide, Habits and tips, Your data, Settings, a Task's page) and the seven task
  pages, at 1280 px light and 720 px dark, and fails on a page error, a banner the store does not call for or a
  missing one, a page or `main` wider than the window, an axe finding, or a task page that does not draw. "hard:
  the same screens with one project picked" repeats the first five with a project picked. Red first: four plants,
  each red: the tour's "failed" core state put in the hard store, a Task page that draws no banners, Right now
  throwing at six open tasks, and long names that never wrap (a task page 2 px too wide at 720 px).
- **Rule:** a hard state is written through the store, once, and drawn on every screen; the test says which
  banners the data calls for and fails on any other.

### DC-185 — A switch kept in two places, a file and the core's setting, joined only when the core starts
- **Signature:** 2026-12-05, found by `one_fact.rs` (DC-171's class control), not seen in the field. AIQ home, the
  hooks and the status line read pause from the pause file. The core read its own stored setting and took the
  file's value only at start (`reconcile_pause`). `aiq resume` removes the file and then asks the core, and drops the
  answer. When the ask did not arrive (the pipe at its connection limit, a wrong token), Home said AIQ was running
  and the core stored no prompt until it started again: every prompt in between was lost with no sign. The other
  way round, Home said paused and `aiq status` said running. How often an ask is lost while the core runs is read
  from the code only. `accepted(the fix removes the second source, so it holds however often the ask is lost)`
- **Why it survives:** each side was tested against its own source: `control.rs` against the file, the core's
  `paused_nothing_captured` against the setting. The comment on `set_paused` said "the file is the switch", and
  only the start path made it true.
- **Sweep:** every file that a hook, the status line or Home reads as a switch, and whether the core keeps its own
  copy: the pause file is the only one (`Paths`: the setup and tour files are Home's alone; the spool and the
  records are data, not switches). Every reader of pause now asks the file: Home and the tray through
  `control::is_paused`, the hook (`hook.rs`), the status line (`aiq-statusline`), `aiq analyze` (`judge.rs`), and the
  core through `Service::paused`.
- **Control (tests):** `pause_file_is_the_switch_when_the_ask_is_lost` (crates/aiq-core/tests/service.rs) changes
  the file behind the core's back both ways: a prompt sent after the unheard resume is stored, and none after the
  unheard pause. `paused_reads_alike_in_the_core_and_home` (crates/aiq-home/tests/one_fact.rs) now expects the core
  and Home to agree in both cases, and its two `KNOWN` lines are gone. Red first: with the core reading its stored
  setting again (the file ignored), both tests fail.
- **Rule:** a switch has one home. A copy is read at every use from that home, never joined at start only.

### DC-188 — A step a caller must take first, kept by the caller: the second caller skipped it and a prompt went missing
- **Signature:** 2026-12-05, found by `sync_converges_for_any_number_of_computers` (DC-181's class control) on a
  pull request's Windows run, then on main on Linux with the same seed. Five computers: computer 0 left a change
  file unmarked, computer 4 applied it, a prompt was typed on computer 0, and the next cut ran while another
  connection committed a prompt. Computer 4 ended with the later prompt and without the earlier one. Cause: the
  store's `sync_export` cuts the next number after the last mark, so it must run only after `settle_unmarked` has
  marked a file already on disk (DC-176). Only its doc comment said so. The pass took that step; the test's two
  fault steps called `sync_export` on their own, re-cut the used number with the new prompt in it, and the
  computer that held the first file never read the second. In the shipped AIQ only the pass cuts files, so this
  history ran in the test alone; no person's prompt was lost this way. `accepted(the pass was the only caller)`
- **Why it survives:** the precondition lived in a comment and in the one caller that existed. The fault steps were
  written to copy the pass and copied all of it but that step; a red result then reads as a product loss.
- **Sweep:** every call of `sync_export`: the pass (now `cut_files`), the store's own tests and Home's test seeds,
  which cut into a folder with no file left unmarked, and the two fault steps in `sync_converge.rs`, which now cut
  through `cut_files`. No other code cuts a change file.
- **Control (tests):** `cut_files` (crates/aiq-core/src/sync.rs) settles and cuts in one step, and the pass and both
  fault steps use it, so no caller can cut over an unmarked file. The seed is kept in
  crates/aiq-core/tests/sync_converge.proptest-regressions and runs first on every run.
  `a_cut_after_a_file_left_unmarked_never_reuses_its_number_even_while_a_prompt_is_committed`
  (crates/aiq-core/tests/sync.rs) is the shrunk history written out. Red first: with the settling line taken out of
  `cut_files`, the seed, the 120 fixed histories of `the_sync_histories_walk_every_road` and the new test all fail.
- **Rule:** a step that must come before another lives in the same function as that step, never in a comment for
  the caller.

### DC-184 — An update tested on a store today's code wrote: the step a released AIQ took is never replayed
- **Signature:** 2026-12-04, test-gap review (finding R6-2). Every update test built its old store with today's
  code: `Store::open_with(&p, &MIGRATIONS[..n])` and then today's writers (`crates/aiq-store/tests/store.rs`). So an
  edited shipped step, or a column a release wrote that today's steps no longer expect, passed: the old store and
  the update came from the same text. No store written by a released AIQ was opened by today's AIQ in any test.
- **Why it survives:** a round trip through today's code is the quickest way to an old store, and it is green by
  construction. A released binary is slow to build, and nothing asked for one.
- **Sweep:** store formats 8 to 14, one fixture each, written by the last release of that format (0.1.0, 0.1.4,
  0.1.20, 0.1.45, 0.1.66, 0.1.80, 0.1.83). Writing them found one fault: AIQ home reads a store the core has not
  updated yet and fails on formats before 13 ("no such column: computer" in the judge_call reads, then
  judge_check_run's `scope`). Home starts the core, which updates the store, so the error lasts until the core is
  up; that time was not measured. `open(P-47)`
- **Not covered:** the rows the fixtures do not hold and AIQ home before the core updates the store, listed in row
  P-47. `open(P-47)`
- **Control (tests):** `crates/aiq-store/tests/fixtures/stores/` holds the dumps, made by `make.py` there with the
  released binary (its own `aiq import`, `aiq hook` to a running `aiq core`, `aiq config set`, made-up data).
  `crates/aiq-home/tests/old_stores.rs`: `every_released_store_format_has_a_fixture_written_by_a_release` fails when
  a store format has no fixture; `old_stores_read_the_same_after_the_update` checks, for each, that today's steps up
  to that format build the schema the release built, that `Store::open` updates it, that no table but the sync queue
  loses a row, that every prompt's words stay, that AIQ home counts the prompts, turn ends and imported history the
  old store holds, and that a second start changes nothing. Red first: five plants, each red: an edited shipped step
  (format 8's default), a sync trigger dropped from format 12, a new step deleting a prompt's words, a new step
  dropping an imported session, a fixture removed.
- **Rule:** an update is tested on a store a released AIQ wrote; a release that adds a store format adds its fixture.
### DC-186 — A reader of a tool's log proven on lines written for it: the recorded files blank what the rule reads, and no test runs the readers on a recording
- **Signature:** 2026-12-04, test-gap review (finding 4, R3-1). Who wrote a turn, a person or a tool, is read
  from the tools' own logs by four readers: the live core (`copilot_log.rs`, `projects.rs`), the history import
  (`import.rs`), AIQ home's read rule and the prompt check. Each was proven on JSON lines typed into its own unit
  tests. The recorded files (`crates/aiq-core/tests/fixtures/copilot-shapes` and `claude-shapes`, 2026-11-09)
  had been cleaned by blanking values, and the values blanked were the ones these rules decide on (`source`,
  `agentMode`, `hookType`, `turnOrigin`). They hold no blank `content`, no `queued` message and no
  `workspace.yaml`, and no test ran the live decision or the history import on them. Five escapes had this
  shape (DC-043, DC-162, DC-163, DC-165, DC-168): a tool wrote a turn in a way no test line had, and AIQ counted
  a tool's turn as typed or stored a wrapper as the person's words.
- **Why it survives:** a file kept to show a log's shape was cleaned by eye, and the eye blanked what looked
  private, which was what the rules read. Each rule's test was written from the rule, so the two agree by
  construction. No test asked two readers of one log for the same answer. No list said which log fields AIQ
  reads, so nothing failed when a reader began to read a new one.
- **Sweep:** the replay's first run over ten sessions written by hand (four Copilot, six Claude Code), five
  readers each. It found 18 places where a reader's answer differs from the session's own, in four groups, and
  nobody had listed one of them. Rule FAST leaves out a long message that Copilot's log calls the person's
  (2 places) `closed(DC-187)`. The history import decides by rules of its own (13 places) `closed(DC-192)`. The prompt
  check calls a session missed when every turn of it was a tool's (1 place) `closed(DC-192)`. The import sets a
  Projects session aside whole (2 places; row P-6 of DC-043). Each place is a line of
  `evals/capture/known.json` with its row, and this entry changes none of them. 32 past bugs of this kind were
  planted one at a time (the five escapes above and their neighbours): 28 turn the tests red. Two of the other
  four need a prompt hook that wrote no message, a core restart or events out of order, and no hand-written
  session shows those `open(P-51)`. The last two switch off a check that the import makes in two places, and
  are red when both places are off. A count over one computer's Copilot sessions of 30 days (2026-12-05, counts
  only) is the first measure of what rule FAST takes for granted about a queued message, and it says the
  opposite (DC-187). It also found four real shapes that no hand-written session holds (row P-51). A second pass
  replayed ten cuts of those logs, cleaned on that computer. The eight from after AIQ stored its first prompt
  agree with every live reader at all three timings. The history import leaves out the one queued message, as
  the hand-written session showed `closed(DC-192)`. Cuts from before AIQ at first read as turns the live
  readers dropped: no hook of AIQ's had run for them, so a recording now says so (`before_aiq`) and only the
  history readers take it.
- **Control (tests):** `crates/aiq/src/capture_replay.rs`, on every recording under `evals/capture/recordings`
  (a cleaned log, who wrote each turn and when each hook ran, and Copilot's client name).
  `every_reader_counts_the_turns_a_person_wrote_in_every_recording` sends each log through the real hook code,
  the live core at three timings (hook first, hook last, the log written 2 s late), AIQ home's task pages, the
  prompt check and the history import, and compares each with the answer beside the recording. A difference
  that `evals/capture/known.json` does not list fails, and so does a listed one that is gone or whose register
  row is closed. `the_replay_walks_every_road_through_the_live_decision` (12 roads, each required; the prompt check's own road is walked by `the_prompt_check_calls_missed_exactly_the_persons_turns_when_no_hook_ran`).
  `some_recording_holds_every_way_a_turn_is_a_persons_or_a_tools`.
  `the_wording_the_cleaning_keeps_is_the_wording_the_readers_know` (the openings, wrappers and limits in
  `evals/capture/fields.json` equal the Rust constants).
  `every_field_a_log_reader_names_is_declared_for_the_recordings` (every word a log reader's source names is
  declared for its tool or listed as AIQ's own, and no other source file names a log-only field). The answer
  beside a recording is worked out apart from the readers, from the raw log, by
  `evals/capture/tools/capture.py`, whose check fails on any key or value the declared list does not allow.
  `evals/capture/tools/by_hand.py` rebuilds the hand-written sessions and fails when they differ.
  `evals/capture/tools/survey.py` counts a computer's logs with fixed labels only. Their tests
  (`evals/capture/tools/test_capture.py`, `evals/capture/tools/test_survey.py`) and both checks run in rust.yml.
- **Rule:** a rule that reads a tool's log is proven on a recording of that log that keeps every value the
  rule reads, by every reader of the same fact, against an answer worked out apart from them. A difference
  between two readers is listed with its open row, or it fails.

### DC-187 — A guess kept for turns no record answers runs after the record answered, and drops what it kept
- **Signature:** 2026-12-05, the replay of DC-186 on a Copilot session written by hand: a 194-character follow-up
  that the person queued while the agent worked was left out by the live core, and so by Home, at all three
  timings, though Copilot's log said the person wrote it (`queued`, no `source`, no turn-end hook's text in it).
  Rule FAST's own comment called it "the backstop where no log is read", but `not_typed_gate` ran it after
  `typed_gate` had read the log and answered `Own`. Copilot delivers a queued message when the turn ends, so its
  prompt hook runs just after the turn-end hook: on one computer's Copilot logs of 30 days, 2 of 2 queued
  messages reached it under 5 s after, which is the rule's shape for a message of 150 characters or more. None
  of that computer's 273 turn-opening messages had the shape (its queued messages were short), so no loss
  happened there. Imran chose "Fix it, merge on green" on the card (2026-12-05).
- **Why it survives:** the two gates decide alone. The log's answer only said "hold the prompt or go on"; it was
  not a fact the next rule read. Each gate was tested apart: rule FAST on VS Code sessions with no log, the log's
  answer on short prompts. No test sent a long message soon after a turn end through a session with a log. Home
  reads only stored rows, so a fact the core did not store could not reach Home's copy of the rule.
- **Sweep:** every rule of `automated::not_typed` that runs after the log's answer. TOOL, WRAP and AGENT read
  what the log does not say (the hook's text, the session's first prompt) and stay. The core's other fallbacks
  run only where no answer came: a prompt whose message never shows counts as the person's after `TURN_WAIT_MS`,
  and a Claude Code record with no `turnOrigin` counts as the person's outside Projects. Home: live prompts
  (fixed, by the stored fact) and imported Copilot prompts, which the import keeps only when the log calls them
  the person's (fixed, same instance). Where the log gives no answer, rule FAST stays the guess: a session with
  no log, and a message Copilot writes more than 5 s after the prompt hook started `open(P-48)`.
- **Control (tests):** `a_long_message_queued_while_the_agent_works_counts_when_copilots_log_says_the_person_wrote_it`
  (crates/aiq-core/tests/service.rs: counted and stored with `log_says_typed`; the same text whose message never
  shows is still left out; a prompt the log did not answer carries no such fact).
  `a_long_message_copilots_log_calls_the_persons_counts_right_after_a_turn_end` and
  `an_imported_copilot_prompt_right_after_a_turn_end_counts` (crates/aiq-home/tests/snapshot.rs).
  `not_typed_applies_the_rules_in_order` (the log's word lifts rule FAST only). The typed-turn library row
  `queued-long-log-says-person` (evals/typed-turns/corpus.jsonl). The replay's two rows for this are gone from
  `evals/capture/known.json`; with the old rule the replay fails at every timing of the core and Home. Each new
  test was run red on the old code.
- **Rule:** a fallback runs only where the answer it stands in for is missing, and every reader of that answer
  reads the same stored fact.

### DC-189 — A safety limit on a wait counted against a wait that had already ended
- **Signature:** 2026-12-05, Imran's screenshot of a Copilot CLI task on a Devbox: "Ready, not shown.
  Not shown: ready, but the session ended first", though the session went on for two more hours. Measured on the
  laptop's synced store: the tip was decided at the first prompt (07:19:20 PT), the fleet turn ran 4 h 7 min, and at
  its turn end (11:26:04) the hook's `take_card` first ran `expire_stale`. `Store::stale_ready` dropped a card whose
  turn had ended less than 30 minutes before **or** that was decided more than `READY_TURN_MAX_MS` (4 h) before, with
  no condition that no turn end had come. The turn end had just been stored, so the second clause dropped the tip as
  `expired` in the moment it should have shown. The doc comment said "with no turn end seen"; the SQL did not. The
  `assume:` on `READY_TURN_MAX_MS` ("a turn ends within 4 h") `closed(DC-189)` was also false: 15 turns over 4 h in 30 days across
  four computers. In 31 days 3 tips ended `expired`; this was the only one with the shape.
- **Why it survives:** the 4-hour tests stopped at `expire_stale` with no turn end at all, and the long-turn test
  (37 minutes) never crossed the limit. No test sent a turn end after the limit. The random histories
  (tests/tip_conservation.rs) modelled the same limit from the decision, so the model agreed with the bug.
- **Sweep:** every place a wait ends. `stale_ready` (fixed): a card with a turn end since its decision is stale only
  30 minutes after that turn end. A card with none is stale by its age only when its session's turn is over (a label
  that came back late, `READY_TURN_MAX_MS` from the decision) and no prompt has come since. A card whose turn is
  still running is never stale, so a sweep in the middle of a long turn (another session's prompt, a spool drain, a
  status-line draw) no longer drops it either. `kept_back_by` already read the wait from the turn end (unchanged).
  `expire_other_tasks` still ends a wait when a new task starts in the session, which is what keeps a waiting card
  out of a later, unrelated turn. The random histories' `stale` now follows the same rule.
- **Not covered:** `accepted(turn ends are spooled since DC-048 and #178, and a waiting card blocks only its own
  session)` a turn whose turn-end event is lost for good keeps its card waiting in that session until a new task
  starts there; it can show nowhere else.
- **Control (tests):** crates/aiq-core/tests/service.rs:
  `a_copilot_tip_decided_at_the_start_of_a_four_hour_turn_shows_at_that_turns_end` (the Devbox shape, with and
  without a sweep in the middle of the turn), `a_tip_whose_turn_has_not_ended_waits_past_four_hours_and_shows_at_its_end`,
  `ready_card_with_no_turn_end_waits_past_4_hours`; crates/aiq-store/tests/store.rs:
  `a_long_turn_keeps_its_tip_until_it_ends_and_only_a_late_label_tip_ages_out`; crates/aiq-core/tests/next_rung.rs:
  `a_late_label_tip_left_waiting_past_its_wait_is_held_for_the_quiet_time` (the late-label limit still holds). Each of
  the first four was run red on the old code.
- **Rule:** a limit that guards against a missing event is checked only while that event is missing. Once the event
  is stored, the rule for after the event decides.

### DC-190 — A prompt the tool writes as a record of another kind: the reader finds none of its own and the session's default decides it, and the turn it joined
- **Signature:** 2026-12-05, the Claude Code count on Imran's laptop (`survey.py claude`, 123 transcripts,
  read-only). Claude Code 2.1.101 and later write a message sent while the agent works as an `attachment` record of
  type `queued_command`, never as a `user` record. The laptop held 180: 125 relays of Claude's, 50 task notices and 5
  notes of Claude Code's own; none was the person's. No reader of AIQ's read the record: rule RC
  (`projects::turn_at`) reads `user` records, the turn-end reader read Copilot's log only, and the history import
  reads `user` records. Claude Code 2.1.337's code runs the prompt hook for such a message as the turn takes it in,
  and the laptop saw it run for one on 2026-11-09 (a relayed brief, see `turn_at`). So the hook's copy waited for a
  record of its own and never found one, and the session's default decided it. In a Remote Control session the
  person's mid-turn message was dropped at the turn's end, and the drop marked the turn as Claude's, so the person's
  turn end was set aside with it. A relay or a task notice handed to the person's running turn set that turn end aside
  the same way. Outside a Projects session the copy counted at the turn's end. The tests show each case on the old
  code; the laptop shows none of the person's, and how many of its turn ends a relay set aside has no count
  `open(P-52)`.
- **Why it survives:** rule RC was measured on `user` records (829 transcripts, 2026-11-09), and the fix for the
  2026-11-09 turn (`taken`) kept a queued brief from taking the person's record but left its copy to the session's
  default. Every Claude Code test built its turns from `user` records; none handed a message to a running turn. The
  reader of Copilot's mid-turn messages (DC-120) had no Claude Code counterpart, and the count that would have shown
  the record only came with `survey.py claude` (#385).
- **Sweep:** every reader of a Claude Code transcript. Rule RC (`Service::rc_prompt_turn`, fixed): a hook's copy with
  no record of its own is decided by the `queued_command` record with the same words, written from the message's
  sending to its hand-over, by that record's own fields; a message handed to a running turn never decides whose turn
  it joined (`Service::typed_gate`). The turn-end reader (`Service::store_queued`, new): counts the person's message
  that no hook copy brought, once, with every rule a hook's prompt meets (rule WRAP, a project message counted once,
  folder and session rules), and decides a copy still waiting when the turn end came by the spool. The actions reader
  (`agent_actions::read_since`): a handed-over message stays in its turn. The count (`survey.py claude`, 13921bc1):
  says who sent each message and what the core makes of it. The history import skips these records `closed(DC-192)`. No
  Claude Code recording is replayed `open(P-51)`.
- **Not covered:** the person's shape is read from Claude Code 2.1.337's code, not from a real transcript, and after
  a core restart in the middle of a turn a hook's copy can still take the running turn's record `open(P-52)`.
- **Control (tests):** crates/aiq-core/tests/service.rs:
  `claude_messages_sent_while_the_agent_works_are_read_from_the_transcript_at_the_turn_end`,
  `in_a_remote_control_session_only_the_persons_mid_turn_messages_count_and_each_project_message_once`,
  `a_mid_turn_message_the_hook_also_sent_counts_once`,
  `a_message_handed_to_the_persons_running_turn_is_decided_by_its_own_record` (each run red on the old code);
  crates/aiq-core/src/projects.rs: `a_message_handed_to_the_running_turn_says_who_sent_it_by_its_own_fields`;
  crates/aiq-core/src/agent_actions.rs: `claude_read_keeps_queued_messages_in_their_turn_with_their_sending_time`;
  evals/capture/tools/test_survey.py:
  `test_each_message_sent_while_the_agent_works_says_who_sent_it_and_what_the_core_makes_of_it`.
- **Rule:** when a tool writes a prompt as a record of another kind, every reader of that tool's log reads that kind,
  and the prompt is decided by its own record, never by the turn it joined.

### DC-191 — A rule that tells agents from people read one tell the tool stopped writing
- **Signature:** 2026-12-05, Imran's screenshot of Home's Right now card: four open Devbox Copilot CLI tasks, two
  with no rung chart, "No estimate yet" and "Turn 1/2/3: no details (AIQ found no log for it)", and an AIQ tip on one
  of them. Measured in the laptop's synced store (main database file, to about 17:00 UTC): those sessions are `/fleet`
  sub-agents. Copilot writes no session log for a sub-agent, so every turn end read `no_log`. Rule AGENT
  (`automated::named_sessions`) caught a sub-agent only when its brief named the parent's session id; since about
  2026-12-03 the briefs ("Resume TASK-020 …", "Parent now confirms …") name none. 144 of 191 Devbox sessions with a turn
  end never had a log (14 of 20 in the last 9 days), none was set aside, and 4 of the 9 tips shown on that computer went
  into them. On the laptop every Copilot session had its log (14 of 14 in 30 days, written 13 s or more before the
  first prompt).
- **Why it survives:** rule AGENT was measured once (2026-11-12, 104 of 104 briefs named the parent) and its tests
  only write briefs that name one. Nothing compared the sessions AIQ counts with the sessions whose log it could
  never find, though both facts were stored.
- **Sweep:** every place a session is told to be an agent's. Live (`Service::agent_session`): rule NOLOG, a Copilot
  CLI session whose log is not on disk at its first prompt is an agent's, when this computer recorded a Copilot turn
  in the last 7 days (`automated::NO_LOG_WINDOW_MS`); it is set aside with reason `agent`, so no prompt is stored and
  no tip is shown. Stored and synced rows (`aiq_home::typed_mask`, through `Store::logless_sessions`): a session whose
  every turn end read `no_log`, on a computer that recorded another Copilot session's turn within the window, is not a
  task, so the Tasks list, the Right now card and coaching all leave it out. VS Code is left alone, as its agent mode
  writes the log only for some sessions. The imported history reads sessions from their own logs, so the rule never
  holds there.
- **Not covered:** `open(P-53)` a sub-agent session that was already stored before the update is caught only by the
  stored rule, so it can show on the Right now card until its first turn end reads `no_log`.
- **Control (tests):** crates/aiq-core/tests/service.rs: `a_copilot_session_with_no_log_of_its_own_is_a_sub_agents`
  and `copilot_prompts_with_no_log_are_counted_at_once` (the rule stays off where AIQ never recorded a Copilot turn);
  crates/aiq-home/tests/snapshot.rs: `copilot_sessions_with_no_log_of_their_own_are_not_tasks`. The first and the third
  were run red on the old code.
- **Rule:** to tell an agent's session from a person's, read a fact the tool must produce (its own log), not a
  wording it happens to use, and turn the rule off where that fact can't be read at all.

### DC-192 — Two readers of one log with two rule sets: the history import decided who typed a turn by rules of its own
- **Signature:** 2026-12-05, from the replay of DC-186 (register rows P-49 and P-50). The history import read a tool's
  log with rules of its own (`import::claude_prompt`, `import::copilot_prompt`), and the prompt check (`check::missed`),
  `aiq aside` and the analysis's turn reader read history through them. The live core decides each turn from the
  turn's own record (`projects::turn_at`, `copilot_log::turn_at`), a message handed to a running turn from its own record
  (`projects::queued`), then rules TOOL and WRAP (`automated::not_typed`). The two answers differed in 13 places of the
  recordings: the import counted a turn the Claude desktop app started, a scheduled run and a compaction summary as
  typed, and a scheduled Copilot prompt in the session's typed turns; it left out a prompt sent with a picture, every
  Copilot `queued` message (a person's message sent while the agent works, real-6 in a real log) and every delivery word
  other than `idle` and `steering`. The prompt check then called a desktop-app session missed whose every turn the live
  core had decided was not typed.
- **Why it survives:** the import was written before the live core read who wrote a turn (2026-11-01), and each live
  fix (DC-043, DC-162, DC-163, DC-190) changed the live rule and left the import's copy as it was. The import's tests
  were written from the import's rule, so they agreed with it. Nothing asked the two readers of one log for the same
  answer until the replay (DC-186).
- **Sweep:** every reader of a whole log: the history import (`import::read_claude`, `import::read_copilot`), the prompt
  check (through the import's readers), `aiq aside` (`aside::first_prompt` had its own copy of the import's rule) and
  the analysis's turn reader (`judge::transcript`, through the import's readers). All now read through one reader per
  tool in the live core's own files, built from the functions the live decision calls: `projects::TranscriptTurns`
  (`projects::typed`, `projects::origin`, `projects::queued`, the head check `projects::scan`) and
  `copilot_log::LogTurns` (`copilot_log::own_message`, the same check `copilot_log::turn_at` makes, with
  `copilot_log::stop_hook_text`), then `history::said` (rules TOOL and WRAP, `automated::not_typed`). A folder the person
  counts takes every turn's origin as theirs, as live, where rule RC does not run. One live change with it: a compaction
  summary is no turn for `projects::turn_at` either (a prompt whose own record was not written yet could be matched to
  it, and in a Projects session dropped). Past sessions reach the new readers by themselves, once: `COPILOT_READER` is 5
  and a new `CLAUDE_READER` (2) does for Claude Code what the Copilot one does (DC-092). What only the live core knows
  stays live-only `open(P-54)`. The import's whole-session rule for Projects sessions is unchanged `open(P-6)`.
- **Control (tests):** `every_reader_counts_the_turns_a_person_wrote_in_every_recording` (crates/aiq/src/capture_replay.rs:
  the 16 rows of `evals/capture/known.json` for P-49 and P-50 are deleted, so the old readers fail it), and
  `the_prompt_check_calls_missed_exactly_the_persons_turns_when_no_hook_ran` (every recording with no hook run: the
  check calls missed exactly the person's turns). crates/aiq/src/import.rs:
  `claude_history_counts_the_turns_the_live_core_counts`,
  `claude_history_reads_an_unmarked_turn_in_a_projects_session_as_claudes`,
  `copilot_history_counts_the_turns_the_live_core_counts`, `aside_shows_the_first_prompt_the_import_keeps`,
  `a_new_claude_reader_reads_unchanged_sessions_again_once`. The replay test and the first four were run red on the old
  code (2026-12-05, main at de7b8ab).
- **Rule:** one log, one reader. When a second consumer needs to know who wrote a turn, it calls the reader the live
  decision calls, never a copy of its rule.

### DC-193 — One card, two lists: Right now hid a starting task whenever another task was open
- **Signature:** 2026-12-07, Devbox (Copilot CLI, AIQ 0.1.88). The person sent a `/fleet` prompt at 21:01 local while
  a status-check task was open. AIQ recorded it at once, but Home's Right now showed only the open task for 11 minutes,
  until the `/fleet` task's first turn ended. Then the task appeared with its estimate and tip. The prompt looked lost.
  Home's snapshot carries two lists: `live` (tasks whose first turn ended) and `starting` (first turn still running).
  `RightNow` read `starting` only in its quiet view (`quiet`), which shows only when `live` is empty.
- **Why it survives:** the starting state was built for an empty card, and every test of it set `live` to
  empty. A `/fleet` first turn runs for many minutes, where an ordinary first turn ends in seconds, so the gap was short
  enough to pass unseen until fleet work.
- **Sweep:** every reader of `Snapshot.starting`: Home's `RightNow` (both views; the quiet view already named it) and
  nothing else (`aiq show`, the status line and the VS Code extension read no starting list). The core and the store
  were not involved: the prompt was stored on arrival.
- **Control (tests):** apps/home/src/rightnowStarting.test.ts renders `RightNow` with one and with several open tasks
  plus starting ones and finds the "Also starting" line; it fails on the old code (run red 2026-12-07 at a2845ec).
- **Rule:** when a card has more than one source list, each state's view renders every list, and a test renders the
  card with all lists non-empty at once.
### DC-195 — A step that is cheap on a local disk, repeated for every file ever synced, over a link where each step is a trip
- **Signature:** 2026-12-07, Devbox CPC-imran-SJZWD on 0.1.88: prompts sent at 04:55Z reached the laptop's AIQ at
  05:04Z. Measured on the laptop's sync folder (file times, read-only): the Devbox's change files arrived 772 to 802 s
  apart, or a multiple of that, through 12-06 and 12-07; the shortest gap per day grew from 58 s (11-12) through 236 s
  (11-15), 574 s (12-01) and 709 s (12-04) to 787 s (12-07), as the folders grew to about 2,850 files (SJZWD 1,703, the
  laptop 1,120, two more Devboxes 37). The J4TX3 Devbox, reaching the same folders, copied every 1,311 to 1,337 s.
  Sync is meant to run every minute (`EVERY`). The copy step (`mirror`, also behind `relay`) asked both folders for
  the size of every change file, one file at a time, to find the new ones: two trips over Remote Desktop's drive link
  per file ever synced (counted with strace on Linux, 1,002 files with 1,000 already copied: 2,005 path lookups), so a
  pass grew by a trip per file and the newest file, copied last, waited for all of them.
- **Why it survives:** on a local disk each lookup costs microseconds, so every test and the laptop's own passes were
  fast; the trip cost is only on the Devbox, whose log nobody reads from the laptop, and it grew by about a second a
  day. The status said "ok" throughout: a slow pass is not an error, and nothing compared the time between passes with
  `EVERY`.
- **Sweep:** every step a pass takes on another computer's folder: `mirror` (this computer's files out, and through
  `relay` every other computer's files both ways) made the per-file lookups; `newest_seq` and `peer_dirs` list a folder
  once; `apply_from` reads only the next file it needs; `read_status_at` and `read_computer` read one file each;
  `settle_unmarked`, `cut_files` and `scrub` touch this computer's own folder only. Now `mirror_on` lists each folder
  once through `Drive::list` (on Windows each size comes with the listing, `DirEntry::metadata`) and reads only the
  files it copies. Whether the drive link brings a listing in a few trips was not measured on a Devbox: it does not
  (a pass still grew with the history, DC-224) `closed(DC-224)`.
- **Control (test):** `a_copy_costs_two_trips_per_new_file_and_one_cut_short_is_copied_again_once_reported`
  (crates/aiq-core/src/sync.rs, which replaced the first test of this entry under DC-224): 1,000 files already copied
  and two new ones cost no listing, six sizes and two reads; a copy cut short is copied again and a file still being
  written still waits. On the old code the copy step had no `Drive`,
  so the test does not build there; the old step's cost was counted instead (2,005 lookups against 2 listings).
- **Rule:** a step that runs on another computer's drive is counted in trips, and a pass's trips do not grow with the
  history: list a folder once, never ask it about each file.

### DC-196 — One habit drawn into every column, and a rung coached before anything can measure it
- **Signature:** 2026-12-08, Imran on Home's Rung guide, step 4 → 5 (To Factory): "Save a task you repeat as a prompt
  file and run it by name" showed four times, once per kind of work, and three columns had nothing else. The guide put
  a habit for every kind of work (pack `job = "any"`) into each column (`Guide.tsx` `inCell`), so steps 1 and 3
  repeated too (three habits, four times each). Step 4 held only two habits: that one, which can never fire because
  F9 is unread, and "Ask the agent to prove each claim with a query or test" (F3), which the other three kinds of
  work coach one step earlier.
- **Why it survives:** the e2e test counted pills as "one per cell a habit fits", so it asserted the repeats; and a
  step's habits were read only by count per cell, never as "does each place add something new". Factory's habits were
  written before the rung was defined or measurable, so nothing could show they coached toward it.
- **Sweep:** every reader of the pack's moves. Coaching (the core's cache in `coaching.rs`, Home's coaching in
  `aiq-home` `lib.rs`, its Settings tip list, `aiq coach reach` in `cli.rs`) now reads `PackV1::coached_moves`, which
  leaves out `coach.held_steps` (`[4]` in bundled-16). The Rung guide sends every move with `held`, shows a held step as
  one line built from the rung's own meaning (`RUNGS` in `format.ts`), and keeps a team tool keyed to a held habit on
  that line. Lookups by id (a past tip's habit, a flag on a move, the team tips file check) still read every move, so
  history and team tools keep their ids. `docs/rungs-and-habits.md` lists shared habits once and the held step as one
  line. A kind already at Orchestrated now gets no next-rung tip: Imran accepted this on the card for Ask or research,
  the one kind that had one `accepted(Factory on hold until defined)`.
- **Control (tests):** `every_job_coaches_the_agent_checking_on_its_own_at_the_step_toward_orchestrated` and
  `a_step_on_hold_is_never_coached` (crates/aiq-core/src/pack.rs); apps/home/src/guide.test.ts (each habit in exactly
  one place, every kind of work has its own habit at every step not on hold, Factory held); the two Rung guide tests in
  apps/home/tests/e2e.mjs (no habit text twice, the held line, a held habit's team tool). The first and the e2e tests
  were run red on the old pack and page (2026-12-08, main at 260891b).
- **Rule:** a grid shows each item once: an item that belongs to every column gets its own band. A rung's coaching
  waits until the rung is defined and something can measure it; until then its step is held, not filled.
### DC-197 — A turn the agent is still working on read as idle, because the hooks send nothing mid-turn
- **Signature:** 2026-12-09, laptop, AIQ 0.1.91. The person asked why Right now said nothing was in progress while
  Claude Code worked on several tasks. Measured that day (read-only, the laptop's store and Claude Code's transcripts):
  no Claude Code session ran on the laptop at that time except a check started after the question, and AIQ had
  recorded every typed prompt of the day, so that report came from work running off the laptop (`accepted(cloud
  sessions run off this computer, so no hook of AIQ's fires for them)`). Reading the Right now code for it found a real gap:
  the hooks send a prompt and a turn end, nothing in between, and `open_task` and Home's `live` closed a session
  whose last event was older than the idle gap (30 minutes), even when that event was a prompt the agent was still
  working on. In 30 days on the laptop (every computer), 126 of 904 turns (14%) ran past 30 minutes: Claude Code 12
  of 63, Copilot CLI 108 of 753, VS Code 6 of 88. Each of those vanished from Right now, and from the status line's
  trend, while it ran.
- **Why it survives:** every Right now test's running turn was minutes old, and the idle-gap test
  (`live_trend_goes_when_the_task_ends_or_is_switched_off`) moved the clock 31 minutes past a prompt with no turn end
  and called the task ended, so it asserted the gap. Ordinary turns end in seconds; long turns are agentic and
  `/fleet` work, where the person is away from the card.
- **Sweep:** every reader of the idle gap on live events: `live_trend::open_task` (Home's Right now and the core's
  status-line trend) and Home's `live` session list now share `live_trend::open_window`. The Task list's split rule
  (`split_tasks`) only joins prompts, and a long turn's next prompt counts from its turn end (DC-073), so it is
  unaffected. The analysis queue (`judge::queue`, `t.last_ms + gap`) has the same shape: `closed(DC-204)`.
- **Control (tests):** `right_now_keeps_a_task_whose_agent_is_still_working_past_the_idle_gap` in
  crates/aiq-home/tests/snapshot.rs seeds a first turn running 50 minutes, a later turn running 45 minutes, a finished
  turn and an abandoned prompt past `RUNNING_TURN_MAX_MS`; it fails on the old code (run red 2026-12-09 at 1680b06).
  The idle-gap test now ends the turn before moving the clock.
- **Rule:** when a signal arrives only at the edges of an activity (start, end), "no event for a while" means idle
  only after an end. Between a start and its end, absence is the activity itself: bound it by a ceiling sized from
  measured durations, never by the idle gap.

### DC-198 — A duty the background process owns ran on a cadence only the window had
- **Signature:** 2026-12-09 and 12-10, laptop, AIQ 0.1.91 and 0.1.92. Measured by the alpha thread from
  `upgrade-log.txt` and the System event log: after Windows restarted, the core was back at 11:24Z and 08:49Z and no
  update check ran from 11:13Z to 14:31Z and from 08:39Z to 19:50Z, while checks had run about every 16 minutes before.
  The cause, read in `update::decide`: the core's kicker woke hourly but a check was due only 24 hours after the last
  good one; the 15-minute cadence (`home_check_due`) was AIQ home's alone. So "every 16 minutes" was Home's timer, and a
  restart, which closes Home, dropped the computer to one check a day.
- **Why it survives:** each cadence had its own tests and each passed: the kicker's test asserted the day
  (`a_good_check_is_repeated_once_a_day`) and Home's asserted 15 minutes. No test asked the question a person asks,
  "how often does this computer check?", and on the laptop Home was nearly always open, so the field saw Home's
  cadence and read it as the product's.
- **Sweep:** every schedule the core and AIQ home share. Analysis: the core's kicker owns it and Home only starts a run
  when the core has not run one in 10 minutes (`START_AFTER_MS` in `crates/aiq-home/src/lib.rs`), so the core alone keeps it. Team tips: the
  core's hourly search; Home's Refresh now only adds a run. Update checks: fixed here. AIQ home's open also runs
  `aiq install --new --yes` (a tool installed after setup), which the core never does: `open(P-57)`. Windows wait
  functions skip time the computer spends asleep, so after a resume the kicker's next wake can lag by up to its
  15 minutes of awake time `accepted(bounded by KICK_EVERY, which this fix cut from an hour to 15 minutes)`.
- **Control (tests):** `after_a_restart_the_core_alone_checks_every_15_minutes_without_home` replays the laptop's
  12-10 restart with Home never open and counts the kicker's checks over the 11 hours (at least 4 an hour, at most 4
  an hour); `the_kicker_never_waits_longer_than_home_for_a_check` asserts, for every update state and mode, minute by
  minute over 26 hours, that whenever `home_check_due` says yes, `decide` says check. Both in
  `crates/aiq-core/src/update.rs`; both run red on 91a6546 (2026-12-10). One constant, `CHECK_EVERY_MS`, now holds the
  cadence for both.
- **Rule:** a duty of the long-running process (update, analysis, sync) is scheduled by that process at the cadence
  the person is promised. A window may make it sooner, never be the only reason it runs; test the cadence with the
  window closed.

### DC-199 — A log line read by a parser older than the line's format
- **Signature:** 2026-12-10, laptop, AIQ 0.1.92. Home said Claude Code wasn't signed in while Imran was working in the
  Claude desktop app. Measured: the headless `claude` command (2.1.316, first on PATH) answered "Failed to authenticate:
  OAuth session expired and could not be refreshed" to AIQ's call and to a plain call; the desktop app's own Claude Code
  kept its own sign-in. So the banner was right. Two gaps showed while proving it: (1) judge.log wrote the cause word
  `signed_out` for an expired sign-in and for a never-made one alike, so the log could not say which; (2) the task page
  read judge.log's `failed` line through `why_code` on the whole tail, and since DC-161 that tail carries the call's
  shape (`signed_out exit=1 out=1251 err=0`), which matches no word, so every shaped failure read "It stopped with an
  error AIQ has no name for yet."
- **Why it survives:** the task page's test fed lines in the pre-DC-161 form (`error rate_limited`), so it kept passing
  after the writer added the shape; the diagnostics reader was moved to `cause_and_shape` with DC-161 and the page's
  reader was not.
- **Sweep:** every reader of judge.log and label.log `failed`/`why` lines: `crates/aiq-home/src/diagnostics.rs` already
  uses `cause_and_shape`; `crates/aiq-home/src/detail.rs` fixed here; no other Rust or TypeScript code parses those lines.
  The cause list itself: `sign_in_expired` added for "could not be refreshed", "session expired", "token expired",
  "token has expired", "login expired"; the page shows it with the same sentence as `signed_out`.
- **Control (tests):** `every_cause_word_a_log_can_hold_has_a_sentence_on_the_task_page` (crates/aiq-home/src/lib.rs)
  writes every cause word the way judge.log does, with its shape, and asserts each has its own sentence and only
  `other` reads as unnamed; red on ca7ae66. `why_code_names_the_cause_and_never_returns_the_text` now holds Claude
  Code's two expired-sign-in wordings.
- **Rule:** a log reader parses with the writer's own function, and its test writes lines with that writer's current
  format, never a hand-typed old one.

### DC-200 — A failure said only when work needs the tool, so it waits for the next task to be noticed
- **Signature:** 2026-12-10, laptop, AIQ 0.1.92. Claude Code's last analysis call worked at 00:03Z; the stored sign-in
  the `claude` command line reads ran out later the same day while the Claude desktop app's windows kept working
  (the app renews its own sign-in in memory). No Claude Code task waited, so no call ran and nothing said so until a
  task needed analysis at 20:34Z; the banner and the status line both key on the newest analysis call. Once Imran
  signed in, a banner with nothing waiting would also have stayed until the next task, for the same reason.
- **Why it survives:** every reader of "can this tool run?" (`Store::tools_down`, `stuck_note`, Home's
  `analysis_state`) reads analysis calls, and analysis calls happen only when a task waits; the tests fed calls, so
  "no task, no news" was never a case.
- **Sweep:** Copilot CLI has no sign-in check AIQ can run without a request `accepted(Copilot's own sign-in is a
  GitHub sign-in that rarely runs out; revisit when a Copilot sign-out goes unsaid)`; the Copilot pick already checks
  `--version` (DC-067). Readers moved to `analysis_health::with_sign_in`: Home's snapshot and `stuck_note`. The judge
  run's own `tools_down` reads only `failing` and is unchanged.
- **Control (tests):** `a_sign_in_check_newer_than_the_newest_call_decides_whether_the_tool_is_signed_out`
  (crates/aiq-core/src/analysis_health.rs), `a_run_asks_claude_code_whether_it_is_signed_in_once_an_hour_and_keeps_the_answer`
  and `claude_auth_status_is_read_from_its_logged_in_field` (crates/aiq/src/judge.rs),
  `a_signed_out_tool_the_person_uses_blocks_even_when_nothing_waits` (crates/aiq-home/src/lib.rs),
  `copilot_status_line_says_a_sign_in_the_hourly_check_found_signed_out` (crates/aiq-core/tests/milestone_note.rs),
  and the e2e case for a banner with nothing waiting. The Home and status-line tests fail on ca7ae66.
- **Rule:** a "can this run?" signal is measured on its own cadence, not only as a side effect of doing the work.

### DC-201 — A background process started by a child of a packaged app belongs to that app
- **Signature:** 2026-12-11 03:24:41Z, laptop, AIQ 0.1.93. Windows logged event 1002 ("aiq.exe stopped interacting with
  Windows and was closed", hang type Quiesce, WER AppHangB1) and AIQ home restarted the core one second later. 40 s
  before, the Claude desktop app (an MSIX package) began updating with ForceApplicationShutdownOption; at 03:24:35 its
  update logged "TerminateApplications successful". aiq.log shows sync passes every 60 s, each 5 to 10 ms, up to the
  close: the core was not stuck in its own work. Claude Code prompts in the Claude desktop app run AIQ's hook inside the
  app's package, and the hook started the core as its own detached child, which Windows counts as part of the package
  (measured 2026-11-01: such a core wrote into the package's redirected %LOCALAPPDATA%). Quiesce closes every process
  of a package being updated.
- **Why it survives:** `CREATE_BREAKAWAY_FROM_JOB` leaves a job, not an app package; the hook's start was tested only
  from plain processes, and a core closed by an app update comes back at the next prompt or Home read, so it looked
  like a rare freeze.
- **Sweep:** every starter of the core. The hook (`maybe_start_core`) and the CLI's `ensure_core` now ask
  `spawn::core_way`: inside an app package with `aiq-start-core.lnk` beside the exe, Explorer opens the shortcut
  (AIQ home's start-only mode), as upgrade.ps1 has done since 11-08. install.ps1 now writes the shortcut too.
  Sign-in (Run entry) and the updater already start outside any package. AIQ home's own start (`autostart::spawn_core`)
  stays direct: Home is opened from the Start menu or by Explorer `open(P-58)`. The background analysis and label runs
  the hook starts (`spawn::detached`) are short and end on their own `accepted(a run closed mid-call is retried by the
  next run)`. The core now logs `app_package` on its "core started" line, and the hook counts `AIQ-CORE-START-EXPLORER`.
- **Control (tests):** `a_starter_inside_an_app_package_starts_the_core_through_explorer` and
  `a_plain_process_has_no_app_package` (crates/aiq-core/src/autostart.rs);
  `a_hook_inside_the_claude_app_leaves_the_start_to_aiq_home_and_backs_off_on_its_own_mark` (crates/aiq/src/hook.rs)
  asserts AIQ home's start-only mode still starts the core after the hook's Explorer start, and that the next prompt
  backs off; it fails when the hook marks the shared start time as the old start did.
- **Rule:** never start a long-running process as the child of a starter that may run inside another app's package:
  start it through the shell, and log which package the process ended up in.

### DC-202 — The words shown with a merged answer come from the run that was dropped
- **Signature:** whole-product review R (2026-12-01, re-checked on main 2026-12-11). When the two runs named different
  rungs, the lower rung was kept but the evidence, the next step and the blockers were the first run's: golden case h16
  was placed Delegated with a next step written for Orchestrated to Factory. Runs three rungs apart read as sure. A task
  whose second run failed was stored Uncertain at today's versions and never asked again.
- **Why it survives:** the eval scored the shown rung only, never which run's words were shown or whether a split was
  shown as sure. Nothing queued a one-answer analysis again, because its versions were current.
- **Sweep:** `place` takes gap, evidence and blockers from the kept run (`kept`); the kind and job rules already read
  every run. Two more changes from the review were measured on both recordings (Claude's and Copilot's, 2026-12-11) and
  left out. "Delegated starts from Directed" moved h08 and m03, labelled Delegated and above, down to Assisted, because
  the model reads "goal stated" as no where it reads "whole outcome with done criteria" as yes. A 0.8 bar on "not
  checked" (two answers at 0.59 place a task at Delegated, at 0.60 at Assisted) moved nothing on Claude's answers and
  lifted Copilot's k14, a short ask used as is, from Assisted to Delegated. Both need a prompt change and recordings
  from a signed-in computer `open(P-59)`.
- **Control (tests):** `the_kept_runs_words_are_shown` and `runs_two_rungs_apart_are_not_sure`
  (crates/aiq-domain/src/rung.rs), both failing on the r5 code; `one_answer_of_two_is_asked_again_once`
  (crates/aiq/src/judge.rs). `replay_gate` replays both recordings at r6: no case moves on Claude's, and Copilot's h15
  (a rung miss) is now shown as not sure.
- **Rule:** the words shown with a merged answer come from the answer whose rung was kept, and a placement change is
  measured on every provider's recording before it ships.

### DC-203 — A success measure replayed from history, so chance and re-reads award and take away what the person saw
- **Signature:** whole-product review P (2026-12-01, re-checked on main 2026-12-11). Milestones were not stored: the
  page replayed the whole history on every look and awarded a "moved up" on the first day a 5% chance test passed.
  With no change in the work for 180 days, up to 67% of kinds got a move (measured 2026-12-11, 200 histories per case,
  `measure_false_awards`). A later analysis or a re-read could remove an entry the person had seen, or add one dated
  weeks back. A new move was dated with each rebuild, so its note was said again after refreshes (13 times in 12 hours).
- **Why it survives:** each look was sound on its own (wrong on 0% to 2% of single looks), and the tests checked single
  looks. Nothing simulated a long steady history, and nothing stored what the person had been shown.
- **Sweep:** `milestones` (Home's page, the CLI, the in-tool note) now awards a move only after `MOVE_HOLD_DAYS` daily
  checks in a row; the record (`MILESTONE_RECORD_KEY`, built by `record_milestones`) keeps every entry once shown,
  dates a new one no earlier than the last look, and drops an entry only when its tasks are gone (set aside or
  deleted). The note reads the record, so a move's date no longer moves. Home's page and the CLI read the record too.
  Two siblings in the same finding: Home's first sentence named a growing rung on 50% to 96% of looks at a steady mix,
  and a milestone's link opened "not found" for a kind with no task in the last 30 days. `closed(#415)` (the sentence
  uses the core's chance test, `fisherP` in apps/home/src/mix.ts, 0.6% to 15% of looks; the Kind page names an older
  kind and points back to its milestones)
  Comparing across rule versions `open(P-60)`.
- **Control (tests):** `a_steady_mix_is_rarely_awarded_a_move` (ceiling 15% per case on 100 steady histories),
  `the_record_keeps_what_was_earned_and_never_backdates_a_new_entry`, `a_new_move_enters_the_record_only_while_it_holds`
  `a_move_on_a_short_history_is_a_milestone_once_it_has_held_ten_days` and
  `a_move_still_holding_is_moving_up_with_its_days_held` (a move shows at once as "moving up" while it holds, Imran
  2026-12-11) (crates/aiq-domain/src/coach.rs);
  `milestones_read_the_whole_history_and_stay_out_of_projects` (crates/aiq-home/tests/snapshot.rs).
- **Rule:** a measure that tells a person they changed is stored when it is first shown, and its rule is tested on a
  simulated history with no change, not only on single looks.

### DC-205 — An id that is a position, so a reader change moves an analysis onto another task
- **Signature:** whole-product review K (2026-12-01, re-checked on main 2026-12-11). An imported task's id is its first
  prompt's place in the session (`import:<tool>:<session>:<seq>`). A reader change that stops counting an earlier turn
  moves later prompts up a place; the stored analysis then sits on another task ("why does the nightly job time out"
  showed the analysis of "write the release notes"), and nothing analyzes it again, because its id is in the old
  analysis's list.
- **Why it survives:** the analysis recorded its prompts' ids, and the ids stayed equal while their prompts changed.
  The re-read after each reader change (#309) re-reads sessions but keeps their analyses by id.
- **Sweep:** live task ids are event ids and do not move. Imported ids: every reader takes judgments from
  `Store::current_judgments`, which now drops an imported analysis whose recorded first prompt time (`first_ms`, written
  by every analysis from now on) no longer matches the prompt at its place, so Home, coaching and the queue agree and
  the task is analyzed again. An analysis from before `first_ms` is checked once by the run (`stamp_first`): kept with
  its time added and no model call when today's prompts have the same count and characters, analyzed again when they
  don't. How many older analyses moved on the laptop is not measured; the first run after the update says it in its
  "kept their analysis" and analyzed counts. `accepted(the first run reports the count; each re-analysis goes through the daily cap)`
- **Control (tests):** `an_analysis_whose_imported_prompt_moved_is_dropped_and_the_task_analyzed_again`
  (crates/aiq/src/judge.rs), failing without the store rule; `a_second_pass_asks_nothing` keeps the stamp from asking twice.
- **Rule:** an analysis names what it read by something that cannot move (a time, a hash), not only by a position.

### DC-204 — The analysis queue reads a running turn as finished, and nothing reads it again when it ends
- **Signature:** whole-product review K (2026-12-01, re-checked on main 2026-12-11; register P-56, P-12). The queue
  (`judge::queue`) called a task finished one idle gap (30 minutes) after its last prompt, while the agent still
  worked: the review measured 2 of a turn's 4 tool calls read 40 minutes into a 90-minute run, and nothing queued the
  task again when the run ended. Right now had the same shape and was fixed by DC-197; the queue kept the old rule.
- **Why it survives:** the hooks send nothing mid-turn, so a running turn and a finished one look alike by their last
  event time. DC-197 fixed the reader a person saw and left the queue on its own copy of the rule.
- **Sweep:** every place that decides a task is finished: the background queue, one task asked by id (`--task`) and
  Home's count of tasks waiting for analysis now share `TaskRow::closed`, which uses Right now's
  `live_trend::open_window`. A task whose last live prompt has no turn end waits up to `RUNNING_TURN_MAX_MS` (6 h).
  A prompt read later from a tool's log has no live turn end and closes on the idle gap as before. A task analyzed
  while its turn ran (past 6 h) records `turn_open` and the last turn end it saw (`turn_end_ms`, event time); it is
  analyzed once more when a later turn end arrives (`turn_ended_after`).
- **Control (tests):** `a_turn_still_running_is_not_analyzed_until_it_ends` and
  `a_turn_analyzed_while_running_is_analyzed_again_once_when_it_ends` (crates/aiq/src/judge.rs), both failing on the
  old rule; `a_second_pass_asks_nothing` keeps the rule from asking twice.
- **Rule:** a rule that decides when work is finished has one function, and every reader calls it.

### DC-206 — VS Code put several chats, and several folders, into one task
- **Signature:** whole-product review K, item c (2026-12-01, measured on the laptop 2026-12-11, 30.7 days, 267 VS Code
  prompts in 31 chats). The pack's `span_surfaces = ["vscode"]` made all VS Code chats one stream split only at a
  30-minute gap: 63 tasks, of which 18 held prompts of two or more chats (147 prompts) and 13 of two or more folders
  (106 prompts). Of 57 chat switches inside 30 minutes, 32 went to another folder and 37 went back to an earlier
  chat, so two pieces of work were interleaved into one task. The reason given for the rule, that agent mode opens a
  new chat every turn, held for 2 of 11 one-prompt chats; 244 of 267 prompts had their turn end in their own chat.
- **Why it survives:** the rule was set from one probe run and never counted on a real store. Analysis, Kinds and
  tips each took one task per stream as given, so a mixed task read as one piece of work.
- **Sweep:** `span_surfaces` is empty in the bundled pack (bundled-17), so a VS Code chat is its own task, as on every
  other surface; split by chat the same store gives 101 tasks (by folder 83). The mechanism stays for a pack that
  needs it. An analysis that read a prompt the task no longer has is asked again (`members_changed`, which before
  checked only for a prompt it had not read), so the tasks the old rule merged are analyzed on their own prompts once.
  The split-off chats are new tasks and are analyzed as such.
- **Control (tests):** `a_new_vs_code_chat_is_a_new_task_and_a_restart_keeps_both`
  (crates/aiq-core/tests/next_rung.rs) and the "shrank" case of `a_second_pass_asks_nothing` and
  `try_now_asks_about_a_task_exactly_when_the_background_pass_would` (crates/aiq/src/judge.rs), each failing on the
  old pack or rule. `a_tip_held_for_a_vscode_chat_is_decided_at_its_own_turn_end_when_another_chat_started` keeps a
  held tip found by its own chat's turn end.
- **Rule:** a rule that groups a person's prompts into tasks is counted on a real store before it ships, and an
  analysis is current only for the exact prompts it read.

### DC-209 — A rule the person must meet that no screen states, so the first week reads as broken
- **Signature:** whole-product review F (2026-12-01, re-checked on main 2026-12-11). Three rules decided what a new
  person saw, and no screen said them. VS Code sends AIQ only Copilot Chat's Agent mode turns, so a person in Ask or
  Edit mode saw an empty AIQ with no reason. Tips need 3 analyzed tasks of one kind within 30 days (pack
  `recurring_min`), and Getting started never said so. Factory's step is on hold (`held_steps`), and only the guide
  said it; Home's ladder showed Factory as "none", like a rung not yet used.
- **Why it survives:** each rule was written where it is enforced (the hooks, the coaching rows, the pack), and the
  screens were tested against the snapshot's numbers, not against the rules the numbers depend on.
- **Sweep:** Getting started (Home's card and the empty Home page) says the Agent mode rule while VS Code is connected
  and has sent nothing, and gains a "Your first tip" step that names the minimum and the closest kind. Home's ladder
  says "not coached yet" for a held rung with no task, with the guide's text (`HELD_RUNG`) on hover and for screen
  readers. Setup already said the Agent mode rule.
- **Control (tests):** apps/home/src/firstWeek.test.ts (each case fails on the old code); the e2e checks the ladder's
  held rung and the new step.
- **Rule:** a threshold or a mode that decides what a person sees is said on the screen where its absence shows.

### DC-210 — A product that claims to change behaviour with no measure of whether it does
- **Signature:** whole-product review, Plans (2026-12-01, re-checked on main 2026-12-11). AIQ showed after each tip
  how the next 3 tasks went, but nothing compared a habit's use before and after tips, and nothing compared it with
  tips the rule picked but never showed. So no file could tell "coaching works" from "the person was already
  changing".
- **Why it survives:** each tip's own outcome looked like a measure, and the daily limit's held tips, the natural
  comparison, were stored only as funnel steps.
- **Sweep:** `coach::coaching_effect` reads, per habit, the `EFFECT_TASKS` analyzed tasks before and after each next-step
  tip shown, and the same around each tip the daily limit held and nothing showed (`before_tip`, `after_tip`). The
  diagnostics file carries it as `coaching_measure`, whole history, counts only, so each computer's file can be added
  up. How large an effect is real is not decided here: the counts come first `accepted(a first read of the counts decides the next step; no claim is shown to users)`.
- **Control (tests):** `the_coaching_measure_reads_the_habit_around_shown_and_held_tips` (crates/aiq-domain/src/coach.rs)
  and `the_coaching_measure_compares_shown_tips_with_tips_the_daily_limit_held` (crates/aiq-home/tests/diagnostics.rs).
- **Rule:** a claim that coaching changes behaviour needs a measure with a comparison group, built before the claim.

### DC-207 — An update nobody checks after the swap, and a way back that cannot work
- **Signature:** whole-product review U (2026-12-01, re-checked on main 2026-12-11; register P-19). upgrade.ps1 swapped
  the exes, started the core and wrote "applied" without looking whether the core came up. A new version whose core
  failed to start stayed in place until the person noticed. "Go back" swapped in an older version even when the newer
  one had already changed the store's format, so the older core refused the store ("newer than this aiq knows") and
  AIQ stayed down. Every store failure in AIQ home said "Close other AIQ windows, then try again", also for a full
  disk; a core that can never read the store said "It keeps trying".
- **Why it survives:** the script may not run aiq.exe itself (DC-170), so nothing asked the new version anything after
  the swap; the release tests install the same build under another number, which always starts.
- **Sweep:** after the swap in `-Apply` and in `-Rollback`, the script removes `core-error`, starts the core and reads
  `core-error` for up to 60 s (`Start-Failure`, `AIQ-UPDATE-HEALTH`). Only the core's own line counts: AIQ home's
  `AIQ-HOME-CORE-START` (Windows refused the exe) says nothing about the version. A failed new version goes back to
  the one before (state `rolled_back`, `message`, `reason`, `skip`); a failed way back puts the newer version back
  (state `back_refused`). No core running before the swap, or none seen in the time: nothing is known and nothing is
  undone. `-Zip` (a manual install through install.ps1) is not checked `accepted(a person runs it by hand and sees the result; install.ps1 starts no core itself)`. Home's banners take their words from the error
  (`storeTrouble`, `coreTrouble`).
- **Control (tests):** release.yml Windows smoke: a store set to a format no build knows makes `-Rollback` end in
  `back_refused` with the running exe unchanged and the `AIQ-UPDATE-HEALTH` line. `a_put_back_and_a_refused_way_back_say_why`
  (crates/aiq/src/cli.rs), `a_refused_way_back_is_a_note_for_a_day` (crates/aiq-core/src/update.rs), and
  apps/home/src/updateNow.test.ts and storeTrouble.test.ts, each red before.
- **Rule:** a step that replaces what runs checks that the replacement runs, and undoes itself when it does not.

### DC-211 — A partial success reported in the words of a failure
- **Signature:** whole-product review M (2026-12-01, re-checked on main 2026-12-11). A first install with `-NoLaunch`
  whose `aiq install --yes` could not connect one tool exited with that code, and both the one-command install and
  install.cmd then said "AIQ install stopped", though AIQ was installed and Setup connects the tool. The downloads in
  the one-command install and the updater had no time limit. The landing page still said prompts are "set aside"
  (the wording rule says "not counted").
- **Why it survives:** the installer passed one exit code through, so "installed, one tool left" and "nothing
  installed" read the same to every caller.
- **Sweep:** install.ps1 exits 3 for "installed, a tool didn't connect" and says so; site/install.ps1 and install.cmd
  say "AIQ is installed" for 3 and keep "stopped" for every other non-zero code. Both downloads give up after 300 s
  (`-TimeoutSec 300`). The update never refreshing the VS Code extension is left for its own change `accepted(needs a design for when the extension may be replaced while VS Code runs)`.
- **Control (tests):** the `partial` scenario of packaging/windows/tests/bootstrap.ps1 (exit 3, said as installed,
  never "install stopped"), run on Windows in release.yml.
- **Rule:** an exit code that callers turn into words has one value per outcome the person must act on differently.

### DC-208 — A session read again by a newer reader stays the old read on every other computer
- **Signature:** whole-product review S (2026-12-01, re-checked on main 2026-12-11). A reader change reads every
  unchanged session file again (`readers_changed`, import.rs), so the computer that holds the file stores the new read
  under the same file time. Sync replaced an imported session only for a newer file time (`replace_older_import`),
  so every other computer kept the old reader's copy: the typed-turn fixes reached one computer. A copy arriving late
  with an older read also added its extra events to the newer copy here (the session row was ignored, its events
  were not). The apply transaction began as a reader and turned into a writer after its reads.
- **Why it survives:** the sync test changed the file time with every new read, the one case the rule covered.
- **Sweep:** `replace_older_import` also replaces a copy of the same file time read by an earlier run (run ids are
  UUID v7, so later sorts after); the events of a session line not taken (a newer copy here) stay out of the same file
  (`stale`). `sync_apply` and `sync_queue_all_if_never_sent` open their transactions as writers. The cut's range was
  already fixed before writing (DC-176, DC-188) and deletes travel in order (DC-181). Left: a store copied with its
  identity (row P-36 of DC-181); the folder is never pruned `open(P-62)`; the computer a person connects to joins the sync
  the other computer chose `accepted(the person pressed Keep in sync on the computer they connected from)`.
- **Control (tests):** `a_session_read_again_by_a_newer_reader_replaces_the_old_copy_on_the_other_computer`
  (crates/aiq-store/tests/sync.rs), red on the old rule; its last step keeps an older read out.
- **Rule:** a copy that replaces another is chosen by when it was read, not only by when its source changed.

### DC-212 — A model alias moves to a newer model and nothing says the scores were measured on another
- **Signature:** whole-product review, smaller items (2026-12-11). Analysis asks Claude Code for `sonnet` and labels
  ask for `haiku` (`rung::DEFAULT_CLAUDE_MODEL`, `label::DEFAULT_CLAUDE_MODEL`). Both are aliases: Anthropic points
  them at its newest model, so a person's rungs and Kinds can start to come from a model the recordings
  (`evals/judge/replay.json`, claude-sonnet-5-5; `evals/label/replay.json`, claude-haiku-5-5) never measured. The
  owner chose to keep the alias (2026-12-12) and have AIQ say when the answering model differs. Row P-44 of DC-180.
- **Why it survives:** the stored call rows name the answering model, and nothing compared it with the recording's.
- **Sweep:** every Claude Code alias AIQ sends. Analysis: judge.log writes `model-moved provider=claude-code
  measured=claude-sonnet-5-5 answered=<model>` once per run per model, and the diagnostics file's
  `analysis_calls.by_model` counts calls by answering model with `measured_on` and `moved`. Labels: one process per
  label, so only `label_calls.by_model` (a log line per label would repeat on every task). Copilot names its model by
  id and its second call is meant to be another model, so `moved` is null for it. The accuracy check's `opus` has no
  recording to compare with (row P-44 of DC-180 stays for it).
- **Control (tests):** `a_run_says_once_when_claude_code_answers_with_another_model_than_the_scores_were_measured_on`
  (crates/aiq/src/judge.rs), red with the line removed; `analysis_calls_are_counted_by_answering_model_against_the_measured_one`
  (crates/aiq-home/tests/diagnostics.rs), red on the old file (no `by_model`); `the_measured_claude_model_is_the_one_the_recording_names`
  (crates/aiq/src/judge_eval.rs) and `the_measured_label_model_is_the_one_the_recording_names` (crates/aiq/src/label.rs)
  tie each constant to its recording, so a new recording on another model fails until the constant follows it.
- **Rule:** when AIQ sends a name that can change its meaning by itself, it records what answered and says when that
  is not what was measured.

### DC-213 — A slow core's silent turn end is logged as "nothing to say"
- **Signature:** main 7d5ed16 (Version 0.1.98), linux CI, 2026-12-12: `e2e_stop_without_signal_says_aiq_is_here_once_then_nothing`
  got an empty Stop answer ("EOF while parsing") and the 0.1.98 draft refused to build. Half an hour before, the
  Copilot status-line test failed the same way on #430. The Stop hook waits 55 ms; the core says a tip or a line only
  for a request it took within 30 ms, and holds both for the next turn end otherwise (by design). But the core's reply
  for a late request was the same as for "nothing to say", so the hook logged `no-card` for both (DC-038 measured 13 of
  16 missed turn ends as such `no-card`), and no test could tell a slow runner from a lost line.
- **Why it survives:** the reply had no field for "taken too late", and the tests that expect a line at a turn end
  (the presence line, a milestone note) had no retry, unlike the card tests (`stop_until_card`).
- **Sweep:** every turn-end reply. Claude Code Stop and Copilot CLI agentStop (`answer_take_card`, now a function the
  core tests call) and the VS Code poll (`answer_take_card_any`) set `late` on `TakeCardReply`; the hook logs `late`.
  The e2e tests that expect a line or silence at a turn end use `stop_settled`, which ends the turn again only after
  `late`, `stop-timeout` or `stop-timeout-spooled` in hook-timings.log, for up to 3 s. A core that is always late still
  fails them (checked with `STOP_WAIT_MS` set to 0). The status line's own budget miss is DC-172 and #429. A slow core
  is a user symptom too: its count is in hook-timings.log, and `aiq status` does not sum it `accepted(the timings log already keeps each turn end's outcome; a summary waits for a field report of late lines)`.
- **Control (tests):** `a_turn_end_taken_after_the_hooks_wait_says_late_and_keeps_the_line_for_the_next`
  (crates/aiq-core/tests/presence_line.rs); `a_silent_turn_end_is_forgiven_only_when_it_missed_its_budget`
  (crates/aiq/tests/e2e.rs).
- **Rule:** a reply that can be empty for two reasons says which, so the log and the tests can tell them apart.

### DC-214 — A Home figure reads another set of tasks than the words beside it
- **Signature:** whole-product review, smaller items (2026-12-01, re-checked on main 2026-12-13). The Kind page's
  "Moving up?" said "last 30 days against the 30 before" and drew only the 30-day task window, so the earlier half and
  the split it named were never on it (the split was drawn only when `progress_days` < the window, never true). The Day
  view's session line "Mostly" counted Uncertain tasks and the day line "mostly" didn't, so the two could name different
  rungs for the same tasks. "N tips shown" on the Day view counted every tip of the day under a project, kind or
  computer filter.
- **Why it survives:** each figure computed its own set inline, and the fixtures had no Uncertain task in a session
  and no tip from another project on a filtered day.
- **Sweep:** the chart now draws `ProgressRow.points`, the very tasks `coach::progress` read (both halves, Uncertain
  marked); `movingUpChart` falls back to the window's tasks for a kind with no row. One `usualRung` for both "mostly"
  lines. `dayTips` counts the tips of the tasks shown; a tip with no task recorded counts only with no filter. The other
  tip counts (Home's "Tips today", the Tips page) are the day's cap and the tip history, which a project does not narrow
  `accepted(the daily cap is per person, not per project)`.
- **Control (tests):** `progress_compares_each_kinds_typical_rung_over_two_30_day_halves` (crates/aiq-home/tests/snapshot.rs,
  points per half); apps/home/src/movingUp.test.ts; apps/home/src/day.test.ts ("one rule for its numbers"); the Kind page
  e2e in apps/home/tests/e2e.mjs (both halves and the split drawn).
- **Rule:** a figure and the sentence that explains it read one list of tasks, from one function.

### DC-215 — A suggestion is built from what every session has, so it says nothing
- **Signature:** Imran 2026-12-15, on 0.1.99: the Found for you skill "Building or adding a feature, through to passing
  checks" (72 sessions) was four generic steps ("Look around first", "Make the change", "Hand separate parts to
  sub-agents", "Run the checks") that any agent already takes; the lines for the instructions file were "low value"
  too. Measured on his store the same day (read-only, counts only): the groups mixed repos and kinds, live turns kept
  no command text or file names (510 of 1,014 tasks had any, almost none in the 60 days the page reads), and of 5
  lines 3 were "commit"/"push" asks. Split by repo, 23 of 26 groups had two or more kinds of specific material.
- **Why it survives:** the skill was cut from the shape of the steps alone, and the draft turned each step into a
  fixed sentence; no rule asked whether a suggestion held anything a generic agent would not already do. The live
  reader dropped the commands and files it had read (`turn_action` kept counts only), so the specifics did not exist
  for recent work. The tests checked that a draft existed and named one command, not that it was specific.
- **Sweep:** `aiq_domain::finds`: skills group within one repo folder; a skill needs `SKILL_SPECIFIC` kinds of
  `Specifics` (folders worked in, commands, checks that failed, follow-ups typed again, request sentences written
  again), and its draft is written from those alone, each line with how many sessions it comes from. Lines: next-step
  asks are a skill's "Done when", not a line; a line an instructions file already says (the repo's AGENTS.md, CLAUDE.md,
  .github/copilot-instructions.md, .github/instructions/*.md, or the user-level files) is left out; a check that failed
  in `FAIL_LINE_MIN` sessions in a repo is a line; each line names its repo and that repo's file. Store format 15 keeps
  a live turn's summary (`turn_action.actions`), as import already did; its old-store fixture was made from 0.1.100, the first
  release with it `closed(#439)`. The third find,
  own best example, is the person's own prompt and already specific `accepted(it quotes the person's own words)`.
- **Control (tests):** `steps_alone_are_no_skill`, `a_skill_never_mixes_repos`, `the_draft_says_only_what_these_sessions_have`,
  `next_steps_after_a_plan_are_no_line`, `a_check_that_keeps_failing_in_a_repo_is_a_line` (crates/aiq-domain/src/finds.rs);
  `found_for_you_offers_nothing_generic` (fails on 0.1.99 with the old generic draft), `found_for_you_drafts_from_live_sessions`
  (crates/aiq-home/tests/snapshot.rs); the Found for you e2e in apps/home/tests/e2e.mjs.
- **Rule:** a suggestion AIQ makes from a person's sessions carries something only those sessions have, with how often;
  when nothing is specific, AIQ suggests nothing.

### DC-216 — Windows stops part of AIQ and only a log knows
- **Signature:** an alpha user's upgrade-log (2026-12-01 16:56:56Z): Defender's antivirus flagged `aiq-home.exe` 0.1.71
  ("could not start AIQ home (... virus or potentially unwanted software)"). AIQ home never opened again, and nothing
  told the person why: the line sat in `upgrade-log.txt`. On 2026-12-04 the same computer showed "Risky action
  blocked" (event 1121) and AIQ home said nothing; `aiq check` named Defender only inside a missing-prompts row, and
  sent the person to "your IT team" with a diagnostics file though there was nothing for them to do (Imran
  2026-12-15: "there is no action the user needs to take to follow up with IT").
- **Why it survives:** every Defender fix (DC-033, DC-041, DC-170) was about not tripping the rule; none was about what
  the person sees when it trips anyway, and without signing it still can. The events were read only when prompts went
  missing, and the one surface that could speak when AIQ home is the stopped file (the tray in the core) never read
  them.
- **Sweep:** `aiq security` (crates/aiq/src/security.rs) reads 1121 and the antivirus pair 1116/1117 naming `\.aiq\`
  once, for Home's note and explanation, the tray and `aiq check` (whose own text reader is gone). The tray says a
  flagged AIQ home once per detection and opens the install page's answers. README, README.txt, the install page and
  the one-command install say the same four answers. The explanation claims the files match the release only when the
  update check compared them with that version's FILES-SHA256SUMS (upgrade.ps1 Check-Files). Releases before 0.1.100
  have no such file and say nothing about it `accepted(an older release can't gain a file list after it was published)`.
- **Control (tests):** `report_counts_blocks_and_one_flag_per_detection_and_names_aiq_home`,
  `the_tray_says_a_flagged_aiq_home_once_per_detection`, `files_match_only_for_the_version_running`
  (crates/aiq/src/security.rs); `a_stopped_aiq_home_is_said_from_the_tray_and_its_click_opens_the_explanation`
  (crates/aiq-tray/src/lib.rs); apps/home/src/security.test.ts (note, explanation, no IT follow-up, README and install
  page carry the same answers); packaging/windows/tests/upgrade-network.ps1 (Check-Files match, differ, unlisted).
- **Rule:** when Windows stops part of AIQ, the person hears it from a part of AIQ that is still running, in plain
  words, with what it affected and their choices; never only a log line.

### DC-217 — Background analysis keeps an update from installing
- **Signature:** laptop, 2026-12-14 and 12-15: the away installs of 0.1.99 and 0.1.100 were both skipped with "AIQ
  is busy (judge)" in upgrade-log.txt (0.1.100 at 06:23:35Z), and each waited 30 minutes for the next try. Busy-Reason
  says "(judge)" only for an `aiq.exe judge` from bin: the background analysis run the core starts every 10 minutes.
  One run took ~30 minutes for 73 tasks (2026-12-12), so an install tried every 30 minutes could keep meeting one.
- **Why it survives:** -Apply treated any running analysis like an open AIQ home, a reason to wait for later, though
  analysis can stop between tasks and lose nothing. Analysis had no way to hear that an update was waiting, and the
  core started a new run whatever the update's state. The smoke tests covered an open AIQ home and a held aiq.exe,
  never a running analysis.
- **Sweep:** the other `aiq.exe` commands Busy-Reason names are short (hooks, `aiq import` started by a person); only
  analysis runs for many minutes on its own schedule. `aiq judge --auto` also runs the history catch-up and the weekly
  check; both are skipped while an update waits.
- **Control (tests):** `analysis_stops_after_its_current_task_when_an_update_waits_to_install` (crates/aiq/src/judge.rs,
  fails on the old code: all four tasks analyzed), `a_yield_marker_holds_analysis_back_past_the_next_away_try_and_no_longer`
  (crates/aiq-core/src/update.rs); the release.yml Windows smoke step with a stand-in `aiq.exe judge` under bin:
  `--auto` stops and the install goes through, `--stubborn` leaves the update waiting with the marker kept.
  `AIQ-UPDATE-YIELD` lines in upgrade-log.txt and judge.log show it on real computers. The release that carries this
  installs with the script of the release before, so it first acts on the update after it `accepted(every -Apply change
  first runs one release later, U5p)`.
- **Rule:** an update waiting to install goes before background work that can stop and resume; the install asks it to
  stop, waits a bounded time, and the work starts no new run until the install is done.

### DC-218 — A "starts nothing" read that Windows counts as a start
- **Signature:** 2026-12-14 and 15, Imran's laptop: Defender's ransomware ASR rule (C1DB55AB, event 1121) logged 43
  blocks of powershell.exe "starting" `%USERPROFILE%\.aiq\bin\aiq.exe`, about one update check in three. Measured from
  the events: every one had an empty Target Commandline, and every parent was AIQ's own `upgrade.ps1` (37 `-Check
  -Apply`, 4 `-Check`, 2 away installs `-Apply -WaitPid -Relaunch`, each 1 s before that run's busy line). The only
  touch of aiq.exe before those lines is DC-170's fix, `(Get-Item aiq.exe).VersionInfo.ProductVersion`, which Windows
  answers by mapping the exe as an image. Installs and core starts still worked. Four more blocks named `aiq-home.exe`
  with Defender for Endpoint's own DataCollection script as the parent, as on 2026-11-09 `accepted(Defender's own
  script, not AIQ's; it reads every running program)`.
- **Why it survives:** DC-170 fixed the starts by reading the version "without starting anything", on the reasoning
  that a read is not a start. Its control looked for start shapes only (`& aiq.exe`, Start-Process), so a read that
  Windows treats as a load passed it. The rule weighs cloud reputation, so it refuses only some of these reads, and no
  step failed: the version still came back. Only the Defender log showed it.
- **Sweep:** every place a shipped script reads an AIQ exe: install.ps1 and upgrade.ps1 version reads (both now
  `Exe-Version`, which opens the file as data and finds the UTF-16 ProductVersion value in its bytes; one function,
  the same text in both scripts); Check-Files and Checksum-Ok hash files with Get-FileHash, a plain read; Busy-Reason,
  Core-Running and Home-Running read the process list, not the files; site/install.ps1 reads no exe. The only
  `VersionInfo` left is release.yml's own smoke test on a CI runner, which no user runs.
- **Control (tests):** `install_and_update_scripts_start_no_aiq_exe_themselves` now also fails on a line that maps an
  exe as an image (VersionInfo, GetVersionInfo, assembly LoadFile or LoadFrom, Add-Type -Path), with planted shapes in
  `the_check_catches_each_start_shape_and_lets_explorer_and_marked_starts_through`;
  `install_and_update_read_the_version_with_the_same_byte_reader` fails when the two copies of Exe-Version differ or
  stop reading bytes (all in crates/aiq/tests/scripts_start_no_aiq_exe.rs). Both fail on 0.1.101's scripts. release.yml's
  install smoke test checks that install.ps1 recorded the release version, which now comes from Exe-Version on the
  real aiq.exe.
- **Rule:** for Defender, "starts nothing" means the script never asks Windows to load the exe. Read its bytes as data,
  and let a check fail on any API that loads it.

### DC-219 — A timing test that one slow round on a shared runner fails
- **Signature:** 2026-12-15, main f48743b, Windows CI (job 152722290627, the 0.1.102 draft's run):
  `e2e_core_down_stop_exits_zero_within_budget_p95_and_spools` measured the core-down Stop hook's p95 at 241 ms against
  the job's 200 ms. Measured from the rust runs' logs: the same test failed on Windows 6 times before (p95 241, 257,
  362, 393, 692 and 912 ms), while 40 passing runs measured 28 to 182 ms (32 of them 28 to 50 ms). One Linux run failed
  `secrets::tests::hostile_input_stays_fast` the same way (598 ms for one `cookie:` input against 500 ms).
- **Cause:** each test took one sample (one round of 50 hook runs, or one timed call) on a shared runner where three
  other test threads and the runner's own scanning run at once. Measured on PR #444's Windows job: 16 rounds of 50 in
  one run gave p95 9 to 30 ms, single runs up to 289 ms, and one round's in-process part reached 50 ms, so a busy
  runner slows both the process start and AIQ's own part, in some rounds only. Timing the test with the other tests
  held off made no clear difference (alone 9 to 25 ms, beside them 11 to 30 ms), so that was not kept.
- **Why it survives:** the test read one round as the verdict, and its only budget was the whole process, which the
  Windows job had already widened to 200 ms; nothing checked AIQ's own part, the figure `aiq status` holds to 100 ms
  (`HOOK_BUDGET_MS`, gate G1).
- **Sweep:** every test that asserts a time: `crates/aiq/tests/e2e.rs` (this one), `hostile_input_stays_fast`
  (one call per input, now the fastest of three), `items_are_capped_counts_exact_and_read_is_fast` (p95 of 10 reads
  against 600 ms, 4 times the 150 ms design budget) and `guess_and_decision_fit_the_budget_with_5000_judgments`
  (`crates/aiq-core/tests/next_rung.rs`, p95 of 20 against 2,000 ms; Linux CI measured 728 ms, Windows 146 ms)
  have wide margins and no failure in the 46 failed rust runs read, `accepted(no failure measured, margins 3 to 4 times)`.
  A test in `crates/aiq-core/tests/service.rs` checks an answer comes back in under 30 ms where the slow path waits 30 ms, and
  `tip_line_late.rs` in under 3 times the render wait: neither failed in those runs `accepted(no failure measured)`.
  The UI job on this PR (job 152753213372) timed out `rarely names a trend that isn't there, and still finds a real
  one` (`apps/home/src/mix.test.ts`) at vitest's default 5 s: a correctness check of 5,000 looks that took 2.5 s on
  the run before. It now has its own 30 s limit. It is the only UI test file over one second.
- **Control (tests):** the core-down Stop test runs up to three rounds of 50 and passes on the first within both
  budgets: the whole process (100 ms, widened on Windows CI) and AIQ's own part from the hook's timing log, 100 ms
  on every runner. A slower AIQ is slow in every round, so it still fails (shown with the budget set to 0: all three
  rounds fail). `own_part_p95_reads_stop_lines_less_their_input_read` pins how the own part is read.
  `hostile_input_stays_fast` checks the fastest of three runs.
- **Rule:** a speed check takes the best of a few rounds, because noise only adds time and a regression is slow every
  time; and it checks AIQ's own part, timed inside the process, against the budget of record, unwidened.

### DC-220 — A cheap question answered by the busy worker
- **Signature:** 2026-12-17, laptop on 0.1.102 and 0.1.103. Copilot's status line drew late (`AIQ-TIP-LINE-LATE`) 532
  times in two days, up to 28% of an hour's refreshes, while the line itself took 0 to 4 ms to render and 455 of the late
  ones had no other core log line within 3 s. The timing line added in #445 (`core.tip_line_timing`) showed it at once:
  seven refreshes queued 4.5 to 15 s behind one `status` command that held the writer for 18,350 ms; other `status`
  commands took 78 to 537 ms, each one longer than the 50 ms render wait.
- **Cause:** Home asks "is a core running?" every 15 s (`with_core`, and `aiq` CLI's `ensure_core`), and asked it with
  a full `Status`. `Status` runs on the one writer thread: it rebuilds the coaching cache when it is stale (1.5 s and
  up) and counts across the whole store. Every status-line refresh that arrived meanwhile waited behind it.
- **Why it survives:** liveness and the full status shared one request, so the cheap question paid the full price, on
  the thread every renderer waits on. The late warning logged only `wait_ms=50`, so nothing named the command ahead of
  the refresh. Home's milestones also leaned on that `Status` as a side effect: the coaching-cache build is what stores
  the milestone record Home reads.
- **Sweep:** every `Request::Status` sender: Home's `core_answers` (every 15 s, now `Ping`), the CLI's `ensure_core` (now
  `Ping`), `aiq status` and `aiq check` (want the counters, keep `Status`, run by hand), `aiq export` (through
  `core_answers`, now `Ping`). Other work that can hold the writer while a renderer waits: the coaching-cache rebuild
  inside a status-line refresh after a turn end `open(P-64)`.
- **Control (tests):** `a_liveness_ping_is_answered_without_the_writer` (crates/aiq-core/tests/tip_line_late.rs): a
  `Ping` gets its answer at once from a writer that never reads, and nothing is queued for it.
  `the_idle_tick_keeps_homes_milestone_record_current` (crates/aiq-core/tests/milestone_note.rs): with Home no longer
  asking for `Status`, the writer's idle tick stores the record. `home_starts_one_core_and_never_a_second`
  (crates/aiq/tests/keep_core.rs) runs `core_answers` against a real core. An older core that does not know `Ping`
  sends nothing back, and `core_answers` asks it for `Status` once more.
- **Rule:** a question that only needs "are you there?" is answered by the thread that took the connection, never
  queued for the worker that renderers wait on; and a late warning names what was ahead of it.

### DC-221 — Hidden text that stretches the window past the app's own scroll box
- **Signature:** 2026-12-23, Imran: users saw two vertical scroll bars on the Rung guide. Measured in the Home build at
  1280x800: the window scrolled to 1,046 px over an 800 px view while `<main>` scrolled too, so two bars showed side by
  side. Home, Tasks, Habits and tips and Settings did the same (1,165 px) at most sizes; only very wide windows escaped.
- **Cause:** the window is the app shell and only `<main>` and the sidebar scroll (`.app main{overflow:auto}`). The
  screen-reader-only class `.sr` was `position:absolute` with no offsets, so each such span stayed at its place in the
  long page. No element between it and the window is positioned, so its box belonged to the window, not to `<main>`:
  a hidden label low in the Rung guide (the step names) or Home's live status line pushed the window's height past the
  screen.
- **Why it survives:** the text is 1 px and clipped, so nothing looks wrong in a screenshot of `<main>`, and every
  e2e check reads inside `<main>`. Full-page screenshots hid it too: they grow to fit the window's height.
- **Sweep:** every `position:absolute` / `fixed` rule in apps/home/src/styles.css. The chart labels (`.lc-*`, `.km-*`,
  `.dv-axis`) sit in positioned plots and get their offsets inline; the tour (`.tour-spot`, `.tour-pop`) is fixed with
  offsets set by script. `.sr` was the only box left at its static place. The test covers every page, so a new one fails.
- **Control (tests):** `one scroll bar: the window never scrolls, only main does, on every page at every size`
  (apps/home/tests/e2e.mjs): every page and a Kind's page, two snapshots, five window sizes from 700x600 to 1600x900,
  light and dark; the window's scroll height and width must fit its view. It fails on the old `.sr` at Home 1600x900.
- **Rule:** in an app whose shell fills the window, nothing may size the window: hidden or absolute boxes are pinned to
  a box inside the scroll area, and a test reads the window's own scroll size on every page.

### DC-222 — Two copies that each call the other's analysis stale
- **Signature:** 2026-12-26, laptop store (read-only, synced rows from Devbox CPC-imran-SJZWD). Three imported Copilot
  tasks were analyzed again every 10 to 30 minutes, the laptop and the Devbox in strict turn: 529 to 570 analyses per
  task per computer, about 1,100 per task since j11 (12-12), two judge calls each, all ok. The Devbox holds a shorter
  copy of the same three sessions (49a1736c:0 read 3 prompts there, 7 on the laptop; the other two 1 against 2).
- **Cause:** DC-095 lets a computer take back a task another computer analyzed last when "the task grew here". The
  guard was `members_changed`: the prompts this copy holds differ from the ones the other analysis read. Two copies
  that differ make that true on both sides, so each analysis made the other computer's newest analysis stale again.
- **Why it survives:** the DC-095 test had one copy, so the two sides never differed. Each analysis is correct on its
  own copy, every call answers ok, and nothing counts how often one task goes to the model.
- **Sweep:** every reader of another computer's analysis: `judge::queue_here` (background pass, `aiq analyze`,
  `--dry-run`, `--versions`) is the only place that takes a task back. `aiq analyze --task` is the person's own ask
  for one task. `members_changed` stays for this computer's own analyses, where only one side moves.
- **Control (build):** `judge::grew_here`: a task analyzed elsewhere comes back only when this copy holds more prompts
  than that analysis read, one of them unread there. A strictly larger copy wins, so two copies settle after at most
  one more analysis, whichever was newest.
- **Control (tests):** `two_copies_of_a_session_on_two_computers_settle_instead_of_analyzing_each_other_forever`
  (red on the old guard: "a fuller copy elsewhere keeps the task").
- **Rule:** a rule that hands work between two computers must be one-way on the data: when both sides can satisfy
  it, the hand-off never ends.

### DC-223 — The agent's own turns in a person's session left no trace, so the task closed while it worked
- **Signature:** 2026-12-26, Imran: AIQ on the laptop said "nothing in progress" while all three Devboxes ran Copilot
  CLI work. Measured read-only on the laptop's store: sync was healthy (every peer ok, 25 ms a pass); SJZWD's last
  stored turn ended 12-25 03:50Z and after it came only sub-agent set-asides (9 by 04:00Z 12-26); W9KK9's last prompt
  was 12-23 20:45Z. Devbox rows reached the laptop 0.6 to 17 minutes late, while the card said "up to a minute behind".
- **Cause:** a turn the tool or the agent starts in the person's own session (a sub-agent's "finished" notice,
  autopilot's nudge, a scheduled prompt) is left out by rules TOOL, WRAP, FAST and Copilot's log, and a left-out
  event was stored nowhere (`Gate::Skip` returns before `record`). Right now's only clock is the stored events, so the
  person's task closed one idle gap after their last typed turn while the agent was still at work on it.
- **Why it survives:** leaving those turns out is right for every count, so each test checked that they count nothing
  and none asked what Right now shows meanwhile. The laptop runs few sub-agents; the Devboxes, where the work is, are
  read only through sync.
- **Sweep:** every reader of "is this session active": `live_trend::open_task` (Right now and the status line) and
  `aiq-home` `live()` read the new rows; the judge's queue and the task split read only typed turns, as they should.
  Claude Code's left-out turns go the same way (one gate for every tool). The card's "a minute behind" was the one
  sync-lag wording in the app; README and the sync design say the same now.
- **Control (tests):** `the_agents_own_turns_in_a_persons_session_are_noted_without_counting` and the
  `agent_activity` check in `copilot_turns_the_tool_wrote_are_read_from_its_log_and_left_out`
  (crates/aiq-core/tests/service.rs: fail on 0.1.105, which has no such table);
  `right_now_keeps_a_devbox_task_open_while_its_agent_works_on_after_the_persons_last_turn`
  (crates/aiq-home/tests/snapshot.rs, through a real change file); the e2e `Right now card, a task open on another
  computer` check reads "agent working on its own" and "can be a few minutes behind". Open: `open(P-65)`. Its old-store fixture was made from 0.1.106, the first release with it, through a
  Copilot CLI /fleet notice in make.py `closed(#455)`.
- **Rule:** when a rule leaves an event out of the counts, keep the fact that it happened (time, no text) for the
  readers that ask "is anything going on", and test what each screen shows while only left-out events arrive.

### DC-224 — A pass that still listed every file ever synced, over a link that lists one file per trip
- **Signature:** 2026-12-28, Imran on the laptop: AIQ "doesn't seem to recognize" activity on 3 of his 4 Devboxes.
  Measured read-only on the laptop: it applied each Devbox file within about 60 s (`sync.pass` every minute, no
  errors), but the files arrived every 28 to 50 minutes (0TM5K about 45, W9KK9 about 29, SJZWD 20 to 110) against
  13 minutes on 2026-12-07 and 1 minute on 2026-11-12. A typed prompt waited up to a whole pass, past Right now's
  30-minute idle gap, so the task had closed before it arrived. The laptop's sync folder held about 7,500 change files.
  J4TX3 sent nothing since 12-13: no Remote Desktop window was open to it (not a defect).
- **Cause:** DC-195 took out the per-file size lookups but each pass still listed every folder it copied to or from
  (`mirror` to and from the laptop's folder, both ways through `relay`) and listed every other computer's folder
  there again to count files still to apply (`newest_seq`): about 17,000 to 19,000 files a pass, about 0.1 s each.
  The drive link answers a directory listing about one file per trip, so the gaps grew after DC-195 instead of
  shrinking `open(P-67)`.
- **Why it survives:** the open promise of DC-195 named this exact case, and nothing compared it: a pass on a local
  disk lists thousands of files in milliseconds, so every test and the laptop's own passes were fast. The DC-195 test
  counted listings, not the files a listing returns. A slow pass is not an error, so every status said "ok".
- **Sweep:** every step a Devbox's pass takes on the laptop's drive: `mirror_on` (own files out, `relay` both ways)
  now keeps a mark per copy and lists only without one; `newest_seq` reads this computer's own folder only (every
  whole file there was passed on into it first); `peer_dirs`, `read_status_at`, `read_computer` read a handful of
  small files; `apply_from` reads only the next file it needs; `reachable_homes` lists the laptop's Users folder;
  `scrub`, `cut_files`, `settle_unmarked` and the new `broken_copies` touch this computer's own disk only. Repair
  of a copy cut short behind a mark moves from the copier's listing to the holder's own check (`broken_copies`,
  reported as `Status::broken`), so the convergence history test still holds with copies cut short at the hub.
- **Control (tests):** `a_pass_lists_no_file_it_already_copied_however_many_the_folders_hold`
  (crates/aiq-core/src/sync.rs: fails on 0.1.106, 2,002 files listed for two new ones); `a_copy_costs_two_trips_per_new_file_and_one_cut_short_is_copied_again_once_reported`
  (the same file: sizes, reads and listings counted); `a_copy_cut_short_behind_the_newest_file_is_replaced_once_the_laptop_reports_it`
  and `a_copy_cut_short_after_it_was_applied_is_reported_until_the_devbox_replaces_it` (crates/aiq-core/tests/sync.rs);
  `sync_converges_for_any_number_of_computers` and `the_sync_histories_walk_every_road`
  (crates/aiq-core/tests/sync_converge.rs) with copies cut short at the hub.
- **Rule:** a step on another computer's drive is counted in the files it touches, not the calls it makes; a pass
  touches only what changed since the last one, and it checks what it already knows by its newest entry alone.
