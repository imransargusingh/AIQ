#!/usr/bin/env python3
"""The survey's own tests: what it counts, that it prints no value of a log, and what `record` picks.

Every text, id, folder and unknown word of the sessions below carries the mark PRIVATE (see test_capture.py).
"""
import contextlib
import io
import json
import os
import sqlite3
import tempfile
import unittest

import capture
import survey
from test_capture import P, at, claude_session, copilot_session, line, long_session, message

LONG = f"{P} " + "please go through every service and make each retry use the same helper " * 3


def write_session(top, name, records, client="github/cli"):
    folder = os.path.join(top, name)
    os.makedirs(folder)
    capture.write(os.path.join(folder, "events.jsonl"), "".join(line(r) + "\n" for r in records))
    capture.write(os.path.join(folder, "workspace.yaml"), f"id: {name}\nclient_name: {client}\n")
    return folder


def hook(kind, start, end, n, **more):
    return [{"type": "hook.start", "timestamp": start, "data": {"hookInvocationId": f"{P}-{n}", "hookType": kind} | more},
            {"type": "hook.end", "timestamp": end, "data": {"hookInvocationId": f"{P}-{n}", "hookType": kind, "output": {}}}]


def turn_end(when):
    return {"type": "assistant.turn_end", "timestamp": when, "data": {}}


def said(run, *args):
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        code = run(*args)
    return code, out.getvalue()


def counts_of(records, **more):
    with tempfile.TemporaryDirectory() as top:
        counts, shapes = survey.survey_session(write_session(top, "s-1", records), **more)
    return counts, shapes


def with_store(records, prompts, copied_after_ms):
    """The session's counts beside a store that holds `prompts`: (ms after the session's first second, AIQ's
    version, and the mode AIQ kept when it kept one), copied `copied_after_ms` after that second."""
    first = round(capture.parse_time(at(1)).timestamp() * 1000)
    with tempfile.TemporaryDirectory() as top:
        folder = write_session(top, "s-1", records)
        store = sqlite3.connect(os.path.join(top, "aiq.db"))
        store.execute("CREATE TABLE event (kind TEXT, surface_session_id TEXT, ts_utc_ms INTEGER, collector_version TEXT, "
                      "payload_meta TEXT)")
        store.executemany("INSERT INTO event VALUES ('prompt', 's-1', ?, ?, ?)", [
            (first + ms, v, json.dumps({"chars": 9, "mode": mode[0] if mode else None})) for ms, v, *mode in prompts])
        reach = (min((first + ms for ms, *_ in prompts), default=0), first + copied_after_ms)
        counts, _ = survey.survey_session(folder, store, reach)
        store.close()
    return counts


