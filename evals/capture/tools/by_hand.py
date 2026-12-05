#!/usr/bin/env python3
"""Sessions written by hand, in the tools' own log shapes, for turns no real recording holds yet (see ../README.md).

  by_hand.py <recordings folder>           writes every session below there, through the same cleaning as a real one
  by_hand.py --check <recordings folder>   fails when a hand-written recording there is not what this file gives

A hand-written session is the weakest evidence there is: it shows how AIQ reads a shape, not that a tool writes
that shape. Each is marked `written by hand` in its recording.json, and goes when a real recording holds the same
turns. The words below are made up; the cleaning replaces them like any others.
"""
import json
import os
import sys
import tempfile

import capture


def t(seconds):
    """A time in the session: seconds after 09:00 on a made-up day."""
    whole, milli = divmod(round(seconds * 1000), 1000)
    return f"2026-06-01T09:{whole // 60:02d}:{whole % 60:02d}.{milli:03d}Z"


# ---- Copilot's log, as copilot_log.rs and the recordings of 2026-11-09 show it ---------------------------------

FLEET = ("You are now in fleet mode. Split the work across sub-agents and run them in parallel. Report when every "
         "one has finished.\nUser request: ")
PLAN = ("[[PLAN]] I want to create an implementation plan. Do not change any file until I have read the plan and "
        "said to go ahead.\nMy request: ")
NUDGE = ("You have not yet marked the task as complete using the task_complete tool. If the task is done, call it "
         "now; if not, keep going.")
APP = ("<copilot_tauri_workspace>\nrepository: shop\nbranch: main\n</copilot_tauri_workspace>\n"
       "<copilot_working_context>\nopen files: src/login.rs\n</copilot_working_context>\n"
       "<branch_rename_request>\nname the branch after the task\n</branch_rename_request>\n")
LEDGER = "Ledger: this turn changed files and recorded no premise. Write the premise down first."
LEDGER_LONG = ("Ledger: this turn made edits that rest on an assumption and the ledger holds nothing from them. Record "
               "the premise each change rests on, what would confirm it and what breaks if it is false, then stop.")
LONG_ASK = ("when that is done please also go through the three services and make every retry use the same backoff "
            "helper, keep the public function names as they are and tell me which call sites you had to leave alone")
TRACE = "the build fails with this:\nerror[E0308]: mismatched types\n  --> src/upload.rs:41:9\n   |\n41 |     retry(3)\n"


def started(at, version="1.0.121", cwd="C:\\work\\shop"):
    return {"type": "session.start", "id": "e-0", "timestamp": t(at), "parentId": None, "data": {
        "sessionId": "6f1c2a9e-0000-4000-8000-000000000001", "version": 1, "producer": "copilot-agent",
        "copilotVersion": version, "startTime": t(at), "selectedModel": "a-model",
        "context": {"cwd": cwd, "gitRoot": cwd, "branch": "main"}}}


def said(at, content, delivery="idle", sent=None, **data):
    """A message in the session's main line. `sent`: the text the model got, when it is not the typed text."""
    d = {"content": content, "transformedContent": content if sent is None else sent, "attachments": [],
         "interactionId": "i-1", "turnId": "t-1"}
    if delivery is not None:
        d["delivery"] = delivery
    return {"type": "user.message", "id": "e-1", "timestamp": t(at), "parentId": "e-0", "data": d | data}


def agent(at, kind="assistant.message", words=40):
    return {"type": kind, "id": "e-2", "timestamp": t(at), "parentId": "e-1",
            "data": {"turnId": "t-1", "content": "the agent's reply " * words}}


def ran(at, took, name, arguments, result="done", call="call-1"):
    return [
        {"type": "tool.execution_start", "id": "e-3", "timestamp": t(at), "data": {
            "toolCallId": call, "toolName": name, "arguments": arguments}},
        {"type": "tool.execution_complete", "id": "e-4", "timestamp": t(at + took), "data": {
            "toolCallId": call, "success": True, "result": {"content": result}}},
    ]


