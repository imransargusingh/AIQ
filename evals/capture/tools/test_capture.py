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


QUEUED = f"{P} " + "and when that is done go through every service once more " * 4


def hook_run(event, start, end, n, **more):
    """One command of one hook: its start and its end, as Copilot logs them."""
    data = {"hookInvocationId": f"{P}-{n}", "hookType": event}
    return [{"type": "hook.start", "timestamp": start, "data": data | more},
            {"type": "hook.end", "timestamp": end, "data": data | {"success": True, "output": {}}}]


def long_session():
    """Six turns of one Copilot session with what a real log holds between the records AIQ reads (tool calls, other
    hooks, replies): a steered turn whose turn-end hook blocks with words, those words as the next turn, a message
    sent while the agent worked, a turn with no prompt hook record, and a prompt hook with no message after it.
    The number beside a line is the place of its first record."""
    def work(n, when):
        call = {"toolCallId": f"{P}-call-{n}"}
        return [*hook_run("preToolUse", when, when, f"pre-{n}"),
                {"type": "tool.execution_start", "timestamp": when,
                 "data": call | {"toolName": "powershell", "arguments": json.dumps({"command": f"cargo test {P}"})}},
                {"type": "tool.execution_complete", "timestamp": when,
                 "data": call | {"success": True, "result": {"content": f"{P} output"}}},
                {"type": "assistant.message", "timestamp": when, "data": {"content": f"{P} reply"}}]

    end = lambda when: {"type": "assistant.turn_end", "timestamp": when, "data": {"turnId": f"{P}-turn"}}
    says = hook_run("agentStop", at(50, 5), at(56), "stop-2")
    says[1]["data"]["output"] = {"decision": "block", "reason": HOOK_WORDS}
    return [
        {"type": "session.start", "timestamp": at(0), "data": {                                         # 0
            "sessionId": f"{P}-session", "startTime": at(0), "copilotVersion": "1.0.121",
            "context": {"cwd": f"C:\\{P}\\repo"}}},
        *hook_run("sessionStart", at(1), at(1, 10), "start"),                                           # 1
        *hook_run("userPromptSubmitted", at(10), at(10, 40), "prompt-1"),                               # 3
        message(at(10, 50), f"{P} start", delivery="idle"),                                             # 5
        *work(1, at(12)), end(at(20)),                                                                  # 6, 11
        *hook_run("agentStop", at(20, 5), at(20, 50), "stop-1"),                                        # 12
        *hook_run("userPromptSubmitted", at(40), at(40, 40), "prompt-2"),                               # 14
        message(at(40, 50), f"{P} second", delivery="idle"),                                            # 16
        *work(2, at(42)),                                                                               # 17
        message(at(45), f"{P} also the tests", delivery="steering"),                                    # 22
        end(at(50)), *says,                                                                             # 23, 24
        *hook_run("userPromptSubmitted", at(56, 10), at(56, 20), "prompt-3"),                           # 26
        message(at(56, 30), HOOK_WORDS, delivery="queued"),                                             # 28
        *work(3, at(60)), end(at(65)), *work(4, at(66)), end(at(70)),                                   # 29, 34, 35, 40
        *hook_run("agentStop", at(70, 5), at(70, 50), "stop-3"),                                        # 41
        *hook_run("userPromptSubmitted", at(70, 100), at(70, 150), "prompt-4"),                         # 43
        message(at(70, 200), QUEUED, delivery="queued"),                                                # 45
        *work(5, at(80)), end(at(90)),                                                                  # 46, 51
        *hook_run("agentStop", at(90, 5), at(90, 50), "stop-4"),                                        # 52
        message(at(120), f"{P} fifth", delivery="idle"),                                                # 54
        *work(6, at(122)), end(at(130)),                                                                # 55, 60
        *hook_run("agentStop", at(130, 5), at(130, 50), "stop-5"),                                      # 61
        *hook_run("userPromptSubmitted", at(150), at(150, 40), "prompt-5"),                             # 63
        {"type": "session.info", "timestamp": at(150, 500), "data": {"message": P}},                    # 65
        *hook_run("userPromptSubmitted", at(160), at(160, 40), "prompt-6"),                             # 66
        message(at(160, 50), f"{P} last", delivery="idle"),                                             # 68
        end(at(170)),                                                                                   # 69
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


def write_raw(folder, records, client="github/cli"):
    os.makedirs(folder)
    capture.write(os.path.join(folder, "events.jsonl"), "".join(line(r) + "\n" for r in records))
    capture.write(os.path.join(folder, "workspace.yaml"), f"id: {P}\nclient_name: {client}\n")
    return folder


class Cuts(unittest.TestCase):
    """A recording that is a few turns of a long session."""

    def test_a_window_runs_from_the_turn_before_the_records_own_to_the_turn_after_it(self):
        raw = long_session()
        self.assertEqual(len(raw), 70)
        self.assertEqual(capture.window(raw, 45), (26, 54), "a turn starts at its prompt hooks, where the log has them")
        self.assertEqual(capture.window(raw, 45, before=2), (14, 54))
        self.assertEqual(capture.window(raw, 22), (3, 26), "a message sent into a turn: that turn and the one before")
        self.assertEqual(capture.window(raw, 54), (43, 66), "a turn with no prompt hook starts at its message")
        self.assertEqual(capture.window(raw, 63), (43, 66), "a prompt hook with no message belongs to no turn")
        self.assertEqual(capture.window(raw, 5), (3, 14), "the first turn has none before it")
        self.assertEqual(capture.window(raw, 1), (0, 3), "before the first turn")
        self.assertEqual(capture.window(raw, 68), (54, 70), "the last turn runs to the end")
        bare = [r for r in raw if not r["type"].startswith("hook.")]
        messages = [i for i, r in enumerate(bare) if r["type"] == "user.message" and r["data"].get("delivery") != "steering"]
        self.assertEqual(capture.window(bare, messages[3]), (messages[2], messages[4]), "a log with no hook records")
        self.assertEqual(capture.window([], 0), (0, 0))

    def test_a_cut_shows_what_says_who_wrote_its_turns_and_counts_every_other_record(self):
        session = long_session()
        with tempfile.TemporaryDirectory() as d:
            raw, out = write_raw(os.path.join(d, "raw"), session), os.path.join(d, "out")
            about = capture.clean_copilot(raw, out, "cut", keep=capture.window(session, 54))
            self.assertEqual(capture.check_tree(out), ([], 3))
            with open(os.path.join(out, "copilot", "cut", "events.jsonl"), encoding="utf-8") as f:
                text = f.read()
            with open(os.path.join(out, "copilot", "cut", "recording.json"), encoding="utf-8") as f:
                self.assertEqual(json.load(f), about)
        self.assertNotIn(P, text + json.dumps(about))
        records = [json.loads(x) for x in text.splitlines()]
        kinds = [r["type"] if r["type"] != "hook.start" and r["type"] != "hook.end" else r["data"]["hookType"] for r in records]
        self.assertEqual(kinds, [
            "session.start", "<other>",
            "userPromptSubmitted", "userPromptSubmitted", "user.message", "<other>", "assistant.turn_end", "agentStop", "agentStop",
            "user.message", "<other>", "assistant.turn_end", "agentStop", "agentStop",
            "userPromptSubmitted", "userPromptSubmitted", "<other>"])
        # The turns before the cut are one line: as many records and bytes as they were, at the time of the last.
        sizes = [len(line(r).encode()) for r in session]
        self.assertEqual(records[1], {"type": "<other>", "bytes": sum(sizes[1:43]) + 41, "records": 42,
                                      "timestamp": "2026-01-01T00:01:10.050Z"})
        self.assertEqual((records[5]["records"], records[10]["records"], records[16]["records"]), (5, 5, 5),
                         "tool calls and other hooks inside the cut, and what follows it")
        self.assertEqual(sum(r["bytes"] + 1 for r in records), sum(sizes) + len(sizes),
                         "written a line each at these sizes, the file is as long as the session's")
        self.assertEqual(records[2]["timestamp"], "2026-01-01T00:01:10.100Z", "times count from the session's start")
        self.assertEqual(records[2]["data"]["hookInvocationId"], "id-1", "stand-ins count from the cut's first record")
        self.assertEqual(about["part"], {"from": 44, "to": 66, "of": 70})
        self.assertEqual(about["turns"], [{"line": 5, "who": "person", "why": "queued"},
                                          {"line": 10, "who": "person", "why": "idle"}])
        self.assertEqual([(h["event"], h.get("line"), h["basis"]) for h in about["hooks"]], [
            ("prompt", 5, "recorded"), ("stop", None, "recorded"), ("stop", None, "recorded"), ("prompt", None, "recorded")],
            "the turn with no prompt hook record has none, and the prompt hook with no message has no line")

    def test_a_cut_of_a_log_that_records_its_hooks_never_gets_an_assumed_one(self):
        end = lambda when: {"type": "assistant.turn_end", "timestamp": when, "data": {}}
        session = [
            *hook_run("userPromptSubmitted", at(1), at(1, 40), 1), message(at(1, 50), f"{P} one", delivery="idle"),
            end(at(10)), *hook_run("agentStop", at(10, 5), at(10, 50), 2),
            message(at(30), f"{P} two", delivery="idle"), end(at(40)), *hook_run("agentStop", at(40, 5), at(40, 50), 3),
            message(at(60), f"{P} three", delivery="idle"), end(at(70)), *hook_run("agentStop", at(70, 5), at(70, 50), 4),
        ]
        keep = capture.window(session, 10)
        self.assertEqual(keep, (6, 14))
        cleaner = capture.Cleaner("copilot")
        _, where, raw = cleaner.clean([line(r) for r in session], keep)
        self.assertEqual(raw[:6], [{}] * 6)
        hooks = capture.copilot_hooks(raw, where, cleaner.delta, cleaner.whole)
        self.assertEqual([(h["event"], h["basis"]) for h in hooks], [("stop", "recorded"), ("stop", "recorded")])
        alone = capture.copilot_hooks(raw, where, cleaner.delta)
        self.assertEqual([(h["event"], h["line"]) for h in alone if h["basis"] == "assumed"], [("prompt", where[6])],
                         "read alone, the cut's first turn looks written before the log recorded any hook")

    def test_a_turn_written_before_the_logs_first_hook_record_gets_assumed_hooks_and_a_later_one_only_its_own(self):
        end = lambda when: {"type": "assistant.turn_end", "timestamp": when, "data": {}}
        session = [
            message(at(1), f"{P} one", delivery="idle"), end(at(10)),                                   # 0, 1
            message(at(20), f"{P} two", delivery="idle"), end(at(30)),                                  # 2, 3
            *hook_run("agentStop", at(30, 5), at(30, 50), 1),                                           # 4
            message(at(50), f"{P} three", delivery="idle"), end(at(60)),                                # 6, 7
            *hook_run("userPromptSubmitted", at(70), at(70, 40), 2),                                    # 8
            message(at(70, 50), f"{P} four", delivery="idle"), end(at(80)),                             # 10, 11
            *hook_run("agentStop", at(80, 5), at(80, 50), 3),                                           # 12
        ]
        self.assertEqual(capture.hooks_logged_from(session), 4)
        self.assertIsNone(capture.hooks_logged_from([r for r in session if not r["type"].startswith("hook.")]))
        cleaner = capture.Cleaner("copilot")
        _, where, raw = cleaner.clean([line(r) for r in session])
        hooks = capture.copilot_hooks(raw, where, cleaner.delta)
        self.assertEqual([(h["event"], h.get("line"), h["basis"]) for h in hooks], [
            ("prompt", where[0], "assumed"), ("stop", None, "assumed"),
            ("prompt", where[2], "assumed"), ("stop", None, "recorded"),
            ("prompt", where[10], "recorded"), ("stop", None, "recorded")],
            "the log starts to record hooks inside the second turn; the third turn, after it, has no run and gets none")

    def test_a_cut_that_leaves_out_what_says_who_wrote_a_turn_is_not_written(self):
        session = long_session()
        narrow, wide = capture.window(session, 45), capture.window(session, 45, before=2)
        self.assertFalse(capture.same_answers(session, capture.cut(session, narrow)),
                         "the hook's words are before the window, so the message that repeats them reads as a person's")
        self.assertTrue(capture.same_answers(session, capture.cut(session, wide)))
        with tempfile.TemporaryDirectory() as d:
            raw, out = write_raw(os.path.join(d, "raw"), session), os.path.join(d, "out")
            with self.assertRaises(ValueError):
                capture.clean_copilot(raw, out, "cut", keep=narrow)
            self.assertFalse(os.path.exists(out))
            about = capture.clean_copilot(raw, out, "cut", keep=wide)
            with open(os.path.join(out, "copilot", "cut", "events.jsonl"), encoding="utf-8") as f:
                text = f.read()
        self.assertEqual([(t["who"], t["why"]) for t in about["turns"]], [
            ("person", "idle"), ("person", "steering"), ("tool", "turn-end hook"), ("person", "queued")])
        self.assertEqual(text.count("<turn-end hook text 1>"), 2, "the hook's words and the message that repeats them")
        self.assertNotIn(P, text)

    def test_a_recording_written_before_aiq_says_so_and_holds_no_hook_run(self):
        end = lambda when: {"type": "assistant.turn_end", "timestamp": when, "data": {}}
        bare = [message(at(1), f"{P} one", delivery="idle"), end(at(10)),
                message(at(20), f"{P} two", delivery="queued"), end(at(30))]
        logged = [*hook_run("userPromptSubmitted", at(1), at(1, 40), 1), message(at(1, 50), f"{P} one", delivery="idle"),
                  end(at(10))]
        with tempfile.TemporaryDirectory() as d:
            raw, out = write_raw(os.path.join(d, "bare"), bare), os.path.join(d, "out")
            self.assertEqual({h["basis"] for h in capture.clean_copilot(raw, out, "later")["hooks"]}, {"assumed"})
            about = capture.clean_copilot(raw, out, "early", before_aiq=True)
            self.assertEqual((about["before_aiq"], about["hooks"]), (True, []))
            self.assertEqual([(t["who"], t["why"]) for t in about["turns"]], [("person", "idle"), ("person", "queued")],
                             "who wrote each turn does not change")
            self.assertEqual(capture.check_tree(out), ([], 6))
            with self.assertRaises(ValueError):
                capture.clean_copilot(write_raw(os.path.join(d, "logged"), logged), out, "refused", before_aiq=True)
            self.assertFalse(os.path.exists(os.path.join(out, "copilot", "refused")))

    def test_check_sees_a_before_aiq_the_cleaning_does_not_write(self):
        session = [message(at(1), f"{P} one", delivery="idle"), {"type": "assistant.turn_end", "timestamp": at(10), "data": {}}]
        with tempfile.TemporaryDirectory() as d:
            raw, out = write_raw(os.path.join(d, "raw"), session), os.path.join(d, "out")
            early = capture.clean_copilot(raw, out, "cut", before_aiq=True)
            later = capture.clean_copilot(raw, os.path.join(d, "other"), "cut")
            path = os.path.join(out, "copilot", "cut", "recording.json")
            for n, about in enumerate((early | {"before_aiq": False}, early | {"before_aiq": P},
                                       early | {"hooks": later["hooks"]}, early | {"source": "written by hand"})):
                with open(path, "w", encoding="utf-8") as f:
                    json.dump(about, f)
                problems, _ = capture.check_tree(out)
                self.assertEqual(len(problems), 1, f"fault {n}: {problems}")
                self.assertNotIn(P, problems[0], f"fault {n}: the report prints no value")

    def test_check_sees_a_part_the_cleaning_does_not_write(self):
        session = long_session()
        with tempfile.TemporaryDirectory() as d:
            raw, out = write_raw(os.path.join(d, "raw"), session), os.path.join(d, "out")
            good = capture.clean_copilot(raw, out, "cut", keep=capture.window(session, 54))
            path = os.path.join(out, "copilot", "cut", "recording.json")
            for n, part in enumerate(({"from": 0, "to": 66, "of": 70}, {"from": 44, "to": 71, "of": 70},
                                      {"from": 67, "to": 66, "of": 70}, {"from": 44, "to": 66, "of": P},
                                      {"from": 44, "to": 66, "of": 70, P: 1}, {"from": 44, "to": 66}, P, True)):
                with open(path, "w", encoding="utf-8") as f:
                    json.dump(good | {"part": part}, f)
                problems, _ = capture.check_tree(out)
                self.assertEqual(len(problems), 1, f"fault {n}: {problems}")
                self.assertNotIn(P, problems[0], f"fault {n}: the report prints no value")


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
