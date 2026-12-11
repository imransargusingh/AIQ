#!/usr/bin/env python3
"""Generate docs/rungs-and-habits.md from the code: the habit pack and the task Kinds list.

Usage:
    python3 docs/tools/gen_rungs_and_habits.py          # write docs/rungs-and-habits.md
    python3 docs/tools/gen_rungs_and_habits.py --check  # exit 1 when the committed file differs

Sources it reads (stdlib only):
    crates/aiq-core/packs/bundled.toml         habits, their text, and the [coach] numbers
    crates/aiq-contracts/src/judge.rs          TASK_TYPES (today's Kinds) and RETIRED_TASK_TYPES
    apps/home/src/format.ts                    what each rung means (the Rung guide's words)

The prose about rung needs and coaching is written here by hand. It restates the rule functions
listed in RULE_SOURCES (crates/aiq-domain/src/rung.rs and crates/aiq-domain/src/coach.rs). When those
rules change, change the prose here and rerun.
CI (.github/workflows/docs.yml) runs --check on a change to any source above, rung.rs or coach.rs. The
doc carries a fingerprint of the RULE_SOURCES bodies, so a rule change that leaves this file alone fails
the check (DC-100: #325 changed the F6 rule three hours after #324 added the check, and it stayed green).
The fingerprint cannot read the prose: when it fails, re-read the rung and coaching sentences against
the changed functions, fix them, then rerun.
"""
import hashlib
import re
import sys
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
OUT = REPO / "docs" / "rungs-and-habits.md"

JOBS = [("code_change", "Code a change"), ("write_doc", "Write a spec or doc"),
        ("ask_research", "Ask or research"), ("run_ship", "Run or ship it")]


def read(rel: str) -> str:
    return (REPO / rel).read_text(encoding="utf-8")


def const_block(src: str, name: str) -> str:
    """The body of `pub const NAME: [...] = [ ... ];`, so one list is never read as another."""
    m = re.search(rf"pub const {name}\b[^=]*=\s*\[(.*?)\n\];", src, re.S)
    if not m:
        sys.exit(f"{name} not found in judge.rs")
    return m.group(1)


def kinds(src: str, name: str) -> list[tuple[str, str, str]]:
    return re.findall(r'\("(\w+)",\s*"(\w+)",\s*"([^"]+)"\)', const_block(src, name))


# The functions and constants the hand-written prose restates. A name that is renamed or removed fails the run,
# so this list cannot go stale without someone looking at it.
RULE_SOURCES = {
    "crates/aiq-domain/src/rung.rs": [
        "fn merge_fact", "fn need", "fn hedged_review", "fn checked", "fn directed", "fn delegated",
        "fn checks_by_agent", "fn orchestrated", "fn factory", "fn gate", "fn missing", "fn floor", "fn place",
        "const FACT_THRESHOLD", "const F6_HEDGED_THRESHOLD",
    ],
    "crates/aiq-domain/src/coach.rs": [
        "fn tip_pref", "fn flagged_now", "fn type_rows", "fn job_rows", "fn rate", "fn next_habits", "fn skipped", "fn observe_floored",
        "fn moves_for", "fn no_rung", "fn observe_seen", "fn replay", "fn habits", "fn typical_rung",
    ],
}


def item_source(src: str, rel: str, item: str) -> str:
    """The text of one top-level `fn` (signature to its closing `}` at column 0) or `const` line."""
    kind, name = item.split()
    if kind == "const":
        m = re.search(rf"^pub const {name}\b[^\n]*$", src, re.M)
    else:
        m = re.search(rf"^(?:pub )?fn {name}\b.*?^\}}[ \t]*$", src, re.M | re.S)
    if not m:
        sys.exit(f"{item} not found at the top level of {rel}: update RULE_SOURCES and the prose that restates it")
    return m.group(0)


def rule_fingerprint() -> str:
    h = hashlib.sha256()
    for rel, items in RULE_SOURCES.items():
        src = read(rel).replace("\r\n", "\n")
        for item in items:
            h.update(f"{rel}:{item}\n".encode())
            h.update(item_source(src, rel, item).encode())
    return h.hexdigest()[:16]


FINGERPRINT = re.compile(r"^<!-- rule source fingerprint: (\w+) .*-->$", re.M)


def rungs(ts: str) -> list[tuple[str, str]]:
    found = re.findall(r'\{ name: "(\w+)", means: "([^"]+)" \}', ts)
    if len(found) != 5:
        sys.exit(f"expected 5 rungs in apps/home/src/format.ts, found {len(found)}")
    return found