def hook(at, took, kind, n, prompt=None, output=None):
    """One run of the hooks on an event, as Copilot logs it: a start and an end."""
    first = {"hookInvocationId": f"h-{n}", "hookType": kind}
    if prompt is not None:
        first["input"] = {"prompt": prompt, "cwd": "C:\\work\\shop", "timestamp": 1780304400000}
    last = {"hookInvocationId": f"h-{n}", "hookType": kind, "success": True}
    if output is not None:
        last["output"] = output
    return [{"type": "hook.start", "id": "e-5", "timestamp": t(at), "data": first},
            {"type": "hook.end", "id": "e-6", "timestamp": t(at + took), "data": last}]


def turn(at, took, *between):
    """The agent's side of one turn: it starts 40 ms after its message, works, and ends."""
    return [agent(at + 0.04, "assistant.turn_start", 0), agent(at + 1), *between, agent(at + took - 0.5),
            agent(at + took, "assistant.turn_end", 0)]


def copilot_cli_plain():
    """Copilot CLI, a log with no record of its hooks: a typed turn, a message sent into the running turn, one
    sent while the agent worked and delivered at the turn's end, a paste, a long follow-up delivered at a turn's
    end, /fleet, and a message with a delivery word AIQ does not know (a word Copilot may add; the cleaning keeps
    it as `<other>`)."""
    return "github/cli", [
        started(0),
        said(5, "add a retry to the upload call", agentMode="autopilot"),
        *turn(5, 10,
              *ran(7.1, 1.9, "powershell", json.dumps({"command": "cargo test -p upload"}),
                   "test result: FAILED\n<shellId: 2 completed with exit code 101>"),
              said(9.5, "also update the changelog", delivery="steering"),
              *ran(12, 0.2, "edit", {"path": "C:\\work\\shop\\src\\upload.rs", "old_str": "a", "new_str": "b"})),
        said(15.05, "then run the linter", delivery="queued", agentMode="autopilot"),
        *turn(15.05, 15, *ran(20, 2, "powershell", json.dumps({"command": "cargo clippy"}),
                              "<shellId: 3 completed with exit code 0>", call="call-2")),
        said(100, TRACE, agentMode="autopilot"),
        *turn(100, 30),
        said(130.06, LONG_ASK, delivery="queued", agentMode="autopilot"),
        *turn(130.06, 30),
        said(400, "/fleet split the work across the three services", sent=FLEET + "split the work across the three services",
             agentMode="autopilot"),
        *turn(400, 30, {"type": "subagent.started", "id": "e-7", "timestamp": t(405), "agentId": "agent-1", "data": {}},
              said(405.01, "work on the orders service only", delivery="idle") | {"agentId": "agent-1"}),
        said(500, "and bump the version", delivery="immediate", agentMode="autopilot"),
        *turn(500, 20),
    ]


def copilot_cli_autopilot():
    """Copilot CLI in autopilot with a turn-end hook that sends the next turn, in a log that records its hooks:
    stored memories read in before a turn, plan mode, autopilot's own follow-up, the hook's reason as the next
    message, a scheduled prompt, a notification with no words of the person's, a typed turn that names its source,
    and a typed turn whose message is written 12 s after AIQ's hook ran, because a second, slow command runs on the
    same event (measured 2026-12-04: 3 of 307 live prompts had their message 5 to 23 s after the hook)."""
    stop = lambda at, n, output=None, took=0.05: hook(at, took, "agentStop", n, output=output if output is not None else {})
    prompt = lambda at, n: hook(at, 0.045, "userPromptSubmitted", n)
    return "github/cli", [
        started(0),
        *prompt(3, 1),
        said(3.046, "", delivery=None, sent="<stored_memories>\nthe orders table is partitioned by month\n</stored_memories>",
             source="memory"),
        said(3.048, "plan the migration of the orders table", sent=PLAN + "plan the migration of the orders table",
             agentMode="plan"),
        *turn(3.048, 17),
        *stop(20.058, 2),
        *prompt(20.12, 3),
        said(20.167, "", sent=NUDGE, source="autopilot", isAutopilotContinuation=True, agentMode="autopilot"),
        *turn(20.167, 20),
        *stop(40.177, 4, {"decision": "block", "reason": LEDGER}, took=6.4),
        *prompt(46.6, 5),
        said(46.647, LEDGER, delivery="queued", agentMode="autopilot"),
        *turn(46.647, 14),
        *stop(60.66, 6, {"decision": "block", "reason": LEDGER_LONG}, took=21),
        *prompt(81.7, 7),
        said(81.747, LEDGER_LONG, delivery="queued", agentMode="autopilot"),
        *turn(81.747, 18),
        *stop(99.76, 8),
        said(200, "context restored from the last session", delivery=None),
        *prompt(300, 9),
        said(300.047, "[Scheduled prompt #4]\ncontinue with the next table", agentMode="autopilot"),
        *turn(300.047, 20),
        *stop(320.06, 10),
        *prompt(500, 11),
        said(500.047, "", sent="<system_notification>\nshell 3 has finished\n</system_notification>", agentMode="autopilot"),
        *turn(500.047, 20),
        *stop(520.06, 12),
        *prompt(800, 13),
        said(800.047, "now tidy the imports", source="user", agentMode="interactive"),
        *turn(800.047, 20),
        *stop(820.06, 14),
        *prompt(900, 15),
        *hook(900.05, 12, "userPromptSubmitted", 16),
        said(912.1, "and run the tests once more", agentMode="autopilot"),
        *turn(912.1, 20),
        *stop(932.11, 17),
    ]


