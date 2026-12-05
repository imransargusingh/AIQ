# Recorded sessions, replayed through every reader of "did a person write this turn"

AIQ counts a turn only when a person wrote it. Five parts of AIQ answer that question from a tool's own session
log: the hook, the live core, AIQ home's task pages, the prompt check and the history import. Each had tests on
records its author typed. The recorded shape files (`crates/aiq-core/tests/fixtures`) keep a record's keys and
blank its values, so none of them holds a value that a rule reads. Five defects came through that gap (DC-043,
DC-162, DC-163, DC-165, DC-168 in `docs/lessons/defect-classes.md`).

This folder holds session logs in which every value a rule reads is the tool's own, and a test that runs all five
readers on each log and compares them with one answer written beside it (DC-186).

## What is here

| File | What it is |
| --- | --- |
| `fields.json` | Every field of a tool's log that AIQ reads, the words a recording may keep for it, the tools' fixed wording, and the files of AIQ's code that read a log. The cleaning and the test both read it. |
| `recordings/<tool>/<name>/` | One session: the cleaned log (`events.jsonl` for Copilot, `transcript.jsonl` for Claude Code), `recording.json`, and for Copilot `workspace.yaml` with the client's name. `real-*` are cuts of one computer's Copilot logs (2026-12-05); `hand-*` are written by hand. |
| `known.json` | Every difference between a reader and a recording that is known today, with the reason and the open row of the register that carries it. |
| `tools/capture.py` | Cleans a real log into a recording (`clean`), and checks a tree of recordings (`check`). Standard library only. |
| `tools/by_hand.py` | Sessions written by hand in the tools' shapes, for turns no real recording holds yet. |
| `tools/survey.py` | Counts what the Copilot logs and Claude Code transcripts of a computer hold (`copilot`, `claude`, `report`) and cleans cuts of Copilot sessions that together hold every shape it saw (`record`). |
| `tools/test_capture.py`, `tools/test_survey.py` | The tools' own tests. |
| `crates/aiq/src/capture_replay.rs` | The replay and the checks on `fields.json`. |

## What a recording keeps

A value is kept only when `fields.json` declares its field. What is kept depends on the field's `kind`:

| Kind | Kept |
| --- | --- |
| `word` | The value, when it is on the field's list of public words. Any other value becomes `<other>`. |
| `flag` | `true` or `false`. |
| `version` | A version number (`1.0.121`). Anything else becomes `<other>`. |
| `text` | A stand-in, `<text 3>` and dots up to the length of the original. A blank text stays blank. A text that was pasted (a code fence or three line breaks) stays pasted. The tool's own fixed wording stays: an opening AIQ knows (`openings`), a mode's wrapper, the Copilot app's blocks, a project message's envelope with the attributes AIQ reads, a slash command's name when it is a public one. |
| `id` | `id-1`, `id-2`, in order of first use. |
| `time` | The time, moved so that the session starts on 2026-01-01 at 00:00. Gaps between records stay as they were. |
| `folder` | `C:\work\folder-1`. |
| `exit` | Whether a result holds `exit code N`, and N. |
| `arguments` | Which of the keys AIQ reads a tool call has (`command`, `path`, `file_path`, `notebook_path`), never what they hold. |
| `hook_output` | The shape of what a hook printed. A long text of a turn-end hook becomes `<turn-end hook text 1>`, and a message that repeats it keeps the same stand-in, because AIQ matches the two word for word. |

Every record keeps `bytes`, the size of its line in the real log. A record of a type AIQ does not read becomes one
line with the size of the run it stands for. The replay writes each line as long as the real one, so the file grows
as it did.

What a recording still tells about the session: how many records it has, how long each text was, the gaps between
them, the tool's version and the client's public name. Nothing a person or an agent wrote, no name, no path, no id
and no date is in it.

`capture.py check <recordings folder>` reads a tree with rules written apart from the cleaning. It fails on any
value the cleaning may not write, and it never prints a value. CI runs it on every pull request.

## `recording.json`

The cleaning works out two things from the raw log, before any value is replaced, and writes them beside the log:

- `turns`: each message of the session's main line, as a line of the cleaned log, with `who` wrote it (`person` or
  `tool`), `why` (one of the answers in `fields.json`, `reasons`) and the `mode` the person chose (plan, fleet, goal).
