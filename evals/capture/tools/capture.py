#!/usr/bin/env python3
"""Real session logs, cleaned so that they can sit in a public repository (see ../README.md).

A value is kept only when ../fields.json declares its field, and then only as a public word from that field's
list, a flag, or a made-up stand-in. Everything a person or an agent wrote becomes `<text N>`; ids, folders and
times are replaced. No character of a log reaches a recording unless it is on a list in ../fields.json.

  capture.py clean copilot <session folder> <out folder> <name> [--by-hand]
  capture.py clean claude <transcript.jsonl> <out folder> <name> [--by-hand]
  capture.py check <recordings folder>

`clean` writes the cleaned log and, beside it, recording.json: who wrote each turn and when each hook ran, both
worked out here from the raw log. `check` reads a cleaned tree with rules written apart from the cleaning, and
fails on any value the cleaning may not write. Inputs are only read; standard library only.

A recording can be a cut of a long Copilot session (`window`, `cut`; survey.py's `record` makes them): a few turns
around one message, of which it shows only the records a reader of "who wrote this turn" reads. Every record it
does not show is still counted, with its size, so the cut sits as deep in the file as the turns did.
"""
import datetime as dt
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
with open(os.path.join(HERE, "..", "fields.json"), encoding="utf-8") as _f:
    FIELDS = json.load(_f)

OTHER = "<other>"
DROP = object()
BASE = dt.datetime(2026, 1, 1, tzinfo=dt.timezone.utc)
TS = re.compile(r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?(Z|[+-]\d\d:\d\d)$")
VERSION = re.compile(r"^\d+(\.\d+){1,3}(-\d+)?$")
EXIT = re.compile(r"exit code (-?\d+)")
GUID = r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}"
OPENINGS = FIELDS["openings"]
SESSION_MESSAGE = re.compile(r"^\[message from (" + GUID + r")\]", re.I)
BLOCK = re.compile(r"^<([a-z0-9_]+)>")
COMMAND = re.compile(r"^/([A-Za-z0-9_:-]+)(?:\s+(.*))?$", re.S)
COMMAND_TAGS = re.compile(r"^<command-name>/([^<]*)</command-name>(.*)$", re.S)
COMMAND_ARGS = re.compile(r"<command-args>(.*?)</command-args>", re.S)
WAKE_ATTR = re.compile(r'([A-Za-z-]+)="([^"]*)"')
PATH_KEYS = ("file_path", "path", "notebook_path")
# A turn-end hook's output shorter than this is never matched to a message (`copilot_log::HOOK_TEXT_MIN_CHARS`).
HOOK_TEXT_MIN_CHARS = FIELDS["hook_text_min_chars"]
# The two hooks AIQ installs on Copilot (`install_copilot::EVENTS`), and what each is here.
HOOK_EVENTS = FIELDS["hook_events"]


def pasted(text):
    """`aiq_domain::text::Features::pasted`: a code fence or three line breaks."""
    return "```" in text or text.count("\n") >= 3


def command_parts(s):
    """A slash command as typed (`/goal …`) or as Claude Code's transcript keeps it (`<command-name>/goal…`):
    whether it came in tags, its name in small letters and its arguments. None for any other text."""
    tags = COMMAND_TAGS.match(s)
    if tags:
        args = COMMAND_ARGS.search(tags.group(2))
        return True, tags.group(1).strip().lower(), (args.group(1) if args else "").strip()
    typed = COMMAND.match(s)
    return (False, typed.group(1).lower(), (typed.group(2) or "").strip()) if typed else None


def parse_time(v):
    if not isinstance(v, str) or not TS.match(v):
        return None
    return dt.datetime.fromisoformat(v.replace("Z", "+00:00"))


def iso(t):
    return t.astimezone(dt.timezone.utc).isoformat(timespec="milliseconds").replace("+00:00", "Z")


def ms(n):
    return dt.timedelta(milliseconds=n)


class Node:
    def __init__(self):
        self.kind = None
        self.words = frozenset()
        self.children = {}
        self.elem = None


def tree(rows):
    """The declared fields as a tree: `a.b[].c` is key `a`, key `b`, each element, key `c`."""
    root = Node()
    for row in rows:
        node = root
        for part in row["path"].split("."):
            each = part.endswith("[]")
            node = node.children.setdefault(part[:-2] if each else part, Node())
            if each:
                node.elem = node.elem or Node()
                node = node.elem
        node.kind = row["kind"]
        node.words = frozenset(row.get("words", []))
    return root


def strings_in(v):
    """Every string in a JSON value, in a fixed order."""
    if isinstance(v, str):
        yield v
    elif isinstance(v, list):
        for x in v:
            yield from strings_in(x)
    elif isinstance(v, dict):
        for k in sorted(v):
            yield from strings_in(v[k])


def is_stop_hook_end(r):
    d = r.get("data")
    return (r.get("type") == "hook.end" and isinstance(d, dict) and isinstance(d.get("hookType"), str)
            and d["hookType"].lower().endswith("stop"))


def parse(lines):
    """Each line as a JSON object; `{}` for a line that is none."""
    raw = []
    for line in lines:
        try:
            r = json.loads(line)
        except ValueError:
            r = None
        raw.append(r if isinstance(r, dict) else {})
    return raw


def shown_in_a_cut(r):
    """The Copilot records a cut shows: the ones a reader of "who wrote this turn" reads. That is each message, each
    turn end, the runs of the two hooks AIQ installs, a turn-end hook's words and the session's start. A tool call, a
    sub-agent's start and every other hook are counted in a line of their own, not shown."""
    kind, d = r.get("type"), r.get("data")
    if kind in ("session.start", "user.message", "assistant.turn_end"):
        return True
    hook = d.get("hookType") if kind in ("hook.start", "hook.end") and isinstance(d, dict) else None
    return isinstance(hook, str) and (hook in HOOK_EVENTS or hook.lower().endswith("stop"))


