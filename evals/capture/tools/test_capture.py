#!/usr/bin/env python3
"""The cleaning tool's own tests: what it keeps, what it never keeps, and that `check` sees a value it may not write.

Every text, id, folder and unknown word below carries the mark PRIVATE. No cleaned output may hold it.
"""
import json
import os
import random
import tempfile
import unittest

import capture

P = "PRIVATE"
HOOK_WORDS = f"{P}: this turn made edits and the ledger has nothing from them. Record the premise."


def line(record):
    return json.dumps(record)


def message(at, content, **data):
    return {"type": "user.message", "timestamp": at, "id": f"{P}-id", "data": {"content": content, **data}}


def at(seconds, ms=0):
    return f"2026-11-20T10:{seconds // 60:02d}:{seconds % 60:02d}.{ms:03d}Z"


def copilot_session():
    """A Copilot session in the shapes `copilot_log.rs` records: memory before the person's message, an autopilot
    turn, a mode's wrapper, a turn-end hook that sends the next turn, steering, a sub-agent."""
    fleet = f"You are now in fleet mode. {P} instructions for the fleet.\nUser request: {P} ship the fix"
    return [
        {"type": "session.start", "timestamp": at(0), "data": {
            "sessionId": f"{P}-session", "startTime": at(0), "copilotVersion": "1.0.121",
            "context": {"cwd": f"C:\\{P}\\repo", "branch": f"{P}-branch"}, "selectedModel": f"{P}-model"}},
        {"type": "hook.start", "timestamp": at(10), "data": {
            "hookInvocationId": f"{P}-h1", "hookType": "userPromptSubmitted", "input": {"prompt": fleet, "cwd": f"C:\\{P}"}}},
        {"type": "hook.end", "timestamp": at(10, 40), "data": {
            "hookInvocationId": f"{P}-h1", "hookType": "userPromptSubmitted", "success": True, "output": {}}},
        message(at(10, 50), "", source="memory", transformedContent=f"{P} stored memories"),
        message(at(10, 52), f"{P} ship the fix", delivery="idle", agentMode="plan", transformedContent=fleet,
                attachments=[{"type": "file", "path": f"C:\\{P}\\a.rs"}]),
        {"type": "assistant.message", "timestamp": at(11), "data": {"content": f"{P} reply " * 50}},
        {"type": "assistant.message_delta", "timestamp": at(12), "data": {"deltaContent": f"{P} more"}},
        {"type": "tool.execution_start", "timestamp": at(13), "data": {
            "toolCallId": f"{P}-call", "toolName": "powershell", "arguments": json.dumps({"command": f"cargo test {P}"})}},
        {"type": "tool.execution_complete", "timestamp": at(14), "data": {
            "toolCallId": f"{P}-call", "success": True,
            "result": {"content": f"{P} output\n<shellId: 3 completed with exit code 1>"}}},
        {"type": "tool.execution_start", "timestamp": at(15), "data": {
            "toolCallId": f"{P}-call2", "toolName": f"{P}_mcp_tool", "arguments": {"path": f"C:\\{P}\\a.rs", "query": P}}},
        message(at(16), f"{P} also the tests", delivery="steering"),
        {"type": "subagent.started", "timestamp": at(17), "agentId": f"{P}-agent", "data": {}},
        message(at(17, 5), f"{P} brief", delivery="idle") | {"agentId": f"{P}-agent"},
        {"type": "assistant.turn_end", "timestamp": at(20), "data": {"turnId": f"{P}-turn"}},
        {"type": "hook.start", "timestamp": at(20, 5), "data": {"hookInvocationId": f"{P}-h2", "hookType": "agentStop"}},
        {"type": "hook.end", "timestamp": at(26), "data": {
            "hookInvocationId": f"{P}-h2", "hookType": "agentStop", "success": True,
            "output": {"decision": "block", "reason": HOOK_WORDS, f"{P}Key": f"{P} tiny"}}},
        message(at(26, 30), HOOK_WORDS, delivery="queued"),
        message(at(40), "", source="autopilot", isAutopilotContinuation=True, delivery="idle"),
        message(at(50), f"{P} why does it say: {HOOK_WORDS}", delivery="idle", source=f"{P}-source"),
        message(at(55), f"[Scheduled prompt #3]\n{P} continue the plan", delivery="idle"),
        message(at(58), "   ", delivery="idle"),
        message(at(59), f"/fleet {P} do it all", delivery="idle", agentMode=f"{P}-mode"),
    ]


