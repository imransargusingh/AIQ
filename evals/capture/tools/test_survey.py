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
from test_capture import P, at, copilot_session, line, message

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
    version), copied `copied_after_ms` after that second."""
    first = round(capture.parse_time(at(1)).timestamp() * 1000)
    with tempfile.TemporaryDirectory() as top:
        folder = write_session(top, "s-1", records)
        store = sqlite3.connect(os.path.join(top, "aiq.db"))
        store.execute("CREATE TABLE event (kind TEXT, surface_session_id TEXT, ts_utc_ms INTEGER, collector_version TEXT)")
        store.executemany("INSERT INTO event VALUES ('prompt', 's-1', ?, ?)", [(first + ms, v) for ms, v in prompts])
        counts, _ = survey.survey_session(folder, store, first + copied_after_ms)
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

    def test_record_cleans_the_smallest_session_that_holds_each_shape(self):
        with tempfile.TemporaryDirectory() as top:
            sessions, out = os.path.join(top, "sessions"), os.path.join(top, "out")
            write_session(sessions, f"{P}-a", copilot_session())
            write_session(sessions, f"{P}-b", [message(at(1), f"{P} hello", delivery="idle")])
            two = [message(at(1), f"{P} hello", delivery="idle"), message(at(90), f"{P} and more", delivery="idle")]
            write_session(sessions, f"{P}-c", two, client="vscode")
            write_session(sessions, f"{P}-d", [message(at(1), f"{P} hello", delivery="idle")], client="vscode")
            state = os.path.join(top, "state.json")
            said(survey.survey, sessions, state, 36_500, 100, None)
            code, text = said(survey.record, state, sessions, out, 12, 400_000)
            self.assertEqual(code, 0, text)
            self.assertNotIn(P, text)
            # The one session with the shapes no other holds, then the smaller of the two with the other client
            # (one turn, not two). The session that adds nothing is not written.
            self.assertEqual(sorted(os.listdir(os.path.join(out, "copilot"))), ["real-1", "real-2"])
            self.assertIn("copilot/real-2: 1 turns, 1 a person's, 1 hook runs; adds client vscode, hooks not recorded\n", text)
            self.assertIn("6 files written, 0 problems", text)
            for folder, _, files in os.walk(out):
                for name in files:
                    with open(os.path.join(folder, name), encoding="utf-8") as f:
                        self.assertNotIn(P, f.read(), name)
            with open(os.path.join(out, "copilot", "real-1", "recording.json"), encoding="utf-8") as f:
                self.assertEqual(json.load(f)["source"], "recorded")

    def test_record_says_which_shape_no_small_session_holds(self):
        with tempfile.TemporaryDirectory() as top:
            sessions, out = os.path.join(top, "sessions"), os.path.join(top, "out")
            write_session(sessions, "s-1", copilot_session())
            state = os.path.join(top, "state.json")
            said(survey.survey, sessions, state, 36_500, 100, None)
            code, text = said(survey.record, state, sessions, out, 12, 10)
        self.assertEqual(code, 0)
        self.assertIn("no session of 10 bytes or less holds: client github/cli (the smallest that holds it is under 100 kB)", text)
        self.assertIn("0 files written, 0 problems", text)

    def test_record_stops_at_the_number_of_sessions_it_may_write(self):
        with tempfile.TemporaryDirectory() as top:
            sessions, out = os.path.join(top, "sessions"), os.path.join(top, "out")
            write_session(sessions, "s-1", copilot_session())
            write_session(sessions, "s-2", [message(at(1), f"{P} hello", delivery="idle")], client="vscode")
            state = os.path.join(top, "state.json")
            said(survey.survey, sessions, state, 36_500, 100, None)
            code, text = said(survey.record, state, sessions, out, 1, 400_000)
            self.assertEqual((code, os.listdir(os.path.join(out, "copilot"))), (0, ["real-1"]))
        self.assertIn("not recorded, 1 sessions are written: client vscode (the smallest that holds it is under 100 kB)", text)


if __name__ == "__main__":
    unittest.main()
