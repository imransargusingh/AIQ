#!/usr/bin/env python3
"""What the Copilot session logs on this computer hold, as counts, and the sessions worth recording (see ../README.md).

  survey.py copilot <session-state folder> <state file> [--days N] [--seconds S] [--store <copy of aiq.db>]
  survey.py report <state file>
  survey.py record <state file> <session-state folder> <out folder> [--most N] [--max-bytes N]

`copilot` reads every session changed in the last N days (30) and adds what it found to the state file. It stops
after S seconds (100) and says how far it got: run it again until it says `done`. With `--store` it also asks a
copy of AIQ's store which of the messages AIQ stored as prompts.
`report` prints the counts. A line is a label made of this file's own words and a number: no text, id, path or
time of a log is printed, and a word of a log is printed only when ../fields.json lists it.
`record` cleans small sessions that together hold every shape the survey saw (`capture.py clean`), and
checks what it wrote. The state file names sessions, so it stays on the computer.

Inputs are only read; standard library only.
"""
import collections
import json
import os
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
    it). None with no store."""
    if store is None:
        return None
    rows = store.execute("SELECT ts_utc_ms, collector_version FROM event WHERE kind = 'prompt' AND "
                         "surface_session_id = ?", (session,))
    return sorted((r[0], r[1] if isinstance(r[1], str) else "") for r in rows if isinstance(r[0], int))


def era(version):
    """Which rule FAST the AIQ of this version had, in this file's own words."""
    try:
        v = tuple(int(part) for part in version.split("."))
    except ValueError:
        return "AIQ of a version not read"
    if v < FAST_SINCE:
        return "AIQ before rule FAST"
    return "AIQ with rule FAST at 5 s" if v < FAST_15_SINCE else "AIQ with rule FAST at 15 s"


def survey_session(folder, store=None, horizon=None):
    """One session's counts (label -> number) and the shapes it holds. Labels are built from fixed words only."""
    raw, log_bytes = [], 0
    for line in capture.read_lines(os.path.join(folder, "events.jsonl")):
        log_bytes += len(line)
        try:
            r = json.loads(line)
        except ValueError:
            r = None
        raw.append(r if isinstance(r, dict) else {})
    counts, shapes = collections.Counter(), set()
    main = lambda r: r.get("agentId") is None
    stamp = [capture.parse_time(r.get("timestamp")) for r in raw]
    turns = {t["line"]: t for t in capture.copilot_turns(raw, list(range(len(raw))))}
    runs = capture.hook_runs(raw)
    client = word(capture.client_name(folder), capture.FIELDS["client_names"])
    start = next((capture.data_of(r) for r in raw if r.get("type") == "session.start"), {})
    context = start.get("context") if isinstance(start.get("context"), dict) else {}
    ours = is_aiq_check_folder(context.get("cwd"))
    version = start.get("copilotVersion")
    version = version if isinstance(version, str) and capture.VERSION.match(version) else "another word"
    recorded = bool(runs["prompt"])
    people = sum(t["who"] == "person" for t in turns.values())
    counts[f"session | client {client} | prompt hooks {'recorded' if recorded else 'not recorded'} | "
           f"{'has' if people else 'no'} turn of a person{' | an AIQ check folder' if ours else ''}"] += 1
    counts[f"session | Copilot {version}"] += 1
    counts[f"session | {next((name for limit, name in SIZES if log_bytes < limit), 'over 5 MB')}"] += 1
    shapes.add(f"client {client}")
    shapes.add("hooks recorded" if recorded else "hooks not recorded")
    for r in raw:
        if r.get("type") in ("hook.start", "hook.end") and main(r):
            counts[f"hook record | {word(capture.data_of(r).get('hookType'), FIELD['data.hookType']['words'])}"] += 1
    # The message each recorded prompt hook ran for, as `capture.copilot_hooks` takes it.
    messages = [i for i, r in enumerate(raw) if capture.turn_message(r)]
    hook_of = {}
    for n, run in enumerate(runs["prompt"]):
        limit = runs["prompt"][n + 1][0] if n + 1 < len(runs["prompt"]) else len(raw)
        i = next((i for i in messages if run[0] < i < limit), None)
        if i is None:
            counts["prompt hook with no message after it"] += 1
            shapes.add("a prompt hook with no message after it")
        else:
            hook_of[i] = run
    stored = stored_prompts(store, os.path.basename(os.path.normpath(folder)))
    ended, ends_in_turn, stop_text_at = None, 0, None
    for i, r in enumerate(raw):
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
                shapes.add("turn-end hook with a long text")
        if kind != "user.message" or i not in turns:
            continue
        turn, delivery = turns[i], word(d.get("delivery"), DELIVERIES)
        who, why = turn["who"], turn["why"]
        counts[f"message | a {who}'s: {why} | delivery {delivery} | source "
               f"{word(d.get('source'), FIELD['data.source']['words'])} | mode "
               f"{word(d.get('agentMode'), FIELD['data.agentMode']['words'])}"] += 1
        shapes.add(f"a {who}'s turn: {why}")
        if turn.get("mode"):
            shapes.add(f"mode {turn['mode']}")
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
        elif not recorded:
            gap, basis = millis(at, ended), "from the turn end's record"
        else:
            gap, basis = None, "no turn end before it"
        long, paste = len(text) >= FAST_CHARS, capture.pasted(text)
        fast = long and not paste and gap is not None and 0 <= gap < FAST_MS
        size = "150 characters or more" if long else "under 150 characters"
        if who == "person":
            counts[f"person | delivery {delivery} | {size} | {'pasted' if paste else 'not pasted'} | "
                   f"after the turn end {span(millis(at, ended))}"] += 1
            if delivery != "steering":
                counts[f"person | delivery {delivery} | rule FAST {'would leave it out' if fast else 'keeps it'} | {basis}"] += 1
            if run and stops:
                counts[f"person | delivery {delivery} | {size} | prompt hook {span(gap)} after the turn-end hook"] += 1
            if fast:
                shapes.add(f"a person's turn rule FAST leaves out: {delivery}")
            if long and paste and gap is not None and 0 <= gap < FAST_MS:
                shapes.add("a person's long pasted turn just after a turn end")
            if run:
                counts[f"person | delivery {delivery} | message {span(millis(at, run[2]))} after its hook's start"] += 1
                counts[f"person | prompt hooks ran for {span(millis(run[3], run[2]))}"] += 1
                counts[f"person | the log {'keeps' if isinstance(sent, str) else 'does not keep'} the hook's text"] += 1
                if millis(at, run[2]) is not None and millis(at, run[2]) > MATCH_AFTER_MS:
                    shapes.add("a message written over 5 s after its hook")
            elif recorded and delivery != "steering":
                counts[f"person | delivery {delivery} | no prompt hook record before it"] += 1
                shapes.add("a person's turn with no prompt hook record")
        else:
            counts[f"tool | {why} | {size} | rule FAST {'would leave it out' if fast else 'keeps it'}"] += 1
            if why == "turn-end hook":
                counts[f"tool | turn-end hook's message {span(millis(at, stop_text_at))} after the hook's end"] += 1
                if (millis(at, stop_text_at) or 0) > MATCH_AFTER_MS:
                    shapes.add("a turn-end hook's message over 5 s after the hook")
        if stored is None or at is None or (horizon is not None and at.timestamp() * 1000 > horizon):
            continue
        # AIQ stores a prompt at its hook's time: the message's own time is tried too, for a log with no hook record.
        times = [at.timestamp() * 1000] + ([run[2].timestamp() * 1000] if run else [])
        rule = ("keeps it" if not fast else "would leave it out at 5 s" if gap < FAST_FIRST_MS
                else "would leave it out at 15 s only")
        about = f"a {who}'s: {why} | delivery {delivery} | rule FAST {rule}"
        if stored:
            kept = any(abs(s - t) <= MATCH_AFTER_MS for s, _ in stored for t in times)
            nearest = min(stored, key=lambda s: abs(s[0] - times[0]))
            counts[f"in AIQ's store | {era(nearest[1])} | {about} | {'stored' if kept else 'not stored'}"] += 1
        elif who == "person":
            counts[f"in AIQ's store | no prompt of the session is stored | client {client} | {about}"] += 1
    return dict(counts), sorted(shapes)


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


