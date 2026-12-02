# Team tips file

A team can add one **Tool to try** line to AIQ's habit tips, naming a tool it uses internally. The file
lives in the team's own folder (an internal repo clone or a share), never in this repo. AIQ reads it in
place, so updating the folder updates the tips. AIQ never downloads it.

## How AIQ gets it (no step for people)

1. **Download.** A release built with the repository secret `AIQ_TEAM_TIPS_REPO` (the team repo's `https://`
   git address) downloads `team-tips.toml` from that repo every hour into `%USERPROFILE%\.aiq\team-tips`,
   with `git` and the person's own Git Credential Manager sign-in. It never opens a sign-in window by
   itself; someone who has never signed in to that site gets a one-time **Sign in** button in Settings >
   Team tips (or `aiq team-tips sign-in`). The address is never written in this repo.
2. **Another repo.** Settings > Team tips > Another repo (or `aiq team-tips repo <https-address>`) downloads from
   that repo instead of the built-in one. The address may not hold a user name or password; Git signs in.
   `aiq team-tips repo built-in` goes back. A changed repo is downloaded afresh, never mixed with the old copy.
3. **A folder.** Settings > Team tips > A folder on this computer (Choose folder…), or
   `aiq team-tips add <folder>`, wins over the download; `aiq team-tips off` (or **Stop using** in
   Settings) turns team tips off until `aiq team-tips auto`.

AIQ never uses a `team-tips.toml` it finds in a code folder by itself: any cloned repo could hold one, and its
lines would show as **Tool to try** (2026-12-02 review). A clone works only when someone chooses it with
`aiq team-tips add`.

`aiq team-tips` shows where the lines come from and how many habits have one, never tool names. A failed
download keeps the last good copy.

## The file

```toml
schema = "aiq.team-tips.v1"

[[tools]]
move_id = "check_code"     # the habit's id; see move-ids.txt
tool = "Example Test Runner" # at most 32 characters
how = "runs the team's whole test suite in one step."   # one sentence, at most 160 characters
link = "https://example.com/test-runner"                 # optional, https only
```

One entry per habit at most. Habit ids stay the same when a habit's words change. Every id is listed in
[move-ids.txt](move-ids.txt), and a test fails if one disappears from AIQ without notice.

## Where the line shows

| Surface | Shows the tool? |
|---|---|
| Copilot CLI | Yes: in the tip in the conversation, and on the status line when the line stays within 104 characters |
| VS Code | Yes: in the tip notification and in its details |
| AIQ Home | Yes: under "Try this" on a kind's next step and in tip history; in the Rung guide, a **Team** mark on each habit with a tool, named in the habit's panel |
| `aiq show` | Yes, except when run inside Claude Code (`CLAUDECODE` set) |
| Claude Code | **Never** |

## What it never does

- It never changes when or whether a tip shows. A missing or broken file means tips show as before, and
  Home and `aiq team-tips check` say what's wrong without quoting the file.
- Its text is never stored in AIQ's database, written to a log, included in `aiq export`, or sent in an
  analysis call. The database keeps the tip as shown without the tool line.
- `aiq team-tips check` prints counts and habit ids, never tool names.

## What this repo must never contain

Real tool names, links, internal host names, or a real team tips file. `team-tips.toml` is git-ignored,
and a test (`team_tips_files_stay_out_of_the_repo`) fails if any file other than the example uses the
schema.