def claude_session():
    wake = (f'<wake reason="{P}"><thread ts="{P}"><message trigger="true" from="human" trust="principal" '
            f'author-id="user_{P}" author="{P} Name" id="cmsg_{P}1" sent-at="2026-11-20T10:00:05Z">'
            f"{P} fix the &lt;login&gt; test</message></thread></wake>")
    base = {"sessionId": f"{P}-session", "cwd": f"C:\\{P}\\repo", "version": "2.1.316", "entrypoint": "claude-desktop",
            "gitBranch": f"{P}-branch", "userType": "external", "uuid": f"{P}-uuid"}
    return [
        base | {"type": "queue-operation", "operation": "enqueue", "timestamp": at(0), "content": f"{P} queued"},
        base | {"type": "user", "isMeta": True, "turnOrigin": "system", "timestamp": at(0, 2), "promptId": f"{P}-p0",
                "message": {"role": "user", "content": f"{P} caveat"}},
        base | {"type": "user", "turnOrigin": "human", "origin": {"kind": "human"}, "projectsUserTurn": True,
                "timestamp": at(5), "promptId": f"{P}-p1", "message": {"role": "user", "content": wake}},
        base | {"type": "assistant", "timestamp": at(6), "message": {"role": "assistant", "content": [
            {"type": "text", "text": f"{P} reply"},
            {"type": "tool_use", "id": f"toolu_{P}", "name": "Bash", "input": {"command": f"ls {P}", "description": P}},
            {"type": "tool_use", "id": f"toolu_{P}2", "name": f"mcp__{P}__tool", "input": {"file_path": f"C:\\{P}\\x"}}]}},
        base | {"type": "user", "timestamp": at(7), "promptId": f"{P}-p1", "toolUseResult": {"stdout": f"{P} out"}, "message": {
            "role": "user", "content": [{"type": "tool_result", "tool_use_id": f"toolu_{P}", "is_error": True,
                                        "content": f"{P} failed"}]}},
        base | {"type": "system", "subtype": "stop_hook_summary", "timestamp": at(8), "hookInfos": [{"command": f"{P} cmd"}]},
        base | {"type": "user", "turnOrigin": "peer", "origin": {"kind": f"{P}-kind", "subkind": "projects-relay"},
                "timestamp": at(20), "promptId": f"{P}-p2",
                "message": {"role": "user", "content": f"<coordinator-relay>{P} brief</coordinator-relay>"}},
        base | {"type": "user", "turnOrigin": "human", "origin": {"kind": "human"}, "timestamp": at(30), "promptId": f"{P}-p3",
                "message": {"role": "user", "content": [{"type": "text", "text": f"{P} look at this"},
                                                        {"type": "image", "source": {"data": f"{P}base64"}}]}},
        base | {"type": "user", "isCompactSummary": True, "timestamp": at(40),
                "message": {"role": "user", "content": f"{P} This session is being continued"}},
        base | {"type": "user", "isSidechain": True, "turnOrigin": None, "timestamp": at(41),
                "message": {"role": "user", "content": f"{P} sub-agent brief"}},
        base | {"type": "user", "turnOrigin": "human", "origin": {"kind": "human"}, "timestamp": at(50), "promptId": f"{P}-p4",
                "message": {"role": "user", "content": f"<command-name>/goal</command-name>\n<command-message>goal</command-message>"
                                                       f"\n<command-args>{P} the build passes</command-args>"}},
        base | {"type": "user", "turnOrigin": f"{P}_origin", "timestamp": at(55), "promptId": f"{P}-p5",
                "message": {"role": "user", "content": f"<task-notification>{P} done</task-notification>"}},
    ]


def clean(tool, records):
    cleaner = capture.Cleaner(tool)
    lines = [line(r) for r in records]
    out, where, raw = cleaner.clean(lines)
    return out, where, raw


