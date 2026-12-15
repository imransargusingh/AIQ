import { describe, expect, it } from "vitest";
import { DAY, fisherP, kindsOn, ladder, mixHeadline, rungCounts, shift, type Five } from "./mix";
import type { Snapshot, TaskRow } from "./types";
import coaching from "../tests/fixtures/coaching.json";
import full from "../tests/fixtures/full.json";
import noRung from "../tests/fixtures/no-rung.json";
import progress from "../tests/fixtures/progress.json";

const FX = { coaching, full, progress, "no-rung": noRung } as unknown as Record<string, Snapshot>;
const fx = (n: string) => FX[n];
const NAMES = ["Assisted", "Directed", "Delegated", "Orchestrated", "Factory"];
const name = (i: number) => NAMES[i];

describe("rung mix agrees with the core", () => {
  // "no-rung" holds tasks with no rung of their own: the core leaves them out of home.rungs, and so must this.
  for (const f of ["full", "coaching", "progress", "no-rung"]) {
    it(`${f}: rung counts over the window equal home.rungs, and the kinds on each rung add up to it`, () => {
      const s = fx(f);
      const n = rungCounts(s.tasks, s.now_ms - s.home.window_days * DAY, s.now_ms + 1);
      expect(n).toEqual(s.home.rungs);
      n.forEach((v, i) => expect(kindsOn(s.tasks, i).reduce((a, k) => a + k.n, 0)).toBe(v));
    });
  }
});

const t = (first_ms: number, current: number, state = "judged", label: string | null = "Writing tests"): TaskRow =>
  ({ first_ms, judgment: { current, state, task_type_label: label } }) as unknown as TaskRow;

describe("shift", () => {
  const now = 100 * DAY;
  const recent = [...Array(8)].map(() => t(now - DAY, 1)).concat([t(now - DAY, 3), t(now - DAY, 3)]);
  const earlier = [...Array(10)].map(() => t(now - 20 * DAY, 1));
  it("says how many share points each rung moved, last half against the one before", () => {
    expect(shift([...recent, ...earlier], now, 14, 10)).toEqual({
      points: [-20, 0, 20, 0, 0],
      sure: [false, false, false, false, false],
      recent: 10,
      earlier: 10,
      days: 14,
    });
  });
  it("says nothing while a half has too few counted tasks, and never counts Uncertain", () => {
    expect(shift([...recent, ...earlier.slice(1), t(now - 20 * DAY, 2, "uncertain")], now, 14, 10)).toBeNull();
  });
});

describe("fisherP", () => {
  it("gives the core's numbers (crates/aiq-domain/src/coach.rs fisher_p tests)", () => {
    expect(fisherP(0, 3, 4, 4)).toBeCloseTo(1 / 35, 6);
    expect(fisherP(4, 7, 6, 18)).toBeCloseTo(0.378, 3);
    expect(fisherP(2, 12, 9, 14)).toBeCloseTo(0.021, 3);
    expect(fisherP(2, 7, 11, 11)).toBeCloseTo(0.002, 3);
    expect(fisherP(3, 6, 3, 6)).toBeCloseTo(1, 9);
    expect(fisherP(1, 0, 3, 4)).toBe(1);
  });
});

