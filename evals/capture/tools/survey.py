#!/usr/bin/env python3
"""What the Copilot session logs and Claude Code transcripts on this computer hold, as counts, and the Copilot sessions
worth recording (see ../README.md).

  survey.py copilot <session-state folder> <state file> [--days N] [--seconds S] [--store <copy of aiq.db>]
  survey.py claude <Claude Code projects folder> <state file> [--days N] [--seconds S] [--store <aiq.db>]
  survey.py report <state file>
  survey.py record <state file> <session-state folder> <out folder> [--most N] [--max-lines N] [--seconds S]
            [--store <copy of aiq.db>]

`copilot` reads every session changed in the last N days (30) and adds what it found to the state file. It stops
after S seconds (100) and says how far it got: run it again until it says `done`. With `--store` it also asks a
copy of AIQ's store which of the messages AIQ stored as prompts.
`claude` does the same for every transcript of a Claude Code projects folder: who wrote each turn (as a recording
says it), the rule the core applies to the turn's record, and the messages sent while the agent worked, with who
sent each as its own fields say and what the core's rule for them makes of it. With `--store` (AIQ's store itself,
opened read-only, or a copy) it asks which turns and messages AIQ stored, by prompt id or by time, and for what it
did not store, whether AIQ was paused then and whether AIQ had counted the project message the turn delivers.
`report` prints the counts. A line is a label made of this file's own words and a number: no text, id, path or
time of a log is printed, and a word of a log is printed only when ../fields.json or a list in this file holds it.
`record` writes cleaned cuts that together hold every shape the survey saw: for each shape a few turns of one
session (`capture.window`), at most N cuts (12) of at most N lines each (400). It stops after S seconds like
`copilot`, and checks what is in the out folder. With `--store` a cut is wholly before AIQ's first stored prompt
or wholly after it. One from after is taken first, because only those turns reached AIQ's hooks; one from before
says so (`before_aiq`), and only the history import reads it. The state file names sessions, so it stays on the
computer.

Inputs are only read; standard library only.
"""
import bisect
import collections
import json
import os
import pathlib
import re
import sqlite3
import sys
import time

import capture

DELIVERIES = ("idle", "queued", "steering")
FAST_MS, FAST_CHARS = 15_000, 150      # `automated::FAST_AFTER_STOP_MS`, `FAST_MIN_CHARS`
FAST_FIRST_MS = 5_000                  # the rule's time in the AIQ versions before FAST_15_SINCE
FAST_SINCE, FAST_15_SINCE = (0, 1, 69), (0, 1, 80)     # the first AIQ with rule FAST, and with its 15 seconds
MATCH_AFTER_MS = 5_000                 # `copilot_log::MATCH_AFTER_MS`
SIZES = ((100_000, "under 100 kB"), (400_000, "under 400 kB"), (1_000_000, "under 1 MB"), (5_000_000, "under 5 MB"))
FIELD = {row["path"]: row for row in capture.FIELDS["copilot"]}
ANCHORS = 5                            # how many records that show a shape `record` tries a cut around, per session
WIDER = (1, 2, 3)                      # how many turns ahead of the shape's own a cut starts: the next when one fails
MORE = 3                               # how many more sessions `record` opens for a cut from after AIQ's first
                                       # stored prompt with no assumed hook


def word(v, allowed):
    """A value of the log as a word that may be printed: itself when it is on a public list."""
    if v is None:
        return "none"
    return v if isinstance(v, str) and v in allowed else "another word"


def span(ms):
    """A length of time as one of a few fixed words."""
    if ms is None:
        return "none"
    for limit, name in ((0, "before"), (100, "under 0.1 s"), (1_000, "under 1 s"), (5_000, "under 5 s"),
                        (15_000, "under 15 s"), (60_000, "under 60 s")):
        if ms < limit:
            return name
    return "60 s or more"


def millis(later, earlier):
    return None if later is None or earlier is None else round((later - earlier).total_seconds() * 1000)


def is_aiq_check_folder(cwd):
    """`automated::is_aiq_check_folder`: a temp folder whose name starts with `aiq-`, or below one."""
    parts = cwd.replace("/", "\\").lower().split("\\") if isinstance(cwd, str) else []
    return any(a in ("temp", "tmp") and b.startswith("aiq-") for a, b in zip(parts, parts[1:]))


def stored_prompts(store, session):
    """The prompts AIQ stored of this session, from a copy of its store: (time in ms, the AIQ version that sent
    it, the mode AIQ kept for it or ""). None with no store."""
    if store is None:
        return None
    rows = store.execute("SELECT ts_utc_ms, collector_version, payload_meta FROM event WHERE kind = 'prompt' AND "
                         "surface_session_id = ?", (session,))
    return sorted((r[0], r[1] if isinstance(r[1], str) else "", stored_mode(r[2])) for r in rows if isinstance(r[0], int))


def stored_mode(meta):
    try:
        mode = json.loads(meta).get("mode")
    except (TypeError, ValueError, AttributeError):
        return ""
    return mode if isinstance(mode, str) else ""


def wrapper(text):
    """Where a text holds the opening of a mode's wrapper (../fields.json `openings.modes`), in this file's words."""
    opens = [o for o, _ in capture.OPENINGS["modes"]]
    if not isinstance(text, str):
        return "is not kept"
    if any(text.lstrip().startswith(o) for o in opens):
        return "starts with a mode's wrapper"
    return "holds a mode's wrapper after other text" if any(o in text for o in opens) else "holds no mode's wrapper"


def era(version):
    """Which rule FAST the AIQ of this version had, in this file's own words."""
    try:
        v = tuple(int(part) for part in version.split("."))
    except ValueError:
        return "AIQ of a version not read"
    if v < FAST_SINCE:
        return "AIQ before rule FAST"
    return "AIQ with rule FAST at 5 s" if v < FAST_15_SINCE else "AIQ with rule FAST at 15 s"


def when(at, reach):
    """A message's time beside the first prompt AIQ stored, in this file's words."""
    if reach is None or at is None:
        return "no store asked"
    return "before AIQ's first stored prompt" if at.timestamp() * 1000 < reach[0] else "after AIQ's first stored prompt"


def survey_session(folder, store=None, reach=None):
    """One session's counts (label -> number) and the shapes it holds. Labels are built from fixed words only.
    `reach`: the times of the first prompt and the last event in the store (ms)."""
    lines = capture.read_lines(os.path.join(folder, "events.jsonl"))
    session = os.path.basename(os.path.normpath(folder))
    counts, shapes = survey_records(capture.parse(lines), sum(len(line) for line in lines),
                                    capture.client_name(folder), stored_prompts(store, session), reach)
    return counts, sorted(shapes)