- `hooks`: each run of the two hooks AIQ installs (`prompt`, `stop`), with the message it ran for and the time it
  took (`from`, `to`). `basis` is `recorded` when the log records its hooks, and `assumed` when it does not: the
  time is then taken from the message's own time and a measured window (`hook_windows_ms`).

`source` is `recorded` for a real log and `written by hand` for a session from `by_hand.py`.

A real recording can be a cut: a few turns of a long session, from the turn before the one that shows a shape to
the turn after it (`capture.window`). It shows only the records a reader of "who wrote this turn" reads. Each run
of other records is one line with their count and size, so the cut sits as deep in the file as the turns did.
`part` says which records of how many the cut shows. The answers in `turns` are worked out on the whole log, and
a cut that would change one is not written.

`before_aiq: true` says that every turn of the recording was written before AIQ stored its first prompt on that
computer (`survey.py record --store` asks a copy of the store). No hook of AIQ's ran for those turns, so
`hooks` is empty, and only the history import and AIQ home over it read them. On the computer counted, all 15
turns that a person wrote and no prompt hook saw were of this kind: only another tool's hooks ran before them.

The test never reads the raw log, and the cleaning never runs AIQ's readers. The answer and the readers meet only
in the test.

## The replay

`cargo test -p aiq --bin aiq capture_replay` runs every recording through five readers:

| Reader | What runs | What it must give |
| --- | --- | --- |
| `core` | The hook builds its event from the tool's payload. The live core decides it, while the log grows as it did and the core re-reads at the times the server does. | Each turn a person wrote is stored once, as the person's own words, with the mode they chose and the client the log names. No other turn is stored. |
| `home` | AIQ home's task list and task pages over that store. | The pages show the same turns and the same words. |
| `check` | The prompt check over the tool's log and that store. | It calls a prompt missed only when a person wrote it and the core has nothing of its session. |
| `import` | The history import of the whole log. | The same turns as `core`. |
| `home-import` | AIQ home's pages over what the import stored. | The same turns and words. |

A recording with `before_aiq` goes through `import` and `home-import` only: no hook of AIQ's ran for it, and the
prompt check looks only at the time since AIQ was connected to the tool.

The live readers run three times, because the answer depends on when things happen: the hook's event sent at the
start of the time the hooks took (`hook first`), at the end (`hook last`), and with every record written 2 s after
its own time (`slow log`).

`the_replay_walks_every_road_through_the_live_decision` counts thirteen roads (a prompt held for its record, one
decided after the 10 s wait, a message sent into a running turn, and so on) and fails when no recording walks one.
`some_recording_holds_every_way_a_turn_is_a_persons_or_a_tools` fails when no recording holds one of the `reasons`.

## Reading a failure

`every_reader_counts_the_turns_a_person_wrote_in_every_recording` prints two lists.

**Not listed in `known.json`.** A reader and a recording differ, and nobody wrote the difference down. The line
names the recording, the reader, the timing and the line of the cleaned log:

    copilot/hand-cli-plain  core (hook last)  line 20: left out

`left out`: a person wrote the turn and the reader did not count it. `counted`: the reader counted a turn a tool
wrote. `called missed`: the prompt check reports a prompt that was not lost. A sentence such as `another text than
the person's words` or `mode none, the person chose plan` says what else is wrong with a counted turn.
Open the recording at that line and `recording.json` at that turn. Then one of three things is true:

1. The change under test broke a rule. Fix the change.
2. The reader was wrong before and the recording is new. Fix the reader, or, when the fix changes what people see
   and needs its own decision, add a row to `known.json`. A row needs `why` and a `promise`: the row of the Open
   promises table in `docs/lessons/defect-classes.md` that says what is open. The test fails on a row with no such
   promise, so a known difference is never only a line in this folder.
3. `recording.json` is wrong. Fix the labelling in `tools/capture.py` (it has its own tests) and clean again.

**Listed there, and no longer true.** A fix made a known difference go away. Delete its row from `known.json`, and
close the register's row when nothing else stands on it.

The other tests name their own fix: `every_field_a_log_reader_names_is_declared_for_the_recordings` (a reader
names a field or a word that `fields.json` does not declare, so no recording keeps it),
`the_wording_the_cleaning_keeps_is_the_wording_the_readers_know` (a fixed wording changed in the code or in
`fields.json` and not in the other).

## Adding a recording

