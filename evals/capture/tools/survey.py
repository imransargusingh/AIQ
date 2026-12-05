#!/usr/bin/env python3
"""What the Copilot session logs on this computer hold, as counts, and the sessions worth recording (see ../README.md).

  survey.py copilot <session-state folder> <state file> [--days N] [--seconds S] [--store <copy of aiq.db>]
  survey.py report <state file>
  survey.py record <state file> <session-state folder> <out folder> [--most N] [--max-lines N] [--seconds S]
            [--store <copy of aiq.db>]

`copilot` reads every session changed in the last N days (30) and adds what it found to the state file. It stops
after S seconds (100) and says how far it got: run it again until it says `done`. With `--store` it also asks a
copy of AIQ's store which of the messages AIQ stored as prompts.
`report` prints the counts. A line is a label made of this file's own words and a number: no text, id, path or
time of a log is printed, and a word of a log is printed only when ../fields.json lists it.
`record` writes cleaned cuts that together hold every shape the survey saw: for each shape a few turns of one
session (`capture.window`), at most N cuts (12) of at most N lines each (400). It stops after S seconds like
`copilot`, and checks what is in the out folder. With `--store` a cut is wholly before AIQ's first stored prompt
or wholly after it. One from after is taken first, because only those turns reached AIQ's hooks; one from before
says so (`before_aiq`), and only the history import reads it. The state file names sessions, so it stays on the
computer.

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
    store = sqlite3.connect(f"file:{store_path}?mode=ro", uri=True)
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
    if len(argv) == 3 and argv[1] == "report":
        return report(argv[2])
    if len(argv) == 5 and argv[1] == "record":
        return record(argv[2], argv[3], argv[4], most, max_lines, seconds, store)
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
