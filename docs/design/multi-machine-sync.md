---
id: design-multi-machine-sync
title: "Design: keep your computers in sync (slice 1, Remote Desktop)"
type: design
status: proposed
owner: "Imran"
phase: "5"
tags: [design, sync, privacy, store]
links:
  - { to: privacy-and-terms, rel: documents }
  - { to: design-tip-funnel, rel: relates-to }
review-by: 2027-05-12
summary: >-
  People use AIQ on more than one computer (a laptop and a Devbox), so one computer's AIQ told half the story. A
  computer reached through Remote Desktop now offers "Keep in sync"; the two then swap numbered change files through
  the Remote Desktop drive link, so the data lives only on the person's own computers, with no server, relay, cloud
  folder or open port.
---

# Keep your computers in sync

## Why

Imran (2026-11-12): "many users use multiple machines. As a result, AIQ reporting based on a single machine's data
tells an incomplete/misleading story." Requirements: the person stays in control, the data is never stored on a
device they don't control, and turning it on and off is surprisingly easy.

## What was measured before building (2026-11-12, Imran's laptop and Devbox)

| Check | Result |
|---|---|
| Laptop store | 18.2 MB + 4.1 MB WAL after 11 days; most is one-time imported history. Live growth ≤ ~0.2 MB a day. |
| Direct computer-to-computer QUIC (iroh 1.4.1, relay off, no lookup service), both directions | Failed. The laptop is behind home Wi-Fi; the Devbox has a private cloud address the VPN does not route. |
| Devbox reads the laptop's drive over Remote Desktop (`\\tsclient\c`) | Works. |
| Devbox writes 20.9 MB to the laptop over it | 3.46 s, byte-identical (SHA-256 checked). |

Imran ruled out running a relay server. So slice 1 moves files over the Remote Desktop link the person already has.

## How it works

- **Identity.** Each store gets a random computer id at schema v12 (`sync_self`). A fresh store after "Delete
  everything" is a new computer, so change numbers are never reused.
- **Change files.** Insert triggers queue every row this computer records (`sync_outbox`, AUTOINCREMENT). A pass
  cuts the queue into numbered JSON-lines files (`<aiq home>/sync/<id>/00000001.jsonl`, at most 5,000 lines) and
  marks a file sent only after it is written whole (temp file, then rename).
  A queued row leaves the queue once it is in a written file. While sync has never been on, no queue is kept;
  turning sync on the first time queues every row recorded here, so nothing is missed.
- **A number is used once (DC-176, 2026-12-04).** What is written under a number never changes, because another
  computer may already have applied it. The queue is read and the file is marked in two transactions, so the core
  goes on recording while a file is written. A whole file the store has not marked (the core stopped between the
  file and its mark) stays as it is: the next pass skips past its number and sends everything not marked, that
  file's rows too, under the number after it. A row that arrives twice changes nothing. An unmarked file that is
  not whole was applied nowhere: it is removed, and the next file takes its number. One that cannot be read at
  that moment stops the cut for that pass (`AIQ-SYNC-WRITE`).
- **The meeting point is the laptop's AIQ home.** The computer inside the Remote Desktop session (the Devbox) copies
  its files into the laptop's `sync/<devbox id>/` and applies the laptop's files from `sync/<laptop id>/`. The
  laptop only reads its own folder. It needs no network, port or relay.
- **More than two computers.** Each computer also passes on the other computers' whole change files it holds, both
  ways: to the AIQ home it reaches, and from there into its own folder. So two Devboxes both opened from the laptop
  meet in the laptop's folder, and a Devbox opened from another Devbox still reaches the laptop through it (one pass
  per hop). Files are passed on, never rows; a file cut short is left for the next pass and never passed on.