A real session, on the computer that holds the log:

    python3 evals/capture/tools/capture.py clean copilot <session folder> <out folder> <name>
    python3 evals/capture/tools/capture.py clean claude <transcript.jsonl> <out folder> <name>
    python3 evals/capture/tools/capture.py check <out folder>

Only the cleaned folder leaves the computer. Read every cleaned file before it goes into this repository, which
is public: the check is a second reader, not the last one.

A session by hand: add a function to `tools/by_hand.py` and run it with the recordings folder. It writes the raw
shape through the same cleaning. `by_hand.py --check` fails in CI when a hand-written recording is not what the
file gives. A hand-written session shows how AIQ reads a shape. It does not show that a tool writes that shape.

## Counting what a computer's logs hold

Which shapes do real logs hold, and how often? On the computer that holds them:

    python3 evals/capture/tools/survey.py copilot <session-state folder> <state file> --store <copy of aiq.db>
    python3 evals/capture/tools/survey.py report <state file>
    python3 evals/capture/tools/survey.py record <state file> <session-state folder> <out folder> --store <copy of aiq.db>

`copilot` reads the sessions changed in the last 30 days and stops after 100 seconds: run it again until it says
`done`. `report` prints one line per label, a label made of the tool's own words and a number. It prints no text,
id, path or time of a log, and a word of a log only when `fields.json` lists it. The state file names sessions:
it stays on that computer. With `--store`, a copy of AIQ's store says which of the messages AIQ stored.
`record` takes, for each shape, the shortest cut of the smallest session that shows it, cleans it and checks what
it wrote. With `--store`, a cut lies wholly before AIQ's first stored prompt or wholly after it. A cut from after
is taken first, because only those turns reached AIQ's hooks; a cut from before is written with `before_aiq`.

The first count (one computer, 2026-12-05, 76 sessions): 292 messages a person wrote and 45 a tool wrote. Copilot
writes a message to its log after the prompt hooks ran: within 5 s of their start for 254 of 257, later for 3.
A message sent while the agent works reached its hook after the turn's end, both times the log shows it.

Claude Code's transcripts are counted the same way, and only counted (no `record` yet):

    python3 evals/capture/tools/survey.py claude <Claude Code projects folder> <state file> --days 60 --store <aiq.db>
    python3 evals/capture/tools/survey.py report <state file>

For each turn it prints who wrote it, as a recording would say it (`capture.claude_turns`), beside what the core
makes of the turn's record (`projects::turn_at`), and whether the core reads the head of the transcript as a
Projects session. It also counts the messages sent while the agent worked: Claude Code 2.1.101 and later hands
them to the running turn as an `attachment` of type `queued_command`, not as a typed record. For each it prints
who sent it, by the record's own fields, and what the core makes of it: the core decides the prompt hook's copy by
this record, and reads the person's messages from the transcript at the turn's end (DC-190).
With `--store` (AIQ's store, opened read-only, or a copy; rows synced from another computer are
left out) a turn is stored when a prompt of its session carries its `promptId`, else when one is matched by time
as the core matches a prompt to a record. Each stored prompt explains one turn, and the ones no turn explains are
counted too.

The first Claude Code count (one computer, 2026-12-05, 121 transcripts): all 105 prompts AIQ stored match their
turn by `promptId`, and 180 messages were handed to a running turn. A second count the same evening (123
transcripts) said who sent each: 125 were relays of Claude's, 50 task notices and 5 notes of Claude Code's own;
none was the person's (row P-52 of the register).

## What this does not prove

- The real recordings are ten cuts of one computer's Copilot logs. No Claude Code log is recorded, and a shape
  no real log holds is shown only by a session written by hand (row P-51 of the register).
- Where a log does not record its hooks, the hook's time is taken from a measured window, and a message sent
  while the agent works is taken to reach the hook when the turn ends (seen twice in real logs, see above).
- A name is checked alone, not its place: `origin.kind` and `message.kind` are both `kind` to the check on
  `fields.json`.
- Sessions of sub-agents and the rule that leaves them out, the text the analysis is sent, and the VS Code
  extension's own code are outside the replay.
- The 2 s of `slow log` is a choice inside what was counted for Copilot (see above). One computer's Claude Code
  transcripts have been counted, not recorded, and none of them holds a person's message sent while the agent
  worked: that shape is read from Claude Code's code (row P-52).