def cut(raw, keep):
    """The records a cut of `raw` to the window `keep` (first record, the one after the last) shows, each in its
    place, and `{}` in the place of every other: the session's first `session.start`, and inside the window the
    records `shown_in_a_cut` names."""
    opening = next((i for i, r in enumerate(raw) if r.get("type") == "session.start"), None)
    return [r if i == opening or (keep[0] <= i < keep[1] and shown_in_a_cut(r)) else {} for i, r in enumerate(raw)]


class Cleaner:
    """Cleans one session. Stand-ins are numbered in order of first use, so the same text, id or folder gets the
    same stand-in everywhere in the recording and nothing about the original can be read back from it."""

    def __init__(self, tool):
        self.tool = tool
        self.root = tree(FIELDS[tool])
        self.numbers = {}
        self.hook_texts = {}
        self.delta = dt.timedelta(0)

    def number(self, group, raw):
        seen = self.numbers.setdefault(group, {})
        return seen.setdefault(raw, len(seen) + 1)

    # ---- stand-ins -------------------------------------------------------------------------------------------

    def tag(self, raw):
        return f"<text {self.number('text', raw)}>"

    def time(self, v):
        t = parse_time(v)
        if t is not None:
            return iso(t - self.delta)
        if isinstance(v, (int, float)) and not isinstance(v, bool) and v > 10**11:
            return int(v - self.delta.total_seconds() * 1000)
        return DROP

    def text(self, raw):
        """A stand-in for one text: as long as the original, pasted if it was, blank if it was, and with the
        tool's own opening or wrapper kept when the text has one."""
        s = raw.strip()
        if not s:
            return ""
        prefix, suffix = self.frame(s)
        paste = "\n\n\n" if pasted(s) and not pasted(prefix + suffix) else ""
        pad = "." * max(0, len(s) - len(prefix) - len(suffix) - len(paste))
        return (prefix + paste + pad + suffix).strip()

    def frame(self, s):
        """The stand-in in two parts; padding goes between them, so that what follows a wrapper stays whole."""
        if s in self.hook_texts:
            return self.hook_texts[s], ""
        inside = [stand_in for words, stand_in in self.hook_texts.items() if words in s]
        if inside:
            return self.tag(s) + " " + " ".join(inside), ""
        low = s.lower()
        for opening in OPENINGS["tool"]:
            if low.startswith(opening):
                return opening + " " + self.tag(s), ""
        m = SESSION_MESSAGE.match(s)
        if m:
            sender = self.number("session", m.group(1).lower())
            return f"[Message from 00000000-0000-4000-8000-{sender:012d}] " + self.tag(s), ""
        for opening, line in OPENINGS["modes"]:
            if s.startswith(opening):
                at = s.find(line)
                if at < 0:
                    return opening + " " + self.tag(s), ""
                return opening + " <text>", line + " " + self.text(s[at + len(line):])
        if s.startswith(OPENINGS["app"]):
            return self.app(s)
        if s.startswith("<wake"):
            return self.wake(s)
        for opening in OPENINGS["envelopes"]:
            if s.startswith(opening):
                name = opening.strip("< ")
                return f"<{name}>" + self.tag(s), f"</{name}>"
        command = self.command(s)
        if command:
            return command, ""
        return self.tag(s), ""

    def app(self, s):
        """The GitHub Copilot app's context blocks, then the person's request (`aiq_domain::text::app_request`)."""
        rest, blocks = s, []
        while True:
            m = BLOCK.match(rest)
            if not m:
                break
            close = f"</{m.group(1)}>"
            end = rest.find(close)
            if end < 0:
                return OPENINGS["app"] + self.tag(s), ""
            blocks.append(m.group(1) if m.group(1) in FIELDS["app_blocks"] else "other_block")
            rest = rest[end + len(close):].lstrip()
        later = "".join(f"<{b}><text></{b}>" for b in blocks[1:])
        return f"<{blocks[0]}><text>", f"</{blocks[0]}>" + later + " " + self.text(rest)

    def wake(self, s):
        """A project message's envelope: each `<message …>` keeps the attributes AIQ reads (`text::own_words`,
        `projects::delivered_id`), in their order, and its body becomes a stand-in."""
        messages = []
        for part in s.split("<message ")[1:]:
            attrs, closed, rest = part.partition(">")
            body, ended, _ = rest.partition("</message>")
            if not closed or not ended:
                continue
            kept = []
            for name, value in WAKE_ATTR.findall(attrs):
                spec = FIELDS["wake_attributes"].get(name)
                if spec is None:
                    continue
                if isinstance(spec, list):
                    value = value if value in spec else "other"
                elif spec == "message id":
                    value = f"cmsg_fake_{self.number('message', value)}" if value.startswith("cmsg_") else "other"
                elif spec == "id":
                    value = f"id-{self.number('id', value)}"
                elif spec == "time":
                    shifted = self.time(value)
                    value = shifted if isinstance(shifted, str) else "other"
                else:
                    value = "person"
                kept.append(f'{name}="{value}"')
            stand_in = self.text(body).replace("<", "&lt;").replace(">", "&gt;")
            messages.append("<message " + " ".join(kept) + ">" + stand_in + "</message>")
        return '<wake reason="other"><text>', "".join(messages) + "</wake>"

    def command(self, s):
        """A slash command's stand-in: its name when it is a public one, and a stand-in for what follows."""
        parts = command_parts(s)
        if parts is None:
            return None
        tags, name, args = parts
        name = name if name in FIELDS["commands"] else "other"
        if name == "goal" and args.lower() in FIELDS["goal_ends"]:
            args = args.lower()
        elif args:
            args = self.text(args)
        if tags:
            end = f" <command-args>{args}</command-args>" if args else ""
            return f"<command-name>/{name}</command-name> <command-message>{name}</command-message>{end}"
        return f"/{name} {args}".strip()

    def arguments(self, v):
        """A tool call's arguments: which of the keys AIQ reads are there, never what they hold."""
        as_text = isinstance(v, str)
        if as_text:
            try:
                v = json.loads(v)
            except ValueError:
                return "<text>"
        if not isinstance(v, dict):
            return "<text>" if as_text else DROP
        out = {}
        if isinstance(v.get("command"), str):
            out["command"] = "<command>"
        for key in PATH_KEYS:
            if isinstance(v.get(key), str):
                out[key] = f"<path {self.number('path', v[key])}>"
        return json.dumps(out, separators=(",", ":")) if as_text else out

    def hook_output(self, v):
        """What a hook printed: its shape, with a stand-in for each text. A turn-end hook's long texts are the
        ones Copilot can send on as the next turn, so a message that repeats one keeps the same stand-in."""
        if isinstance(v, dict):
            out, unknown = {}, 0
            for k in v:
                if k in FIELDS["hook_output_keys"]:
                    name = k
                else:
                    unknown += 1
                    name = f"k{unknown}"
                out[name] = self.hook_output(v[k])
            return out
        if isinstance(v, list):
            return [self.hook_output(x) for x in v]
        if isinstance(v, str):
            s = v.strip()
            if s in self.hook_texts:
                return self.hook_texts[s]
            return v if v in FIELDS["hook_output_words"] else "<short>" if len(s) < HOOK_TEXT_MIN_CHARS else self.text(v)
        return v if v is None or isinstance(v, (bool, int, float)) else DROP

    # ---- one value, one record ---------------------------------------------------------------------------------

    def value(self, node, v):
        kind = node.kind
        if kind == "arguments":
            return self.arguments(v)
        if kind == "hook_output":
            return self.hook_output(v)
        if kind == "exit":
            found = EXIT.findall(v if isinstance(v, str) else json.dumps(v))
            return f"<text> exit code {found[-1]}" if found else "<text>"
        if isinstance(v, dict):
            out = {}
            for key, child in node.children.items():
                if key in v:
                    kept = self.value(child, v[key])
                    if kept is not DROP:
                        out[key] = kept
            return out
        if isinstance(v, list):
            if node.elem is None:
                return DROP
            return [kept for kept in (self.value(node.elem, x) for x in v) if kept is not DROP]
        if kind is None:
            return DROP
        if v is None:
            return None
        if kind == "word":
            return v if isinstance(v, str) and v in node.words else OTHER
        if kind == "text":
            return self.text(v) if isinstance(v, str) else DROP
        if kind == "id":
            return f"id-{self.number('id', str(v))}"
        if kind == "time":
            return self.time(v)
        if kind == "flag":
            return v if isinstance(v, bool) else DROP
        if kind == "version":
            return v if isinstance(v, str) and VERSION.match(v) else OTHER
        if kind == "folder":
            return f"C:\\work\\folder-{self.number('folder', v)}" if isinstance(v, str) else DROP
        raise ValueError(f"fields.json names a kind this tool does not know: {kind}")

    def clean(self, lines, keep=None):
        """Raw log lines to cleaned records, for each raw line the cleaned line it became (1-based), and the raw
        records the recording shows. Records of a type AIQ does not read are kept as one line per run, with their
        size, so that the file a test writes from the recording grows as the real one did. With `keep` the recording
        is a cut (`cut`): a record it does not show is counted in such a line too, and is `{}` in the raw records
        returned. `self.whole` holds every raw record."""
        self.whole = parse(lines)
        raw = self.whole if keep is None else cut(self.whole, keep)
        first = next((t for t in (parse_time(r.get("timestamp")) for r in self.whole) if t is not None), None)
        self.delta = (first - BASE) if first else dt.timedelta(0)
        if self.tool == "copilot":
            # Before any message is cleaned: a message can repeat a hook's words, wherever the hook's record is.
            for r in raw:
                if is_stop_hook_end(r):
                    for s in strings_in(r["data"].get("output")):
                        s = s.strip()
                        if len(s) >= HOOK_TEXT_MIN_CHARS and s not in self.hook_texts:
                            head = f"<turn-end hook text {len(self.hook_texts) + 1}>"
                            self.hook_texts[s] = head + "." * max(0, len(s) - len(head))
        out, where = [], []
        for line, r, real in zip(lines, raw, self.whole):
            rec = self.value(self.root, r)
            if r is not real and self.time(real.get("timestamp")) is not DROP:
                rec["timestamp"] = self.time(real.get("timestamp"))
            size = len(line.encode("utf-8"))
            if rec.get("type") in (None, OTHER):
                filler = {"type": OTHER, "bytes": size, "records": 1}
                if "timestamp" in rec:
                    filler["timestamp"] = rec["timestamp"]
                if out and out[-1]["type"] == OTHER:
                    out[-1]["bytes"] += size + 1
                    out[-1]["records"] += 1
                    if "timestamp" in filler:
                        out[-1]["timestamp"] = filler["timestamp"]
                else:
                    out.append(filler)
            else:
                rec["bytes"] = size
                out.append(rec)
            where.append(len(out))
        return out, where, raw