def survey_records(raw, log_bytes, client, stored=None, reach=None, whole=None):
    """The counts of one log's records, and for each shape they hold the records that show it. `whole`: the whole
    log, for records that are a cut of it: where a log starts to record hooks is not the cut's to say."""
    counts, shapes = collections.Counter(), collections.defaultdict(list)
    main = lambda r: r.get("agentId") is None
    stamp = [capture.parse_time(r.get("timestamp")) for r in raw]
    turns = {t["line"]: t for t in capture.copilot_turns(raw, range(len(raw)))}
    runs = capture.hook_runs(raw)
    logged = capture.hooks_logged_from(raw if whole is None else whole)
    client = word(client, capture.FIELDS["client_names"])
    start = next((capture.data_of(r) for r in raw if r.get("type") == "session.start"), {})
    context = start.get("context") if isinstance(start.get("context"), dict) else {}
    ours = is_aiq_check_folder(context.get("cwd"))
    version = start.get("copilotVersion")
    version = version if isinstance(version, str) and capture.VERSION.match(version) else "another word"
    people = sum(t["who"] == "person" for t in turns.values())
    counts[f"session | client {client} | prompt hooks {'recorded' if runs['prompt'] else 'not recorded'} | "
           f"{'has' if people else 'no'} turn of a person{' | an AIQ check folder' if ours else ''}"] += 1
    counts[f"session | Copilot {version}"] += 1
    counts[f"session | {next((name for limit, name in SIZES if log_bytes < limit), 'over 5 MB')}"] += 1
    for r in raw:
        if r.get("type") in ("hook.start", "hook.end") and main(r):
            counts[f"hook record | {word(capture.data_of(r).get('hookType'), FIELD['data.hookType']['words'])}"] += 1
    # The message each recorded prompt hook ran for, as `capture.copilot_hooks` takes it.
    messages = [i for i, r in enumerate(raw) if capture.turn_message(r)]
    # What is true of the whole session is shown by its first turn.
    shapes[f"client {client}"].append(messages[0] if messages else 0)
    # A turn written after the log's first hook record has the hook runs the log shows, and no other.
    after_hooks = lambda i: logged is not None and logged < i
    for i in messages:
        shapes["hooks recorded" if after_hooks(i) else "hooks not recorded"].append(i)
    hook_of = {}
    for n, run in enumerate(runs["prompt"]):
        i = capture.message_of(runs["prompt"], n, messages, len(raw))
        if i is None:
            counts["prompt hook with no message after it"] += 1
            shapes["a prompt hook with no message after it"].append(run[0])
        else:
            hook_of[i] = run
    ended, ends_in_turn, stop_text_at, hooks_seen = None, 0, None, set()
    for i, r in enumerate(raw):
        if r.get("type") in ("hook.start", "hook.end"):
            hooks_seen.add(word(capture.data_of(r).get("hookType"), FIELD["data.hookType"]["words"]))
        if not main(r):
            continue
        kind, d, at = r.get("type"), capture.data_of(r), stamp[i]
        if kind == "assistant.turn_end" and at is not None:
            ended, ends_in_turn = at, ends_in_turn + 1
        if capture.is_stop_hook_end(r):
            texts = [s for s in capture.strings_in(d.get("output")) if len(s.strip()) >= capture.HOOK_TEXT_MIN_CHARS]
            counts[f"turn-end hook | {'gives a text of 20 characters or more' if texts else 'gives no long text'}"] += 1
            if texts:
                stop_text_at = at
                shapes["turn-end hook with a long text"].append(i)
        if kind != "user.message" or i not in turns:
            continue
        turn, delivery = turns[i], word(d.get("delivery"), DELIVERIES)
        who, why = turn["who"], turn["why"]
        counts[f"message | a {who}'s: {why} | delivery {delivery} | source "
               f"{word(d.get('source'), FIELD['data.source']['words'])} | mode "
               f"{word(d.get('agentMode'), FIELD['data.agentMode']['words'])}"] += 1
        shapes[f"a {who}'s turn: {why}"].append(i)
        if turn.get("mode"):
            shapes[f"mode {turn['mode']}"].append(i)
        if i in messages:
            counts[f"turn | {'1 round' if ends_in_turn <= 1 else '2 to 5 rounds' if ends_in_turn <= 5 else 'over 5 rounds'}"
                   " before it"] += 1
            ends_in_turn = 0
        run = hook_of.get(i)
        # What rule FAST is given: the hook's text, and the time from the session's last turn end to the prompt.
        sent = capture.data_of(raw[run[0]]).get("input") if run else None
        sent = sent.get("prompt") if isinstance(sent, dict) else None
        content = d.get("content") if isinstance(d.get("content"), str) else ""
        other = d.get("transformedContent") if isinstance(d.get("transformedContent"), str) else ""
        text = sent if isinstance(sent, str) else content if content.strip() else other
        stops = [s for s in runs["stop"] if s[0] < (run[0] if run else i)]
        if run and stops:
            gap, basis = millis(run[2], stops[-1][2]), "both hooks recorded"
        elif not after_hooks(i):
            gap, basis = millis(at, ended), "from the turn end's record"
        else:
            gap, basis = None, "no turn end before it"
        long, paste = len(text) >= FAST_CHARS, capture.pasted(text)
        fast = long and not paste and gap is not None and 0 <= gap < FAST_MS
        size = "150 characters or more" if long else "under 150 characters"
        # What the prompt hook was sent, beside the two texts the message's record keeps.
        if isinstance(sent, str):
            same = ("the person's own text" if sent.strip() == content.strip() else
                    "the text the model got" if sent.strip() == other.strip() else
                    "the end of the text the model got" if sent.strip() and other.strip().endswith(sent.strip()) else
                    "neither text of the record")
            counts[f"hook's text | a {who}'s: {why} | {same}"] += 1
        if who == "person":
            counts[f"person | delivery {delivery} | {size} | {'pasted' if paste else 'not pasted'} | "
                   f"after the turn end {span(millis(at, ended))}"] += 1
            if delivery != "steering":
                counts[f"person | delivery {delivery} | rule FAST {'would leave it out' if fast else 'keeps it'} | {basis}"] += 1
            if run and stops:
                counts[f"person | delivery {delivery} | {size} | prompt hook {span(gap)} after the turn-end hook"] += 1
            if fast:
                shapes[f"a person's turn rule FAST leaves out: {delivery}"].append(i)
            if long and paste and gap is not None and 0 <= gap < FAST_MS:
                shapes["a person's long pasted turn just after a turn end"].append(i)
            if run:
                counts[f"person | delivery {delivery} | message {span(millis(at, run[2]))} after its hook's start"] += 1
                counts[f"person | prompt hooks ran for {span(millis(run[3], run[2]))}"] += 1
                counts[f"person | the log {'keeps' if isinstance(sent, str) else 'does not keep'} the hook's text"] += 1
                if millis(at, run[2]) is not None and millis(at, run[2]) > MATCH_AFTER_MS:
                    shapes["a message written over 5 s after its hook"].append(i)
            elif after_hooks(i) and delivery != "steering":
                earlier = "prompt hooks ran earlier" if any(r[0] < i for r in runs["prompt"]) else "no prompt hook ran yet"
                counts[f"person | delivery {delivery} | no prompt hook record before it | {earlier}"] += 1
                shapes["a person's turn with no prompt hook record"].append(i)
                limit = next((k for k in messages if k > i), len(raw))
                stopped = any(i < first < limit for first, _, _, _ in runs["stop"])
                counts[f"no prompt hook | Copilot {version} | {when(at, reach)} | turn-end hook "
                       f"{'ran' if stopped else 'did not run'} for the turn | hooks before it: {', '.join(sorted(hooks_seen))}"] += 1
            elif logged is not None and delivery != "steering":
                counts[f"person | delivery {delivery} | written before the log's first hook record"] += 1
            if turn.get("mode") == "plan":
                counts[f"person | mode plan | the hook's text {wrapper(sent)}"] += 1
                counts[f"person | mode plan | the text the model got {wrapper(other)}"] += 1
        else:
            counts[f"tool | {why} | {size} | rule FAST {'would leave it out' if fast else 'keeps it'}"] += 1
            if why == "turn-end hook":
                counts[f"tool | turn-end hook's message {span(millis(at, stop_text_at))} after the hook's end"] += 1
                if (millis(at, stop_text_at) or 0) > MATCH_AFTER_MS:
                    shapes["a turn-end hook's message over 5 s after the hook"].append(i)
        if stored is None or at is None or (reach is not None and at.timestamp() * 1000 > reach[1]):
            continue
        # AIQ stores a prompt at its hook's time: the message's own time is tried too, for a log with no hook record.
        times = [at.timestamp() * 1000] + ([run[2].timestamp() * 1000] if run else [])
        rule = ("keeps it" if not fast else "would leave it out at 5 s" if gap < FAST_FIRST_MS
                else "would leave it out at 15 s only")
        about = f"a {who}'s: {why} | delivery {delivery} | rule FAST {rule}"
        if stored:
            own = [s for s in stored if any(abs(s[0] - t) <= MATCH_AFTER_MS for t in times)]
            kept = "stored" if own else "not stored"
            nearest = min(stored, key=lambda s: abs(s[0] - times[0]))
            counts[f"in AIQ's store | {era(nearest[1])} | {about} | {kept}"] += 1
            if who == "person" and not run and delivery != "steering" and logged is not None:
                where = "with no prompt hook record" if after_hooks(i) else "before the log's first hook record"
                counts[f"in AIQ's store | {era(nearest[1])} | a person's turn {where} | {kept}"] += 1
            if who == "person" and turn.get("mode") == "plan":
                counts[f"in AIQ's store | {era(nearest[1])} | a person's turn in plan mode | "
                       f"{'stored with mode ' + word(own[0][2] or None, capture.FIELDS['modes']) if own else kept}"] += 1
        elif who == "person":
            counts[f"in AIQ's store | no prompt of the session is stored | client {client} | {about}"] += 1
            counts[f"in AIQ's store | no prompt of the session is stored | {'a' if run else 'no'} prompt hook ran | "
                   f"{when(at, reach)}"] += 1
    return dict(counts), dict(shapes)