- **A pass costs the same however long the history (DC-224).** Over Remote Desktop's drive link every lookup is a
  trip, and a listing comes back about one file per trip: on 2026-12-28 a Devbox's pass over about 7,500 files took
  29 to 45 minutes. Change files are numbered in order and never change once whole, so each copy keeps a mark (how
  far the folder it writes to holds every file whole, and the size of that last file) in `sync-marks.json`, this
  computer's own file. A pass checks the marked file's size, then asks for each number after it: two trips when
  nothing is new. A copy with no mark, or whose marked file changed, lists both folders and marks again. A copy cut
  short behind a mark is found by the computer holding it (`broken_copies`: copies changed since its last check, and
  every copy after a start), named in its status as `broken` until it is whole, and a computer that copies that
  folder there lists it again; a peer it reports as `error` or `waiting` does the same.
- **Apply exactly once, in order.** `sync_applied (peer, seq)` in the same transaction as the rows. A missing
  earlier file waits; a file cut short or unreadable is an error and is tried again; a file from a newer store
  format is held until this computer updates. Nothing is dropped or guessed.
- **Merge = add what you don't have.** Rows keep their keys (`INSERT OR IGNORE`) and arrive with `computer` set to
  where they came from. Rows that arrived are never sent on. AUTOINCREMENT ids (`card_open`, `tip_feedback`,
  `guidance_flag`) are renumbered locally. An imported session that grew and was re-imported replaces the older
  copy.
- **Deletes follow.** "Delete a prompt" and "forget imported history" write `sync_delete`; the other computer
  repeats them. `aiq forget --all` is this computer only (it says so).
- **A delete stands (DC-130).** "Delete a prompt" and the same delete arriving run one function
  (`aiq_store::forget`): the `content` row, the text of imported prompts of the same session within 30 s
  (`twins::TWIN_MS`, by time, as the words are gone), and the model's sentences (`evidence`, `gap`, `blockers`) of
  every analysis that read either. `sync_delete` stays a standing fact: a row arriving later (a third computer that
  applies the delete before the prompt, a re-import, a re-sent session) is cleared before it is stored. Each
  computer clears its own change files on disk (`sync::scrub`) at the same length in bytes, so `mirror`'s
  size check never copies an uncleared file over a cleared one; it checks every file when a delete is new and only
  newer files after that. The core sweeps the standing deletes once at start, which clears what deletes made
  before this change left behind.
- **Delete everything leaves sync (DC-130).** `forget --all` also removes `sync/` and, on a computer that synced,
  writes `sync-left.json` (its old id) and a status that says sync is off. The new store starts with sync off,
  removes what was copied in meanwhile, and never keeps or applies files under the old id. Other computers write
  nothing into a home whose status says sync is off.

## What merges, what stays

| Merges | Stays on each computer |
|---|---|
| Sessions, prompts, prompt text, turn actions, set-aside sessions, imported history | Settings, connected tools, folder rules (paths are local), update state, logs |
| Analyses, analysis calls, kind labels, type guesses | `import_run`, accuracy-check runs and checks |
| Signals, tip decisions and deliveries, tip opens, tip answers, "This doesn't fit" flags, tip paths | |

## Rules that keep each computer honest

- **Tasks never join prompts from two computers.** Tasks are split per computer, so each computer's task ids are
  exactly what that computer computes, and analyses keyed on them agree.
- **Only the computer that saw a task analyzes it** (`aiq_home::own_tasks`, the judge queue, Home's "waiting"
  count). Nothing is analyzed or paid for twice.
- **A session copied to two computers is analyzed by one** (DC-095, 2026-11-23). Both import it under the same task
  ids, so `computer` alone can't tell. The computer whose analysis of a task is newest keeps it; the other leaves it
  (`Store::analyzed_elsewhere`, `judge::queue_here`), unless the task grew there or the first computer has not
  synced for 14 days. Two computers that analyze a new copied task before either syncs still both pay once.
- **Tips:** another computer's ready tips are never offered, delivered or handed back here; detectors never rerun
  on its prompts. Its deliveries do count toward tips a day and the quiet period.