class Survey(unittest.TestCase):
    def test_the_report_prints_no_value_of_a_log(self):
        with tempfile.TemporaryDirectory() as top:
            write_session(top, f"{P}-session-1", copilot_session(), client=f"{P}-client")
            state = os.path.join(top, "state.json")
            code, text = said(survey.survey, top, state, 36_500, 100, None)
            self.assertEqual((code, text), (0, "1 sessions read, 0 still to read: done\n"))
            code, text = said(survey.report, state)
        self.assertEqual(code, 0)
        self.assertNotIn(P, text)
        self.assertNotIn("2026-11-20", text)
        # The public words are there, and a word no list holds is only counted.
        self.assertIn("client another word", text)
        self.assertIn("delivery queued", text)
        self.assertIn("source another word", text)
        self.assertIn("session | Copilot 1.0.121", text)

    def test_a_long_message_just_after_a_turn_end_is_one_rule_fast_leaves_out(self):
        records = [
            *hook("userPromptSubmitted", at(1), at(1, 40), 1), message(at(1, 50), f"{P} start", delivery="idle"),
            turn_end(at(30)), *hook("agentStop", at(30, 5), at(30, 50), 2),
            # Sent while the agent worked, delivered when the turn ended: long, not pasted, 0.2 s after the turn end.
            *hook("userPromptSubmitted", at(30, 200), at(30, 240), 3), message(at(30, 250), LONG, delivery="queued"),
            turn_end(at(60)), *hook("agentStop", at(60, 5), at(60, 50), 4),
            # The same words pasted, and the same words half a minute later: both kept.
            *hook("userPromptSubmitted", at(61), at(61, 40), 5), message(at(61, 50), LONG + "\n\n\n", delivery="idle"),
            turn_end(at(90)), *hook("agentStop", at(90, 5), at(90, 50), 6),
            *hook("userPromptSubmitted", at(120), at(120, 40), 7), message(at(120, 50), LONG, delivery="idle"),
        ]
        counts, shapes = counts_of(records)
        self.assertEqual(counts["person | delivery queued | rule FAST would leave it out | both hooks recorded"], 1)
        self.assertEqual(counts["person | delivery idle | rule FAST keeps it | both hooks recorded"], 2)
        self.assertEqual(counts["person | delivery idle | rule FAST keeps it | no turn end before it"], 1)
        self.assertIn("a person's turn rule FAST leaves out: queued", shapes)
        self.assertEqual(counts["person | delivery queued | 150 characters or more | prompt hook under 1 s after the turn-end hook"], 1)
        self.assertEqual(counts["person | delivery queued | 150 characters or more | not pasted | after the turn end under 1 s"], 1)
        self.assertEqual(counts["person | delivery idle | 150 characters or more | pasted | after the turn end under 5 s"], 1)

    def test_with_no_hook_records_the_turn_ends_own_record_gives_the_time(self):
        records = [message(at(1), f"{P} start", delivery="idle"), turn_end(at(30)),
                   message(at(30, 60), LONG, delivery="queued"), turn_end(at(60)), message(at(200), LONG, delivery="idle")]
        counts, shapes = counts_of(records)
        self.assertEqual(counts["person | delivery queued | rule FAST would leave it out | from the turn end's record"], 1)
        self.assertEqual(counts["person | delivery idle | rule FAST keeps it | from the turn end's record"], 2)
        self.assertIn("hooks not recorded", shapes)

    def test_a_hooks_text_decides_the_length_when_the_log_keeps_it(self):
        fleet = "You are now in fleet mode. " + "x" * 200 + "\nUser request: go"
        records = [turn_end(at(1)), *hook("agentStop", at(1, 5), at(1, 50), 1),
                   *hook("userPromptSubmitted", at(2), at(2, 40), 2, input={"prompt": fleet}),
                   message(at(2, 50), "/fleet go", delivery="idle", transformedContent=fleet)]
        counts, _ = counts_of(records)
        self.assertEqual(counts["person | delivery idle | rule FAST would leave it out | both hooks recorded"], 1)
        self.assertEqual(counts["person | the log keeps the hook's text"], 1)

    def test_the_store_says_which_messages_aiq_kept(self):
        records = [message(at(1), f"{P} one", delivery="idle"), turn_end(at(30)), message(at(100), f"{P} two", delivery="idle")]
        counts = with_store(records, [(-40, "0.1.68")], 3_600_000)
        kept = "in AIQ's store | AIQ before rule FAST | a person's: idle | delivery idle | rule FAST keeps it | "
        self.assertEqual((counts[kept + "stored"], counts[kept + "not stored"]), (1, 1))

    def test_the_store_is_asked_at_the_hooks_time_and_names_the_rule_its_aiq_had(self):
        # Sent while the agent worked: the hook ran when it was sent, the log wrote the message 20 s later, 0.2 s
        # after the turn end. AIQ stored it at the hook's time.
        records = [
            *hook("userPromptSubmitted", at(1), at(1, 40), 1), message(at(1, 50), f"{P} start", delivery="idle"),
            *hook("userPromptSubmitted", at(10), at(10, 40), 2), turn_end(at(30)),
            *hook("agentStop", at(30, 5), at(30, 50), 3), message(at(30, 250), LONG, delivery="queued"),
            turn_end(at(60)), *hook("agentStop", at(60, 5), at(60, 50), 4),
            *hook("userPromptSubmitted", at(63), at(63, 40), 5), message(at(63, 50), LONG, delivery="idle"),
            turn_end(at(190)), *hook("agentStop", at(190, 5), at(190, 50), 6),
            *hook("userPromptSubmitted", at(198), at(198, 40), 7), message(at(198, 50), LONG, delivery="idle"),
        ]
        counts = with_store(records, [(0, "0.1.79"), (10_000, "0.1.79"), (198_000, "0.1.80")], 3_600_000)
        head = "in AIQ's store | AIQ with rule FAST at "
        self.assertEqual(counts[head + "5 s | a person's: queued | delivery queued | rule FAST keeps it | stored"], 1)
        self.assertEqual(counts[head + "5 s | a person's: idle | delivery idle | rule FAST would leave it out at 5 s | not stored"], 1)
        self.assertEqual(counts[head + "15 s | a person's: idle | delivery idle | rule FAST would leave it out at 15 s only | stored"], 1)

    def test_a_session_aiq_stored_nothing_of_is_counted_apart(self):
        counts = with_store([message(at(1), f"{P} one", delivery="idle")], [], 3_600_000)
        self.assertEqual(counts["in AIQ's store | no prompt of the session is stored | client github/cli | "
                                "a person's: idle | delivery idle | rule FAST keeps it"], 1)

    def test_the_shapes_name_what_only_a_real_log_shows(self):
        reason = f"{P} this turn made edits and the ledger holds nothing from them"
        stop = hook("agentStop", at(30, 5), at(30, 50), 3)
        stop[1]["data"]["output"] = {"decision": "block", "reason": reason}
        records = [
            # A prompt hook with no message (a command the tool answered itself), then a message with no hook.
            *hook("userPromptSubmitted", at(1), at(1, 40), 1), {"type": "session.info", "timestamp": at(1, 500), "data": {}},
            *hook("userPromptSubmitted", at(2), at(2, 40), 2), message(at(2, 50), f"{P} start", delivery="idle"),
            turn_end(at(30)), *stop,
            # The turn-end hook's own words, sent 6 s after it ended.
            *hook("userPromptSubmitted", at(36), at(36, 40), 4), message(at(36, 50), reason, delivery="queued"),
            turn_end(at(60)), *hook("agentStop", at(60, 5), at(60, 50), 5),
            # Long, pasted, 2 s after the turn end.
            *hook("userPromptSubmitted", at(62), at(62, 40), 6), message(at(62, 50), LONG + "\n\n\n", delivery="idle"),
            turn_end(at(90)), message(at(200), f"{P} and one more", delivery="idle"),
        ]
        counts, shapes = counts_of(records)
        for shape in ("a prompt hook with no message after it", "a person's turn with no prompt hook record",
                      "a person's long pasted turn just after a turn end",
                      "a turn-end hook's message over 5 s after the hook"):
            self.assertIn(shape, shapes)
        self.assertEqual(counts["session | under 100 kB"], 1)
        self.assertEqual(counts["tool | turn-end hook's message under 15 s after the hook's end"], 1)

    def test_a_turn_before_the_logs_first_hook_record_is_not_one_whose_hook_is_missing(self):
        records = [
            message(at(1), f"{P} one", delivery="idle"), turn_end(at(10)),                              # 0
            # The log's first hook record is another hook's: from here on a turn with no prompt hook had none.
            *hook("sessionStart", at(20), at(20, 40), 1),                                               # 2
            message(at(30), f"{P} two", delivery="idle"), turn_end(at(40)),                             # 4
            *hook("userPromptSubmitted", at(50), at(50, 40), 2), message(at(50, 50), f"{P} three", delivery="idle"),   # 8
            turn_end(at(60)), message(at(70), f"{P} four", delivery="idle"),                            # 10
        ]
        counts, shapes = counts_of(records)
        self.assertEqual(counts["person | delivery idle | written before the log's first hook record"], 1)
        self.assertEqual(counts["person | delivery idle | no prompt hook record before it | no prompt hook ran yet"], 1)
        self.assertEqual(counts["person | delivery idle | no prompt hook record before it | prompt hooks ran earlier"], 1)
        self.assertEqual(counts["person | delivery idle | rule FAST keeps it | from the turn end's record"], 1,
                         "the first turn alone is timed from the turn end's record")
        with tempfile.TemporaryDirectory() as top:
            folder = write_session(top, "s-1", records)
            raw = capture.parse(capture.read_lines(os.path.join(folder, "events.jsonl")))
        where = survey.survey_records(raw, 0, "github/cli")[1]
        self.assertEqual((where["hooks not recorded"], where["hooks recorded"]), ([0], [4, 8, 10]))
        self.assertEqual(where["a person's turn with no prompt hook record"], [4, 10])
        self.assertEqual(shapes, sorted(where))
        self.assertEqual(counts["no prompt hook | Copilot another word | no store asked | turn-end hook did not run for the "
                                "turn | hooks before it: sessionStart"], 1)
        self.assertEqual(counts["no prompt hook | Copilot another word | no store asked | turn-end hook did not run for the "
                                "turn | hooks before it: sessionStart, userPromptSubmitted"], 1)
        # Beside the store: the turn before the log's first hook record is asked about apart, and a turn with no
        # prompt hook says whether AIQ had stored a prompt by then.
        counts = with_store(records, [(50_000, "0.1.80")], 3_600_000)
        head = "in AIQ's store | AIQ with rule FAST at 15 s | a person's turn "
        self.assertEqual(counts[head + "before the log's first hook record | not stored"], 1)
        self.assertEqual(counts[head + "with no prompt hook record | not stored"], 2)
        tail = " | turn-end hook did not run for the turn | hooks before it: sessionStart"
        self.assertEqual(counts["no prompt hook | Copilot another word | before AIQ's first stored prompt" + tail], 1)
        self.assertEqual(counts["no prompt hook | Copilot another word | after AIQ's first stored prompt" + tail +
                                ", userPromptSubmitted"], 1)

    def test_a_turn_with_no_prompt_hook_says_whether_its_turn_end_hook_ran(self):
        inside = [r | {"agentId": f"{P}-agent"} for r in hook("postToolUse", at(1), at(1, 40), 1)]
        records = [
            # A sub-agent's hook is a hook record too: the log was recording hooks by then.
            *inside, message(at(2), f"{P} one", delivery="idle"), turn_end(at(10)), *hook(f"{P}Hook", at(11), at(11, 40), 2),
            message(at(20), f"{P} two", delivery="idle"), turn_end(at(30)), *hook("agentStop", at(30, 5), at(30, 50), 3),
        ]
        counts, _ = counts_of(records)
        head = "no prompt hook | Copilot another word | no store asked | turn-end hook "
        self.assertEqual(counts[head + "did not run for the turn | hooks before it: postToolUse"], 1,
                         "the turn-end hook of the turn after it is not this turn's")
        self.assertEqual(counts[head + "ran for the turn | hooks before it: another word, postToolUse"], 1)

    def test_a_session_with_nothing_stored_says_whether_its_prompt_hooks_ran_and_when(self):
        records = [message(at(1), f"{P} one", delivery="idle"), turn_end(at(10)),
                   *hook("userPromptSubmitted", at(20), at(20, 40), 1), message(at(20, 50), f"{P} two", delivery="idle")]
        with tempfile.TemporaryDirectory() as top:
            folder = write_session(top, "s-1", records)
            store = sqlite3.connect(os.path.join(top, "aiq.db"))
            store.execute("CREATE TABLE event (kind TEXT, surface_session_id TEXT, ts_utc_ms INTEGER, collector_version TEXT, "
                          "payload_meta TEXT)")
            first = round(capture.parse_time(at(1)).timestamp() * 1000)
            counts, _ = survey.survey_session(folder, store, (first + 15_000, first + 3_600_000))
            store.close()
        head = "in AIQ's store | no prompt of the session is stored | "
        self.assertEqual(counts[head + "no prompt hook ran | before AIQ's first stored prompt"], 1)
        self.assertEqual(counts[head + "a prompt hook ran | after AIQ's first stored prompt"], 1)

    def test_a_hooks_text_that_ends_the_text_the_model_got_is_named(self):
        nudge = f"{P} you are not done"
        records = [*hook("userPromptSubmitted", at(1), at(1, 40), 1, input={"prompt": nudge}),
                   message(at(1, 50), "", delivery="idle", source="autopilot", transformedContent=f"<when>{P}</when>\n{nudge}")]
        counts, _ = counts_of(records)
        self.assertEqual(counts["hook's text | a tool's: source | the end of the text the model got"], 1)

    def test_a_plan_mode_turn_says_where_its_wrapper_is_and_what_aiq_kept(self):
        wrapped = "[[PLAN]] I want to create an implementation plan. " + f"{P} rules\nMy request: {P} do it"
        records = [
            *hook("userPromptSubmitted", at(1), at(1, 40), 1, input={"prompt": wrapped}),
            message(at(1, 50), f"{P} do it", delivery="idle", agentMode="plan", transformedContent=f"<when>{P}</when>\n{wrapped}"),
            turn_end(at(30)), *hook("agentStop", at(30, 5), at(30, 50), 2),
            *hook("userPromptSubmitted", at(60), at(60, 40), 3, input={"prompt": f"{P} then this"}),
            message(at(60, 50), f"{P} then this", delivery="idle", agentMode="plan", transformedContent=f"{P} other"),
            turn_end(at(90)), message(at(100), f"{P} last", delivery="idle", agentMode="plan"),
        ]
        counts = with_store(records, [(0, "0.1.80", "plan"), (59_000, "0.1.80")], 3_600_000)
        self.assertEqual(counts["person | mode plan | the hook's text starts with a mode's wrapper"], 1)
        self.assertEqual(counts["person | mode plan | the hook's text holds no mode's wrapper"], 1)
        self.assertEqual(counts["person | mode plan | the hook's text is not kept"], 1)
        self.assertEqual(counts["person | mode plan | the text the model got holds a mode's wrapper after other text"], 1)
        self.assertEqual(counts["person | mode plan | the text the model got holds no mode's wrapper"], 2)
        self.assertEqual(counts["hook's text | a person's: idle | the end of the text the model got"], 1)
        self.assertEqual(counts["hook's text | a person's: idle | the person's own text"], 1)
        head = "in AIQ's store | AIQ with rule FAST at 15 s | a person's turn in plan mode | "
        self.assertEqual((counts[head + "stored with mode plan"], counts[head + "stored with mode none"],
                          counts[head + "not stored"]), (1, 1, 1))

    def test_a_message_after_the_store_copy_was_made_is_not_asked_about(self):
        records = [message(at(1), f"{P} one", delivery="idle"), message(at(100), f"{P} two", delivery="idle")]
        counts = with_store(records, [(0, "0.1.80")], 1_000)
        self.assertEqual(sum(n for label, n in counts.items() if label.startswith("in AIQ's store")), 1)

    def test_the_survey_stops_at_its_time_and_reads_an_unchanged_session_once(self):
        with tempfile.TemporaryDirectory() as top:
            sessions = os.path.join(top, "sessions")
            for n in (1, 2):
                write_session(sessions, f"s-{n}", [message(at(n), f"{P} hello", delivery="idle")])
            state = os.path.join(top, "state.json")
            self.assertEqual(said(survey.survey, sessions, state, 36_500, -1, None)[1], "0 sessions read, 2 still to read: run again\n")
            self.assertEqual(said(survey.survey, sessions, state, 36_500, 100, None)[1], "2 sessions read, 0 still to read: done\n")
            before = os.stat(state).st_mtime_ns
            os.remove(os.path.join(sessions, "s-1", "events.jsonl"))
            # An unchanged session is not opened again, and one whose log is gone is passed over.
            self.assertEqual(said(survey.survey, sessions, state, 36_500, 100, None)[1], "2 sessions read, 0 still to read: done\n")
            self.assertGreaterEqual(os.stat(state).st_mtime_ns, before)
            self.assertEqual(said(survey.survey, sessions, state, 0, 100, None)[1], "2 sessions read, 0 still to read: done\n")

    def recorded(self, sessions, most=12, max_lines=400, first_prompt=None):
        """What `record` prints and writes for these sessions: its exit code, its words, and each recording.json.
        `first_prompt`: the time of the first prompt in a copy of AIQ's store that `record` is given."""
        with tempfile.TemporaryDirectory() as top:
            folder, out = os.path.join(top, "sessions"), os.path.join(top, "out")
            for name, (records, client) in sessions.items():
                write_session(folder, name, records, client)
            state, store = os.path.join(top, "state.json"), None
            said(survey.survey, folder, state, 36_500, 100, None)
            if first_prompt is not None:
                store = os.path.join(top, "aiq.db")
                db = sqlite3.connect(store)
                db.execute("CREATE TABLE event (kind TEXT, surface_session_id TEXT, ts_utc_ms INTEGER)")
                db.execute("INSERT INTO event VALUES ('prompt', 'another', ?)",
                           (round(capture.parse_time(first_prompt).timestamp() * 1000),))
                db.commit()
                db.close()
            code, text = said(survey.record, state, folder, out, most, max_lines, 100, store)
            about = {}
            for base, _, files in os.walk(out):
                for name in files:
                    with open(os.path.join(base, name), encoding="utf-8") as f:
                        body = f.read()
                    self.assertNotIn(P, body, name)
                    if name == "recording.json":
                        about[os.path.basename(base)] = json.loads(body)
        self.assertNotIn(P, text)
        return code, text, about

    def test_record_writes_a_cut_for_each_shape_until_every_shape_is_in_one(self):
        code, text, about = self.recorded({
            f"{P}-long": (long_session(), "github/cli"),
            f"{P}-short": ([message(at(1), f"{P} hello", delivery="idle")], "vscode"),
            f"{P}-same": ([message(at(1), f"{P} hello", delivery="idle"), turn_end(at(9))], "vscode"),
        })
        self.assertEqual(code, 0, text)
        self.assertEqual(text.splitlines(), [
            # The shape one session holds, first by name. Its message follows a turn that a turn-end hook's words
            # opened, so the cut starts a turn earlier, where the hook says them.
            "copilot/real-1: 27 lines, 4 turns, 3 a person's, 6 hook runs; adds a person's turn rule FAST leaves out: "
            "queued, a person's turn: idle, a person's turn: queued, a person's turn: steering, a tool's turn: "
            "turn-end hook, client github/cli, hooks recorded, turn-end hook with a long text",
            "copilot/real-2: 17 lines, 2 turns, 2 a person's, 4 hook runs; adds a person's turn with no prompt hook "
            "record, a prompt hook with no message after it",
            # The smaller of the two sessions of the other client. The one that adds nothing is not written.
            "copilot/real-3: 1 lines, 1 turns, 1 a person's, 1 hook runs; adds client vscode, hooks not recorded",
            "9 files there, 0 problems, 0 shapes still to look at: done"])
        self.assertEqual([about[name].get("part") for name in ("real-1", "real-2", "real-3")],
                         [{"from": 15, "to": 54, "of": 70}, {"from": 44, "to": 66, "of": 70}, {"from": 1, "to": 1, "of": 1}])
        self.assertEqual({a["source"] for a in about.values()}, {"recorded"})

    def test_record_takes_the_shortest_cut_that_shows_the_shape(self):
        rounds = [turn_end(at(20 + n)) for n in range(30)]
        session = [
            message(at(1), f"{P} one", delivery="idle"), message(at(5), f"{P} and this", delivery="steering"), *rounds,
            message(at(100), f"{P} two", delivery="idle"), message(at(105), f"{P} and that", delivery="steering"),
            turn_end(at(110)), message(at(200), f"{P} three", delivery="idle"),
        ]
        code, text, about = self.recorded({"s-1": (session, "github/cli")})
        self.assertEqual(code, 0, text)
        # A person opened each of the three turns. A cut around the first or the second holds the first turn's 30
        # turn ends; the cut around the third holds the second turn and the third, and is the one written.
        self.assertEqual(text, "copilot/real-1: 5 lines, 3 turns, 3 a person's, 3 hook runs; adds a person's turn: idle, "
                               "a person's turn: steering, client github/cli, hooks not recorded\n"
                               "3 files there, 0 problems, 0 shapes still to look at: done\n")
        self.assertEqual(about["real-1"]["part"], {"from": 33, "to": 36, "of": 36})

    def test_record_takes_a_cut_whose_hooks_the_log_records_before_a_shorter_one_with_assumed_hooks(self):
        bare = [message(at(1), f"{P} one", delivery="idle"), turn_end(at(9)),
                message(at(9, 200), f"{P} and then", delivery="queued"), turn_end(at(20))]
        logged = [
            *hook("userPromptSubmitted", at(1), at(1, 40), 1), message(at(1, 50), f"{P} one", delivery="idle"),
            turn_end(at(9)), *hook("agentStop", at(9, 5), at(9, 50), 2),
            *hook("userPromptSubmitted", at(9, 200), at(9, 240), 3), message(at(9, 250), f"{P} and then", delivery="queued"),
            turn_end(at(20)), *hook("agentStop", at(20, 5), at(20, 50), 4),
        ]
        code, text, about = self.recorded({"s-1": (bare, "github/cli"), "s-2": (logged, "github/cli")})
        self.assertEqual(code, 0, text)
        self.assertEqual(text.splitlines(), [
            "copilot/real-1: 3 lines, 1 turns, 1 a person's, 2 hook runs; adds a person's turn: idle, client github/cli, "
            "hooks not recorded",
            "copilot/real-2: 7 lines, 1 turns, 1 a person's, 2 hook runs; adds hooks recorded",
            # The smaller session shows the queued message in 4 lines, with hooks that are assumed. The larger one's
            # log says when the hooks ran, and is the one written.
            "copilot/real-3: 12 lines, 2 turns, 2 a person's, 4 hook runs; adds a person's turn: queued",
            "9 files there, 0 problems, 0 shapes still to look at: done"])
        self.assertEqual({h["basis"] for h in about["real-3"]["hooks"]}, {"recorded"})
        self.assertEqual({h["basis"] for h in about["real-1"]["hooks"]}, {"assumed"})

    def test_record_opens_only_a_few_more_sessions_for_a_cut_with_no_assumed_hook(self):
        bare = lambda n: [message(at(1), f"{P} one", delivery="idle"), *[turn_end(at(2 + k)) for k in range(n)]]
        sessions = {f"s-{n}": (bare(n), "github/cli") for n in range(1, 8)}
        opened = []
        cuts_of = survey.cuts_of
        survey.cuts_of = lambda folder, shape, max_lines, first: opened.append((shape, os.path.basename(folder))) or cuts_of(
            folder, shape, max_lines, first)
        try:
            code, text, about = self.recorded(sessions)
        finally:
            survey.cuts_of = cuts_of
        self.assertEqual((code, sorted(about)), (0, ["real-1"]), text)
        # Every session holds the same shapes with assumed hooks: the smallest is written after MORE others were opened.
        self.assertEqual(opened, [("a person's turn: idle", f"s-{n}") for n in range(1, survey.MORE + 2)])
        self.assertEqual(about["real-1"]["part"], {"from": 1, "to": 2, "of": 2})

    def test_record_takes_a_cut_from_after_aiqs_first_stored_prompt_before_a_smaller_one_from_before(self):
        early = [message(at(1), f"{P} one", delivery="idle"), turn_end(at(9))]
        later = [message(at(200), f"{P} one", delivery="idle"), turn_end(at(209)), turn_end(at(219))]
        code, text, about = self.recorded({"s-1": (early, "github/cli"), "s-2": (later, "github/cli")},
                                          first_prompt=at(100))
        self.assertEqual(code, 0, text)
        # Both show the same shapes. Only the larger one's turn reached AIQ's hooks, and it is the one written.
        self.assertEqual(sorted(about), ["real-1"], text)
        self.assertEqual(about["real-1"]["part"], {"from": 1, "to": 3, "of": 3})
        self.assertNotIn("before_aiq", about["real-1"])
        self.assertEqual({h["basis"] for h in about["real-1"]["hooks"]}, {"assumed"})

    def test_record_writes_a_cut_from_before_aiqs_first_stored_prompt_when_no_other_shows_the_shape(self):
        early = [message(at(1), f"{P} one", delivery="idle"), turn_end(at(9))]
        code, text, about = self.recorded({"s-1": (early, "github/cli")}, first_prompt=at(100))
        self.assertEqual(code, 0, text)
        self.assertEqual(text.splitlines(), [
            "copilot/real-1: 2 lines, 1 turns, 1 a person's, 0 hook runs, before AIQ; adds a person's turn: idle, "
            "client github/cli, hooks not recorded",
            "3 files there, 0 problems, 0 shapes still to look at: done"])
        self.assertEqual((about["real-1"]["before_aiq"], about["real-1"]["hooks"]), (True, []),
                         "no hook of AIQ's ran before it stored anything: none is assumed")

    def test_record_takes_no_cut_with_turns_on_both_sides_of_aiqs_first_stored_prompt(self):
        session = [message(at(1), f"{P} one", delivery="idle"), turn_end(at(9)),
                   message(at(200), f"{P} and then", delivery="queued"), turn_end(at(209))]
        code, text, about = self.recorded({"s-1": (session, "github/cli")}, first_prompt=at(100))
        self.assertEqual(code, 0, text)
        # The queued message's cut starts a turn earlier, before AIQ stored anything: it is not taken. The idle
        # message's own turn is a cut wholly before.
        self.assertIn("no cut of 400 lines or fewer on one side of AIQ's first stored prompt shows: "
                      "a person's turn: queued\n", text)
        self.assertEqual([(name, a.get("before_aiq"), len(a["turns"])) for name, a in sorted(about.items())],
                         [("real-1", True, 1)])
        # With no copy of the store, record cannot tell, and takes the cut.
        code, text, about = self.recorded({"s-1": (session, "github/cli")})
        self.assertEqual([(name, a.get("before_aiq"), len(a["turns"])) for name, a in sorted(about.items())],
                         [("real-1", None, 1), ("real-2", None, 2)], text)

    def test_record_says_which_shape_no_cut_of_the_length_shows(self):
        code, text, about = self.recorded({"s-1": (long_session(), "github/cli"),
                                           "s-2": ([message(at(1), f"{P} hello", delivery="idle")], "vscode")}, max_lines=16)
        self.assertEqual(code, 0, text)
        self.assertIn("no cut of 16 lines or fewer shows: a person's turn: queued\n", text)
        self.assertIn("no cut of 16 lines or fewer shows: a person's turn with no prompt hook record\n", text)
        self.assertEqual(sorted(about), ["real-1", "real-2"], "a shorter cut of the long session, and the short one")
        self.assertIn("6 files there, 0 problems, 0 shapes still to look at: done", text)

    def test_record_stops_at_the_number_of_cuts_it_may_write(self):
        code, text, about = self.recorded({"s-1": (long_session(), "github/cli"),
                                           "s-2": ([message(at(1), f"{P} hello", delivery="idle")], "vscode")}, most=1)
        self.assertEqual((code, sorted(about)), (0, ["real-1"]))
        self.assertIn("not recorded, 1 cuts are written: client vscode\n", text)

    def test_record_stops_at_its_time_and_goes_on_where_it_stopped(self):
        with tempfile.TemporaryDirectory() as top:
            folder, out = os.path.join(top, "sessions"), os.path.join(top, "out")
            write_session(folder, "s-1", long_session())
            state = os.path.join(top, "state.json")
            said(survey.survey, folder, state, 36_500, 100, None)
            code, text = said(survey.record, state, folder, out, 12, 400, -1)
            self.assertEqual((code, text), (0, "0 files there, 0 problems, 10 shapes still to look at: run again\n"))
            code, text = said(survey.record, state, folder, out, 12, 400, 100)
            self.assertEqual(text.count("copilot/real-"), 2, text)
            self.assertIn("6 files there, 0 problems, 0 shapes still to look at: done\n", text)
            written = sorted(os.listdir(os.path.join(out, "copilot")))
            # A third run has nothing left to look at, and writes nothing.
            self.assertEqual(said(survey.record, state, folder, out, 12, 400, 100),
                             (0, "6 files there, 0 problems, 0 shapes still to look at: done\n"))
            self.assertEqual(sorted(os.listdir(os.path.join(out, "copilot"))), written)

    def test_record_passes_over_a_session_whose_log_is_gone(self):
        with tempfile.TemporaryDirectory() as top:
            folder, out = os.path.join(top, "sessions"), os.path.join(top, "out")
            write_session(folder, "s-1", [message(at(1), f"{P} hello", delivery="idle")])
            state = os.path.join(top, "state.json")
            said(survey.survey, folder, state, 36_500, 100, None)
            os.remove(os.path.join(folder, "s-1", "events.jsonl"))
            code, text = said(survey.record, state, folder, out, 12, 400, 100)
        self.assertEqual(code, 0)
        self.assertIn("no cut of 400 lines or fewer shows: client github/cli\n", text)
        self.assertIn("0 files there, 0 problems, 0 shapes still to look at: done", text)


