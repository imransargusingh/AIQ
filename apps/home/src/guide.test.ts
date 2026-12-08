// Imran 2026-12-08: the Rung guide repeated each habit for every kind of work in all four columns, and Factory read
// as four copies of one habit. A habit now lands in exactly one place, and a step on hold is a placeholder.
import progress from "../tests/fixtures/progress.json";
import { describe, expect, it } from "vitest";
import { guideRows } from "./pages/Guide";
import type { Snapshot } from "./types";

const snap = progress as unknown as Snapshot;

describe("guideRows", () => {
  const rows = guideRows(snap.guide);

  it("puts every habit in exactly one place: the band, its own kind's cell, or a step on hold", () => {
    const placed = rows.flatMap((r) => [...r.shared, ...Object.values(r.own).flat(), ...r.heldMoves].map((m) => m.move_id));
    expect(placed.sort()).toEqual(snap.guide.map((m) => m.move_id).sort());
    expect(new Set(placed).size).toBe(placed.length);
  });

  it("keeps a habit for every kind of work out of the four columns", () => {
    for (const r of rows) for (const ms of Object.values(r.own)) expect(ms.every((m) => m.job !== "any")).toBe(true);
    expect(rows.find((r) => r.step === 1)?.shared.map((m) => m.move_id)).toEqual(["new_info"]);
  });

  it("gives every kind of work a habit of its own at every step that isn't on hold", () => {
    for (const r of rows.filter((x) => !x.held)) for (const [job, ms] of Object.entries(r.own)) expect(ms.length, `${job} ${r.step}`).toBeGreaterThan(0);
  });

  it("holds Factory: its step shows no habit, and keeps its habits only for their team tools", () => {
    const factory = rows.find((r) => r.step === 4)!;
    expect(factory.held).toBe(true);
    expect(factory.shared).toEqual([]);
    expect(Object.values(factory.own).flat()).toEqual([]);
    expect(factory.heldMoves.map((m) => m.move_id)).toEqual(["saved_workflow"]);
  });
});
