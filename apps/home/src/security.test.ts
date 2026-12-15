import { describe, expect, it } from "vitest";
import { explain, note, sentences } from "./security";
import type { WindowsSecurity } from "./types";
import readme from "../../../README.md?raw";
import site from "../../../site/index.html?raw";
import txt from "../../../packaging/windows/README.txt?raw";

const DEC_11 = Date.UTC(2026, 11, 11, 9, 0);
const base: WindowsSecurity = {
  read: true,
  blocked: 3,
  flagged: 0,
  first_ms: DEC_11,
  newest_ms: DEC_11 + 86_400_000,
  home_flagged_ms: null,
  prompts_arrived: true,
  files: { state: "match", version: "0.1.100", checked_at: "2026-12-15T05:00:00Z" },
};

describe("Windows Security note (design windows-security-note)", () => {
  it("shows when Windows stopped AIQ, says the prompts arrived, and stays gone once dismissed until a newer block", () => {
    const n = note(base, 0);
    expect(n?.head).toBe("Windows Security stopped part of AIQ 3 times in the last 7 days");
    expect(n?.sub).toBe("Your prompts all arrived. Here's what the message means and your choices.");
    expect(note(base, base.newest_ms!)).toBeNull();
    expect(note({ ...base, newest_ms: base.newest_ms! + 1 }, base.newest_ms!)).not.toBeNull();
  });

  it("says nothing when the log wasn't read or nothing happened", () => {
    expect(note(null, 0)).toBeNull();
    expect(note({ ...base, read: false }, 0)).toBeNull();
    expect(note({ ...base, blocked: 0 }, 0)).toBeNull();
  });

  it("explains a blocked start: nothing to do, keep Windows Security on, and no follow-up with IT", () => {
    const e = explain(base, 0);
    expect(e.title).toBe('Why Windows showed "Risky action blocked"');
    expect(e.affected).toBe("Windows stopped AIQ 3 times since Fri 11 Dec. Your prompts all arrived. Nothing outside AIQ was changed.");
    expect(e.files?.text).toBe("The AIQ files on this computer match AIQ 0.1.100 as published on GitHub.");
    expect(e.choices.map((c) => c.lead)).toEqual(["Nothing to do.", "Don't turn off Windows Security"]);
    const all = sentences(e);
    // Imran 2026-12-15: "there is no action the user needs to take to follow up with IT".
    expect(all).not.toMatch(/note for IT|ask (your )?IT|contact|exception|help ?desk/i);
    for (const bad of ["watch", "monitor", "judge", "virus"]) expect(all.toLowerCase()).not.toContain(bad);
  });

  it("never claims the files match unless the update check compared them for this version", () => {
    expect(explain({ ...base, files: { state: "unknown", version: "0.1.100", checked_at: null } }, 0).files).toBeNull();
    const differ = explain({ ...base, files: { state: "differ", version: "0.1.100", checked_at: null } }, 0);
    expect(differ.files?.mark).toBe("warn");
    expect(differ.files?.text).toContain("don't match AIQ 0.1.100");
  });

  it("explains a flagged AIQ Home with the person's own choices, and the allow line leans on the files check only when it matched", () => {
    const av = { ...base, blocked: 0, flagged: 1, home_flagged_ms: DEC_11 };
    const e = explain(av, 0);
    expect(e.title).toBe("Why Windows Security flagged AIQ");
    expect(e.affected).toContain("That file was AIQ Home, so it may not open until it's allowed.");
    expect(e.choices.map((c) => c.lead)).toEqual([
      "Not sure? Leave it as Windows Security set it.",
      "If you trust it, allow it",
      "Report it to Microsoft as a mistake",
      "Don't turn off Windows Security",
    ]);
    expect(e.choices[1].rest).toContain("the one AIQ published");
    const unchecked = explain({ ...av, files: { state: "unknown", version: "0.1.100", checked_at: null } }, 0);
    expect(unchecked.choices[1].rest).not.toContain("the one AIQ published");
    expect(note(av, 0)?.head).toBe("Windows Security flagged an AIQ file once in the last 7 days");
  });

  it("still explains both messages in general when opened from Settings with nothing read", () => {
    const e = explain(null, 0);
    expect(e.affected).toBe("Windows Security hasn't stopped AIQ in the last 7 days.");
    expect(e.files).toBeNull();
  });
});

describe("the same answers wherever AIQ explains it", () => {
  it("README, the install page and the zip's README.txt give the four answers and ask no follow-up with IT", () => {
    for (const doc of [readme, site]) {
      for (const say of ['"Risky action blocked"', '"Unwanted software" about an AIQ file', "Is AIQ safe to allow?", "There's nothing you need to do.", "turn off Windows Security or its rules", "FILES-SHA256SUMS"])
        expect(doc).toContain(say);
    }
    expect(site).toContain('id="windows-security"');
    expect(txt).toContain("https://imransargusingh.github.io/AIQ/#windows-security");
    const section = (doc: string, from: string, end: string) => {
      const i = doc.indexOf(from);
      return doc.slice(i, doc.indexOf(end, i + from.length));
    };
    for (const s of [section(readme, "### If Windows Security stops AIQ", "\n#"), section(site, 'id="windows-security"', "</section>")])
      expect(s).not.toMatch(/note for IT|ask (your )?IT|IT team|contact|exception|help ?desk/i);
  });
});
