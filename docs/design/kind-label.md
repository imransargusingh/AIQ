---
id: design-kind-label
title: "Design: label the kind of task with a small model"
type: design
status: accepted
owner: "Imran"
phase: "5"
tags: [design, coaching, kind-of-task, judge, copilot]
links:
  - { to: design-coaching-from-rungs, rel: depends-on }
  - { to: design-rung-judge, rel: depends-on }
  - { to: design-kind-of-task, rel: relates-to }
  - { to: design-judge-accuracy-check, rel: relates-to }
  - { to: privacy-and-terms, rel: relates-to }
review-by: 2027-05-10
summary: >-
  Next-step tips almost never fired because the word-match guess could not name a new task's kind
  (8 of 9 new tasks on 2026-11-02). When the word guess finds nothing, AIQ now asks a small model, through
  the tool that already saw the task and sealed like the judge, to name the job and kind from the first
  prompt, in the background. A confident label goes through the same next-step decision as a word guess,
  with its own daily budget and its own 8-in-10 self-check.
---

# Design: label the kind of task with a small model

Approved by Imran on 2026-11-02 ("let's go with your recommendation", thread "Find out why no tips have
fired").

## Problem (measured)

From the tip decision log and store on the laptop, 2026-11-02:

- Since the tips went live: 29 prompts, 9 new tasks. 8 of 9 stopped at the kind guess (`no_guess`).
- Best word overlap (Jaccard) of a real first prompt with any of 122 judged tasks: 0.03 to 0.15. The bar
  (`[coach] match_threshold`) is 0.45; only 2 to 3 word prompts reach it.
- Leave-one-out over the 122 judged tasks: the live rule 9 of 13 right; TF-IDF at most 15 of 32. No word
  rule reaches the 8-in-10 self-check bar.

## Decision

1. **Word guess first.** `coach::guess_type` is unchanged and free. When it names a kind, nothing is sent.
2. **Otherwise ask for a label, off every clock that matters.** The core (`Service::next_rung`) calls a
   labeller the `aiq` binary wires in; it starts `aiq label --task … --surface … --session …` detached, on
   its own thread. The hook already returned (ingest has no reply), and the core never waits on a model
   (C9). Hook time is unchanged: nothing on the hook path changed.
3. **One sealed call, same provider, the person's own sign-in.** `aiq label` reuses the judge's
   `ClaudeCli` / `CopilotCli`: Claude Code `claude -p` in an empty folder, no tools, hooks off, no saved
   session; Copilot CLI with its own empty `COPILOT_HOME` (in `label-work`, not `judge-work`, which the
   judge sweeps under its lock), no tools, no MCP servers, its session id recorded as AIQ's own (US-11).
   Models: Claude `haiku` (`kind-label-claude-model`); Copilot the label model if set
   (`kind-label-copilot-model`), else the judge's Copilot model, else Copilot's default.
4. **What is sent:** only the first prompt, secrets removed again, cut to 4,000 bytes, inside a per-call
   fence. The system prompt is the judge's own JOB and TASK TYPE text, cut from `rung::SYSTEM` at run time,
   so the label and the judgment it is checked against share one vocabulary.
5. **What is stored:** one append-only `kind_label` row per call (schema v8): ids, outcome, job, kind, both
   confidences, model, request time, call time, tokens, cost. Never text.
6. **Decision.** `aiq label` tells the core (`Request::KindLabel`, no reply). `Service::on_kind_label`
   drops the label when the session has moved to another task, the task already has a guess, or
   `label::accept` fails (needs a pack job, a named kind, and both confidences at least 0.8, the coaching
   bar). Otherwise it writes a `type_guess` row with `method = label` and runs the same decision as a word
   guess: the kind's coached move, the accuracy pause (K6b, PR #59), tip answers, cooldown, habit, then the
   trigger engine's budget and quiet period. The card waits for the turn's end (Claude Code Stop, Copilot
   CLI status line) as before.
7. **Own self-check.** D10 (`check_guesses` against the later judgment) now runs per method. Labels turn
   off by themselves below 8 in 10 right with at least 10 checked, without touching word guesses, and the
   other way round. `next-rung-tips on` overrides both, as before.
8. **Switches, no daily limit.** Labels run only while background judging is on (PR #75) and
   `kind-label` is not `off`. There is no daily limit (Imran 2026-11-14): the old `kind-label-daily`
   budget of 20, counted over every computer's synced rows, left 207 new tasks unlabelled on 10-13 Nov
   (82 asks on one Devbox day). At most two labels a task (the first prompt and one second try). A label
   that is not asked (labels off, no tool, no text) ends the task's tip path as `label_skipped`, never as
   "never came back". Set-aside and automated sessions
   never reach the decision, so they are never labelled.

## Second try (2026-11-08)

Measured on Imran's laptop, 2026-11-08: one of three new tasks that day opened with a 15-character prompt;
its label came back at 0.78 / 0.74, under the 0.8 bar, and the task got no tip although the prompts after it
said what the task was. Only the first prompt was ever read.

1. When the first label is **not sure enough** (`label_unsure`, not a failure, not a sure question), the next
   later prompt of the **same task** with at least `RETRY_MIN_WORDS` (4) content words is labelled instead:
   `aiq label … --prompt <event id>`. A shorter reply ("ok go ahead") waits for the next one.
2. If that later prompt arrives while the first label is still out, it is remembered and sent the moment the
   first label comes back unsure.
3. **Once per task.** The second label is the last (`MAX_LABELS_PER_TASK` = 2 in `aiq label`; `LabelWait` in the
   core). It is stored under the task's id, so it decides the tip exactly as the first would have, and the
   self-check scores it against the same analysis of the whole task.
4. **No double tip.** A task decides once: a `type_guess` row ends it, and a sure first label never retries. The
   card engine's per-session budget still applies.
5. The prompt sent is the later prompt alone, inside the same fence and system text (`PROMPT_VERSION`
   unchanged, so the replay gate and its recorded answers stand).
6. Counted: tip-funnel step `label_retry`, then that label's own end (`decided`, `label_unsure`,
   `label_failed`, …). `core.log` `coach.label` `label_retry_requested`. The daily label budget covers both
   tries.
7. The wait is in memory: a core restart between the two prompts forgets it, and that task keeps its first
   label's end (`label_unsure`). `assume:` 4 content words separates an ask from a reply; confirm from the
   laptop's `label_retry` rows and their ends.

## Measured vs guessed

| Claim | Status |
| --- | --- |
| Word guess misses 8 of 9 new tasks | Measured on the laptop, one day |
| Hook time unchanged | Inferred from the code: no hook-path change; the hook budget block in `aiq status` will show it |
| A label returns before most first turns end | Inferred: a sealed Copilot judge call took ~11 s (measured); turns ran 18 s to 42 min that day. Each `kind_label` row records `wait_ms` (request to answer) in `label.log`, so this becomes measured after install |
| Label accuracy against the judge | Measured 2026-11-08 (see Accuracy): live 6 of 10; with troubleshoot labels not coached, 8 of 10 confident on the 20 newest tasks |
| Labels a day | No limit. Measured 2026-11-12: 82 label asks on the Devbox in one day, 8 on the laptop |
| Copilot model | Labels now use the analysis models (gpt-6.1-sol first). Luna with a rewritten prompt measured 8 of 14 confident right |

## Accuracy (measured 2026-11-08)

Live, from Imran's laptop (read-only): 10 label guesses checked against the analysis, 6 right, so the
self-check held label tips from 11-04. Then `label_eval.py` (in the project files, sealed like `aiq label`)
labelled the 20 newest analyzed Copilot tasks once per variant, through his Copilot (about 88 premium requests
including a crashed first run):

| Variant | Answered | Kind right | Confident | Confident right |
| --- | --- | --- | --- | --- |
| label-1 prompt, gpt-6.1-sol (today) | 18 | 10 | 18 | 10 |
| rewritten prompt ("name the job the whole task ends in"), gpt-6.1-sol | 20 | 8 | 10 | 5 |
| rewritten prompt, gpt-6-luna | 20 | 9 | 14 | 8 |
| label-1 on gpt-6.1-sol, troubleshoot labels not coached | 18 | 10 | 10 | 8 |

The main miss: a first prompt that reports a problem reads as `ask_research/troubleshoot`, and the task then
fixes it, so the analysis says `code_change/fix_bug`. No prompt wording fixed it (the rewrite made those labels
unsure and broke others), so label-1 stays. 0.1.22 stopped troubleshoot labels coaching.

A confirmation run on 60 fresh tasks (17:04Z, 60 premium requests, label-1 on gpt-6.1-sol) disproved that
8 of 10: 13 of 29 confident labels right with troubleshoot left out (14 of 37 with it). The miss is wider than
troubleshoot. Any confident `ask_research` label was right 2 of 22 times (6 of 14 on the first 20). The task
the person starts with a question mostly becomes a code change. Labels naming any other job were right 12 of
15 (4 of 4 on the first 20), 16 of 19 together. So `label::NOT_COACHED_JOBS` keeps every `ask_research` label
from coaching. The rule was drawn from the 60, so the first 20 are its only out-of-sample check (4 of 4).
Coverage falls to about a quarter of new tasks (19 of 78). Word guesses and the analysis still coach questions.

| Rule | First 20 | Fresh 60 |
| --- | --- | --- |
| Every confident label (0.1.21) | 10 of 18 | 14 of 37 |
| No troubleshoot labels (0.1.22) | 8 of 10 | 13 of 29 |
| No `ask_research` labels | 4 of 4 | 12 of 15 |

Controls: `evals/label/golden.json` (67 synthetic first prompts since set `l2`, 59 before) with recorded
answers in `replay.json` (`label_replay_gate`: a prompt change without a version bump and new recording
fails: the recording holds the system text whole and, since DC-180, a hash of the answer schema and of
every case's user message; at least 19 in 20 recorded answers must parse; confident labels must stay at
8 in 10 and cover a third of the set). `evals/label/measured.json` replays the real measured labels
(hashed ids, no text) through today's `accept` (`measured_labels_clear_the_bar`). `aiq label --eval` prints
whether the bar is cleared, names each miss, and exits 3 under the bar.

## Coach by job (2026-11-10)

Imran, 2026-11-10: "devise a better/more accurate way to classify tasks" (thread "Find habit-forming psychology
opportunities", card "All five steps"). Measured read-only on a copy of the laptop's aiq.db the same day: 0 of the
15 new tasks since 11-08 reached a tip. 11 stopped at "label unsure", 2 were sure questions, and 2 were decided
and then dropped because the habit was already Adopted.

| Finding | Measured |
| --- | --- |
| A sure label's job matches the analysis | 17 of 21 live; non-question jobs 23 of 24 in `measured.json` |
| A sure label's job and kind both match | 9 of 13 live |
| Habits are defined per job, never per kind | Every `[[moves]]` in `bundled.toml` has a `job`, none a kind |
| Claude Code first prompts were Projects envelopes | 7 of 7 since 11-08, about 470 characters, labelled `other` at 0.3 to 0.5 |
| Sure question labels name the right job | 11 of 40 (`measured.json`), 9 of 12 live |
| The analysis is sure enough to be the answer key | It named no job on 13 of 36 labelled tasks |
| First-turn agent actions name the job (tested as rules) | 236 of 423 imported tasks (56%), so it is not built |

What changed:

1. **The person's own words** (`text::own_words`). The label and the word guess read the person's message inside a
   Projects `<wake>` envelope, not the envelope itself.
2. **Coach by job** (`label::accept`, `coach::job_rows`). A label coaches when its job is sure. A sure kind words the
   tip ("fixing a bug, test or build error"), and an unsure kind words it by the job ("changing code"). The kind's own
   row still decides when it has enough tasks, and a kind at its right rung, blocked or flagged is never
   overruled by its job.
3. **The next habit when one is adopted** (`coach::adopted`). The rows skip a habit the person already adopted
   and coach the next one. Before, the row and the habit used two definitions, so the tip was dropped.
4. **A bar from measured accuracy** (`label::job_bar`). Each job's bar is the lowest of 0.8, 0.7, 0.6 and 0.5 at
   which its own labels were at least 8 of 10 right over at least 10. The default is 0.8. On `measured.json`
   code_change earns 0.5 (19 of 20 right) and the others keep 0.8. Under this rule, 24 of 26 confident labels
   were right, against 16 of 19 under the old kind-level rule. A computer with fewer than 10 checked labels of
   its own for a job starts at that job's `label::START_BARS` entry (code_change 0.5, from `measured.json`; a
   test recomputes it), via `label::live_bar`. Measured 2026-11-10: the laptop had 2 checked code_change labels,
   so the 0.5 bar never applied there and "generat the fix" (code_change 0.78) stayed unsure.
5. **Questions earn label tips** (`label::earned`, replacing `NOT_COACHED_JOBS`). Question labels coach only once
   their own check clears 8 of 10. Today they stay held.
6. **A sure answer key** (`coach::ANSWER_KEY_MIN`). The self-checks score a guess only against an analysis that is
   at least 0.8 sure of its job. Labels are checked on their job alone.

Not built: rules that name the job from what the agent did (56% on imported tasks, under the bar), and tips
corrected by the person as an answer key ("This doesn't fit" names a habit and a kind, not the task, so it can't
mark a label wrong without a store change).

## The re-cut kinds list (label-3, 2026-11-14)

The kinds list was re-cut on 2026-11-14 (design [kinds-recut](kinds-recut.md)). The label's system text is cut
from `rung::SYSTEM`, so it changed with the list: `PROMPT_VERSION` is `label-3`. Past tasks are not labelled
again; a label reads only a new task. The golden set is `l2`: the 59 prompts of `l1`, 8 of them relabelled for
the new list, plus 8 new prompts, one per new or widened kind. The labels were set from the list's definitions
before any answer was recorded.

Measured 2026-11-14 in the cloud, on the synthetic prompts only: `claude-haiku-5-5` through Claude Code, 2 runs,
134 calls, the same tool and model as the `label-2` recording of 2026-11-08. The recording (20:42Z) is
`replay.json`. A second run (21:25Z), the same in every way, measured how much the totals move between runs.

On the 59 prompts both sets hold (118 answers):

| Measure | `label-2` on `l1` | `label-3`, the recording | `label-3`, second run |
| --- | --- | --- | --- |
| Answers that parse | 118 | 117 | 118 |
| Job right | 112 | 109 | 112 |
| Kind right | 108 | 102 | 105 |
| Confident, all with the right job | 49 | 50 | 52 |

The 8 new prompts: job and kind right in all 16 answers of both runs; 8 and 10 of them confident.

- **The bar that lets a label coach held.** Every confident label named the right job: 58 of 58 in the
  recording, 62 of 62 in the second run.
- **Run-to-run movement.** Between the two `label-3` runs, 4 of the 67 prompts got a different verdict (g-h15,
  g-o01, p04, p17). Job right and kind right each moved by 3, and the confident count by 4. So the fall in job
  right (112 to 109) is inside that movement: the second run gives 112.
- **What the list did.** Two prompts miss their kind in both runs, with the job right. g-h10, a migration
  carried out from a spec, reads as `feature`, which now covers carrying out a build plan. g-r04, a tool setup
  that edits a config file, reads as `code_change`, where no setup kind exists, so its kind is `other`. The
  causes are Inferred from the new wording (the wider `feature` line, and the fixed order that puts changed
  code or config first); no run without those lines tested them. One prompt gained: p12 can no longer name the
  retired `notes`. Labels coach by job, so none of these changes a tip.
- **A kind from another job's list.** One answer in the recording named `write_doc` with `analyse`. The strict
  parse refuses it, so live that label is lost and the task gets no tip from a label. The gate asked that every
  recorded answer parse. It now asks for 19 in 20, and the recorded totals pin the exact count (defect class
  DC-081). The second run held no such answer.

## Instrumentation

- `aiq status`: labels today of the budget, answered, confident, median call time, and labels checked
  against the judge (right of checked).
- `core.log`: `coach.guess` with `coach.outcome = label_requested | no_guess | decided | not_coachable` and
  `method`; `coach.label` with `label_not_confident | label_task_moved_on | label_self_check_off`.
- Counter `AIQ-COACH-LABEL-REQUESTED`.
- `label.log` (bounded): one line per label call or skip, with call time and wait time.
- `aiq export` includes `kind_label`.

## Failure modes

| Failure | Result |
| --- | --- |
| Tool missing, signed out, timeout, bad answer | Row stored with that outcome; no tip; counts against the budget |
| Core down when the label arrives | Row stays unused; nothing shown |
| Label after the session moved to a new task | Dropped (`label_task_moved_on`) |
| First prompt too short or vague ("hi") | Label not sure; the next fuller prompt of the task gets one second try (`label_retry`) |
| Label arrives after the first turn ended | Claude Code: the card shows at the next Stop of the same task. Copilot: the status line shows it |
| Labels wrong too often | Own self-check turns labels off below 8 in 10; word guesses unaffected |
| Process killed mid-call | Its Copilot home in `label-work` is swept by the next label run after 10 minutes |

## Next

- After install, run `aiq label --eval --sample 20` (about 20 premium requests on Copilot) for label
  accuracy before relying on live numbers, then read live labels against the judge in `aiq status`.
- If Copilot's default model is slow or costly, set `kind-label-copilot-model` to a smaller one after
  checking which models the person's Copilot offers.
- AIQ home does not show the label budget yet; `aiq status` does.