SESSION = f"{P}-session"


def write_transcript(top, records, name=SESSION, project=f"C--{P}-repo"):
    folder = os.path.join(top, project)
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, f"{name}.jsonl")
    capture.write(path, "".join(line(r) + "\n" for r in records))
    return path


def typed(seconds, text, prompt_id=None, **more):
    """A record Claude Code writes for a typed turn, on the terminal."""
    r = {"type": "user", "timestamp": at(seconds), "sessionId": SESSION, "cwd": f"C:\\{P}\\repo", "version": "2.1.316",
         "entrypoint": "cli", "message": {"role": "user", "content": text}}
    return r | ({"promptId": prompt_id} if prompt_id else {}) | more


def queued(seconds, text, enqueued=True, **attachment):
    """A message sent while the agent worked: queued, then handed to the running turn (with `attachment`'s fields
    on the record Claude Code writes for it)."""
    put = [{"type": "queue-operation", "operation": "enqueue", "timestamp": at(seconds - 10), "sessionId": SESSION,
            "content": text}] if enqueued else []
    return put + [{"type": "attachment", "timestamp": at(seconds), "sessionId": SESSION, "version": "2.1.337",
                   "attachment": {"type": "queued_command", "prompt": text} | attachment},
                  {"type": "queue-operation", "operation": "remove", "timestamp": at(seconds), "sessionId": SESSION}]


