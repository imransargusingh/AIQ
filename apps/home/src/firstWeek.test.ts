// Review F (2026-12-01): in the first week nothing said why a VS Code Ask-mode user saw an empty AIQ, when tips start,
// or that Factory can't be reached. Each case below failed before the fix.
import firstRun from "../tests/fixtures/first-run.json";
import { describe, expect, it } from "vitest";
import { HELD_RUNG, heldStep } from "./pages/Guide";
import { VSCODE_MODE, steps } from "./pages/GettingStarted";
import type { KindRow, Snapshot } from "./types";

const base = () => structuredClone(firstRun) as unknown as Snapshot;
const go = () => {};
const kind = (label: string, tasks: number): KindRow =>
  ({ job: "code_change", task_type: label, label, tasks, uncertain: 0, per_week: 1, today: 1, potential: null, state: "too_few", next: null, ranked_last: false, last_task_id: null, last_gap: null, task_ids: [] }) as KindRow;

describe("first week: VS Code's chat mode", () => {
  it("says only Agent mode reaches AIQ while VS Code is connected and has sent nothing", () => {
    const s = base();
    s.setup.tools.push({ ...s.setup.tools[0], tool: "vscode", present: true, hooked: true });
    const prompt = steps({ snap: s, go })[1];
    expect(prompt.detail).toContain(VSCODE_MODE.trim());
  });
  it("says nothing about modes once a VS Code prompt has arrived, or without VS Code", () => {
    const s = base();
    expect(steps({ snap: s, go })[1].detail).not.toContain("Agent mode");
    s.setup.tools.push({ ...s.setup.tools[0], tool: "vscode", present: true, hooked: true });
    s.home.by_tool = [["vscode", 4]];
    expect(steps({ snap: s, go })[1].detail).not.toContain("Agent mode");
  });
});

describe("first week: when tips start", () => {
  it("says how many tasks of one kind tips need, and the closest kind", () => {
    const s = base();
    s.coaching.kinds = [kind("Fixing a bug", 2), kind("Writing a spec", 1)];
    const tip = steps({ snap: s, go }).find((x) => x.title === "Your first tip");
    expect(tip?.done).toBe(false);
    expect(tip?.detail).toBe("Tips start once 3 tasks of one kind are analyzed within 30 days. Closest: Fixing a bug, 2 of 3.");
  });
  it("is done once a kind has enough tasks", () => {
    const s = base();
    s.coaching.kinds = [kind("Fixing a bug", 3)];
    const tip = steps({ snap: s, go }).find((x) => x.title === "Enough tasks for tips");
    expect(tip?.done).toBe(true);
  });
});

describe("first week: a rung AIQ doesn't coach", () => {
  it("is Factory today, and the guide and the ladder say it with one text", () => {
    const s = base();
    expect([0, 1, 2, 3, 4].filter((i) => heldStep(s.guide, i))).toEqual([4]);
    expect(HELD_RUNG).toBe("AIQ can't analyze this rung yet, so it doesn't coach toward it.");
  });
});