class Cleaning(unittest.TestCase):
    def test_nothing_private_is_left_in_either_log(self):
        for tool, session in (("copilot", copilot_session()), ("claude", claude_session())):
            out, _, _ = clean(tool, session)
            text = capture.dump(out)
            self.assertNotIn(P, text, tool)
            self.assertNotIn("2026-11-20", text, f"{tool}: the real day is gone")

    def test_the_fixed_words_aiq_reads_are_kept_and_any_other_word_is_a_marker(self):
        out, _, _ = clean("copilot", copilot_session())
        messages = [r for r in out if r["type"] == "user.message"]
        data = [m["data"] for m in messages]
        self.assertEqual([d.get("delivery") for d in data],
                         [None, "idle", "steering", "idle", "queued", "idle", "idle", "idle", "idle", "idle"])
        self.assertEqual([d.get("source") for d in data if "source" in d], ["memory", "autopilot", "<other>"])
        self.assertEqual([d.get("agentMode") for d in data if "agentMode" in d], ["plan", "<other>"])
        self.assertEqual([d["isAutopilotContinuation"] for d in data if "isAutopilotContinuation" in d], [True])
        hooks = [r["data"]["hookType"] for r in out if r["type"] in ("hook.start", "hook.end")]
        self.assertEqual(hooks, ["userPromptSubmitted", "userPromptSubmitted", "agentStop", "agentStop"])
        tools = [r["data"]["toolName"] for r in out if r["type"] == "tool.execution_start"]
        self.assertEqual(tools, ["powershell", "<other>"])
        self.assertEqual(out[0]["data"]["copilotVersion"], "1.0.121")

    def test_a_blank_text_stays_blank_and_a_missing_one_stays_missing(self):
        out, _, _ = clean("copilot", copilot_session())
        contents = [r["data"]["content"] for r in out if r["type"] == "user.message"]
        self.assertEqual(contents[0], "", "the memory message has no words of its own")
        self.assertEqual(contents[8], "", "white space only is blank")
        self.assertTrue(all(c == "" or c.startswith(("<", "[", "/", "Y")) for c in contents))
        claude, _, _ = clean("claude", claude_session())
        sidechain = next(r for r in claude if r.get("isSidechain"))
        self.assertIn("turnOrigin", sidechain)
        self.assertIsNone(sidechain["turnOrigin"], "a null stays a null: AIQ reads whether the field is there")
        self.assertNotIn("origin", sidechain)

    def test_a_text_keeps_its_length_and_whether_it_was_pasted(self):
        cleaner = capture.Cleaner("copilot")
        long = f"{P} " * 60
        self.assertEqual(len(cleaner.text(long)), len(long.strip()))
        pasted = f"{P} error:\nline one\nline two\nline three"
        stand_in = cleaner.text(pasted)
        self.assertTrue(capture.pasted(stand_in))
        self.assertEqual(len(stand_in), len(pasted))
        self.assertFalse(capture.pasted(cleaner.text(f"{P} one line")))
        self.assertEqual(cleaner.text(long), cleaner.text("  " + long), "the same words, the same stand-in")
        self.assertNotEqual(cleaner.text(long), cleaner.text(long + "x"))

    def test_a_message_that_repeats_a_turn_end_hook_keeps_the_hooks_stand_in(self):
        out, _, _ = clean("copilot", copilot_session())
        reason = next(r for r in out if r["type"] == "hook.end" and r["data"]["hookType"] == "agentStop")["data"]["output"]
        self.assertEqual(reason["decision"], "block")
        self.assertEqual(reason["k1"], "<short>")
        self.assertTrue(reason["reason"].startswith("<turn-end hook text 1>"))
        self.assertEqual(len(reason["reason"]), len(HOOK_WORDS))
        contents = [r["data"]["content"] for r in out if r["type"] == "user.message"]
        self.assertEqual(contents[4], reason["reason"], "the hook's words, sent on as the next turn")
        self.assertIn(reason["reason"], contents[6], "a person quoting the hook still holds its words")
        self.assertNotEqual(contents[6], reason["reason"])

    def test_the_tools_own_openings_and_wrappers_survive_and_the_request_matches_the_log(self):
        out, _, _ = clean("copilot", copilot_session())
        messages = [r["data"] for r in out if r["type"] == "user.message"]
        hook_prompt = next(r for r in out if r["type"] == "hook.start")["data"]["input"]["prompt"]
        typed = messages[1]
        self.assertTrue(hook_prompt.startswith("You are now in fleet mode. <text>"))
        self.assertEqual(hook_prompt, typed["transformedContent"])
        self.assertTrue(hook_prompt.endswith("\nUser request: " + typed["content"]),
                        "the wrapper ends in the same stand-in the log keeps as the person's words")
        self.assertTrue(messages[7]["content"].startswith("[scheduled prompt # <text"))
        self.assertTrue(messages[9]["content"].startswith("/fleet <text"))
        app = (f"<copilot_tauri_workspace>\n{P} repo\n</copilot_tauri_workspace>\n<{P.lower()}_block>\n{P}\n</{P.lower()}_block>"
               f"\n{P} rename the branch")
        cleaner = capture.Cleaner("copilot")
        stand_in = cleaner.text(app)
        self.assertTrue(stand_in.startswith("<copilot_tauri_workspace><text>"))
        self.assertIn("</copilot_tauri_workspace><other_block><text></other_block> ", stand_in)
        self.assertTrue(stand_in.endswith(cleaner.text(f"{P} rename the branch")))
        self.assertEqual(cleaner.text("[Message from 0a1b2c3d-0000-4000-8000-00000000abcd]\n" + P)[:52],
                         "[Message from 00000000-0000-4000-8000-000000000001] ")
        self.assertEqual(cleaner.text("/goal clear"), "/goal clear")
        self.assertTrue(cleaner.text(f"/{P}cmd run").startswith("/other <text"))

    def test_a_project_envelope_keeps_what_aiq_reads_in_it(self):
        out, _, _ = clean("claude", claude_session())
        wake = next(r for r in out if r.get("projectsUserTurn"))["message"]["content"]
        self.assertTrue(wake.startswith('<wake reason="other"><text>'))
        self.assertIn('<message trigger="true" from="human" trust="principal" author-id="id-', wake)
        self.assertIn('author="person" id="cmsg_fake_1" sent-at="2026-01-01T00:00:05.000Z">&lt;text ', wake)
        self.assertTrue(wake.endswith("</message></wake>"))
        relay = next(r for r in out if r.get("turnOrigin") == "peer")
        self.assertEqual(relay["origin"], {"kind": "<other>", "subkind": "projects-relay"})
        self.assertTrue(relay["message"]["content"].startswith("<coordinator-relay><text "))
        goal = next(r for r in out if "command-name" in str(r.get("message", {}).get("content")))
        self.assertTrue(goal["message"]["content"].startswith(
            "<command-name>/goal</command-name> <command-message>goal</command-message> <command-args><text "))

    def test_tool_calls_keep_their_shape_and_no_argument(self):
        out, _, _ = clean("copilot", copilot_session())
        start, complete, other = [r["data"] for r in out if r["type"].startswith("tool.execution")]
        self.assertEqual(start["arguments"], '{"command":"<command>"}')
        self.assertEqual(complete["result"], {"content": "<text> exit code 1"})
        self.assertEqual(other["arguments"], {"path": "<path 1>"})
        self.assertEqual(start["toolCallId"], complete["toolCallId"])
        claude, _, _ = clean("claude", claude_session())
        blocks = next(r for r in claude if r["type"] == "assistant")["message"]["content"]
        self.assertEqual(blocks[1], {"type": "tool_use", "id": blocks[1]["id"], "name": "Bash", "input": {"command": "<command>"}})
        self.assertEqual(blocks[2]["name"], "<other>")
        result = next(r for r in claude if isinstance(r.get("message", {}).get("content"), list)
                      and r["message"]["content"][0]["type"] == "tool_result")["message"]["content"][0]
        self.assertEqual(result, {"type": "tool_result", "tool_use_id": blocks[1]["id"], "is_error": True})

    def test_records_aiq_does_not_read_become_one_line_with_their_size(self):
        session = copilot_session()
        out, where, _ = clean("copilot", session)
        filler = [r for r in out if r["type"] == "<other>"]
        self.assertEqual(len(filler), 1, "two assistant records in a row are one line")
        sizes = [len(line(r).encode()) for r in session[5:7]]
        self.assertEqual(filler[0], {"type": "<other>", "bytes": sizes[0] + sizes[1] + 1, "records": 2,
                                     "timestamp": "2026-01-01T00:00:12.000Z"})
        self.assertEqual(where[5], where[6])
        self.assertEqual(out[0]["timestamp"], "2026-01-01T00:00:00.000Z")
        self.assertEqual(out[0]["bytes"], len(line(session[0]).encode()))

    def test_a_line_that_is_not_json_is_kept_as_its_size_only(self):
        cleaner = capture.Cleaner("copilot")
        out, where, _ = cleaner.clean([line(copilot_session()[0]), f'{{"type":"user.message","data":{{"content":"{P}'])
        self.assertEqual(out[1]["type"], "<other>")
        self.assertNotIn(P, capture.dump(out))