def wake(text, msg_id):
    """A project message as Claude Code is handed it in a Remote Control session."""
    return (f'<wake reason="mention">\n  <message trigger="true" from="human" author-id="{P}" id="{msg_id}">{text}'
            f"</message>\n</wake>")


def ms_of(seconds, ms=0):
    return round(capture.parse_time(at(seconds, ms)).timestamp() * 1000)


def claude_store(path, prompts, stops=(), aside=None, rules=(), settings=()):
    """A store shaped like AIQ's, holding Claude Code prompts as (seconds, ms, prompt id, computer) and stops as
    (seconds, computer); computer None is this one. `settings`: setting changes as (seconds, key, value)."""
    db = sqlite3.connect(path)
    db.execute("CREATE TABLE setting_change (key TEXT, value TEXT, utc_ms INTEGER)")
    db.executemany("INSERT INTO setting_change VALUES (?, ?, ?)",
                   [(key, value, ms_of(s)) for s, key, value in settings])
    db.execute("CREATE TABLE event (event_id TEXT, surface TEXT, surface_session_id TEXT, kind TEXT, "
               "ts_utc_ms INTEGER, prompt_id TEXT, collector_version TEXT, computer TEXT)")
    db.execute("CREATE TABLE set_aside_session (surface TEXT, surface_session_id TEXT, folder TEXT, reason TEXT, "
               "utc_ms INTEGER, computer TEXT)")
    db.execute("CREATE TABLE folder_rule (rule_id INTEGER PRIMARY KEY AUTOINCREMENT, folder TEXT, action TEXT, "
               "reason TEXT, source TEXT, utc_ms INTEGER)")
    db.executemany("INSERT INTO event VALUES (?, 'claude-code', ?, 'prompt', ?, ?, '0.1.85', ?)", [
        (f"p{n}", SESSION, ms_of(s, ms), pid, computer) for n, (s, ms, pid, computer) in enumerate(prompts)])
    db.executemany("INSERT INTO event VALUES (?, 'claude-code', ?, 'stop', ?, NULL, '0.1.85', ?)", [
        (f"s{n}", SESSION, ms_of(s), computer) for n, (s, computer) in enumerate(stops)])
    if aside:
        db.execute("INSERT INTO set_aside_session VALUES ('claude-code', ?, 'x', ?, 0, NULL)", (SESSION, aside))
    db.executemany("INSERT INTO folder_rule (folder, action, reason, source, utc_ms) "
                   "VALUES (?, ?, 'person', 'person', 0)", rules)
    db.commit()
    db.close()