def load(path):
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    except OSError:
        return {"sessions": {}}


def save(path, state):
    with open(path + ".part", "w", encoding="utf-8") as f:
        json.dump(state, f)
    os.replace(path + ".part", path)


def open_store(store_path):
    """A copy of AIQ's store, read-only, and the times of its first prompt and its last event (ms; None where it
    holds none). (None, None) with no store."""
    if not store_path:
        return None, None
    store = read_only(store_path)
    return store, store.execute("SELECT MIN(CASE WHEN kind = 'prompt' THEN ts_utc_ms END), MAX(ts_utc_ms) FROM event"
                                ).fetchone()


def survey(top, state_path, days, seconds, store_path):
    state, began = load(state_path), time.time()
    cutoff = began - days * 86_400
    store, reach = open_store(store_path)
    reach = (reach[0] or 0, reach[1] or 0) if reach else None
    waiting = 0
    for entry in sorted(os.scandir(top), key=lambda e: e.name):
        log = os.path.join(entry.path, "events.jsonl")
        try:
            info = os.stat(log)
        except OSError:
            continue
        if info.st_mtime < cutoff:
            continue
        known = state["sessions"].get(entry.name)
        if known and known["changed"] == info.st_mtime and known["bytes"] == info.st_size:
            continue
        if time.time() - began > seconds:
            waiting += 1
            continue
        try:
            counts, shapes = survey_session(entry.path, store, reach)
            problem = None
        except (OSError, ValueError, KeyError, TypeError, AttributeError) as e:
            counts, shapes, problem = {}, [], type(e).__name__
        state["sessions"][entry.name] = {"changed": info.st_mtime, "bytes": info.st_size, "counts": counts,
                                         "shapes": shapes, "problem": problem}
    save(state_path, state)
    if store:
        store.close()
    print(f"{len(state['sessions'])} sessions read, {waiting} still to read: {'run again' if waiting else 'done'}")
    return 0


def report(state_path):
    state = load(state_path)
    total = collections.Counter()
    for s in state["sessions"].values():
        total.update(s["counts"])
        if s["problem"]:
            total[f"session that could not be read | {s['problem']}"] += 1
    print(f"{len(state['sessions'])} sessions, {sum(s['bytes'] for s in state['sessions'].values()) // 1_000_000} MB")
    for label in sorted(total):
        print(f"{total[label]:7d}  {label}")
    return 0


def side(raw, keep, first):
    """Where the turns a cut shows were written beside AIQ's first stored prompt (`first`, ms; None when the store
    holds no prompt): True all before it, False all after it, None on both sides or when a turn has no time."""
    times = [capture.parse_time(r.get("timestamp")) for r in raw[keep[0]:keep[1]]
             if r.get("type") == "user.message" and r.get("agentId") is None]
    if None in times:
        return None
    before = [first is None or t.timestamp() * 1000 < first for t in times]
    return True if all(before) else False if not any(before) else None