def copilot_app():
    """The GitHub Copilot app (DC-168): it runs Copilot CLI's hooks, and the hook gets the app's context blocks
    before the person's request. This log records what the hook was sent."""
    ask = "rename the branch to fix/login and push it"
    return "github/autopilot", [
        started(0, version="1.1.35"),
        *hook(2, 0.05, "userPromptSubmitted", 1, prompt=APP + ask),
        said(2.052, ask, sent=APP + ask, agentMode="autopilot"),
        *turn(2.052, 20, *ran(6, 1, "bash", json.dumps({"command": "git branch -m fix/login"}))),
        *hook(22.06, 0.05, "agentStop", 2, output={}),
        *hook(90, 0.05, "userPromptSubmitted", 3, prompt="and open a pull request"),
        said(90.052, "and open a pull request", agentMode="autopilot"),
        *turn(90.052, 20),
        *hook(110.06, 0.05, "agentStop", 4, output={}),
    ]


def copilot_vscode():
    """VS Code's agent mode: the same log, hooks not recorded, and a turn end that never prints a tip."""
    return "vscode-agent-host", [
        started(0, version="1.0.119"),
        said(4, TRACE),
        *turn(4, 16, *ran(8, 1, "read", {"path": "C:\\work\\shop\\src\\upload.rs"})),
        said(60, "apply that fix"),
        *turn(60, 20, *ran(64, 1, "apply_patch", {"input": "*** Update File: src/upload.rs\n"})),
    ]


# ---- Claude Code's transcript, as projects.rs and the recordings of 2026-11-09 show it -----------------------------

WAKE = ('<wake reason="mention" current-time="2026-06-01T09:00:10Z"><project id="chan_1" type="project"><thread ts="cmsg_A">'
        '<message trigger="true" from="human" trust="principal" author-id="user_1" author="A Person" id="cmsg_B" '
        'sent-at="2026-06-01T09:00:09Z">{}</message></thread></project></wake>')
NOTE = ('<wake reason="reminder" current-time="2026-06-01T09:01:10Z"><project id="chan_1" type="project">'
        "<system-note>the checklist has not changed for five minutes</system-note></project></wake>")


def claude(entrypoint, version="2.1.316"):
    base = {"sessionId": "9d2e4b7a-0000-4000-8000-000000000002", "cwd": "C:\\work\\shop", "version": version,
            "entrypoint": entrypoint, "gitBranch": "main", "userType": "external", "isSidechain": False}

    def user(at, content, prompt=None, **more):
        r = base | {"type": "user", "uuid": "u-1", "parentUuid": None, "timestamp": t(at),
                    "message": {"role": "user", "content": content}} | more
        if prompt is not None:
            r |= {"promptId": f"p-{prompt}", "permissionMode": "default"}
        return r

    def reply(at, *tools):
        blocks = [{"type": "text", "text": "the agent's reply"}]
        blocks += [{"type": "tool_use", "id": f"toolu_{n}", "name": name, "input": args} for n, (name, args) in enumerate(tools)]
        return base | {"type": "assistant", "uuid": "a-1", "timestamp": t(at), "message": {"role": "assistant", "content": blocks}}

    def result(at, prompt, error=False):
        return user(at, [{"type": "tool_result", "tool_use_id": "toolu_0", "content": "the tool's output", "is_error": error}],
                    prompt, toolUseResult={"stdout": "the tool's output"})

    def stopped(at):
        return base | {"type": "system", "subtype": "stop_hook_summary", "uuid": "s-1", "timestamp": t(at),
                       "hookCount": 1, "hookInfos": [{"command": "aiq hook claude-code Stop"}], "preventedContinuation": False}

    return user, reply, result, stopped