- **Right now** shows every computer's open tasks (Imran 2026-11-14: a Devbox Copilot task was missing on the
  laptop while the card's last-turn line showed that Devbox turn as the laptop's). Another computer's task carries
  its name and "can be a few minutes behind" (measured 2026-12-26: 0.6 to 17 min); each tool's last-turn line keeps this computer's own turn and names the
  other computer's. Tips stay with the computer the task runs on. `aiq show` with no id stays this computer's own.

## The experience

- The Devbox, inside a Remote Desktop session, sees `\\tsclient\c\Users\*\.aiq\aiq.db` and Home shows one card:
  "AIQ on LAPTOP is here too" with **Keep in sync** and **Not now**. No code. Nothing is written anywhere before the
  person chooses.
- The laptop turns sync on by itself the first time the Devbox's folder appears (the person chose on the Devbox).
- **Settings > Your computers:** this computer, each other computer with "In sync · 1 min ago", "Sync is off on
  …", "runs a newer AIQ", "Waiting for AIQ to update on …" (it runs an older store format, so this computer's
  newer files wait there; its own still arrive; 2026-11-15), or "catches up next time you connect", and one
  **Keep in sync** switch. Off = each keeps
  what it has, and the other side shows "Sync is off on …".
- **First sync (2026-12-02):** a computer that just joined has the others' whole history to apply (measured on Imran's
  laptop that day: 938 laptop files and 1,424 from a Devbox, 46k rows). A pass applies files for about 5 s
  (`APPLY_BUDGET`, at least one file per computer), writes the status, and the next pass starts at once while it
  moved on. Each computer in the status carries `files_done` and `files_left` (from file names only, nothing read).
  Home shows "Bringing in your work from LAPTOP and DEVBOX-1 · 412 of 2,362 files · Nothing to do" until every file
  is in; Settings reads "Bringing in its work · 412 of 938 files" instead of "In sync".
- Tasks from the other computer carry its name as a tag, in the Tasks list and on the task's page. Tasks (All tasks
  and Day) has a Computer filter: All computers, this one, or each other computer. It shows only once another
  computer's task is here.

## Instrumentation

A pass writes `sync-status.json` (Home reads it) and `computer.json` only when what they say changed, not to move a
time stamp (DC-091). While sync is on or offered, it logs one `sync.pass` line: setting, computers in reach, peers,
rows waiting to be sent, `sync.files_left` (other computers' files still to apply), error codes (`AIQ-SYNC-WRITE`, `AIQ-SYNC-APPLY`, `AIQ-SYNC-READ`), `sync.in_place` (the
names of files written in place because Windows refused the rename, as `name:count`), `sync.listed` (copies that
listed their folders in full, DC-224: 0 on a pass with a mark that holds), and the pass time. A pass
that finds a whole change file its store had not marked logs one `sync.unmarked` line with the file's number and
its count of rows (DC-176). No file content is logged.

## Not in slice 1

- Sync without Remote Desktop. Parked by Imran (2026-11-12) until the Remote Desktop path has been used for a while.
  Options weighed, ranked: (1) encrypted change files in the person's own OneDrive folder, which works for a laptop
  and a Devbox (about two PRs; ciphertext only on OneDrive; not yet checked that the Devbox has the same OneDrive);
  (2) direct pairing with a code on the same network (about three PRs; may raise a firewall prompt; doesn't reach a
  Devbox, whose private address the VPN doesn't route, as measured in the 2026-11-12 spike).
- Preferences that follow you (tips a day, tips turned off).
- "Delete its tasks here" when removing a computer, and "Delete everything on all my computers".
- A split by computer on Home, Progress or Tips (Tasks has the filter).
- Old change files are kept (≤ ~0.2 MB a day); pruning comes with direct pairing.
- Encryption at rest of the store (a lost computer keeps its copy).