def cuts_of(folder, shape, max_lines, first=False):
    """The cuts of one session that show `shape`, as (whether its turns were written before AIQ's first stored
    prompt, whether a hook of the cut is assumed, lines of the cleaned log, window, the shapes the cut holds): one for
    each of the first `ANCHORS` records that show it, a turn wider while the cut would change who wrote one of its
    turns (`capture.same_answers`). `first`: that prompt's time (`side`), or False with no store: then no cut is
    before it. A cut with turns on both sides of it is none."""
    try:
        raw = capture.parse(capture.read_lines(os.path.join(folder, "events.jsonl")))
    except OSError:
        return []
    client = capture.client_name(folder)
    found = []
    for anchor in survey_records(raw, 0, client)[1].get(shape, [])[:ANCHORS]:
        for before in WIDER:
            keep = capture.window(raw, anchor, before)
            shown = capture.cut(raw, keep)
            if not capture.same_answers(raw, shown):
                continue
            # One line for each record shown and for each run of records that are not.
            size = sum(1 for k, r in enumerate(shown) if r or k == 0 or shown[k - 1])
            held = set(survey_records(shown, 0, client, whole=raw)[1])
            before = False if first is False else side(raw, keep, first)
            if shape in held and size <= max_lines and before is not None:
                found.append((before, "hooks not recorded" in held, size, keep, held))
            break
    return found


def record(state_path, top, out, most, max_lines, seconds, store_path=None):
    """Cuts that together hold every shape the survey saw. For each shape no cut holds yet, the shape fewest sessions
    hold first: the smallest session with a cut of `max_lines` or fewer that shows it, and of that session the
    shortest such cut. A cut from after AIQ's first stored prompt (`store_path`) reached AIQ's hooks, and a cut whose
    hooks the log records says when they really ran, so when the first cut found is from before that prompt or has an
    assumed hook, `MORE` further sessions are opened for one that is neither. It stops after `seconds` and says how
    many shapes it has not looked at: run it again. The state file keeps which cut holds each shape (`cuts`; None
    for a shape no cut of that length shows)."""
    store, reach = open_store(store_path)
    first = reach[0] if store else False
    if store:
        store.close()
    state, began = load(state_path), time.time()
    cuts = state.setdefault("cuts", {})
    holders = collections.defaultdict(list)
    for name, s in state["sessions"].items():
        for shape in [] if s["problem"] else s["shapes"]:
            holders[shape].append((s["bytes"], name))
    waiting = 0
    for shape in sorted(holders, key=lambda shape: (len(holders[shape]), shape)):
        if shape in cuts:
            continue
        if time.time() - began > seconds:
            waiting += 1
            continue
        made = len({name for name in cuts.values() if name})
        if made == most:
            print(f"not recorded, {most} cuts are written: {shape}")
            continue
        found, after = None, 0
        for _, session in sorted(holders[shape]):
            folder = os.path.join(top, session)
            best = min(cuts_of(folder, shape, max_lines, first), key=lambda c: c[:4], default=None)
            if best and (found is None or best[:2] < found[1][:2]):
                found = (folder, best)
            after += found is not None
            if found and (found[1][:2] == (False, False) or after > MORE):
                break
        if found is None:
            cuts[shape] = None
            where = "" if first is False else " on one side of AIQ's first stored prompt"
            print(f"no cut of {max_lines} lines or fewer{where} shows: {shape}")
        else:
            folder, (before, _, size, keep, held) = found
            name = f"real-{made + 1}"
            about = capture.clean_copilot(folder, out, name, keep=keep, before_aiq=before)
            adds = sorted(s for s in held if not cuts.get(s))
            cuts.update({s: name for s in adds})
            people = sum(t["who"] == "person" for t in about["turns"])
            print(f"copilot/{name}: {size} lines, {len(about['turns'])} turns, {people} a person's, "
                  f"{len(about['hooks'])} hook runs{', before AIQ' if before else ''}; adds {', '.join(adds)}")
        save(state_path, state)
    problems, files = capture.check_tree(out)
    for p in problems:
        print(p)
    print(f"{files} files there, {len(problems)} problems, {waiting} shapes still to look at: "
          f"{'run again' if waiting else 'done'}")
    return 1 if problems else 0


# ---- Claude Code transcripts -------------------------------------------------------------------------------------

CLAUDE_FIELD = {row["path"]: row for row in capture.FIELDS["claude"]}
CLAUDE_WORDS = {path: CLAUDE_FIELD[path]["words"] for path in ("entrypoint", "subtype", "turnOrigin", "origin.kind",
                                                                "origin.subkind")}
# Claude Code's record types (the list Claude Code 2.1.337 itself keeps, of which only user, assistant, system and
# attachment records carry a turn's messages, and the older progress records), its queue operations, the hook events
# its documentation names, and the modes of a queued message worth telling apart. A value on no list is counted as
# "another word".
RECORD_TYPES = ("user", "assistant", "system", "attachment", "summary", "queue-operation", "file-history-snapshot",
                "file-history-delta", "progress", "hook_progress", "bash_progress", "permission-mode", "ai-title",
                "custom-title", "last-prompt", "pr-link", "continued-in", "resume-head-vouch", "content-replacement",
                "data-flow-records", "data-flow-incomplete", "derived-from", "api-request-shape", "api-request-blob",
                "api-request", "api-request-resumed", "fork-context-ref", "frame-link", "ended-by-model", "tag",
                "relocated", "agent-name", "agent-color", "agent-setting", "artifact-comment-monitor",
                "artifact-autoreact-ledger", "bridge-session", "history-suppression", "attribution-snapshot", "mode",
                "isolation-latch", "session-owner", "dev-mods", "memory-mode", "atis-latch", "denial-counts",
                "tools-used", "worktree-state", "cost-state", "observer-ref", "host-row", "repl-mode",
                "hybrid-organization")
QUEUE_OPERATIONS = ("enqueue", "dequeue", "remove", "popAll")
HOOK_NAMES = ("UserPromptSubmit", "Stop", "SessionStart", "SessionEnd", "PreToolUse", "PostToolUse", "Notification",
              "SubagentStop", "PreCompact")
COMMAND_MODES = ("prompt", "bash", "task-notification")
QUEUED = "queued_command"      # the attachment that carries a message sent while the agent works (Claude Code
                               # 2.1.101 and later); the core reads it at the turn's end (`projects::queued`)
# Who sent a message, as Claude Code 2.1.337 names it on a record or a queued message.
ORIGIN_KINDS = tuple(CLAUDE_WORDS["origin.kind"]) + ("plugin", "channel", "auto-continuation", "observer")
ORIGIN_SUBKINDS = tuple(CLAUDE_WORDS["origin.subkind"]) + ("session-inbox",)
DELIVERED_KEY = "rc.delivered"  # `service::DELIVERED_KEY`: the project messages the core counted once, by hash
DELIVERED_KEEP = 1_024          # `service::DELIVERED_KEEP`
NEAR_MS = 120_000               # how close the core's note of a project message must be to a turn to be that turn's
ASIDE_REASONS = ("aiq-check", "folder", "template", "burst", "agent")
TAGS = ("command-name", "command-message", "command-args", "local-command-stdout", "local-command-stderr",
        "local-command-caveat", "bash-input", "bash-stdout", "bash-stderr", "user-prompt-submit-hook",
        "system-reminder", "task-notification", "wake", "relay", "coordinator-relay", "scheduled-task")