class Turns(unittest.TestCase):
    def test_copilot_turns_say_who_wrote_each_main_line_message(self):
        _, where, raw = clean("copilot", copilot_session())
        turns = capture.copilot_turns(raw, where)
        self.assertEqual([(t["who"], t["why"]) for t in turns], [
            ("tool", "source"), ("person", "idle"), ("person", "steering"), ("tool", "turn-end hook"),
            ("tool", "autopilot"), ("tool", "source"), ("tool", "opening"), ("tool", "blank"), ("person", "idle")])
        self.assertEqual(len({t["line"] for t in turns}), len(turns))

    def test_a_person_who_typed_the_hooks_words_before_the_hook_ran_typed_them(self):
        session = [message(at(1), HOOK_WORDS, delivery="idle")] + copilot_session()
        _, where, raw = clean("copilot", session)
        self.assertEqual(capture.copilot_turns(raw, where)[0]["who"], "person")

    def test_claude_turns_follow_the_tools_own_origin(self):
        _, where, raw = clean("claude", claude_session())
        turns = capture.claude_turns(raw, where)
        self.assertEqual([(t["who"], t["why"]) for t in turns], [
            ("person", "text"), ("tool", "origin"), ("person", "parts"), ("tool", "summary"), ("person", "text"),
            ("tool", "origin")])
        old = [{"type": "user", "timestamp": at(1), "message": {"content": f"{P} typed in an older Claude Code"}}]
        _, where, raw = clean("claude", old)
        self.assertEqual(capture.claude_turns(raw, where)[0]["why"], "unmarked")


