import { describe, expect, it } from "vitest";
import { canRefresh, refreshLine, refreshSaid, teamTipsText, teamTool } from "./team";

const snap = { team_tips: { set: true, state: "download" as const, repo: true, problem: null, tools: [{ move_id: "check_code", tool: "T", how: "h." }], source: "built_in" as const, chosen_repo: null, folder: null } };

describe("teamTool", () => {
  it("finds a habit's tool by move id or next-step tip id, and nothing for other tips", () => {
    expect(teamTool(snap, "check_code")?.tool).toBe("T");
    expect(teamTool(snap, "next_rung.check_code")?.tool).toBe("T");
    expect(teamTool(snap, "next_rung.brief")).toBeUndefined();
    expect(teamTool(snap, "reprompt.add-what-changed")).toBeUndefined();
    expect(teamTool({}, "check_code")).toBeUndefined();
  });
});

describe("teamTipsText", () => {
  it("says where the lines come from and offers the one action that fits, never an address", () => {
    const t = snap.team_tips;
    expect(teamTipsText(t)).toEqual({ line: "1 habit has a Tool to try line. AIQ gets them from your team's repo every hour.", action: { label: "Stop using", does: "off" } });
    expect(teamTipsText({ ...t, state: "off" }).action?.does).toBe("auto");
    expect(teamTipsText({ ...t, state: "sign_in", tools: [] }).action?.does).toBe("sign_in");
    expect(teamTipsText({ ...t, state: "no_git" }).action).toBeUndefined();
    for (const state of ["download", "chosen", "off", "sign_in", "no_git", "none"] as const) {
      expect(teamTipsText({ ...t, state }).line).not.toMatch(/https?:|ghe\.com|github\.com/);
    }
  });
});

describe("Refresh now (Imran 2026-12-08)", () => {
  const t = snap.team_tips;
  const now = Date.UTC(2026, 11, 8, 15, 0);
  it("is offered only when AIQ downloads from a repo and nothing else is in the way", () => {
    expect(canRefresh(t)).toBe(true);
    expect(canRefresh({ ...t, source: "repo", state: "none" })).toBe(true);
    for (const state of ["off", "chosen", "sign_in", "no_git"] as const) expect(canRefresh({ ...t, state })).toBe(false);
    expect(canRefresh({ ...t, source: "folder", state: "chosen" })).toBe(false);
    expect(canRefresh({ ...t, source: "none", state: "none" })).toBe(false);
  });
  it("says when AIQ last checked and, after a failed check, how old the copy in use is", () => {
    expect(refreshLine(t, now, 0)).toBeNull();
    expect(refreshLine({ ...t, outcome: "unchanged", checked_ms: now }, now, 0)).toBe("Last checked just now. Nothing changed.");
    expect(refreshLine({ ...t, outcome: "updated", checked_ms: now - 5 * 60_000 }, now, 0)).toBe("Last checked 5 min ago. Got your team's latest tips.");
    expect(refreshLine({ ...t, outcome: "unchanged", checked_ms: now - 3 * 3_600_000 }, now, 0)).toBe("Last checked today 12:00. Nothing changed.");
    expect(refreshLine({ ...t, outcome: "no_access", checked_ms: now - 60_000, got_ms: now - 86_400_000 }, now, 0)).toBe(
      "Last checked 1 min ago. AIQ couldn't reach the repo then, so it uses its copy from yesterday 15:00.",
    );
    expect(refreshLine({ ...t, state: "chosen", source: "folder", checked_ms: now }, now, 0)).toBeNull();
  });
  it("tells no changes from new lines from a failure, in words with no address or code", () => {
    expect(refreshSaid({ ...t, outcome: "unchanged" })).toMatch(/^Up to date/);
    expect(refreshSaid({ ...t, outcome: "updated" })).toMatch(/latest/);
    expect(refreshSaid({ ...t, outcome: "no_access" })).toMatch(/couldn't reach/);
    for (const outcome of ["downloaded", "updated", "unchanged", "no_access", "git_timeout", "git_missing", null]) {
      expect(refreshSaid({ ...t, outcome })).not.toMatch(/https?:|_/);
    }
  });
});