class ClaudeSurvey(unittest.TestCase):
    maxDiff = None

    def claude_counts(self, records, prompts=None, **store):
        with tempfile.TemporaryDirectory() as top:
            path = write_transcript(top, records)
            if prompts is None:
                return survey.survey_claude_session(path)[0]
            claude_store(os.path.join(top, "aiq.db"), prompts, **store)
            return survey.survey_claude_session(path, survey.ClaudeStore(os.path.join(top, "aiq.db")))[0]

    def test_the_report_prints_no_value_of_a_transcript(self):
        with tempfile.TemporaryDirectory() as top:
            projects = os.path.join(top, "projects")
            write_transcript(projects, claude_session())
            write_transcript(projects, [typed(1, f"{P} hello", f"{P}-p")], name=f"{P}-session-2",
                             project=f"C--{P}-repo-2")
            os.makedirs(os.path.join(projects, f"C--{P}-repo", SESSION, "subagents"))
            state = os.path.join(top, "state.json")
            self.assertEqual(said(survey.survey_claude, projects, state, 36_500, 100, None),
                             (0, "2 transcripts read, 0 still to read: done\n"))
            code, text = said(survey.report, state)
        self.assertEqual(code, 0)
        self.assertNotIn(P, text)
        self.assertNotIn("2026-11-20", text)
        self.assertNotIn("316", text)
        # The public words are there, and a word no list holds is only counted.
        self.assertIn("claude session | entrypoint claude-desktop | Projects marker in the head | has turn of a person",
                      text)
        self.assertIn("claude turn | a tool's: origin | turnOrigin peer | origin another word/projects-relay", text)
        self.assertIn("record rule own | parts with an image", text)

    def test_each_turn_says_who_wrote_it_and_what_the_core_makes_of_its_record(self):
        image = [{"type": "text", "text": f"{P} look"}, {"type": "image", "source": {"data": P}}]
        records = [
            typed(1, f"{P} fix the login test", "p1", turnOrigin="human", origin={"kind": "human"}),
            {"type": "assistant", "timestamp": at(2), "sessionId": SESSION,
             "message": {"role": "assistant", "content": []}},
            typed(3, [{"type": "tool_result", "tool_use_id": P, "content": P}], "p1"),
            typed(4, f"{P} and the signup one", "p1", turnOrigin="human"),
            {"type": "system", "subtype": "stop_hook_summary", "timestamp": at(5), "sessionId": SESSION},
            # An older Claude Code: no origin on the record, so the core takes it for the person's outside a Projects
            # session, and never takes a record of parts at all.
            typed(10, f"{P} now the docs"),
            typed(20, image),
            *queued(40, f"{P} and keep the old names"),
            typed(50, "<command-name>/goal</command-name>\n<command-args>the build passes</command-args>", "p3",
                  turnOrigin="human"),
            typed(60, f"<task-notification>{P}</task-notification>", "p4", turnOrigin="task_notification",
                  origin={"kind": "task-notification"}),
            {"type": f"{P}-kind", "timestamp": at(61), "sessionId": f"{P}-another"},
            # A shell line the person typed after `!`, and a tag no list holds.
            typed(65, f"<bash-input>ls {P}</bash-input>", "p6", turnOrigin="human"),
            typed(70, f"<{P}-tag>{P}</{P}-tag>", "p7", turnOrigin="human"),
        ]
        self.assertEqual(self.claude_counts(records), {
            "claude session | entrypoint cli | no Projects marker | has turn of a person": 1,
            "claude session | Claude Code 2.1.3xx": 1,
            "claude session | under 100 kB": 1,
            "claude record | user": 9,
            "claude record | assistant": 1,
            "claude record | system": 1,
            "claude record | system stop_hook_summary": 1,
            "claude record | attachment": 1,
            "claude record | queue-operation": 2,
            "claude record | queue enqueue": 1,
            "claude record | queue remove": 1,
            "claude record | another word": 1,
            "claude record | written under another session's id": 1,
            "claude queued | text | plain text | commandMode none": 1,
            "claude queued | Claude Code 2.1.3xx | origin none/none | no projectsUserTurn | not meta | no time of "
            "its own": 1,
            "claude queued | an enqueue record with the same words under 15 s before": 1,
            "claude queued | the core's rule: the person's: no origin, outside a Projects session": 1,
            "claude turn | a person's: text | turnOrigin human | origin human/none | record rule own | text": 1,
            "claude turn | a person's: text | turnOrigin human | origin none/none | record rule own | text": 1,
            "claude turn | a person's: unmarked | turnOrigin none | origin none/none | record rule own, no origin | "
            "text": 1,
            "claude turn | a person's: unmarked | turnOrigin none | origin none/none | record rule not read | "
            "parts with an image": 1,
            "claude turn | a person's: text | turnOrigin human | origin none/none | record rule own | text | "
            "slash command goal": 1,
            "claude turn | a person's turn in mode goal": 1,
            "claude turn | a tool's: origin | turnOrigin task_notification | origin task-notification/none | "
            "record rule other | text | opens with tag task-notification": 1,
            "claude turn | a person's: text | turnOrigin human | origin none/none | record rule own | text | "
            "opens with tag bash-input": 1,
            "claude turn | a person's: text | turnOrigin human | origin none/none | record rule own | text | "
            "opens with tag another word": 1,
            "claude turn | no promptId": 2,
            "claude turn | a later typed record of a prompt id already seen": 1,
        })

    def test_the_store_says_which_turns_aiq_stored_by_prompt_id_or_by_time(self):
        records = [
            typed(1, f"{P} before AIQ", "p0", turnOrigin="human"),
            typed(10, f"{P} one", "p1", turnOrigin="human"),
            typed(40, f"{P} two", "p2", turnOrigin="human"),
            typed(50, f"{P} three", "p3", turnOrigin="human"),
            typed(100, f"<task-notification>{P}</task-notification>", "p4", turnOrigin="task_notification"),
            *queued(130, f"{P} and keep the old names"),
            typed(200, f"{P} after the copy", "p5", turnOrigin="human"),
        ]
        counts = self.claude_counts(records, [
            (10, 300, "p1", None),          # the hook's prompt id is the record's
            (40, 500, "", None),            # no prompt id: the newest record before it, not the one before AIQ
            (50, 400, "p3", "devbox"),      # synced from another computer: not this computer's prompt
            (100, 200, "p4", None),         # a tool's turn AIQ stored
            (120, 100, "", None),           # the queued message, stored when it was typed
            (150, 0, "zz", None),           # a prompt no record explains
        ], stops=[(160, None)])
        store = {label: n for label, n in counts.items() if label.startswith("in AIQ's store")}
        start = "in AIQ's store | a person's: text | entrypoint cli | no Projects marker | "
        self.assertEqual(store, {
            start + "before AIQ's first Claude Code event": 1,
            start + "stored, same prompt id": 1,
            start + "stored, matched by time": 1,
            start + "not stored": 1,
            start + "after the store's last event": 1,
            "in AIQ's store | a tool's: origin | entrypoint cli | no Projects marker | stored, same prompt id": 1,
            "in AIQ's store | stored, same prompt id | under 1 s after its record": 2,
            "in AIQ's store | stored, matched by time | under 1 s after its record": 1,
            "in AIQ's store | a tool's turn stored | origin | turnOrigin task_notification | AIQ 0.1.85": 1,
            "in AIQ's store | a person's turn not stored | AIQ 0.1.85 | session has stored prompts | folder no rule | "
            "record rule own": 1,
            "in AIQ's store | a person's turn not stored | AIQ not paused then": 1,
            "in AIQ's store | a message sent while the agent works | plain text | stored, matched by time": 1,
            "in AIQ's store | a message sent while the agent works, after AIQ | the core's rule: the person's: no "
            "origin, outside a Projects session | stored, matched by time": 1,
            survey.NOT_EXPLAINED: 1,
        })

    def test_a_message_sent_while_the_agent_works_with_no_stored_prompt_is_counted_as_not_stored(self):
        records = [typed(10, f"{P} one", "p1", turnOrigin="human"), *queued(40, f"{P} and the docs")]
        counts = self.claude_counts(records, [(10, 300, "p1", None)], stops=[(100, None)])
        self.assertEqual(counts["in AIQ's store | a message sent while the agent works | plain text | not stored"], 1)
        self.assertNotIn(survey.NOT_EXPLAINED, counts)

    def test_each_message_sent_while_the_agent_works_says_who_sent_it_and_what_the_core_makes_of_it(self):
        human = {"origin": {"kind": "human"}, "projectsUserTurn": True}
        records = [
            # The Projects marker the core reads in the head: the desktop app's own first turn.
            {"type": "user", "timestamp": at(1), "sessionId": SESSION, "entrypoint": "claude-desktop",
             "turnOrigin": "system", "isMeta": True, "message": {"role": "user", "content": P}},
            typed(5, wake(f"{P} fix it", "cmsg_1"), "p1", turnOrigin="human", entrypoint="claude-desktop", **human),
            *queued(30, wake(f"{P} and the docs", "cmsg_2"), timestamp=at(25), **human),
            *queued(40, f'<coordinator-relay>{P}</coordinator-relay>', origin={"kind": "peer"}),
            *queued(50, f"<task-notification>{P}</task-notification>", commandMode="task-notification",
                    origin={"kind": "task-notification"}),
            *queued(60, f"{P} no origin", enqueued=False),
            *queued(70, f"{P} a plugin's note", commandMode="prompt", isMeta=True, origin={"kind": "plugin"}),
            *queued(300, wake(f"{P} fix it", "cmsg_1"), **human),
            *queued(400, f'<wake reason="mention"><message from="system">{P}</message></wake>', **human),
        ]
        delivered = f"{survey.fnv64('cmsg_1')}.{'0' * 16}"
        counts = self.claude_counts(records, [(5, 100, "p1", None)], stops=[(500, None)],
                                    settings=[(5, "rc.delivered", delivered), (350, "paused", "true")])
        rule = "claude queued | the core's rule: "
        self.assertEqual({label: n for label, n in counts.items() if label.startswith(rule)}, {
            rule + "the person's": 2,
            rule + "not the person's: origin peer": 1,
            rule + "not a prompt: commandMode task-notification": 1,
            rule + "not the person's: no origin, in a Projects session": 1,
            rule + "not a prompt: meta": 1,
            rule + "not the person's: an envelope with no message from a person": 1,
        })
        self.assertEqual(counts["claude queued | Claude Code 2.1.3xx | origin human/none | projectsUserTurn | not meta "
                                "| its own time"], 1)
        self.assertEqual(counts["claude queued | no enqueue record with the same words"], 1)
        after = "in AIQ's store | a message sent while the agent works, after AIQ | the core's rule: "
        self.assertEqual({label: n for label, n in counts.items() if label.startswith(after)}, {
            after + "the person's | not stored | AIQ not paused then | project message not in AIQ's delivered list": 1,
            after + "not the person's: origin peer | not stored | AIQ not paused then": 1,
            after + "not a prompt: commandMode task-notification | not stored | AIQ not paused then": 1,
            after + "not the person's: no origin, in a Projects session | not stored | AIQ not paused then": 1,
            after + "not a prompt: meta | not stored | AIQ not paused then": 1,
            after + "the person's | not stored | AIQ not paused then | project message counted by AIQ before this "
                    "turn": 1,
            after + "not the person's: an envelope with no message from a person | not stored | AIQ paused then": 1,
        })

    def test_a_person_s_turn_aiq_did_not_store_says_whether_aiq_was_paused_or_had_counted_its_project_message(self):
        human = {"turnOrigin": "human", "origin": {"kind": "human"}, "projectsUserTurn": True,
                 "entrypoint": "claude-desktop"}
        records = [
            typed(5, wake(f"{P} one", "cmsg_1"), "p1", **human),
            typed(300, wake(f"{P} one", "cmsg_1"), "p2", **human),     # handed again: counted once, by design
            typed(600, wake(f"{P} two", "cmsg_3"), "p3", **human),
        ]
        # A full list: the core keeps the newest `DELIVERED_KEEP` messages, so an older one may have left it.
        full = " ".join([f"{n:016x}.{n:016x}" for n in range(survey.DELIVERED_KEEP - 1)]
                        + [f"{survey.fnv64('cmsg_1')}.{'0' * 16}"])
        counts = self.claude_counts(records, [(5, 100, "p1", None)], stops=[(700, None)],
                                    settings=[(5, "rc.delivered", full), (550, "paused", "true")])
        start = "in AIQ's store | a person's turn not stored | "
        self.assertEqual({label: n for label, n in counts.items() if label.startswith(start + "AIQ ")
                          and "paused" in label}, {
            start + "AIQ not paused then | project message counted by AIQ before this turn": 1,
            start + "AIQ paused then | project message not in AIQ's delivered list, whose list is full": 1,
        })

    def test_a_turn_aiq_did_not_store_says_how_its_session_and_folder_stand(self):
        records = [typed(10, f"{P} one", "p1"), typed(40, f"{P} two", "p2", turnOrigin="human")]
        # The person's last rule for the folder is the one that stands; the key is AIQ's (small letters, back slashes).
        folder = f"c:\\{P.lower()}\\repo"
        counts = self.claude_counts(records, [(5, 0, "", None)], stops=[(100, None)], aside="burst",
                                    rules=[(folder, "set_aside"), (folder, "include")])
        start = "in AIQ's store | a person's turn not stored | AIQ 0.1.85 | session set aside: burst | folder counted"
        self.assertEqual({label: n for label, n in counts.items() if "not stored |" in label}, {
            start + " by the person | record rule own, no origin": 1,
            start + " by the person | record rule own": 1,
            "in AIQ's store | a person's turn not stored | AIQ not paused then": 2,
        })
        self.assertEqual(counts[survey.NOT_EXPLAINED], 1)

    def test_a_projects_marker_past_the_head_the_core_reads_is_counted_apart(self):
        filler = {"type": "assistant", "timestamp": at(2), "sessionId": SESSION,
                  "message": {"role": "assistant", "content": [{"type": "text", "text": P * 400}]}}
        records = [typed(1, f"{P} one"), *[filler] * 12, typed(30, f"{P} brief", turnOrigin="peer")]
        counts = self.claude_counts(records)
        self.assertEqual(counts["claude session | entrypoint cli | Projects marker after the head only | no turn of a "
                                "person"], 1)
        # The core reads only the head, so it takes the old record for the person's; the recording does not.
        self.assertEqual(counts["claude turn | a tool's: unmarked in a project session | turnOrigin none | origin "
                                "none/none | record rule own, no origin | text"], 1)

    def test_the_claude_survey_stops_at_its_time_and_reads_an_unchanged_transcript_once(self):
        with tempfile.TemporaryDirectory() as top:
            projects = os.path.join(top, "projects")
            for n in (1, 2):
                write_transcript(projects, [typed(n, f"{P} hello")], name=f"{P}-{n}")
            state = os.path.join(top, "state.json")
            self.assertEqual(said(survey.survey_claude, projects, state, 36_500, -1, None)[1],
                             "0 transcripts read, 2 still to read: run again\n")
            self.assertEqual(said(survey.survey_claude, projects, state, 36_500, 100, None)[1],
                             "2 transcripts read, 0 still to read: done\n")
            os.remove(os.path.join(projects, f"C--{P}-repo", f"{P}-1.jsonl"))
            self.assertEqual(said(survey.survey_claude, projects, state, 36_500, 100, None)[1],
                             "2 transcripts read, 0 still to read: done\n")
            self.assertEqual(said(survey.main, ["survey.py", "claude", projects, state])[1],
                             "2 transcripts read, 0 still to read: done\n")
            self.assertEqual(said(survey.survey_claude, os.path.join(top, "none"), state, 36_500, 100, None)[1],
                             "2 transcripts read, 0 still to read: done\n")

    def test_a_transcript_too_large_to_read_whole_is_counted_not_read(self):
        with tempfile.TemporaryDirectory() as top:
            projects, state = os.path.join(top, "projects"), os.path.join(top, "state.json")
            write_transcript(projects, [typed(1, f"{P} hello " * 40)])
            limit, survey.MAX_TRANSCRIPT_BYTES = survey.MAX_TRANSCRIPT_BYTES, 100
            try:
                said(survey.survey_claude, projects, state, 36_500, 100, None)
            finally:
                survey.MAX_TRANSCRIPT_BYTES = limit
            text = said(survey.report, state)[1]
        self.assertIn("1  session that could not be read | too large to read\n", text)
        self.assertNotIn("claude turn", text)


if __name__ == "__main__":
    unittest.main()