def build() -> str:
    pack = tomllib.loads(read("crates/aiq-core/packs/bundled.toml"))
    judge = read("crates/aiq-contracts/src/judge.rs")
    live = kinds(judge, "TASK_TYPES")
    retired = kinds(judge, "RETIRED_TASK_TYPES")
    rung = rungs(read("apps/home/src/format.ts"))
    coach = pack["coach"]
    moves = pack["moves"]
    named = sum(1 for _, i, _ in live if i != "other")
    others = sum(1 for _, i, _ in live if i == "other")

    held = coach.get("held_steps", [])

    def cell(job, step):
        return [m for m in moves if m["step"] == step and m["job"] in (job, "any") and step not in held]

    def own(job, step):
        return [m for m in cell(job, step) if m["job"] == job]

    def held_line(step):
        return (f"**On hold.** AIQ can't analyze {rung[step][0]} yet, so it doesn't coach toward it. Its habits "
                "come in a later version.")

    def cap(s):
        return s[0].upper() + s[1:]

    L = []
    w = L.append
    w("---")
    w("id: doc-rungs-and-habits")
    w('title: "AIQ rungs and habits, by kind of work"')
    w("type: doc")
    w("status: implemented")
    w('owner: "Imran"')
    w("tags: [rung-model, habits, coaching, reference, generated]")
    w("links:")
    w("  - { to: spec-rung-model, rel: relates-to }")
    w("  - { to: design-coaching-from-rungs, rel: relates-to }")
    w("review-by: 2027-03-01")
    w("summary: >-")
    w("  Every rung, what AIQ needs to see for each, which habit it coaches next, and every habit by kind of")
    w("  work. Generated from the code by docs/tools/gen_rungs_and_habits.py; do not edit by hand.")
    w("---")
    w("")
    w("# AIQ rungs and habits, by kind of work\n")
    w(f"Generated from the code (habit pack `{pack['version']}`) by "
      "`docs/tools/gen_rungs_and_habits.py`. **Do not edit this file by hand**: change the code or the generator, "
      "then rerun it. The habits and their text come from `crates/aiq-core/packs/bundled.toml`, the Kinds from "
      "`crates/aiq-contracts/src/judge.rs`, the rung meanings from the Rung guide in Home "
      "(`apps/home/src/format.ts`). The rules for each rung restate `crates/aiq-domain/src/rung.rs`, and the "
      "coaching rules restate `crates/aiq-domain/src/coach.rs`.\n")
    w(f"<!-- rule source fingerprint: {rule_fingerprint()} (the rung.rs and coach.rs rules this prose restates; "
      "see RULE_SOURCES in the generator) -->\n")
    w(f"{len(moves)} habits in all. A habit marked *All kinds of work* shows in every section below. "
      f"There are {named} named Kinds of task plus {others} \"Other\" Kinds, one per kind of work.\n")

    w("## The five rungs\n")
    w("| # | Rung | What it means |")
    w("|---|---|---|")
    for i, (n, m) in enumerate(rung, 1):
        w(f"| {i} | **{n}** | {m} |")
    w("")

    w("### What AIQ needs to see for each rung\n")
    w("AIQ analyzes each task, then starts at the rung the analysis suggests and steps down until every need of "
      "that rung is met. Your tool's logs can also raise a task to Orchestrated: when they show the agent edited "
      "files, a spec or plan file was named, a sub-agent ran, and the agent ran the checks.\n")
    w("When AIQ can't tell whether a need was met, the task drops one rung and is marked Uncertain. It drops only "
      "once for that need: the rung below that needs the same thing is not lowered again for it. A need that is "
      "clearly missing lowers every rung that needs it. When the two analysis runs place the task two or more rungs "
      "apart, AIQ keeps the lower rung and marks the task Uncertain. The evidence and the next step shown are the "
      "ones from the run whose rung was kept.\n")
    w("- **Assisted (1).** Where every task starts. No needs.")
    w("- **Directed (2).** The request stated a goal, the context and the limits. AIQ assumes you checked the "
      "output before using it, even when the task doesn't show the check. Only a task that clearly shows the output "
      "was used unchecked fails this need: every analysis run must answer that it was not checked, each at least "
      "80% sure. When the two runs disagree, AIQ still counts the output as checked. If you re-prompted two or more times, the re-prompts must add new information, not "
      "only reword.")
    w("- **Delegated (3).** The whole outcome was handed over with done criteria; the agent did the work itself; "
      "you didn't drive it one small step at a time; and the output was not clearly used unchecked (the same check "
      "need as Directed). *The agent did the work* means it edited the files for Code a change and Write a spec or "
      "doc, and it read, searched or ran things itself for Ask or research and Run or ship it. Delegated does not "
      "test Directed's other needs again: a task with no stated goal and limits, or with re-prompts that only "
      "reworded, can still be placed at Delegated.")
    w("- **Orchestrated (4).** Everything Delegated needs, plus a written spec, brief or plan given to the agent. "
      "AIQ sees it when the logs name a spec or plan file, or the analysis reads it in your prompt. For Code a "
      "change, Write a spec or doc and Run or ship it, the work was also split across sub-agents with the agent "
      "running the checks. For Ask or research, the question was split across sub-agents instead.")
    w("- **Factory (5).** A saved workflow that others run was used, and the agent ran the checks. **On hold:** AIQ "
      "can't yet tell when a saved workflow runs, so no task is placed at Factory, and AIQ doesn't coach toward "
      "it. The Rung guide shows Factory as one line until it is defined and measured.\n")
    w("*The agent ran the checks* means the agent's last test, build or lint run came after its last edit and did "
      "not fail. A check you ran yourself, or one followed by more edits, doesn't count.\n")

    w("## Which habit AIQ coaches\n")
    w(f"AIQ looks at each Kind of task over the last {coach['window_days']} days and picks one habit to coach for it. "
      "A tip then names that habit when you next do that Kind of task.\n")
    w(f"1. **Enough tasks.** A Kind needs at least {coach['recurring_min']} tasks in the window before AIQ coaches it.")
    w("2. **Today's rung.** The Kind's rung is the rung most of its tasks were placed at. Uncertain tasks are left "
      "out of this count.")
    w("3. **The habit missing most.** At that rung, AIQ coaches the habit that would have moved most of those "
      "tasks up a step. It must apply to more than half of them.")
    w(f"4. **Habits you already have are skipped.** A habit is *Tried* after you use it once, and *Adopted* when "
      f"you use it on more than half of at least {coach['habit_min']} tasks where it could apply, over "
      f"{coach['habit_days']} days. AIQ never coaches an Adopted habit. A habit you stop using goes back to Tried.")
    w("5. **A next habit when today's rung has none.** If no habit at today's rung qualifies (because you have adopted them all, or "
      "AIQ couldn't tell enough), AIQ coaches the habit you show least from the next step that has one you "
      f"haven't adopted. It needs at least {coach['recurring_min']} tasks where AIQ could see the habit, and you "
      "must be doing it on half of them or fewer. Uncertain tasks count here, because a habit AIQ saw is still seen "
      "even when it couldn't place the rung. A step on hold (Factory, for now) has no habits to coach, so a Kind "
      "already at Orchestrated gets no next-rung tip.")
    w("6. **Your answers win, and coaching goes on.** A habit you said doesn't fit a Kind of task is not coached for it, and a tip you turned off or snoozed is not shown. AIQ coaches the Kind's next habit instead, so one answer never stops a Kind's tips.\n")
    w("Habits that ask you to check the output are coached only on tasks where every analysis run answers that the "
      "output was not checked, each at least 80% sure. The same answer drops the task to Assisted. A run can give "
      "that answer because it saw no check, so a check you did outside the transcript can still count against "
      "you.\n")
    w("Habits that ask for the goal and limits up front are only coached when the analysis is at least 80% sure "
      "they were missing.\n")

    w("## Tasks with no rung\n")
    w("Some tasks get no rung of their own, so they never pull a ladder down and never get a tip:\n")
    w("- **Progress checks.** A short \"status?\" or \"where are you?\" to an agent that is already working, or a "
      "task the analysis names *Checking on progress*. AIQ records these as *no tip needed*: they are not a lost "
      "tip and don't count as a dry day.")
    w("- **Release notices.** A short note that a release is out (\"0.4.2 is published\"), named *Releasing or "
      "publishing*.")
    w("- **No job fits.** A task the analysis can't place in one of the four kinds of work with enough confidence. "
      "It is marked Uncertain and gets no habits, because every habit belongs to a kind of work.\n")
    w("A task only loses its rung this way when the analysis is sure it is Assisted and no goal was given, so real "
      "work is never hidden.\n")

    w("## At a glance\n")
    w("Each row is one step up the ladder. A habit for every kind of work is listed once, in its own column; "
      "each other cell lists that kind's own habits.\n")
    w("| Step | Every kind of work | " + " | ".join(n for _, n in JOBS) + " |")
    w("|---|---|" + "---|" * len(JOBS))
    for s in range(1, 5):
        row = [f"{rung[s - 1][0]} → {rung[s][0]}"]
        if s in held:
            row += [held_line(s)] + ["—"] * len(JOBS)
        else:
            shared = [m for m in moves if m["step"] == s and m["job"] == "any"]
            row.append("<br>".join(f"• {m['habit']}" for m in shared) or "—")
            for j, _ in JOBS:
                row.append("<br>".join(f"• {m['habit']}" for m in own(j, s)) or "—")
        w("| " + " | ".join(row) + " |")
    w("")

    w("## How to read each habit\n")
    w("- **Why** and **Try this** are the text in the Rung guide's side panel and in tips.")
    w("- **How AIQ notices it** says what the analysis counts as doing the habit.")
    w("- **Starter** is a prompt to copy and fill in. The parts in angle brackets are yours. AIQ never sends it.")
    w("- **Tip opens with** is how the tip starts when AIQ spots the gap; the tip then adds the Try this text. "
      "`{type}` becomes the Kind of task, such as \"fixing a bug, test or build error\".")
    w("- **Copilot CLI status line** is the one line under the Copilot prompt. It ends in `· more: !aiq show`; "
      "typed at the Copilot prompt, `!aiq show` opens the full tip.")
    w("- `{review}` and `{run}` become the kind's check from **Checks for each kind** below, in the status line, "
      "Try this and the Starter.\n")

    w("## Checks for each kind\n")
    w("A tip that asks for a check names the exact one for the kind of task. **Proof to ask for** (`{review}`) is "
      "what the agent shows so you can check the result before you use it. **Check the agent runs** (`{run}`) "
      "always names a test, build, lint, link check or check script, because only those count as the agent "
      "checking.\n")
    w("| Kind of task | Proof to ask for | Check the agent runs |")
    w("|---|---|---|")
    checks = pack.get("checks", {})
    for j, jn in JOBS:
        for jj, t, lbl in live:
            if jj == j and f"{j}.{t}" in checks:
                c = checks[f"{j}.{t}"]
                w(f"| {lbl} | {c['review']} | {c['run']} |")
        if j in checks:
            w(f"| *Any other kind ({jn})* | {checks[j]['review']} | {checks[j]['run']} |")
    w("")

    for j, jn in JOBS:
        w(f"## {jn}\n")
        w("**Kinds of task:** " + "; ".join(lbl for jj, _, lbl in live if jj == j)
          + ". Every habit below applies to each of these.\n")
        gone = [lbl for jj, _, lbl in retired if jj == j]
        if gone:
            w("*No longer offered:* " + "; ".join(gone)
              + ". Older tasks keep this name until they are analyzed again.\n")
        for s in range(1, 5):
            w(f"### {rung[s - 1][0]} → {rung[s][0]}\n")
            if s in held:
                w(held_line(s) + "\n")
            for m in cell(j, s):
                scope = " *(All kinds of work)*" if m["job"] == "any" else ""
                w(f"#### {m['habit']}{scope}\n")
                w(f"- **Why:** {cap(m['why'])}")
                w(f"- **Try this:** {cap(m['try_this'])}")
                w(f"- **How AIQ notices it:** {m['counts']}")
                w(f"- **Tip opens with:** \"AIQ tip: {m['noticed']}\"")
                w(f"- **Copilot CLI status line:** \"AIQ tip: {m['status']} · more: !aiq show\"")
                w(f"- **Starter:**\n\n  ```text\n  {m['starter']}\n  ```\n")
    return "\n".join(L).rstrip("\n") + "\n"


def main() -> int:
    text = build()
    if "--check" in sys.argv[1:]:
        current = OUT.read_text(encoding="utf-8") if OUT.exists() else ""
        if current != text:
            old, new = FINGERPRINT.search(current), FINGERPRINT.search(text)
            if old and new and old.group(1) != new.group(1):
                print(f"{OUT.relative_to(REPO)}: a rung or coaching rule changed (RULE_SOURCES in "
                      "docs/tools/gen_rungs_and_habits.py). Re-read the rung and coaching prose in the generator "
                      "against the changed functions, fix any sentence that no longer holds, then run "
                      "python3 docs/tools/gen_rungs_and_habits.py")
            else:
                print(f"{OUT.relative_to(REPO)} is out of date: run python3 docs/tools/gen_rungs_and_habits.py")
            return 1
        print(f"{OUT.relative_to(REPO)} is current")
        return 0
    OUT.write_text(text, encoding="utf-8", newline="\n")
    print(f"wrote {OUT.relative_to(REPO)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