# ---- who wrote each turn: the answer kept beside a recording ---------------------------------------------------


def copilot_turns(raw, where):
    """Each main-line message with who wrote it, decided here from the raw log and written into the manifest.
    The replay test holds AIQ's readers to this list, so it is worked out apart from them."""
    turns, hooks = [], []
    for i, r in enumerate(raw):
        if is_stop_hook_end(r):
            at = parse_time(r.get("timestamp"))
            hooks += [(at, s.strip()) for s in strings_in(r["data"].get("output"))
                      if len(s.strip()) >= HOOK_TEXT_MIN_CHARS]
        if r.get("type") != "user.message" or r.get("agentId") is not None:
            continue
        d = r["data"] if isinstance(r.get("data"), dict) else {}
        content, at = d.get("content"), parse_time(r.get("timestamp"))
        low = content.lstrip().lower() if isinstance(content, str) else ""
        if d.get("isAutopilotContinuation") is True:
            who = ("tool", "autopilot")
        elif isinstance(d.get("source"), str) and d["source"].lower() != "user":
            who = ("tool", "source")
        elif not low.strip():
            who = ("tool", "blank")
        elif not isinstance(d.get("delivery"), str):
            who = ("tool", "no delivery")
        elif any(words in content and (at is None or then is None or then <= at) for then, words in hooks):
            who = ("tool", "turn-end hook")
        elif any(low.startswith(o) for o in OPENINGS["tool"]) or SESSION_MESSAGE.match(low):
            who = ("tool", "opening")
        else:
            who = ("person", d["delivery"] if d["delivery"] in ("idle", "queued", "steering") else "other delivery")
        turns.append({"line": where[i], "who": who[0], "why": who[1]})
        # The mode the person chose for the turn: Copilot names plan mode on the message, and /fleet is typed.
        mode = "plan" if d.get("agentMode") == "plan" else command_mode(content)
        if who[0] == "person" and mode:
            turns[-1]["mode"] = mode
    return turns