OPENING_TAG = re.compile(r"<([A-Za-z][A-Za-z0-9_-]*)[\s>]")
HEAD_BYTES = 32 * 1024         # `projects::HEAD_BYTES`: how much of a transcript the core reads for rule RC
TURN_MATCH_MS = 60_000         # `projects::TURN_MATCH_MS`: a record may sit this long before its prompt's hook,
AFTER_HOOK_MS = 2_000          # and this long after it (`projects::turn_at`)
NOT_EXPLAINED = "in AIQ's store | a stored prompt no typed record or queued message of the transcript explains"
# simplify: a transcript is read whole into memory, so one larger than this is counted, not read. Ceiling: the turns
# of the largest sessions. Upgrade trigger: the report counts transcripts "too large to read".
MAX_TRANSCRIPT_BYTES = 100_000_000


def claude_era(version):
    """A Claude Code version by its hundreds: 2.1.316 is 2.1.3xx."""
    if not isinstance(version, str) or not capture.VERSION.match(version):
        return "another word"
    parts = version.split("-")[0].split(".")
    return ".".join(parts[:2] + [f"{int(parts[2]) // 100}xx"]) if len(parts) > 2 else version


def aiq_version(v):
    return v if isinstance(v, str) and capture.VERSION.match(v) else "another word"


def folder_key(cwd):
    """`automated::folder_key`: how AIQ names a folder in its rules."""
    k = cwd.strip()
    if "\\" in k or k[1:2] == ":":
        k = k.replace("/", "\\").lower()
    while len(k) > 1 and k[-1] in "\\/" and not k.endswith(":\\"):
        k = k[:-1]
    return k


def head_marker(path):
    """`projects::scan`: a Projects marker in the transcript's first `HEAD_BYTES`, the only part the core reads."""
    with open(path, "rb") as f:
        head = f.read(HEAD_BYTES).decode("utf-8", errors="replace")
    return any(capture.is_projects_marker(r) for r in capture.parse(head.split("\n")))


def record_rule(r, marker):
    """What the core makes of a typed record when its prompt is matched to it (`projects::turn_at`, then
    `rc_prompt_turn`): own; other; "own, no origin" for a record with no turnOrigin and no origin outside a Projects
    session (inside one it is other); "not read" for a record `turn_at` never takes (parts with no origin)."""
    message = r.get("message") if isinstance(r.get("message"), dict) else {}
    if not (isinstance(message.get("content"), str) or "turnOrigin" in r or "origin" in r):
        return "not read"
    if r.get("turnOrigin") == "human":
        return "own"
    if "turnOrigin" not in r and "origin" not in r:
        return "other" if marker else "own, no origin"
    return "other"


def text_of(content):
    if isinstance(content, str):
        return content
    blocks = content if isinstance(content, list) else []
    return "\n".join(b["text"] for b in blocks if isinstance(b, dict) and isinstance(b.get("text"), str))


def shape_of(content):
    if isinstance(content, str):
        return "text"
    if not isinstance(content, list):
        return "none"
    return "parts with an image" if any(isinstance(b, dict) and b.get("type") == "image" for b in content) else "parts"


def opening_of(text):
    return "opens with an envelope" if any(text.lstrip().startswith(o) for o in capture.OPENINGS["envelopes"]) \
        else "plain text"


def what_opens(content):
    """" | slash command <name>" or " | opens with tag <tag>" for a record that opens with one, else "": Claude
    Code keeps a typed command, a `!` shell line and its output, and envelopes in tags."""
    text = text_of(content).strip()
    command = capture.command_parts(text)
    if command:
        return f" | slash command {word(command[1], capture.FIELDS['commands'])}"
    tag = OPENING_TAG.match(text)
    return f" | opens with tag {word(tag.group(1), TAGS)}" if tag else ""


def person_message(text):
    """`automated::person_words` is not None: text that is no envelope, or a `<wake …>` envelope that holds a person's
    own `<message … from="human">` (`text::own_words`)."""
    t = text.lstrip()
    if not any(t.startswith(o) for o in capture.OPENINGS["envelopes"]):
        return True
    if not t.startswith("<wake"):
        return False
    for part in t.split("<message ")[1:]:
        attrs, sep, rest = part.partition(">")
        if sep and 'from="human"' in attrs.split() and "</message>" in rest:
            return True
    return False


def queued_rule(a, marker, included):
    """What the core makes of a message Claude Code handed to the running turn (`projects::queued`, then
    `Service::store_queued`): "the person's", "counted", or why it is not counted. `a`: the attachment; `marker`: a
    Projects marker in the transcript's head; `included`: the person counts the session's folder."""
    mode = a.get("commandMode")
    if mode is not None and mode != "prompt":
        return f"not a prompt: commandMode {word(mode, COMMAND_MODES)}"
    if a.get("isMeta") is True:
        return "not a prompt: meta"
    text = text_of(a.get("prompt"))
    if not text.strip():
        return "no words"
    origin = a.get("origin") if isinstance(a.get("origin"), dict) else None
    if included:
        verdict = "counted: a folder the person counts"
    elif a.get("turnOrigin") == "human" or (origin or {}).get("kind") == "human":
        verdict = "the person's"
    elif origin is not None or "turnOrigin" in a:
        return f"not the person's: origin {word((origin or {}).get('kind'), ORIGIN_KINDS)}"
    elif marker:
        return "not the person's: no origin, in a Projects session"
    else:
        verdict = "the person's: no origin, outside a Projects session"
    return verdict if person_message(text) else "not the person's: an envelope with no message from a person"


def fnv64(s):
    """`service::rc_redelivered`'s hash of a project message's id."""
    h = 0xcbf29ce484222325
    for b in s.encode("utf-8"):
        h = ((h ^ b) * 0x100000001b3) % (1 << 64)
    return f"{h:016x}"


def delivered_id(text):
    """`projects::delivered_id`: the id of the project message an envelope delivers (the triggering `<message>`'s,
    else the first one's), or None."""
    first = None
    for part in text.split("<message ")[1:]:
        tag = part.split(">", 1)[0]
        ids = [a[len('id="'):].split('"', 1)[0] for a in tag.split() if a.startswith('id="')]
        if not ids or not ids[0].startswith("cmsg_"):
            continue
        if 'trigger="true"' in tag:
            return ids[0]
        first = first or ids[0]
    return first


