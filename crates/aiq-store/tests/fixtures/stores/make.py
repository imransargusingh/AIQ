#!/usr/bin/env python3
"""Write one old-store fixture with a RELEASED build of AIQ (review gap R6-2, DC-184).

    python3 make.py <aiq binary built from a release tag> <out .sql>

The store must be written by the released code, not by today's (a test that seeds an old schema with today's writers
is a round trip). So this drives the released `aiq` binary the way a person's tools do: past Claude Code and Copilot
CLI sessions on disk read by `aiq import`, live prompts and turn ends through `aiq hook` to a running `aiq core`, and
two settings through `aiq config set`. All data is made up. Times are fixed relative to SEED_NOW, so the dump does not
depend on the day it was made, except the times the core stamps itself (received times, setting times), which no test
compares.

The output is the store as SQL text (reviewable; the private-names check reads it) ending with its user_version.
How to make the set: README.md beside this file.
"""
import json
import os
import pathlib
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

# 2026-11-01 12:00 UTC, the Home fixtures' clock.
SEED_NOW = 1_793_534_400_000
MIN = 60_000
DAY = 86_400_000


def iso(ms):
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(ms / 1000))


def write_lines(path, rows):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")


def main():
    exe, out = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
    home = pathlib.Path(tempfile.mkdtemp(prefix="aiq-old-store-"))
    data = home / ".aiq"
    env = {**os.environ, "HOME": str(home), "AIQ_HOME": str(data), "USERPROFILE": str(home)}
    env.pop("XDG_DATA_HOME", None)
    run = lambda *a, **k: subprocess.run([str(exe), *a], env=env, capture_output=True, text=True, timeout=120, **k)

    # Past sessions: four Claude Code projects and three Copilot CLI sessions, three prompts each.
    n = 0
    for s in range(1, 5):
        rows = []
        for p in range(1, 4):
            n += 1
            ts = iso(SEED_NOW - 2 * s * DAY + 7 * p * MIN)
            rows += [
                {"type": "user", "entrypoint": "cli", "cwd": f"/seed/claude-{s}", "timestamp": ts,
                 "message": {"content": f"Fix the failing parser test in module {s} step {p}, then run the tests (old-store-{n})"}},
                {"type": "assistant", "timestamp": ts,
                 "message": {"content": [{"type": "tool_use", "id": f"t{n}", "name": "Edit", "input": {"file_path": f"src/m{s}.rs"}}]}},
                {"type": "user", "timestamp": ts, "message": {"content": [{"type": "tool_result", "tool_use_id": f"t{n}", "content": "ok"}]}},
            ]
        write_lines(home / ".claude" / "projects" / f"-seed-claude-{s}" / f"seed-claude-{s}.jsonl", rows)
    for s in range(1, 4):
        start = iso(SEED_NOW - (2 * s + 1) * DAY)
        rows = [{"type": "session.start", "timestamp": start, "data": {"startTime": start, "context": {"cwd": f"/seed/copilot-{s}"}}}]
        for p in range(1, 4):
            n += 1
            ts = iso(SEED_NOW - (2 * s + 1) * DAY + 6 * p * MIN)
            rows += [
                {"type": "user.message", "timestamp": ts,
                 "data": {"content": f"Write a short design note for feature {s} part {p} and list open questions (old-store-{n})", "delivery": "idle"}},
                {"type": "tool.execution_start", "timestamp": ts, "data": {"toolName": "edit", "arguments": "{\"path\": \"notes.md\"}"}},
                {"type": "assistant.turn_end", "timestamp": ts, "data": {}},
            ]
        write_lines(home / ".copilot" / "session-state" / f"seed-copilot-{s}" / "events.jsonl", rows)
    r = run("import")
    if r.returncode != 0:
        sys.exit(f"aiq import failed: {r.stdout}{r.stderr}")

    # Live prompts through the hooks to a running core, as on a laptop.
    core = subprocess.Popen([str(exe), "core"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(100):
            if "not running" not in run("status").stdout:
                break
            time.sleep(0.2)
        else:
            sys.exit("the core did not answer")
        # The live session's transcript, grown one turn at a time as Claude Code writes it: from store format 15 a
        # turn end keeps the turn's commands and file names (turn_action.actions); older releases ignore it.
        transcript = home / "live" / "seed-live.jsonl"
        transcript.parent.mkdir(parents=True, exist_ok=True)
        transcript.write_text("", encoding="utf-8")
        for p in range(1, 4):
            n += 1
            words = f"Add input checks to the export command, case {p} (old-store-{n})"
            ts = iso(SEED_NOW + p * MIN)
            with transcript.open("a", encoding="utf-8") as f:
                for row in (
                    {"type": "user", "entrypoint": "cli", "cwd": "/seed/live", "timestamp": ts, "message": {"content": words}},
                    {"type": "assistant", "timestamp": ts, "message": {"content": [
                        {"type": "tool_use", "id": f"live-e{p}", "name": "Edit", "input": {"file_path": f"src/export{p}.rs"}},
                        {"type": "tool_use", "id": f"live-b{p}", "name": "Bash", "input": {"command": "cargo test -p export"}},
                    ]}},
                ):
                    f.write(json.dumps(row) + "\n")
            for event, payload in (
                ("UserPromptSubmit", {"session_id": "seed-live", "hook_event_name": "UserPromptSubmit",
                                      "prompt": words, "cwd": "/seed/live", "transcript_path": str(transcript)}),
                ("Stop", {"session_id": "seed-live", "hook_event_name": "Stop", "cwd": "/seed/live",
                          "transcript_path": str(transcript)}),
            ):
                r = run("hook", "claude-code", event, input=json.dumps(payload))
                if r.returncode != 0:
                    sys.exit(f"aiq hook {event} failed: {r.stdout}{r.stderr}")
            time.sleep(1)
        # A Copilot CLI /fleet session: the person's prompt, then the agent's own "finished" notice in the same
        # session. The notice is not typed, so it counts nowhere; from store format 16 it is noted in agent_activity
        # (time and kind only). Older releases set it aside and keep no row.
        fleet = "a1b2c3d4-4040-446f-ab83-9bed2f4ecfb0"
        for event, payload in (
            ("userPromptSubmitted", {"prompt": "You are now in fleet mode. Dispatch sub-agents to finish the plan."}),
            ("agentStop", {"stopReason": "end_turn"}),
            ("userPromptSubmitted", {"prompt": '<system_notification> Agent "slice" has finished processing and is now idle.'}),
        ):
            payload.update({"sessionId": fleet, "cwd": "/seed/fleet", "timestamp": int(time.time() * 1000)})
            r = run("hook", "copilot", event, input=json.dumps(payload))
            if r.returncode != 0:
                sys.exit(f"aiq hook copilot {event} failed: {r.stdout}{r.stderr}")
            time.sleep(1)
        for name, value in (("daily-cap", "3"), ("tip-highlight", "off")):
            run("config", "set", name, value)
        time.sleep(2)
    finally:
        core.terminate()
        core.wait(timeout=20)

    db = sqlite3.connect(data / "aiq.db")
    version = db.execute("PRAGMA user_version").fetchone()[0]
    prompts = db.execute("SELECT count(*) FROM content").fetchone()[0]
    if prompts < 3:
        sys.exit(f"only {prompts} live prompts stored: the hooks did not reach the core")
    if version >= 16 and db.execute("SELECT count(*) FROM agent_activity").fetchone()[0] < 1:
        sys.exit("no agent_activity row: the fleet notice did not reach the core")
    made = run("version").stdout.strip()
    lines = [f"-- Written by `{made}` (crates/aiq-store/tests/fixtures/stores/make.py). Store format {version}. Made-up data."]
    # The dump writes each table with its rows in name order, so a row can come before the table its key names.
    lines.append("PRAGMA foreign_keys = OFF;")
    lines += list(db.iterdump())
    lines.append(f"PRAGMA user_version = {version};")
    db.close()
    out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    shutil.rmtree(home, ignore_errors=True)
    print(f"{out.name}: {made}, store format {version}, {prompts} live prompts")


if __name__ == "__main__":
    main()