def command_mode(text):
    """`fleet` for a typed /fleet, `goal` for /goal with a condition (typed, or as Claude Code's transcript keeps
    it); None for any other text."""
    parts = command_parts(text.strip()) if isinstance(text, str) else None
    if parts is None:
        return None
    _, name, args = parts
    if name == "fleet":
        return "fleet"
    return "goal" if name == "goal" and args and args.lower() not in FIELDS["goal_ends"] else None


def is_projects_marker(r):
    """`aiq_core::projects::is_marker`, as measured on 2026-11-02."""
    origin = r.get("origin") if isinstance(r.get("origin"), dict) else {}
    return (r.get("projectsUserTurn") is True or origin.get("subkind") == "projects-relay"
            or r.get("turnOrigin") == "peer" or origin.get("kind") == "peer"
            or (r.get("turnOrigin") == "system" and r.get("entrypoint") == "claude-desktop"))


def claude_turns(raw, where):
    turns = []
    projects = any(is_projects_marker(r) for r in raw)
    for i, r in enumerate(raw):
        if r.get("type") != "user" or r.get("isMeta") is True or r.get("isSidechain") is True:
            continue
        message = r.get("message") if isinstance(r.get("message"), dict) else {}
        content = message.get("content")
        blocks = content if isinstance(content, list) else []
        if any(isinstance(b, dict) and b.get("type") == "tool_result" for b in blocks):
            continue
        if not isinstance(content, (str, list)):
            continue
        text = content if isinstance(content, str) else "\n".join(
            b["text"] for b in blocks if isinstance(b, dict) and isinstance(b.get("text"), str))
        opening = text.lstrip()
        envelope = any(opening.startswith(o) for o in OPENINGS["envelopes"])
        if r.get("isCompactSummary") is True:
            who = ("tool", "summary")
        elif "turnOrigin" not in r and "origin" not in r:
            who = ("tool", "unmarked in a project session") if projects else ("person", "unmarked")
        elif r.get("turnOrigin") != "human":
            who = ("tool", "origin")
        elif envelope and not re.search(r'<message [^>]*from="human"', opening):
            who = ("tool", "envelope")
        else:
            who = ("person", "text" if isinstance(content, str) else "parts")
        turns.append({"line": where[i], "who": who[0], "why": who[1]})
        if who[0] == "person" and command_mode(text):
            turns[-1]["mode"] = command_mode(text)
    return turns


# ---- when each hook ran: what the replay sends, and when ----------------------------------------------------------


def data_of(r):
    return r["data"] if isinstance(r.get("data"), dict) else {}


def turn_message(r):
    """A main-line Copilot message that opens a turn: the kind its prompt hook runs for. A message sent into a
    running turn (`steering`) runs no hook, and one with no delivery (stored memories) was not sent at all."""
    d = data_of(r)
    return (r.get("type") == "user.message" and r.get("agentId") is None and isinstance(d.get("delivery"), str)
            and d["delivery"] != "steering" and parse_time(r.get("timestamp")) is not None)


def hook_runs(raw):
    """The main-line runs of the two hooks AIQ installs, where the log records them: per event, a list of
    [first record, last record, start, end]. Runs with nothing but hook records between them are one event's
    hooks (a person can have several commands on one event), so they are one entry."""
    found, waiting = {"prompt": [], "stop": []}, {"prompt": [], "stop": []}
    for i, r in enumerate(raw):
        event = HOOK_EVENTS.get(data_of(r).get("hookType")) if r.get("type") in ("hook.start", "hook.end") else None
        t = parse_time(r.get("timestamp"))
        if event is None or t is None or r.get("agentId") is not None:
            continue
        invocation = data_of(r).get("hookInvocationId")
        if r["type"] == "hook.start":
            waiting[event].append((invocation, i, t))
            continue
        k = next((k for k, w in enumerate(waiting[event]) if w[0] == invocation), 0 if waiting[event] else None)
        if k is not None:
            _, first, start = waiting[event].pop(k)
            found[event].append([first, i, start, max(start, t)])
    runs = {}
    for event in found:
        # A hook the log never closed (the session ended inside it) ran at its start.
        every = sorted(found[event] + [[first, first, start, start] for _, first, start in waiting[event]])
        runs[event] = []
        for first, last, start, end in every:
            before = runs[event][-1] if runs[event] else None
            between = raw[before[1] + 1:first] if before else [{}]
            if before and all(str(r.get("type", "")).startswith("hook.") for r in between if r.get("agentId") is None):
                before[1], before[3] = max(before[1], last), max(before[3], end)
            else:
                runs[event].append([first, last, start, end])
    return runs


def in_order(hooks):
    """By start; a turn end before a prompt stamped at the same instant."""
    return [h for _, _, h in sorted(hooks, key=lambda h: (h[0], h[1]))]