def hook_named(r):
    """The hook event a record of a hook's run names, from `HOOK_NAMES`; None when it names none."""
    for s in capture.strings_in({k: v for k, v in r.items() if k != "message"}):
        for name in HOOK_NAMES:
            if s == name or s.startswith(name + ":"):
                return name
    return None


def at_ms(t):
    return round(t.timestamp() * 1000)


def columns(conn, table):
    return {row[1] for row in conn.execute(f"PRAGMA table_info({table})")}


def read_only(store_path):
    """A store opened so that nothing in it can change."""
    return sqlite3.connect(f"{pathlib.Path(store_path).absolute().as_uri()}?mode=ro", uri=True)


class ClaudeStore:
    """What AIQ's store holds of this computer's Claude Code sessions (rows synced from another computer are left
    out): each session's prompts as (time in ms, prompt id or "", the AIQ version that sent it), the sessions AIQ set
    aside and why, the folder rules, and the times of AIQ's first Claude Code event and of the store's last event (ms;
    None where it holds none). Read once, then the store is closed."""

    def __init__(self, store_path):
        conn = read_only(store_path)
        try:
            mine = lambda table: " AND computer IS NULL" if "computer" in columns(conn, table) else ""
            self.prompts = collections.defaultdict(list)
            for session, ts, pid, version in conn.execute(
                    "SELECT surface_session_id, ts_utc_ms, prompt_id, collector_version FROM event WHERE kind = "
                    f"'prompt' AND surface = 'claude-code'{mine('event')}"):
                if isinstance(ts, int):
                    self.prompts[session].append((ts, pid if isinstance(pid, str) else "", version))
            for rows in self.prompts.values():
                rows.sort(key=lambda row: row[0])
            self.versions = sorted((ts, aiq_version(v)) for rows in self.prompts.values() for ts, _, v in rows)
            self.first = conn.execute("SELECT MIN(ts_utc_ms) FROM event WHERE surface = 'claude-code'"
                                      f"{mine('event')}").fetchone()[0]
            self.last = conn.execute(f"SELECT MAX(ts_utc_ms) FROM event WHERE 1{mine('event')}").fetchone()[0]
            self.aside = dict(conn.execute(
                "SELECT surface_session_id, reason FROM set_aside_session WHERE surface = 'claude-code'"
                f"{mine('set_aside_session')}")) if columns(conn, "set_aside_session") else {}
            self.rules = dict(conn.execute(
                "SELECT folder, action FROM folder_rule r WHERE rule_id = (SELECT MAX(rule_id) FROM folder_rule "
                "WHERE folder = r.folder)")) if columns(conn, "folder_rule") else {}
            # This computer's setting history (never synced): when the core first noted each project message it
            # counted, and every pause and resume it was told of.
            self.delivered, self.delivered_full, self.pauses = {}, False, []
            if columns(conn, "setting_change"):
                history = lambda key: conn.execute(
                    "SELECT utc_ms, value FROM setting_change WHERE key = ? ORDER BY utc_ms, rowid", (key,))
                last = ""
                for utc_ms, value in history(DELIVERED_KEY):
                    last = value if isinstance(value, str) else ""
                    for entry in last.split():
                        self.delivered.setdefault(entry.split(".", 1)[0], utc_ms)
                self.delivered_full = len(last.split()) >= DELIVERED_KEEP
                self.pauses = [(utc_ms, value == "true") for utc_ms, value in history("paused")]
        finally:
            conn.close()

    def version_at(self, t):
        """The AIQ version that sent the stored Claude Code prompt nearest this time (ms)."""
        if not self.versions:
            return "none"
        n = bisect.bisect_left(self.versions, (t, ""))
        return min(self.versions[max(n - 1, 0):n + 1], key=lambda row: abs(row[0] - t))[1]

    def unstored(self, t):
        """Why a turn of this time (ms) was not looked for, or "not stored"."""
        if self.first is None or t < self.first:
            return "before AIQ's first Claude Code event"
        return "after the store's last event" if self.last is None or t > self.last else "not stored"

    def paused_at(self, t):
        """Whether the core had been told to pause at this time (ms), by its last pause or resume before it."""
        n = bisect.bisect_right(self.pauses, (t, True))
        return "AIQ paused then" if n and self.pauses[n - 1][1] else "AIQ not paused then"

    def counted(self, text, t):
        """When the core first noted the project message this text delivers as counted, against the turn's time (ms):
        before it (the turn handed it again), at it, after it, or never; "" when the text delivers none."""
        msg = delivered_id(text)
        if msg is None:
            return ""
        first = self.delivered.get(fnv64(msg))
        if first is None:
            full = ", whose list is full" if self.delivered_full else ""
            return f" | project message not in AIQ's delivered list{full}"
        when = "before this turn" if first < t - NEAR_MS else "after this turn" if first > t + NEAR_MS \
            else "at this turn"
        return f" | project message counted by AIQ {when}"


def survey_claude_session(path, store=None):
    """One transcript's counts and shapes (`survey_claude_records`)."""
    lines = capture.read_lines(path)
    stem = os.path.splitext(os.path.basename(path))[0]
    counts, shapes = survey_claude_records(capture.parse(lines), sum(len(line) for line in lines),
                                           head_marker(path), stem, store)
    return counts, sorted(shapes)


