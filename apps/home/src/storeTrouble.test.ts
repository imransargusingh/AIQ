import { describe, expect, it } from "vitest";
import { coreTrouble, storeTrouble } from "./storeTrouble";

// Whole-product review U: a lock, a full disk and a store from a newer AIQ each say what happened and what to do.
describe("storeTrouble", () => {
  it("names a full disk, not other AIQ windows", () => {
    const t = storeTrouble("AIQ-HOME-STORE-READ: AIQ-STORE-WRITE: database or disk is full");
    expect(t.lead).toContain("disk is full");
    expect(t.advice).not.toContain("Close other AIQ windows");
  });
  it("names a store a newer AIQ wrote", () => {
    const t = storeTrouble("AIQ-HOME-STORE-READ: AIQ's store C:\\x\\aiq.db is format 99, newer than this aiq knows (up to 14).");
    expect(t.lead).toContain("a newer AIQ");
    expect(t.advice).toContain("Install the newest AIQ");
  });
  it("keeps the advice to close other windows for a lock", () => {
    expect(storeTrouble("AIQ-STORE-OPEN: database is locked").advice).toContain("Close other AIQ windows");
  });
  it("says try again for anything else", () => {
    expect(storeTrouble("AIQ-HOME-STORE-READ: something else").lead).toBe("AIQ can't open its data right now.");
  });
});

describe("coreTrouble", () => {
  it("does not say it keeps trying when the core can't read the store", () => {
    expect(coreTrouble("AIQ-STORE-MIGRATION").advice).not.toContain("keeps trying");
  });
  it("keeps trying for any other start failure", () => {
    expect(coreTrouble("AIQ-HOME-CORE-START")).toEqual({ lead: "AIQ couldn't start.", advice: "It keeps trying." });
    expect(coreTrouble(null).advice).toBe("It keeps trying.");
  });
});