def message_of(runs, n, messages, end):
    """The message the n-th recorded run of the prompt hooks ran for: the first that opens a turn after the run's
    first record and before the next run's (`end` after the last run). None when the log shows none."""
    limit = runs[n + 1][0] if n + 1 < len(runs) else end
    return next((i for i in messages if runs[n][0] < i < limit), None)


def window(raw, anchor, before=1):
    """The part of a Copilot log a cut around record `anchor` keeps, as (first record, the one after the last): from
    the start of the turn `before` turns ahead of the anchor's own to the start of the turn after it. So the turn end
    and the turn-end hook that a rule measures a turn from are inside. A turn starts at the first record of its prompt
    hooks' run where the log records one, else at the message that opens it."""
    messages = [i for i, r in enumerate(raw) if turn_message(r)]
    runs = hook_runs(raw)["prompt"]
    hooked = {message_of(runs, n, messages, len(raw)): run[0] for n, run in enumerate(runs)}
    starts = [hooked.get(i, i) for i in messages]
    own = max((k for k, start in enumerate(starts) if start <= anchor), default=None)
    if own is None:
        return 0, starts[0] if starts else len(raw)
    return starts[max(0, own - before)], starts[own + 1] if own + 1 < len(starts) else len(raw)


def hooks_logged_from(raw):
    """Where a Copilot log starts to record hook runs: its first record of any hook, or None for a log with none.
    One session can run for weeks under several Copilot versions, and its log can start before hooks were written
    to it; from the first hook record on, a turn with no run of a hook had none."""
    return next((i for i, r in enumerate(raw) if r.get("type") in ("hook.start", "hook.end")), None)


def copilot_hooks(raw, where, delta, whole=None):
    """Every run of AIQ's two Copilot hooks, as the replay sends them. `recorded`: the log holds the hook's own
    start and end. `assumed`: the turn was written before the log recorded any hook (`hooks_logged_from`), so a
    prompt hook is taken to have run for the message that opens it (measured 2026-11-03: 36 of 38 did), inside the
    window ../fields.json gives and never before the end of the turn before it, and a turn end at the turn's last
    `assistant.turn_end`. A turn written after the log's first hook record has the runs the log records and no
    other. For a cut, `whole` is the whole log: where it starts to record hooks is not the cut's to say."""
    runs = hook_runs(raw)
    logged = hooks_logged_from(raw if whole is None else whole)
    messages = [i for i, r in enumerate(raw) if turn_message(r)]
    hooks = []
    for n, (_, _, start, end) in enumerate(runs["prompt"]):
        i = message_of(runs["prompt"], n, messages, len(raw))
        hooks.append((start, 1, {"event": "prompt", "line": None if i is None else where[i],
                                 "from": iso(start - delta), "to": iso(end - delta), "basis": "recorded"}))
    for _, _, start, end in runs["stop"]:
        hooks.append((start, 0, {"event": "stop", "from": iso(start - delta), "to": iso(end - delta),
                                 "basis": "recorded"}))
    lo, hi = FIELDS["hook_windows_ms"]["copilot"]
    ended = None
    for i, r in enumerate(raw):
        t = parse_time(r.get("timestamp"))
        if r.get("type") == "assistant.turn_end" and r.get("agentId") is None and t is not None:
            ended = t
        if i not in messages or (logged is not None and logged < i):
            continue
        # A message sent while the agent worked is delivered once that turn has ended, and Copilot runs the
        # turn-end hooks first (one can block the end): the prompt hook did not start before the turn's end.
        start = max(t + ms(lo), ended) if ended is not None and ended <= t else t + ms(lo)
        hooks.append((start, 1, {"event": "prompt", "line": where[i], "from": iso(start - delta),
                                 "to": iso(max(start, t + ms(hi)) - delta), "basis": "assumed"}))
        limit = next((k for k in messages if k > i), len(raw))
        ends = [parse_time(x.get("timestamp")) for x in raw[i + 1:limit]
                if x.get("type") == "assistant.turn_end" and x.get("agentId") is None]
        ends = [x for x in ends if x is not None]
        # The log can start to record hooks inside this turn: then its turn end is one of the recorded runs.
        if ends and not any(i < first < limit for first, _, _, _ in runs["stop"]):
            hooks.append((ends[-1], 0, {"event": "stop", "from": iso(ends[-1] - delta), "to": iso(ends[-1] - delta),
                                        "basis": "assumed"}))
    return in_order(hooks)


def opens_a_turn(r):
    """A main-line Claude Code user record that is not a tool's result."""
    if r.get("type") != "user" or r.get("isSidechain") is True:
        return False
    content = (r.get("message") if isinstance(r.get("message"), dict) else {}).get("content")
    if isinstance(content, list):
        return not any(isinstance(b, dict) and b.get("type") == "tool_result" for b in content)
    return isinstance(content, str)