def survey_claude_records(raw, log_bytes, marker, stem, store=None):
    """The counts of one Claude Code transcript, and for each shape it holds the records that show it. `marker`: a
    Projects marker in the head the core reads; `stem`: the file's name, the session's id; `store`: a ClaudeStore.
    Who wrote each turn is `capture.claude_turns`'s answer, the one a recording keeps; beside it stands the rule the
    core applies to the record, and with a store whether AIQ stored the turn as a prompt."""
    counts, shapes = collections.Counter(), collections.defaultdict(list)
    stamp = [capture.parse_time(r.get("timestamp")) for r in raw]
    turns = {t["line"]: t for t in capture.claude_turns(raw, range(len(raw)))}
    first_of = lambda key: next((r[key] for r in raw if isinstance(r.get(key), str)), None)
    entry, cwd = word(first_of("entrypoint"), CLAUDE_WORDS["entrypoint"]), first_of("cwd")
    projects = ("Projects marker in the head" if marker else "Projects marker after the head only"
                if any(capture.is_projects_marker(r) for r in raw) else "no Projects marker")
    session_of = lambda r: r["sessionId"] if isinstance(r.get("sessionId"), str) and r["sessionId"] else stem
    people = sum(t["who"] == "person" for t in turns.values())
    counts[f"claude session | entrypoint {entry} | {projects} | {'has' if people else 'no'} turn of a person"
           f"{' | an AIQ check folder' if is_aiq_check_folder(cwd) else ''}"] += 1
    counts[f"claude session | Claude Code {claude_era(first_of('version'))}"] += 1
    counts[f"claude session | {next((name for limit, name in SIZES if log_bytes < limit), 'over 5 MB')}"] += 1
    shapes[f"claude entrypoint {entry}"].append(min(turns, default=0))
    shapes[projects].append(min(turns, default=0))
    included = store is not None and isinstance(cwd, str) and store.rules.get(folder_key(cwd)) == "include"
    queued, enqueued = [], []
    for i, r in enumerate(raw):
        kind, side = word(r.get("type"), RECORD_TYPES), r.get("isSidechain") is True
        counts[f"claude record | {kind}{' | sub-agent' if side else ''}"] += 1
        if session_of(r) != stem:
            counts["claude record | written under another session's id"] += 1
        a = r.get("attachment") if isinstance(r.get("attachment"), dict) else {}
        if kind == "system":
            counts[f"claude record | system {word(r.get('subtype'), CLAUDE_WORDS['subtype'])}"] += 1
        elif kind == "queue-operation":
            operation = word(r.get("operation"), QUEUE_OPERATIONS)
            counts[f"claude record | queue {operation}"] += 1
            if operation == "enqueue" and stamp[i] is not None:
                enqueued.append((at_ms(stamp[i]), r.get("content")))
        elif kind == "hook_progress" or (kind == "attachment" and str(a.get("type")).startswith("hook")):
            counts[f"claude record | {kind} of a hook's run | hook {hook_named(r) or 'another word'}"] += 1
        elif kind == "attachment" and a.get("type") == QUEUED:
            if side:
                counts["claude queued | in a sub-agent"] += 1
                continue
            prompt, t = a.get("prompt"), at_ms(stamp[i]) if stamp[i] is not None else None
            counts[f"claude queued | {shape_of(prompt)} | {opening_of(text_of(prompt))} | "
                   f"commandMode {word(a.get('commandMode'), COMMAND_MODES)}"] += 1
            origin = a.get("origin") if isinstance(a.get("origin"), dict) else {}
            turn_origin = f"turnOrigin {word(a.get('turnOrigin'), CLAUDE_WORDS['turnOrigin'])} | " \
                if "turnOrigin" in a else ""
            counts[f"claude queued | Claude Code {claude_era(r.get('version'))} | origin "
                   f"{word(origin.get('kind'), ORIGIN_KINDS)}/{word(origin.get('subkind'), ORIGIN_SUBKINDS)} | "
                   f"{turn_origin}{'' if a.get('projectsUserTurn') is True else 'no '}projectsUserTurn | "
                   f"{'meta' if a.get('isMeta') is True else 'not meta'} | "
                   f"{'its own time' if 'timestamp' in a else 'no time of its own'}"] += 1
            # The core takes a message's sending time from its `enqueue` record with the same words.
            same = [e for e, content in enqueued if content == prompt and (t is None or e <= t)]
            counts["claude queued | " + (f"an enqueue record with the same words {span(t - max(same))} before"
                                         if same and t is not None else "no enqueue record with the same words")] += 1
            counts[f"claude queued | the core's rule: {queued_rule(a, marker, included)}"] += 1
            shapes["a message sent while the agent works"].append(i)
            # Typed while a turn ran: a prompt hook, had one run for it, ran between the queueing and the delivery.
            since = max((e for e, _ in enqueued if t is None or e <= t), default=None)
            queued.append((i, since))
        elif kind == "attachment":
            counts["claude record | attachment of another kind"] += 1
        elif kind == "user" and r.get("isMeta") is True and not side:
            origin = word(r.get("turnOrigin"), CLAUDE_WORDS["turnOrigin"])
            counts[f"claude record | meta user record | turnOrigin {origin}"] += 1
    # The turns a prompt hook runs for: the first typed record of each prompt id (each typed record, without one).
    openers, seen = [], set()
    for i in sorted(turns):
        r, turn = raw[i], turns[i]
        content = (r.get("message") if isinstance(r.get("message"), dict) else {}).get("content")
        origin = r.get("origin") if isinstance(r.get("origin"), dict) else {}
        counts[f"claude turn | a {turn['who']}'s: {turn['why']} | turnOrigin "
               f"{word(r.get('turnOrigin'), CLAUDE_WORDS['turnOrigin'])} | origin "
               f"{word(origin.get('kind'), CLAUDE_WORDS['origin.kind'])}/"
               f"{word(origin.get('subkind'), CLAUDE_WORDS['origin.subkind'])} | record rule "
               f"{record_rule(r, marker)} | {shape_of(content)}{what_opens(content)}"] += 1
        shapes[f"a {turn['who']}'s turn: {turn['why']}"].append(i)
        if turn.get("mode"):
            counts[f"claude turn | a person's turn in mode {turn['mode']}"] += 1
            shapes[f"mode {turn['mode']}"].append(i)
        pid = r.get("promptId") if isinstance(r.get("promptId"), str) else None
        if pid is None:
            counts["claude turn | no promptId"] += 1
            shapes["a typed record with no promptId"].append(i)
        elif (session_of(r), pid) in seen:
            counts["claude turn | a later typed record of a prompt id already seen"] += 1
            continue
        seen.add((session_of(r), pid))
        if stamp[i] is not None:
            openers.append(i)
    if store is not None:
        stored_turns(raw, stamp, turns, openers, queued, store, session_of, counts, shapes,
                     {"entry": entry, "projects": projects, "cwd": cwd, "marker": marker, "stem": stem,
                      "included": included})
    return dict(counts), dict(shapes)