def claude_terminal():
    """Claude Code in a terminal: typed turns, a note Claude Code writes into a turn itself (a meta record with
    text, as the recording of 2026-11-09 has one), a turn with a picture, /goal as the transcript keeps it, and
    the summary Claude Code writes when it compacts a session."""
    user, reply, result, stopped = claude("cli")
    human = {"turnOrigin": "human", "origin": {"kind": "human"}}
    return [
        {"type": "file-history-snapshot", "messageId": "m-1", "snapshot": {"trackedFileBackups": {}}},
        user(0.01, "fix the flaky login test", 1, **human),
        reply(2.5, ("Bash", {"command": "cargo test login", "description": "run the login tests"})),
        result(4, 1, error=True),
        user(4.01, "<system-reminder>the task list is empty</system-reminder>", 1, isMeta=True),
        reply(6),
        stopped(6.8),
        user(60, [{"type": "text", "text": "this is what the page shows now"},
                  {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "aGVsbG8="}}], 2, **human),
        reply(62, ("Edit", {"file_path": "C:\\work\\shop\\src\\login.rs", "old_string": "a", "new_string": "b"})),
        result(63, 2),
        reply(64),
        stopped(64.9),
        user(120, "<command-name>/goal</command-name>\n<command-message>goal</command-message>\n"
                  "<command-args>every login test passes three times in a row</command-args>", 3, **human),
        reply(122),
        stopped(125),
        user(200, "This session is being continued from a previous conversation that ran out of context. " * 4,
             isCompactSummary=True, isVisibleInTranscriptOnly=True),
        user(200.5, "now run the whole suite", 4, **human),
        reply(202),
        stopped(204),
    ]


def claude_project():
    """A claude.ai Projects session in the desktop app: Claude's own brief, the person's message in its envelope,
    another Claude's relay, a brief with no origin, a wake with no message from a person and a note Claude Code
    writes into that turn itself (a meta record with text), and a turn typed in the app."""
    user, reply, result, stopped = claude("claude-desktop")
    human = {"turnOrigin": "human", "origin": {"kind": "human"}, "projectsUserTurn": True}
    return [
        {"type": "queue-operation", "operation": "enqueue", "timestamp": t(0), "content": "the brief"},
        user(0.05, "You are working in a thread of a project. Read the files first.", 0, isMeta=True, turnOrigin="system"),
        reply(6.5),
        stopped(8),
        user(10, WAKE.format("can you fix the &lt;login&gt; test?"), 1, **human),
        reply(12, ("Bash", {"command": "cargo test login"})),
        result(14, 1),
        reply(18),
        stopped(20),
        user(30, "<coordinator-relay><relay from=\"coordinator\" session=\"s-1\"><note>also check the logout test</note>"
                 "</relay></coordinator-relay>", 2, turnOrigin="peer", origin={"kind": "peer", "subkind": "projects-relay"}),
        reply(35),
        stopped(40),
        user(50, "Brief for this session: continue the work the last session left.", 3),
        reply(55),
        stopped(58),
        user(70, NOTE, 4, **human),
        reply(72),
        user(73, "<system-reminder>the checklist was updated</system-reminder>", 4, isMeta=True),
        stopped(75),
        user(90, "check the deploy before you go on", 5, **human),
        reply(92),
        stopped(95),
    ]