class Hooks(unittest.TestCase):
    """When each of AIQ's hooks ran: read from the log where it records them, else placed by the stated rule."""

    def test_copilot_hooks_the_log_records_are_taken_from_it(self):
        cleaner = capture.Cleaner("copilot")
        _, where, raw = cleaner.clean([line(r) for r in copilot_session()])
        hooks = capture.copilot_hooks(raw, where, cleaner.delta)
        typed = capture.copilot_turns(raw, where)[1]["line"]
        self.assertEqual(hooks, [
            {"event": "prompt", "line": typed, "from": "2026-01-01T00:00:10.000Z", "to": "2026-01-01T00:00:10.040Z",
             "basis": "recorded"},
            {"event": "stop", "from": "2026-01-01T00:00:20.005Z", "to": "2026-01-01T00:00:26.000Z", "basis": "recorded"},
        ], "the memory message between the hook and the person's message is not the hook's")

    def test_copilot_hooks_the_log_does_not_record_run_for_every_message_that_opens_a_turn(self):
        session = [r for r in copilot_session() if not r["type"].startswith("hook.")]
        cleaner = capture.Cleaner("copilot")
        _, where, raw = cleaner.clean([line(r) for r in session])
        hooks = capture.copilot_hooks(raw, where, cleaner.delta)
        turns = capture.copilot_turns(raw, where)
        opening = [t["line"] for t in turns if t["why"] not in ("steering",)][1:]
        self.assertEqual([h["line"] for h in hooks if h["event"] == "prompt"], opening,
                         "not the memory message, not the steering message, not the sub-agent's")
        self.assertTrue(all(h["basis"] == "assumed" for h in hooks))
        first = hooks[0]
        self.assertEqual((first["from"], first["to"]), ("2026-01-01T00:00:09.986Z", "2026-01-01T00:00:10.052Z"),
                         "66 ms before the message's stamp, to the stamp")
        stops = [h for h in hooks if h["event"] == "stop"]
        self.assertEqual([(h["from"], h["to"]) for h in stops], [("2026-01-01T00:00:20.000Z", "2026-01-01T00:00:20.000Z")])
        self.assertEqual(hooks.index(stops[0]), 1, "hooks are in the order they ran")

    def test_an_assumed_prompt_hook_never_runs_before_the_end_of_the_turn_before_it(self):
        session = [
            message(at(10), f"{P} first", delivery="idle"),
            {"type": "assistant.turn_end", "timestamp": at(20), "data": {}},
            message(at(20, 30), f"{P} sent while the agent worked", delivery="queued"),
            {"type": "assistant.turn_end", "timestamp": at(30), "agentId": f"{P}-agent", "data": {}},
            {"type": "assistant.turn_end", "timestamp": at(40), "data": {}},
            message(at(90), f"{P} later", delivery="idle"),
        ]
        cleaner = capture.Cleaner("copilot")
        _, where, raw = cleaner.clean([line(r) for r in session])
        hooks = capture.copilot_hooks(raw, where, cleaner.delta)
        self.assertEqual([(h["event"], h["from"][-10:], h["to"][-10:]) for h in hooks], [
            ("prompt", "59:59.934Z", "00:00.000Z"),
            ("stop", "00:10.000Z", "00:10.000Z"),
            ("prompt", "00:10.000Z", "00:10.030Z"),
            ("stop", "00:30.000Z", "00:30.000Z"),
            ("prompt", "01:19.934Z", "01:20.000Z"),
        ], "the queued message's hook starts at its turn's end, after that turn end's own hook; a sub-agent's end is not one")

    def test_two_commands_on_one_event_are_one_run_and_an_open_hook_ran_at_its_start(self):
        hook = lambda kind, n, when, event: {"type": f"hook.{kind}", "timestamp": when,
                                             "data": {"hookInvocationId": f"{P}-{n}", "hookType": event}}
        session = [
            hook("start", 1, at(1), "userPromptSubmitted"), hook("end", 1, at(1, 500), "userPromptSubmitted"),
            hook("start", 2, at(1, 510), "userPromptSubmitted"), hook("end", 2, at(2), "userPromptSubmitted"),
            message(at(2, 1), f"{P} first", delivery="idle"),
            hook("start", 3, at(9), "preToolUse"), hook("end", 3, at(9, 1), "preToolUse"),
            hook("start", 4, at(30), "userPromptSubmitted"), hook("end", 4, at(30, 20), "userPromptSubmitted"),
            hook("start", 5, at(40), "agentStop"),
        ]
        cleaner = capture.Cleaner("copilot")
        _, where, raw = cleaner.clean([line(r) for r in session])
        hooks = capture.copilot_hooks(raw, where, cleaner.delta)
        self.assertEqual([(h["event"], h.get("line"), h["from"][-10:], h["to"][-10:]) for h in hooks], [
            ("prompt", where[4], "00:00.000Z", "00:01.000Z"),
            ("prompt", None, "00:29.000Z", "00:29.020Z"),
            ("stop", None, "00:39.000Z", "00:39.000Z"),
        ], "a prompt hook with no message after it is kept, with no line")

    def test_claude_prompt_hooks_run_once_for_each_prompt_id_and_turn_ends_come_from_the_summary(self):
        cleaner = capture.Cleaner("claude")
        _, where, raw = cleaner.clean([line(r) for r in claude_session()])
        hooks = capture.claude_hooks(raw, where, cleaner.delta)
        prompts = [h for h in hooks if h["event"] == "prompt"]
        self.assertEqual([h["line"] for h in prompts], [where[i] for i in (1, 2, 6, 7, 10, 11)],
                         "the tool result shares its turn's id; the summary and the sub-agent's record have none")
        self.assertEqual((prompts[1]["from"], prompts[1]["to"]), ("2026-01-01T00:00:05.028Z", "2026-01-01T00:00:06.000Z"),
                         "28 ms after the record, and never after the turn's first reply")
        self.assertEqual((prompts[2]["from"], prompts[2]["to"]), ("2026-01-01T00:00:20.028Z", "2026-01-01T00:00:22.100Z"))
        stops = [h for h in hooks if h["event"] == "stop"]
        self.assertEqual(stops, [{"event": "stop", "from": "2026-01-01T00:00:07.000Z", "to": "2026-01-01T00:00:08.000Z",
                                  "basis": "recorded"}])

    def test_an_older_transcript_with_no_prompt_ids_gets_a_hook_for_every_record_that_opens_a_turn(self):
        user = lambda when, content, **more: {"type": "user", "timestamp": when, "message": {"content": content}} | more
        session = [
            user(at(1), f"{P} first"),
            {"type": "assistant", "timestamp": at(3), "message": {"content": [{"type": "text", "text": P}]}},
            user(at(4), [{"type": "tool_result", "tool_use_id": P}]),
            user(at(5), f"{P} caveat", isMeta=True),
            {"type": "assistant", "timestamp": at(9), "message": {"content": [{"type": "text", "text": P}]}},
            user(at(20), f"{P} second"),
        ]
        cleaner = capture.Cleaner("claude")
        _, where, raw = cleaner.clean([line(r) for r in session])
        hooks = capture.claude_hooks(raw, where, cleaner.delta)
        self.assertEqual([(h["event"], h.get("line"), h["basis"]) for h in hooks], [
            ("prompt", where[0], "assumed"), ("stop", None, "assumed"), ("prompt", where[5], "assumed")])
        self.assertEqual(hooks[1]["from"], "2026-01-01T00:00:08.000Z", "the turn's last record")