def claude_hooks(raw, where, delta):
    """Every run of AIQ's two Claude Code hooks, as the replay sends them. The transcript never records the prompt
    hook, so each is `assumed`: one for the first record of every `promptId` (one for every record that opens a
    turn, in a transcript older than `promptId`), inside the window ../fields.json gives and before the turn's
    first reply. A turn end is `recorded` where the transcript holds Claude Code's own summary of the turn-end
    hooks, which it writes once they have run; a transcript with none gets one `assumed` at each turn's last record."""
    main = [i for i, r in enumerate(raw) if r.get("isSidechain") is not True]
    stamp = {i: parse_time(raw[i].get("timestamp")) for i in main}
    with_ids = any(isinstance(raw[i].get("promptId"), str) for i in main if raw[i].get("type") == "user")
    prompts, seen = [], set()
    for i in main:
        r = raw[i]
        if stamp[i] is None or not opens_a_turn(r):
            continue
        if with_ids:
            if not isinstance(r.get("promptId"), str) or r["promptId"] in seen:
                continue
            seen.add(r["promptId"])
        elif r.get("isMeta") is True:
            continue
        prompts.append(i)
    lo, hi = FIELDS["hook_windows_ms"]["claude"]
    hooks = []
    for i in prompts:
        t = stamp[i]
        reply = next((stamp[j] for j in main if j > i and raw[j].get("type") == "assistant" and stamp[j] is not None), None)
        start = t + ms(lo)
        end = max(start, min(t + ms(hi), reply) if reply is not None else t + ms(hi))
        hooks.append((start, 1, {"event": "prompt", "line": where[i], "from": iso(start - delta),
                                 "to": iso(end - delta), "basis": "assumed"}))
    summaries = [i for i in main if raw[i].get("type") == "system" and raw[i].get("subtype") == "stop_hook_summary"
                 and stamp[i] is not None]
    if summaries:
        for i in summaries:
            earlier = [stamp[j] for j in main if j < i and stamp[j] is not None and stamp[j] <= stamp[i]]
            start = earlier[-1] if earlier else stamp[i]
            hooks.append((start, 0, {"event": "stop", "from": iso(start - delta), "to": iso(stamp[i] - delta),
                                     "basis": "recorded"}))
    else:
        for n, i in enumerate(prompts):
            limit = prompts[n + 1] if n + 1 < len(prompts) else len(raw)
            later = [stamp[j] for j in main if i < j < limit and stamp[j] is not None]
            if later:
                hooks.append((later[-1], 0, {"event": "stop", "from": iso(later[-1] - delta),
                                             "to": iso(later[-1] - delta), "basis": "assumed"}))
    return in_order(hooks)


# ---- clean one session ------------------------------------------------------------------------------------------