def survey(top, state_path, days, seconds, store_path):
    state, began = load(state_path), time.time()
    cutoff = began - days * 86_400
    store = sqlite3.connect(f"file:{store_path}?mode=ro", uri=True) if store_path else None
    horizon = store.execute("SELECT MAX(ts_utc_ms) FROM event").fetchone()[0] if store else None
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
            counts, shapes = survey_session(entry.path, store, horizon)
            problem = None
        except (OSError, ValueError, KeyError, TypeError, AttributeError) as e:
            counts, shapes, problem = {}, [], type(e).__name__
        state["sessions"][entry.name] = {"changed": info.st_mtime, "bytes": info.st_size, "counts": counts,
                                         "shapes": shapes, "problem": problem}
    save(state_path, state)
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


def record(state_path, top, out, most, max_bytes):
    """Small sessions that together hold every shape: for each shape not held yet, the shape fewest sessions hold
    first, the smallest session that holds it."""
    state = load(state_path)
    sessions = {name: s for name, s in state["sessions"].items() if not s["problem"]}
    holders = collections.defaultdict(list)
    for name, s in sessions.items():
        for shape in s["shapes"]:
            holders[shape].append((s["bytes"], name))
    left, made = set(holders), 0
    for shape in sorted(holders, key=lambda shape: (len(holders[shape]), shape)):
        if shape not in left:
            continue
        size, name = min(holders[shape])
        if size > max_bytes or made == most:
            small = next((word for limit, word in SIZES if size < limit), "over 5 MB")
            print(f"no session of {max_bytes} bytes or less holds: {shape}" if size > max_bytes else
                  f"not recorded, {most} sessions are written: {shape}", f"(the smallest that holds it is {small})")
            continue
        made += 1
        about = capture.clean_copilot(os.path.join(top, name), out, f"real-{made}")
        adds = left & set(sessions[name]["shapes"])
        left -= adds
        people = sum(t["who"] == "person" for t in about["turns"])
        print(f"copilot/real-{made}: {len(about['turns'])} turns, {people} a person's, {len(about['hooks'])} hook runs; "
              f"adds {', '.join(sorted(adds))}")
    problems, files = capture.check_tree(out)
    for p in problems:
        print(p)
    print(f"{files} files written, {len(problems)} problems")
    return 1 if problems else 0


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
    most, max_bytes = int(option(argv, "--most", 12)), int(option(argv, "--max-bytes", 400_000))
    if len(argv) == 4 and argv[1] == "copilot":
        return survey(argv[2], argv[3], days, seconds, store)
    if len(argv) == 3 and argv[1] == "report":
        return report(argv[2])
    if len(argv) == 5 and argv[1] == "record":
        return record(argv[2], argv[3], argv[4], most, max_bytes)
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