class Check(unittest.TestCase):
    def write(self, folder):
        copilot = os.path.join(folder, "raw")
        os.makedirs(copilot)
        with open(os.path.join(copilot, "events.jsonl"), "w", encoding="utf-8") as f:
            f.write("".join(line(r) + "\n" for r in copilot_session()))
        with open(os.path.join(copilot, "workspace.yaml"), "w", encoding="utf-8") as f:
            f.write(f"id: {P}\ncwd: C:\\{P}\nclient_name: github/cli\nname: {P}\n")
        with open(os.path.join(folder, "t.jsonl"), "w", encoding="utf-8") as f:
            f.write("".join(line(r) + "\n" for r in claude_session()))
        out = os.path.join(folder, "out")
        rows = [capture.clean_copilot(copilot, out, "one"), capture.clean_claude(os.path.join(folder, "t.jsonl"), out, "two")]
        return out, rows

    def test_a_cleaned_tree_passes_and_names_its_client_and_version(self):
        with tempfile.TemporaryDirectory() as d:
            out, rows = self.write(d)
            self.assertEqual(capture.check_tree(out), ([], 5))
            self.assertEqual((rows[0]["surface"], rows[0]["client"], rows[0]["tool_version"]),
                             ("copilot-cli", "github/cli", "1.0.121"))
            self.assertEqual((rows[1]["surface"], rows[1]["client"], rows[1]["tool_version"]),
                             ("claude-code", "claude-desktop", "2.1.316"))
            with open(os.path.join(out, "copilot", "one", "workspace.yaml"), encoding="utf-8") as f:
                self.assertEqual(f.read(), "client_name: github/cli\n")
            for base, _, names in os.walk(out):
                for name in names:
                    with open(os.path.join(base, name), encoding="utf-8") as f:
                        self.assertNotIn(P, f.read(), name)

    def test_check_sees_a_private_value_in_every_kind_of_field(self):
        """One fault at a time in a clean file: each must be reported, and the report must not print the value."""
        with tempfile.TemporaryDirectory() as d:
            out, _ = self.write(d)
            path = os.path.join(out, "copilot", "one", "events.jsonl")
            with open(path, encoding="utf-8") as f:
                good = [json.loads(x) for x in f]
            self.assertEqual(capture.check_tree(out)[0], [])
            typed = next(i for i, r in enumerate(good) if r["type"] == "user.message" and r["data"].get("delivery") == "idle")
            start = next(i for i, r in enumerate(good) if r["type"] == "tool.execution_start")
            hook = next(i for i, r in enumerate(good) if r["type"] == "hook.end" and r["data"]["output"])
            faults = [
                (typed, lambda r: r["data"].__setitem__("content", f"fix the {P} login")),
                (typed, lambda r: r["data"].__setitem__("content", r["data"]["content"] + P)),
                (typed, lambda r: r["data"].__setitem__("delivery", P)),
                (typed, lambda r: r["data"].__setitem__("attachments", [{"path": P}])),
                (typed, lambda r: r.__setitem__("timestamp", P)),
                (typed, lambda r: r.__setitem__("agentId", P)),
                (typed, lambda r: r.__setitem__(P, 1)),
                (0, lambda r: r["data"].__setitem__("copilotVersion", P)),
                (0, lambda r: r["data"]["context"].__setitem__("cwd", f"C:\\work\\{P}")),
                (start, lambda r: r["data"].__setitem__("arguments", json.dumps({"command": P}))),
                (start, lambda r: r["data"].__setitem__("arguments", json.dumps({P: "<command>"}))),
                (start, lambda r: r["data"].__setitem__("toolName", P)),
                (start + 1, lambda r: r["data"]["result"].__setitem__("content", f"{P} exit code 1")),
                (hook, lambda r: r["data"]["output"].__setitem__("reason", P * 4)),
                (hook, lambda r: r["data"]["output"].__setitem__(P, "<short>")),
                (hook, lambda r: r["data"]["output"].__setitem__("decision", P)),
            ]
            for n, (i, fault) in enumerate(faults):
                bad = json.loads(json.dumps(good))
                fault(bad[i])
                with open(path, "w", encoding="utf-8") as f:
                    f.write(capture.dump(bad))
                problems, _ = capture.check_tree(out)
                self.assertEqual(len(problems), 1, f"fault {n}: {problems}")
                self.assertIn(f"events.jsonl:{i + 1}:", problems[0])
                self.assertNotIn(P, problems[0], f"fault {n}: the report prints no value")
            with open(path, "w", encoding="utf-8") as f:
                f.write(capture.dump(good))
            with open(os.path.join(out, "copilot", "one", "workspace.yaml"), "w", encoding="utf-8") as f:
                f.write(f"client_name: github/cli\ncwd: {P}\n")
            self.assertEqual(len(capture.check_tree(out)[0]), 1)
            with open(os.path.join(out, "copilot", "one", "notes.txt"), "w", encoding="utf-8") as f:
                f.write(P)
            self.assertEqual(len(capture.check_tree(out)[0]), 2)

    def test_check_sees_a_private_value_beside_a_recording_too(self):
        with tempfile.TemporaryDirectory() as d:
            out, rows = self.write(d)
            self.assertEqual(rows[0]["source"], "recorded")
            path = os.path.join(out, "claude", "two", "recording.json")
            with open(path, encoding="utf-8") as f:
                good = json.load(f)
            self.assertEqual(set(good), {"tool", "surface", "client", "tool_version", "source", "turns", "hooks"})
            faults = [
                lambda a: a.__setitem__("client", P),
                lambda a: a.__setitem__("tool_version", P),
                lambda a: a.__setitem__("surface", P),
                lambda a: a.__setitem__("source", P),
                lambda a: a.__setitem__(P, 1),
                lambda a: a["turns"][0].__setitem__("why", P),
                lambda a: a["turns"][0].__setitem__("line", 10_000),
                lambda a: a["turns"][0].__setitem__(P, 1),
                lambda a: a["hooks"][0].__setitem__("from", P),
                lambda a: a["hooks"][0].__setitem__("basis", P),
                lambda a: a["hooks"][0].__setitem__("line", P),
                lambda a: a.__delitem__("hooks"),
            ]
            for n, fault in enumerate(faults):
                bad = json.loads(json.dumps(good))
                fault(bad)
                with open(path, "w", encoding="utf-8") as f:
                    json.dump(bad, f)
                problems, _ = capture.check_tree(out)
                self.assertEqual(len(problems), 1, f"fault {n}: {problems}")
                self.assertNotIn(P, problems[0], f"fault {n}: the report prints no value")
            os.remove(path)
            self.assertEqual(len(capture.check_tree(out)[0]), 1, "a recording with nothing beside it")
            os.rename(os.path.join(out, "copilot", "one"), os.path.join(out, "copilot", P))
            problems, _ = capture.check_tree(out)
            self.assertEqual(len(problems), 2)
            self.assertNotIn(P, "".join(problems), "a folder's name can be private too")

    def test_cleaning_twice_gives_the_same_files_and_by_hand_is_said(self):
        with tempfile.TemporaryDirectory() as d:
            out, _ = self.write(d)
            def read(*parts):
                with open(os.path.join(out, *parts), encoding="utf-8") as f:
                    return f.read()

            before = [read("copilot", "one", n) for n in ("events.jsonl", "recording.json")]
            capture.clean_copilot(os.path.join(d, "raw"), out, "one")
            self.assertEqual(before, [read("copilot", "one", n) for n in ("events.jsonl", "recording.json")])
            about = capture.clean_claude(os.path.join(d, "t.jsonl"), out, "two", by_hand=True)
            self.assertEqual(about["source"], "written by hand")
            self.assertEqual(json.loads(read("claude", "two", "recording.json")), about)
            self.assertEqual(capture.check_tree(out)[0], [])

    def test_random_logs_never_leak_and_always_pass_the_check(self):
        """Random records with the mark in every string: field names from the declared list and others, values of
        every JSON type, texts that open like each wrapper. Whatever comes in, no mark goes out and `check` agrees."""
        rng = random.Random(20261205)
        openings = (capture.OPENINGS["tool"] + [m[0] for m in capture.OPENINGS["modes"]] + capture.OPENINGS["envelopes"]
                    + ["<copilot_tauri_workspace>x</copilot_tauri_workspace>", "/goal ", "/fleet ", "[Message from "
                       "0a1b2c3d-0000-4000-8000-00000000abcd]", "<command-name>/goal</command-name>", "```", "\n\n\n\n",
                       '<wake><message from="human" id="cmsg_1" author="x y">', "", " "])
        for tool in ("copilot", "claude"):
            rows = capture.FIELDS[tool]
            keys = sorted({part.replace("[]", "") for row in rows for part in row["path"].split(".")}) + [P, "x"]
            words = sorted({w for row in rows for w in row.get("words", [])})

            def value(depth):
                roll = rng.random()
                if depth < 3 and roll < 0.3:
                    return {rng.choice(keys): value(depth + 1) for _ in range(rng.randint(0, 5))}
                if depth < 3 and roll < 0.4:
                    return [value(depth + 1) for _ in range(rng.randint(0, 3))]
                if roll < 0.5:
                    return rng.choice(words)
                if roll < 0.6:
                    return rng.choice([None, True, False, 0, 17, 1793448000000, 2.5])
                if roll < 0.65:
                    return at(rng.randint(0, 3000))
                return rng.choice(openings) + rng.choice(["", P, f" {P} " * rng.randint(1, 30), HOOK_WORDS])

            with tempfile.TemporaryDirectory() as d:
                for n in range(60):
                    records = [{rng.choice(keys): value(0) for _ in range(rng.randint(1, 8))} for _ in range(12)]
                    for r in records:
                        if rng.random() < 0.7:
                            r["type"] = rng.choice(next(row["words"] for row in rows if row["path"] == "type"))
                    cleaner = capture.Cleaner(tool)
                    out, _, _ = cleaner.clean([line(r) for r in records])
                    text = capture.dump(out)
                    self.assertNotIn(P, text, f"{tool} run {n}")
                    path = os.path.join(d, f"{n}.jsonl")
                    with open(path, "w", encoding="utf-8") as f:
                        f.write(text)
                    self.assertEqual(capture.check_file(tool, path), [], f"{tool} run {n}")


if __name__ == "__main__":
    unittest.main()