def claude_desktop_sdk():
    """The desktop app with no project: a turn the app started itself, a scheduled run, and one typed turn."""
    user, reply, result, stopped = claude("claude-desktop")
    return [
        user(0.01, "summarize the open pull requests", 1, turnOrigin="sdk"),
        reply(3),
        stopped(4),
        user(60, "<scheduled-task name=\"morning\">list what changed overnight</scheduled-task>", 2, turnOrigin="scheduled",
             origin={"kind": "task-notification", "subkind": "scheduled-trigger"}),
        reply(63),
        stopped(64),
        user(120, "what changed since yesterday?", 3, turnOrigin="human", origin={"kind": "human"}),
        reply(123),
        stopped(124),
    ]


def claude_desktop_app():
    """The desktop app with no project and no person: two turns the app started itself. Nothing here is typed."""
    user, reply, _, stopped = claude("claude-desktop")
    return [
        user(0.01, "summarize the open pull requests", 1, turnOrigin="sdk"),
        reply(3),
        stopped(4),
        user(60, "now list the ones that changed today", 2, turnOrigin="sdk"),
        reply(63),
        stopped(64),
    ]


def claude_headless():
    """A headless `claude -p` run: a program's prompt, never a person's. AIQ's hook sends nothing for it."""
    user, reply, _, _ = claude("sdk-cli")
    return [user(0.01, "Classify this prompt. Answer with one word.", 1, turnOrigin="sdk"), reply(1)]


def claude_older():
    """A transcript from before Claude Code wrote who started each turn: no `turnOrigin`, no `promptId`, and a
    sub-agent's brief in the same file (`isSidechain`)."""
    user, reply, _, _ = claude("cli", version="2.0.14")
    return [user(0.01, "rename the helper"), reply(2), user(10, "find every caller of the helper", isSidechain=True),
            reply(12) | {"isSidechain": True}, user(30, "and its tests"), reply(32)]


SESSIONS = {
    "copilot": {"hand-cli-plain": copilot_cli_plain, "hand-cli-autopilot": copilot_cli_autopilot,
                "hand-app": copilot_app, "hand-vscode": copilot_vscode},
    "claude": {"hand-terminal": claude_terminal, "hand-project": claude_project, "hand-desktop-sdk": claude_desktop_sdk,
               "hand-desktop-app": claude_desktop_app, "hand-headless": claude_headless, "hand-older": claude_older},
}


def write_all(out):
    """Every session, written raw into a scratch folder and cleaned from there into `out`."""
    with tempfile.TemporaryDirectory() as raw:
        for name, session in SESSIONS["copilot"].items():
            client, records = session()
            folder = os.path.join(raw, name)
            os.makedirs(folder)
            capture.write(os.path.join(folder, "events.jsonl"), "".join(json.dumps(r) + "\n" for r in records))
            capture.write(os.path.join(folder, "workspace.yaml"), f"id: {name}\ncwd: C:\\work\\shop\nclient_name: {client}\n")
            capture.clean_copilot(folder, out, name, by_hand=True)
        for name, session in SESSIONS["claude"].items():
            path = os.path.join(raw, name + ".jsonl")
            capture.write(path, "".join(json.dumps(r) + "\n" for r in session()))
            capture.clean_claude(path, out, name, by_hand=True)


def differing(out):
    """The hand-written recordings in `out` that are not what this file gives, by `tool/name/file`."""
    def read(path):
        try:
            with open(path, encoding="utf-8") as f:
                return f.read()
        except OSError:
            return None

    wrong = []
    with tempfile.TemporaryDirectory() as fresh:
        write_all(fresh)
        for tool in SESSIONS:
            for name in SESSIONS[tool]:
                for item in sorted(os.listdir(os.path.join(fresh, tool, name))):
                    if read(os.path.join(out, tool, name, item)) != read(os.path.join(fresh, tool, name, item)):
                        wrong.append(f"{tool}/{name}/{item}")
    return wrong


def main(argv):
    if len(argv) == 2:
        write_all(argv[1])
        return 0
    if len(argv) == 3 and argv[1] == "--check":
        wrong = differing(argv[2])
        for w in wrong:
            print(f"{w}: not what tools/by_hand.py gives; run `python3 evals/capture/tools/by_hand.py evals/capture/recordings`")
        return 1 if wrong else 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