def stored_turns(raw, stamp, turns, openers, queued, store, session_of, counts, shapes, about):
    """Which turns AIQ stored as prompts: a stored prompt of the same session with the record's prompt id, else one
    matched by time as the core matches a prompt to a record; each stored prompt explains one turn. A message sent
    while the agent works takes a stored prompt no turn took, from its queueing (or its turn's start) to a minute
    after its delivery."""
    used = set()

    def take(session, fits, near):
        rows = store.prompts.get(session, [])
        free = [n for n, row in enumerate(rows) if (session, n) not in used and fits(row)]
        if not free:
            return None
        n = min(free, key=lambda n: abs(rows[n][0] - near))
        used.add((session, n))
        return rows[n]

    found = {}
    for i in openers:   # by prompt id first, so that a match by time never takes the prompt another record names
        pid = raw[i].get("promptId")
        row = take(session_of(raw[i]), lambda row: row[1] == pid, at_ms(stamp[i])) if isinstance(pid, str) else None
        if row:
            found[i] = (row, "stored, same prompt id")
    for session in {session_of(raw[i]) for i in openers}:
        for n, row in enumerate(store.prompts.get(session, [])):
            if (session, n) in used:
                continue
            # As the core matches a prompt to a record: the newest one stamped at most `TURN_MATCH_MS` before the
            # prompt, else the first one stamped at most `AFTER_HOOK_MS` after it.
            free = [(at_ms(stamp[i]), i) for i in openers if i not in found and session_of(raw[i]) == session]
            before = [c for c in free if row[0] - TURN_MATCH_MS <= c[0] <= row[0]]
            after = [c for c in free if row[0] < c[0] <= row[0] + AFTER_HOOK_MS]
            if before or after:
                used.add((session, n))
                found[max(before)[1] if before else min(after)[1]] = (row, "stored, matched by time")
    for i in openers:
        r, turn, t = raw[i], turns[i], at_ms(stamp[i])
        row, how = found.get(i, (None, store.unstored(t)))
        moved = " | written under another session's id" if session_of(r) != about["stem"] else ""
        counts[f"in AIQ's store | a {turn['who']}'s: {turn['why']} | entrypoint {about['entry']} | "
               f"{about['projects']} | {how}{moved}"] += 1
        if row:
            counts[f"in AIQ's store | {how} | {span(row[0] - t)} after its record"] += 1
            if turn["who"] == "tool":
                counts[f"in AIQ's store | a tool's turn stored | {turn['why']} | turnOrigin "
                       f"{word(r.get('turnOrigin'), CLAUDE_WORDS['turnOrigin'])} | AIQ {aiq_version(row[2])}"] += 1
                shapes["a tool's turn AIQ stored"].append(i)
        elif how == "not stored" and turn["who"] == "person":
            session, cwd = session_of(r), about["cwd"]
            state = (f"session set aside: {word(store.aside[session], ASIDE_REASONS)}" if session in store.aside
                     else "session has stored prompts" if store.prompts.get(session)
                     else "session has no stored prompt")
            rule = store.rules.get(folder_key(cwd)) if isinstance(cwd, str) else None
            content = (r.get("message") if isinstance(r.get("message"), dict) else {}).get("content")
            counts[f"in AIQ's store | a person's turn not stored | AIQ {store.version_at(t)} | {state} | folder "
                   f"{'counted by the person' if rule == 'include' else 'set aside' if rule else 'no rule'} | "
                   f"record rule {record_rule(r, about['marker'])}{what_opens(content)}"] += 1
            counts[f"in AIQ's store | a person's turn not stored | {store.paused_at(t)}"
                   f"{store.counted(text_of(content), t)}"] += 1
            shapes["a person's turn AIQ did not store"].append(i)
    for i, since in queued:
        if stamp[i] is None:
            continue
        q = at_ms(stamp[i])
        start = since if since is not None else max((at_ms(stamp[k]) for k in openers if k < i), default=q)
        row = take(session_of(raw[i]), lambda row: start - AFTER_HOOK_MS <= row[0] <= q + TURN_MATCH_MS, q)
        a = raw[i]["attachment"]
        how = "stored, matched by time" if row else store.unstored(q)
        counts[f"in AIQ's store | a message sent while the agent works | {opening_of(text_of(a.get('prompt')))} | "
               f"{how}"] += 1
        if how != "before AIQ's first Claude Code event":
            paused = f" | {store.paused_at(q)}" if not row else ""
            counts[f"in AIQ's store | a message sent while the agent works, after AIQ | the core's rule: "
                   f"{queued_rule(a, about['marker'], about['included'])} | {how}{paused}"
                   f"{store.counted(text_of(a.get('prompt')), q)}"] += 1
    times = [at_ms(t) for t in stamp if t is not None]
    for session in {session_of(r) for r in raw if r} if times else ():
        for n, row in enumerate(store.prompts.get(session, [])):
            if (session, n) not in used and min(times) - TURN_MATCH_MS <= row[0] <= max(times) + TURN_MATCH_MS:
                counts[NOT_EXPLAINED] += 1


def transcripts(top):
    """Every Claude Code transcript under a projects folder, as (its name in the state file, path). A sub-agent's
    own transcript sits a folder deeper and is not read."""
    try:
        projects = sorted((e for e in os.scandir(top) if e.is_dir()), key=lambda e: e.name)
    except OSError:
        return
    for project in projects:
        try:
            files = sorted((e for e in os.scandir(project.path) if e.is_file() and e.name.endswith(".jsonl")),
                           key=lambda e: e.name)
        except OSError:
            continue
        for f in files:
            yield f"{project.name}/{f.name}", f.path


def survey_claude(top, state_path, days, seconds, store_path):
    """`claude`: what `survey` does for Copilot sessions. A transcript over `MAX_TRANSCRIPT_BYTES` is not read, and
    is counted as such. The state file is written as it goes, so a run that stops loses at most a few seconds."""
    state, began = load(state_path), time.time()
    cutoff, saved = began - days * 86_400, began
    store = ClaudeStore(store_path) if store_path else None
    waiting = 0
    for name, path in transcripts(top):
        try:
            info = os.stat(path)
        except OSError:
            continue
        if info.st_mtime < cutoff:
            continue
        known = state["sessions"].get(name)
        if known and known["changed"] == info.st_mtime and known["bytes"] == info.st_size:
            continue
        if time.time() - began > seconds:
            waiting += 1
            continue
        counts, shapes, problem = {}, [], None
        if info.st_size > MAX_TRANSCRIPT_BYTES:
            problem = "too large to read"
        else:
            try:
                counts, shapes = survey_claude_session(path, store)
            except (OSError, ValueError, KeyError, TypeError, AttributeError, IndexError) as e:
                problem = type(e).__name__
        state["sessions"][name] = {"changed": info.st_mtime, "bytes": info.st_size, "counts": counts,
                                   "shapes": shapes, "problem": problem}
        if time.time() - saved > 10:
            save(state_path, state)
            saved = time.time()
    save(state_path, state)
    print(f"{len(state['sessions'])} transcripts read, {waiting} still to read: {'run again' if waiting else 'done'}")
    return 0


def option(argv, name, default):
    if name in argv:
        at = argv.index(name)
        value = argv[at + 1]
        del argv[at:at + 2]
        return value
    return default


def main(argv):
    argv = list(argv)
    days, seconds = int(option(argv, "--days", 30)), int(option(argv, "--seconds", 100))
    store = option(argv, "--store", None)
    most, max_lines = int(option(argv, "--most", 12)), int(option(argv, "--max-lines", 400))
    if len(argv) == 4 and argv[1] == "copilot":
        return survey(argv[2], argv[3], days, seconds, store)
    if len(argv) == 4 and argv[1] == "claude":
        return survey_claude(argv[2], argv[3], days, seconds, store)
    if len(argv) == 3 and argv[1] == "report":
        return report(argv[2])
    if len(argv) == 5 and argv[1] == "record":
        return record(argv[2], argv[3], argv[4], most, max_lines, seconds, store)
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
