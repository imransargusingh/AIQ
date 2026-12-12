import { describe, expect, it } from "vitest";
import { AWAY_INSTALL_MS, awayInstallDue, backLine, backRefusedLine, checkOutcome, failedLine, minuteAsk, outcomeText } from "./updateNow";
import type { Update } from "./types";

const base: Update = {
  supported: true,
  mode: "auto",
  running: "0.1.3",
  note: "none",
  available: null,
  blocked: null,
  from: null,
  at_ms: null,
  message: null,
  reason: null,
  checked_ms: 1_000_000,
  check_error: null,
  latest: "v0.1.3",
  can_rollback: false,
};

describe("checkOutcome", () => {
  it("waits for the script to write a check time at or after the press (whole seconds)", () => {
    expect(checkOutcome(base, 1_002_000)).toBe("pending");
    expect(checkOutcome({ ...base, checked_ms: null }, 0)).toBe("pending");
    expect(checkOutcome(base, 1_000_900)).toBe("newest");
  });
  it("installs as soon as a download waits, even before the check time is read", () => {
    expect(checkOutcome({ ...base, note: "waiting", available: "v0.1.4", checked_ms: 0 }, 1_002_000)).toBe("found");
  });
  it("says a failed check, and a newer release the person went back from", () => {
    expect(checkOutcome({ ...base, check_error: "403" }, 1_000_000)).toBe("error");
    const skipped = { ...base, latest: "v0.1.10" };
    expect(checkOutcome(skipped, 1_000_000)).toBe("skipped");
    expect(outcomeText("skipped", skipped)).toBe("AIQ 0.1.10 is the version you went back from, so it isn't installed.");
    expect(outcomeText("newest", base)).toBe("You have the newest AIQ (0.1.3).");
  });
  it("treats an older or unparsable latest as up to date", () => {
    expect(checkOutcome({ ...base, latest: "v0.1.2" }, 1_000_000)).toBe("newest");
    expect(checkOutcome({ ...base, latest: "nightly" }, 1_000_000)).toBe("newest");
    expect(checkOutcome({ ...base, latest: null }, 1_000_000)).toBe("newest");
  });
});

describe("awayInstallDue (design auto-update U5n)", () => {
  const waiting: Update = { ...base, note: "waiting", available: "v0.1.4", blocked: "AIQ home is open" };
  const away = 5_000_000;
  it("installs a waiting update once Home has been in the background for 10 minutes", () => {
    expect(awayInstallDue(waiting, away, away + AWAY_INSTALL_MS, "idle")).toBe(true);
    expect(awayInstallDue(waiting, away, away + AWAY_INSTALL_MS - 1, "idle")).toBe(false);
  });
  it("never while the person is in the window, or a check or install already runs", () => {
    expect(awayInstallDue(waiting, null, away + 10 * AWAY_INSTALL_MS, "idle")).toBe(false);
    expect(awayInstallDue(waiting, away, away + AWAY_INSTALL_MS, "checking")).toBe(false);
    expect(awayInstallDue(waiting, away, away + AWAY_INSTALL_MS, "installing")).toBe(false);
  });
  it("only under Update automatically, only when something waits, only for an installed copy", () => {
    const t = away + AWAY_INSTALL_MS;
    expect(awayInstallDue({ ...waiting, mode: "ask" }, away, t, "idle")).toBe(false);
    expect(awayInstallDue({ ...waiting, mode: "off" }, away, t, "idle")).toBe(false);
    expect(awayInstallDue({ ...waiting, note: "none" }, away, t, "idle")).toBe(false);
    expect(awayInstallDue({ ...waiting, supported: false }, away, t, "idle")).toBe(false);
  });
});

describe("minuteAsk: one update ask a minute (laptop 2026-11-09 02:52:28Z race)", () => {
  const waiting: Update = { ...base, note: "waiting", available: "v0.1.29", blocked: "AIQ home is open" };
  const away = 5_000_000;
  const due = away + AWAY_INSTALL_MS;
  it("asks for the away install instead of the check when it is due", () => {
    expect(minuteAsk(waiting, away, due, "idle", false)).toBe("install_if_away");
  });
  it("asks for a check otherwise: in the window, too soon, on the tour, before the first snapshot", () => {
    expect(minuteAsk(waiting, null, due, "idle", false)).toBe("check_if_due");
    expect(minuteAsk(waiting, away, due - 1, "idle", false)).toBe("check_if_due");
    expect(minuteAsk(waiting, away, due, "idle", true)).toBe("check_if_due");
    expect(minuteAsk(null, away, due, "idle", false)).toBe("check_if_due");
    expect(minuteAsk({ ...waiting, note: "none" }, away, due, "idle", false)).toBe("check_if_due");
  });
});

describe("failedLine", () => {
  const f = { running: "0.1.54" };
  it("says what failed, why in the error's own words, and that the next check tries again", () => {
    expect(
      failedLine({ ...f, message: "installing v0.1.55 failed", reason: "aiq.exe was in use by another program" }),
    ).toBe("Installing v0.1.55 failed: aiq.exe was in use by another program. AIQ 0.1.54 kept; it tries again at the next check.");
  });
  it("reads an update.json from a script before 0.1.56 without saying the kept version twice or 'tomorrow' (devbox, 2026-11-13)", () => {
    const t = failedLine({ ...f, message: "installing v0.1.55 failed, so AIQ kept 0.1.54", reason: null });
    expect(t).toBe("Installing v0.1.55 failed. AIQ 0.1.54 kept; it tries again at the next check.");
    expect(t).not.toMatch(/tomorrow/);
  });
  it("still reads with no message, and keeps a checksum message whole", () => {
    expect(failedLine({ ...f, message: null, reason: null })).toBe("An update didn't install. AIQ 0.1.54 kept; it tries again at the next check.");
    expect(failedLine({ ...f, message: "the download of v0.1.55 did not match its checksum", reason: null })).toBe(
      "The download of v0.1.55 did not match its checksum. AIQ 0.1.54 kept; it tries again at the next check.",
    );
  });
});

// Whole-product review U: AIQ-UPDATE-HEALTH puts the version before back when the new one's core did not start, and
// refuses a way back to a version that cannot start here. Each line says why and which version runs.
describe("backLine and backRefusedLine", () => {
  const u = { running: "0.1.95", from: "0.1.96", message: null, reason: null };
  it("words a way back the person chose as before", () => {
    expect(backLine(u)).toBe("Back on AIQ 0.1.95. 0.1.96 won't install again by itself.");
  });
  it("says why when AIQ put the version before back itself", () => {
    expect(backLine({ ...u, message: "AIQ 0.1.96 didn't start", reason: "AIQ-STORE-OPEN: database is locked." })).toBe(
      "AIQ 0.1.96 didn't start: AIQ-STORE-OPEN: database is locked. Back on AIQ 0.1.95. 0.1.96 won't install again by itself.",
    );
  });
  it("says a way back was refused, why, and that the newer version runs", () => {
    const r = { running: "0.1.95", from: "0.1.94", message: "AIQ couldn't go back to 0.1.94", reason: "AIQ 0.1.94 can't read your data, which a newer AIQ already updated" };
    expect(backRefusedLine(r)).toBe("AIQ couldn't go back to 0.1.94: AIQ 0.1.94 can't read your data, which a newer AIQ already updated. AIQ 0.1.95 kept.");
    expect(backRefusedLine({ ...r, message: null, reason: null })).toBe("AIQ couldn't go back to 0.1.94. AIQ 0.1.95 kept.");
  });
});
