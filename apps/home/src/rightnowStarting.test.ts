// A task whose first turn hasn't ended shows on Right now even while another task is open (DC-193). Devbox
// 2026-12-07: a /fleet task's first turn ran 11 minutes; Right now showed only the open status check, so the new task
// looked lost until its first turn ended.
import { describe, expect, it } from "vitest";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { RightNow } from "./pages/RightNow";
import type { Ctx } from "./ui";
import type { Snapshot, Starting } from "./types";
import fixture from "../tests/fixtures/live-many.json";

const base = fixture as unknown as Snapshot;
const noop = () => {};
const ctx = (snap: Snapshot) =>
  ({
    snap,
    go: noop,
    openTask: noop,
    openKind: noop,
    announce: noop,
    togglePause: noop,
    refresh: noop,
    project: null,
    setProject: noop,
    update: { phase: "idle", msg: null, run: noop },
    startTour: noop,
    openCheck: noop,
    theme: "system",
    setTheme: noop,
  }) as unknown as Ctx;
const fleet: Starting = {
  surface: "copilot-cli",
  first_ms: base.now_ms - 11 * 60_000,
  last_ms: base.now_ms - 60_000,
  prompts: 1,
  working: true,
  computer: null,
};
const html = (snap: Snapshot) => renderToStaticMarkup(createElement(RightNow, ctx(snap)));

describe("Right now shows a starting task beside open ones (DC-193)", () => {
  it("names the starting task while one task is open", () => {
    const out = html({ ...base, live: base.live.slice(0, 1), starting: [fleet] });
    expect(out).toContain('data-testid="right-now-starting"');
    expect(out).toContain("Also starting");
    expect(out).toContain("Copilot CLI");
    expect(out).toContain("1 prompt");
    expect(out).toContain("agent working");
  });
  it("names it while several tasks are open, and counts each starting task", () => {
    const out = html({ ...base, starting: [fleet, { ...fleet, first_ms: fleet.first_ms + 1, working: false }] });
    expect(out).toContain('data-testid="right-now-starting"');
    expect(out).toContain("Also starting: 2 tasks");
  });
  it("says nothing extra when no task is starting", () => {
    expect(html({ ...base, starting: [] })).not.toContain("right-now-starting");
  });
});