def read_lines(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        return [line.rstrip("\r\n") for line in f if line.strip()]


def client_name(folder):
    """`client_name` from a session's workspace.yaml, when it is one of the public names."""
    try:
        with open(os.path.join(folder, "workspace.yaml"), encoding="utf-8", errors="replace") as f:
            head = f.read(8192)
    except OSError:
        return None
    for line in head.splitlines():
        if line.startswith("client_name:"):
            value = line[len("client_name:"):].strip().strip("\"'")
            if value:
                return value if value in FIELDS["client_names"] else OTHER
    return None


def dump(records):
    return "".join(json.dumps(r, separators=(",", ":"), ensure_ascii=False) + "\n" for r in records)


def first_word(records, path, words):
    """The first kept value of a version or word field, for the manifest."""
    for r in records:
        v = r
        for key in path.split("."):
            v = v.get(key) if isinstance(v, dict) else None
        if isinstance(v, str) and (v in words if words else VERSION.match(v)):
            return v
    return None


LOG_NAME = {"copilot": "events.jsonl", "claude": "transcript.jsonl"}
SOURCES = ("recorded", "written by hand")


def write(path, text):
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def write_recording(target, tool, records, about):
    """The cleaned log and what is known about it, in one folder. `turns` and `hooks` are one object a line, so a
    change to a recording reads as changed lines."""
    os.makedirs(target, exist_ok=True)
    write(os.path.join(target, LOG_NAME[tool]), dump(records))
    lists = {k: about.pop(k) for k in ("turns", "hooks")}
    text = json.dumps(about, indent=1)[:-2]
    for key, rows in lists.items():
        body = ",\n".join("  " + json.dumps(r, separators=(", ", ": ")) for r in rows)
        text += f',\n "{key}": [\n{body}\n ]' if rows else f',\n "{key}": []'
    write(os.path.join(target, "recording.json"), text + "\n}\n")
    return about | lists


def same_answers(whole, shown):
    """True when every turn a cut shows is still whose it is in the whole log. A cut can leave out the record that
    says who wrote a turn: a turn-end hook's words, which a later message repeats."""
    places = range(len(whole))
    answers = {t["line"]: t for t in copilot_turns(whole, places)}
    return all(answers[t["line"]] == t for t in copilot_turns(shown, places))


def clean_copilot(folder, out, name, by_hand=False, keep=None, before_aiq=False):
    """One Copilot session as a recording; with `keep` (first raw record, the one after the last: `window`), a cut
    of it. `part` in recording.json then says which records of how many the cut shows. `before_aiq`: every turn it
    shows was written before AIQ stored its first prompt on that computer (survey.py's `record` asks a copy of the
    store). No hook of AIQ's ran for those turns, so recording.json says `before_aiq` and holds no hook run, not even
    an assumed one; a log that records a run of either hook AIQ installs there is refused."""
    lines = read_lines(os.path.join(folder, "events.jsonl"))
    cleaner = Cleaner("copilot")
    records, where, raw = cleaner.clean(lines, keep)
    if not same_answers(cleaner.whole, raw):
        raise ValueError("the cut leaves out the record that says who wrote one of its turns: widen the window")
    hooks = copilot_hooks(raw, where, cleaner.delta, cleaner.whole)
    if before_aiq and any(h["basis"] == "recorded" for h in hooks):
        raise ValueError("the log records a run of a hook AIQ installs before AIQ stored its first prompt")
    client = client_name(folder)
    target = os.path.join(out, "copilot", name)
    about = {
        "tool": "copilot",
        "surface": "vscode" if (client or "").startswith("vscode") else "copilot-cli",
        "client": client,
        "tool_version": first_word(records, "data.copilotVersion", None),
        "source": SOURCES[by_hand],
        "turns": copilot_turns(raw, where),
        "hooks": [] if before_aiq else hooks,
    }
    if before_aiq:
        about["before_aiq"] = True
    if keep is not None:
        about["part"] = {"from": keep[0] + 1, "to": keep[1], "of": len(lines)}
    about = write_recording(target, "copilot", records, about)
    if client is not None:
        write(os.path.join(target, "workspace.yaml"), f"client_name: {client}\n")
    return about


def clean_claude(path, out, name, by_hand=False):
    cleaner = Cleaner("claude")
    records, where, raw = cleaner.clean(read_lines(path))
    entrypoints = next(row["words"] for row in FIELDS["claude"] if row["path"] == "entrypoint")
    return write_recording(os.path.join(out, "claude", name), "claude", records, {
        "tool": "claude",
        "surface": "claude-code",
        "client": first_word(records, "entrypoint", entrypoints),
        "tool_version": first_word(records, "version", None),
        "source": SOURCES[by_hand],
        "turns": claude_turns(raw, where),
        "hooks": claude_hooks(raw, where, cleaner.delta),
    })


# ---- check: a cleaned tree holds nothing but what the cleaning may write ---------------------------------------


def text_tokens():
    """Every piece a cleaned text can be made of. A text passes only when it is these pieces end to end."""
    names = "|".join(re.escape(c) for c in FIELDS["commands"] + ["other"])
    blocks = "|".join(FIELDS["app_blocks"] + ["other_block"])
    envelopes = "|".join(re.escape(o.strip("< ")) for o in OPENINGS["envelopes"] if not o.startswith("<wake"))
    ends = "|".join(FIELDS["goal_ends"])
    attrs = []
    for name, spec in FIELDS["wake_attributes"].items():
        if isinstance(spec, list):
            values = "|".join(spec + ["other"])
        else:
            values = {"message id": r"cmsg_fake_\d+|other", "id": r"id-\d+", "time": r"[0-9T:.Z-]+|other"}.get(
                spec, "person")
        attrs.append(rf'{re.escape(name)}="(?:{values})"')
    # The tool's own wording first: a piece is taken where it first fits, and `\n` alone would split "\nUser request:".
    pieces = [re.escape(o) for o in OPENINGS["tool"]]
    pieces += [re.escape(part) for mode in OPENINGS["modes"] for part in mode]
    pieces += [
        r"<text \d+>", r"<text>", r"<turn-end hook text \d+>", r"&lt;text \d+&gt;", r"&lt;text&gt;",
        r"\[Message from 00000000-0000-4000-8000-\d{12}\]",
        rf"</?(?:{blocks})>",
        r'<wake reason="other">', r"</wake>", r"</message>", rf"<message(?: (?:{'|'.join(attrs)}))*>",
        rf"</?(?:{envelopes})>",
        rf"<command-name>/(?:{names})</command-name>", rf"<command-message>(?:{names})</command-message>",
        r"</?command-args>", rf"/goal (?:{ends})(?![A-Za-z])", rf"/(?:{names})(?![A-Za-z0-9_:-])", rf"(?:{ends})(?=</command-args>)",
        r"\.+", r"\n", r" ",
    ]
    return [re.compile(p) for p in pieces]


TEXT_TOKENS = text_tokens()


def text_ok(s):
    at = 0
    while at < len(s):
        for token in TEXT_TOKENS:
            m = token.match(s, at)
            if m and m.end() > at:
                at = m.end()
                break
        else:
            return False
    return True


def value_ok(kind, words, v):
    """True when `v` is a value the cleaning writes for a field of this kind."""
    if kind == "arguments":
        if v == "<text>":
            return True
        if isinstance(v, str):
            try:
                v = json.loads(v)
            except ValueError:
                return False
        return isinstance(v, dict) and all(
            (k == "command" and x == "<command>") or (k in PATH_KEYS and re.fullmatch(r"<path \d+>", str(x)))
            for k, x in v.items())
    if kind == "hook_output":
        if isinstance(v, dict):
            return all((k in FIELDS["hook_output_keys"] or re.fullmatch(r"k\d+", k)) and value_ok(kind, words, x)
                       for k, x in v.items())
        if isinstance(v, list):
            return all(value_ok(kind, words, x) for x in v)
        if isinstance(v, str):
            return v in FIELDS["hook_output_words"] or v == "<short>" or text_ok(v)
        return v is None or isinstance(v, (bool, int, float))
    if v is None:
        return True
    if kind == "word":
        return v == OTHER or v in words
    if kind == "text":
        return (isinstance(v, str) and text_ok(v)) or v == {}
    if kind == "id":
        return isinstance(v, str) and re.fullmatch(r"id-\d+", v) is not None
    if kind == "time":
        return (isinstance(v, int) and not isinstance(v, bool)) or (isinstance(v, str) and TS.match(v) is not None)
    if kind == "flag":
        return isinstance(v, bool)
    if kind == "version":
        return v == OTHER or (isinstance(v, str) and VERSION.match(v) is not None)
    if kind == "folder":
        return isinstance(v, str) and re.fullmatch(r"C:\\work\\folder-\d+", v) is not None
    if kind == "exit":
        return isinstance(v, str) and re.fullmatch(r"<text>( exit code -?\d+)?", v) is not None
    return False


def check_value(node, v, path, problems):
    if node.kind in ("arguments", "hook_output", "exit"):
        if not value_ok(node.kind, node.words, v):
            problems.append(f"{path}: not a value the cleaning writes for `{node.kind}`")
    elif isinstance(v, dict):
        for key, x in v.items():
            if key in node.children:
                check_value(node.children[key], x, f"{path}.{key}" if path else key, problems)
            elif not (path == "" and key in ("bytes", "records") and isinstance(x, int)):
                problems.append(f"{path or 'the record'}: holds a field ../fields.json does not declare")
    elif isinstance(v, list):
        if node.elem is None:
            problems.append(f"{path}: a list where ../fields.json declares none")
        else:
            for x in v:
                check_value(node.elem, x, path + "[]", problems)
    elif node.kind is None:
        problems.append(f"{path}: a value where ../fields.json declares only fields below it")
    elif not value_ok(node.kind, node.words, v):
        problems.append(f"{path}: not a value the cleaning writes for `{node.kind}`")


def check_file(tool, path):
    """Problems in one cleaned log, as `file:line: field: what`. The value itself is never printed."""
    root, problems = tree(FIELDS[tool]), []
    for n, line in enumerate(read_lines(path), 1):
        found = []
        try:
            record = json.loads(line)
        except ValueError:
            record = None
        if not isinstance(record, dict):
            found.append("not a JSON object")
        else:
            check_value(root, record, "", found)
        problems += [f"{path}:{n}: {p}" for p in found]
    return problems


def check_about(tool, path, lines):
    """Problems in one recording.json: every value must be a word from a list here, a line number or a time."""
    try:
        with open(path, encoding="utf-8") as f:
            about = json.load(f)
    except ValueError:
        return [f"{path}: not JSON"]
    if not isinstance(about, dict):
        return [f"{path}: not a JSON object"]
    word = lambda row: next(r["words"] for r in FIELDS[tool] if r["path"] == row)
    clients = FIELDS["client_names"] if tool == "copilot" else word("entrypoint")
    surfaces = ("copilot-cli", "vscode") if tool == "copilot" else ("claude-code",)
    reasons = FIELDS["reasons"][tool]
    line = lambda v: isinstance(v, int) and not isinstance(v, bool) and 1 <= v <= lines
    time = lambda v: isinstance(v, str) and TS.match(v) is not None
    rules = {
        "tool": lambda v: v == tool,
        "surface": lambda v: v in surfaces,
        "client": lambda v: v is None or v == OTHER or v in clients,
        "tool_version": lambda v: v is None or (isinstance(v, str) and VERSION.match(v) is not None),
        "source": lambda v: v in SOURCES,
        "turns": lambda v: isinstance(v, list) and all(
            isinstance(t, dict) and set(t) - {"mode"} == {"line", "who", "why"} and line(t["line"])
            and t["who"] in reasons and t["why"] in reasons[t["who"]] and t.get("mode", "plan") in FIELDS["modes"]
            for t in v),
        "hooks": lambda v: isinstance(v, list) and all(
            isinstance(h, dict) and h.get("event") in ("prompt", "stop")
            and set(h) == {"event", "from", "to", "basis"} | ({"line"} if h["event"] == "prompt" else set())
            and (h["event"] == "stop" or h["line"] is None or line(h["line"]))
            and time(h["from"]) and time(h["to"]) and h["basis"] in ("recorded", "assumed") for h in v),
    }
    problems = [f"{path}: {key}: not a value the cleaning writes" for key, ok in rules.items()
                if key not in about or not ok(about[key])]
    # A cut says which of the session's records it shows: three counts.
    count = lambda v: isinstance(v, int) and not isinstance(v, bool) and v >= 1
    part = about.get("part")
    if "part" in about and not (tool == "copilot" and isinstance(part, dict) and set(part) == {"from", "to", "of"}
                                and all(count(v) for v in part.values()) and part["from"] <= part["to"] <= part["of"]):
        problems.append(f"{path}: part: not a value the cleaning writes")
    # A recording of turns written before AIQ stored its first prompt: no hook of AIQ's ran for them.
    if "before_aiq" in about and not (tool == "copilot" and about["before_aiq"] is True and about.get("hooks") == []
                                      and about.get("source") == "recorded"):
        problems.append(f"{path}: before_aiq: not a value the cleaning writes")
    if set(about) - set(rules) - {"part", "before_aiq"}:
        problems.append(f"{path}: holds a field the cleaning does not write")
    return problems


def check_tree(folder):
    """Problems in a tree of recordings, and how many files were read. A recording is a folder
    `<tool>/<name>/` with the cleaned log, recording.json and, for Copilot, workspace.yaml: nothing else."""
    problems, files = [], 0
    for tool in ("copilot", "claude"):
        top = os.path.join(folder, tool)
        for name in sorted(os.listdir(top)) if os.path.isdir(top) else []:
            home = os.path.join(top, name)
            if not os.path.isdir(home) or not re.fullmatch(r"[a-z0-9-]{1,64}", name):
                problems.append(f"{tool}/<name>: every recording is a folder named in small letters, digits and `-`")
                continue
            lines = 0
            for item in sorted(os.listdir(home)):
                path = os.path.join(home, item)
                files += 1
                if item == LOG_NAME[tool] and os.path.isfile(path):
                    problems += check_file(tool, path)
                    lines = len(read_lines(path))
                elif item == "workspace.yaml" and tool == "copilot" and os.path.isfile(path):
                    with open(path, encoding="utf-8") as f:
                        text = f.read()
                    if text not in [f"client_name: {c}\n" for c in FIELDS["client_names"] + [OTHER]]:
                        problems.append(f"{path}: more than one public `client_name` line")
                elif item != "recording.json" or not os.path.isfile(path):
                    problems.append(f"{home}: a file the cleaning does not write")
            for needed in (LOG_NAME[tool], "recording.json"):
                if not os.path.isfile(os.path.join(home, needed)):
                    problems.append(f"{home}: no {needed}")
            if os.path.isfile(os.path.join(home, "recording.json")):
                problems += check_about(tool, os.path.join(home, "recording.json"), lines)
    return problems, files


def main(argv):
    by_hand = argv[-1:] == ["--by-hand"]
    if by_hand:
        argv = argv[:-1]
    if len(argv) == 6 and argv[1] == "clean" and argv[2] in ("copilot", "claude"):
        about = (clean_copilot if argv[2] == "copilot" else clean_claude)(argv[3], argv[4], argv[5], by_hand)
        people = sum(t["who"] == "person" for t in about["turns"])
        print(f"{argv[2]}/{argv[5]}: {len(about['turns'])} turns, {people} a person's, {len(about['hooks'])} hook runs")
        return 0
    if len(argv) == 3 and argv[1] == "check":
        problems, files = check_tree(argv[2])
        for p in problems:
            print(p)
        print(f"{files} files read, {len(problems)} problems")
        return 1 if problems else 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
