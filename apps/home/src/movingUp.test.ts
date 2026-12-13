import { describe, expect, it } from "vitest";
import { movingUpChart } from "./movingUp";
import type { ProgressRow, TaskRow } from "./types";

const DAY = 86_400_000;
const NOW = 20_000 * DAY;
const pt = (id: string, daysAgo: number, rung: number, uncertain = false) => ({ task_id: id, first_ms: NOW - daysAgo * DAY, rung, uncertain });

describe("the Kind page's Moving up? chart", () => {
  it("draws both halves the move compares, with the split between them", () => {
    const row = { job: "code_change", task_type: "tests", points: [pt("old", 50, 1), pt("new", 3, 3), pt("mid", 20, 2, true)] } as ProgressRow;
    const c = movingUpChart(row, [], NOW, 30, 30);
    expect(c.from).toBe(NOW - 60 * DAY);
    expect(c.split).toBe(NOW - 30 * DAY);
    expect(c.points.map((p) => p.task_id)).toEqual(["old", "mid", "new"]); // the earlier half is on the chart
  });

  it("a kind with no progress row falls back to its analyzed tasks in the window", () => {
    const task = { task_id: "a", first_ms: NOW - 2 * DAY, judgment: { current: 2, state: "judged" } } as TaskRow;
    const bare = { task_id: "b", first_ms: NOW - DAY, judgment: null } as TaskRow;
    expect(movingUpChart(undefined, [task, bare], NOW, 30, 30).points).toEqual([pt("a", 2, 2)]);
  });
});