describe("Home's sentence on a steady mix (review P)", () => {
  // Before: a growing or shrinking rung was named on 50% to 96% of looks with a mix that never changes.
  it("rarely names a trend that isn't there, and still finds a real one", () => {
    let seed = 12345;
    const rnd = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
    const tasks = (n: number, mix: number[], from: number) =>
      [...Array(n)].map(() => {
        let u = rnd();
        let j = 0;
        while (j < 4 && u >= mix[j]) u -= mix[j++];
        return t(from, j + 1);
      });
    const now = 100 * DAY;
    const named = (n: number, before: number[], after: number[], looks: number) => {
      let k = 0;
      for (let l = 0; l < looks; l++) {
        const all = [...tasks(n, after, now - DAY), ...tasks(n, before, now - 20 * DAY)];
        if (/growing|shrinking/.test(mixHeadline(rungCounts(all, 0, now + 1), shift(all, now, 14, 10), name))) k++;
      }
      return k / looks;
    };
    for (const n of [10, 30, 100]) {
      for (const mix of [[0.8, 0.07, 0.13], [0.4, 0.3, 0.3], [0.2, 0.5, 0.2, 0.1], [0.5, 0.5]]) {
        expect(named(n, mix, mix, 400), `${n} a half at ${mix}`).toBeLessThanOrEqual(0.2);
      }
    }
    expect(named(100, [0.6, 0.4], [0.4, 0.6], 200)).toBeGreaterThan(0.6);
    // Not a speed check: 5,000 looks take ~2.5 s on CI, and a busy runner once passed vitest's default 5 s (DC-219).
  }, 30_000);
});

describe("mixHeadline", () => {
  const r: Five = [218, 19, 33, 0, 0];
  it("names the main rung, then the biggest move of 3 points or more", () => {
    expect(mixHeadline(r, null, name)).toBe("Most of your work is Assisted.");
    const sure = [true, true, true, true, true];
    const s = (points: Five, ok = sure) => ({ points, sure: ok, recent: 1, earlier: 1, days: 14 });
    expect(mixHeadline(r, s([-5, -1, 6, 0, 0]), name)).toBe("Most of your work is Assisted. Delegated is growing: up 6 points.");
    expect(mixHeadline(r, s([2, -2, 0, 0, 0]), name)).toBe("Most of your work is Assisted. The mix is about the same as the 14 days before.");
    expect(mixHeadline([3, 6, 6, 0, 0], s([0, 4, -4, 0, 0]), name)).toBe("Directed is your most common rung. Delegated is shrinking: down 4 points.");
    // Review P: a change within chance is never named, however many points it shows.
    const chance = [false, false, true, false, false];
    expect(mixHeadline(r, s([-15, -1, 6, 0, 0], chance), name)).toBe("Most of your work is Assisted. Delegated is growing: up 6 points.");
    expect(mixHeadline(r, s([-15, 15, 0, 0, 0], [false, false, false, false, false]), name)).toBe(
      "Most of your work is Assisted. The mix is about the same as the 14 days before.",
    );
    expect(mixHeadline([0, 0, 0, 0, 0], null, name)).toBe("");
    expect(mixHeadline([1, 2, 0, 0, 0], null, name, false)).toBe("Directed is your most common rung so far.");
  });
});

describe("ladder", () => {
  it("shows kinds with a reading or a next step, movers first in their pack, the rest as more", () => {
    const { shown, more } = ladder(fx("progress").coaching);
    expect(shown.map((r) => [r.label, r.now, r.before, r.next])).toEqual([
      ["Writing tests", 3, 2, 4],
      ["Building or adding a feature", 3, null, 4],
      ["Fixing a bug, test or build error", 1, null, null],
      ["Writing a spec or PRD", 2, 3, 3],
    ]);
    expect(more.map((r) => r.label)).toEqual(["Refactoring or cleaning up"]);
    // Building or adding a feature's typical rung went 1 -> 3 by chance only: drawn where it is, no ring, no arrow.
    expect(shown.find((r) => r.label === "Building or adding a feature")!.trend).toBe("same");
  });
  it("a kind with a next step but too few tasks to say still shows, from its typical rung", () => {
    const { shown, more } = ladder(fx("coaching").coaching);
    expect(shown.map((r) => [r.label, r.now, r.before, r.next, r.recent])).toEqual([
      ["Writing tests", 3, null, 4, null],
      ["Writing a spec or PRD", 2, null, 3, null],
    ]);
    expect(more.map((r) => r.label).sort()).toEqual(["Fixing a bug, test or build error", "Refactoring or cleaning up"]);
  });
});
