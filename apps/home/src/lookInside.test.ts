import { describe, expect, it } from "vitest";
import { hoursText, taskHours } from "./lookInside";
import type { TaskRow } from "./types";

describe("Look inside: when runs start", () => {
  it("says around the clock when 20 or more hours have runs", () => {
    expect(hoursText(Array(24).fill(3))).toBe("around the clock, night included");
    const h = Array(24).fill(0);
    for (let i = 0; i < 20; i++) h[i] = 1;
    expect(hoursText(h)).toBe("around the clock, night included");
  });
  it("gives the span from the first to the last hour with runs", () => {
    const h = Array(24).fill(0);
    h[9] = 4;
    h[17] = 1;
    expect(hoursText(h)).toBe("09:00 to 18:00");
    h[23] = 1;
    expect(hoursText(h)).toBe("09:00 to 00:00");
  });
  it("is null when nothing started", () => {
    expect(hoursText(Array(24).fill(0))).toBeNull();
  });
  it("counts only the folder's tasks, by local hour", () => {
    const t = (folder: string | null, first_ms: number) => ({ folder, first_ms }) as TaskRow;
    // 17:30 UTC is 09:30 at UTC-8; 07:00 UTC is 23:00 the day before.
    const h = taskHours([t("c:\\a", Date.UTC(2026, 11, 2, 17, 30)), t("c:\\a", Date.UTC(2026, 11, 2, 7)), t("c:\\b", 0), t(null, 0)], "c:\\a", -480);
    expect(h[9]).toBe(1);
    expect(h[23]).toBe(1);
    expect(h.reduce((a, b) => a + b, 0)).toBe(2);
  });
});
