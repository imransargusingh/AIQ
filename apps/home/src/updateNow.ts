// "Update now" (design auto-update U5h, Imran 2026-11-04): one press checks, downloads and installs. A waiting
// update installs at once; otherwise AIQ home runs the check with the window open, watches update.json through
// the snapshot, and installs as soon as the download is checked. Every step shows on screen, not only to
// screen readers (2026-11-04 laptop: "Check for updates now" said nothing, so it was pressed twice).
import type { Update } from "./types";

export type UpdatePhase = "idle" | "checking" | "installing";

export const ver = (v: string | null | undefined) => (v ?? "").replace(/^v/, "");

/** `1.2.3` as numbers; null for anything else. */
function nums(v: string): number[] | null {
  const p = ver(v).split(".").map(Number);
  return p.every((n) => Number.isInteger(n) && n >= 0) ? p : null;
}

function newer(a: string, b: string): boolean {
  const x = nums(a);
  const y = nums(b);
  if (!x || !y) return false;
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0);
    if (d) return d > 0;
  }
  return false;
}

/** What a check started at `since` (ms) came to, read from the snapshot. `pending` until the script writes its
 * check time (whole seconds, so a second of slack). */
export function checkOutcome(u: Update, since: number): "pending" | "found" | "newest" | "skipped" | "error" {
  if (u.note === "waiting") return "found";
  if (u.checked_ms == null || u.checked_ms < since - 1000) return "pending";
  if (u.check_error) return "error";
  if (u.latest && newer(u.latest, u.running)) return "skipped";
  return "newest";
}

/** The sentence for an outcome; null for found (it installs) and pending. */
export function outcomeText(o: ReturnType<typeof checkOutcome>, u: Update): string | null {
  switch (o) {
    case "newest":
      return `You have the newest AIQ (${ver(u.running)}).`;
    case "skipped":
      return `AIQ ${ver(u.latest)} is the version you went back from, so it isn't installed.`;
    case "error":
      return "Couldn't reach GitHub. Try again in a few minutes.";
    default:
      return null;
  }
}

/** How long Home waits for a check before saying it is still running. */
export const CHECK_WAIT_MS = 180_000;
export const CHECK_POLL_MS = 2_000;

/** AIQ home installs a waiting update by itself once its window has been in the background this long (design
 * auto-update U5n; crates/aiq-core/src/update.rs AWAY_INSTALL_MS). Laptop, 2026-11-08: Home stayed open for
 * hours, so 0.1.19 to 0.1.21 each downloaded and none installed. */
export const AWAY_INSTALL_MS = 10 * 60_000;

/** Should Home ask the shell for an away install now? `awaySince`: when the window last lost focus or was
 * minimised, null while the person is in it. The shell checks the rest again (the stored setting, a try in the
 * last 30 minutes), so this only keeps Home from asking when nothing can happen. */
export function awayInstallDue(u: Update, awaySince: number | null, now: number, phase: UpdatePhase): boolean {
  return (
    u.supported &&
    u.mode === "auto" &&
    u.note === "waiting" &&
    phase === "idle" &&
    awaySince !== null &&
    now - awaySince >= AWAY_INSTALL_MS
  );
}

/** Home's once-a-minute ask: the away install when it is due, else a check (the shell checks only when one is due,
 * and turns an away install it holds back into that check). One ask a minute, never both: laptop 2026-11-09
 * 02:52:28Z, a check and an away install started 18 ms apart, the check took the update lock and the install gave
 * up, so 0.1.29 stayed waiting. No away install during the tour. */
export function minuteAsk(
  u: Update | null,
  awaySince: number | null,
  now: number,
  phase: UpdatePhase,
  touring: boolean,
): "install_if_away" | "check_if_due" {
  return u && !touring && awayInstallDue(u, awaySince, now, phase) ? "install_if_away" : "check_if_due";
}

/** The failed-update sentence: what failed, why in the error's own words when the script recorded it (update.json
 * `reason`, AIQ-UPDATE-REASON), and when it tries again. A failed install leaves nothing waiting, so the next check
 * downloads the release again and it installs as any update does: "tomorrow" was untrue (devbox, 2026-11-13: it
 * failed again on every Check for updates). A script before 0.1.56 put "so AIQ kept <version>" in the message and
 * gave no reason; that tail is dropped so the kept version is said once (`aiq update` does the same:
 * crates/aiq-core/src/update.rs `failed_lead`). */
/** Back on the version before: the person went back, or the new version's core did not start and upgrade.ps1 put
 * the one before back (AIQ-UPDATE-HEALTH: `message` and `reason` say why). */
export function backLine(u: Pick<Update, "message" | "reason" | "running" | "from">): string {
  const from = u.from ? ver(u.from) : "That version";
  const m = (u.message ?? "").trim().replace(/\.+$/, "");
  const why = u.reason?.trim().replace(/\.+$/, "");
  const lead = m ? `${m.charAt(0).toUpperCase()}${m.slice(1)}${why ? `: ${why}` : ""}. ` : "";
  return `${lead}Back on AIQ ${ver(u.running)}. ${from} won't install again by itself.`;
}

/** Going back was refused: the older version's core did not start (most often it can't read a store a newer AIQ
 * already updated), so the newer one was put back (AIQ-UPDATE-HEALTH). */
export function backRefusedLine(u: Pick<Update, "message" | "reason" | "running" | "from">): string {
  const m = (u.message ?? "").trim().replace(/\.+$/, "") || `AIQ couldn't go back to ${u.from ? ver(u.from) : "the version before"}`;
  const why = u.reason?.trim().replace(/\.+$/, "");
  return `${m.charAt(0).toUpperCase()}${m.slice(1)}${why ? `: ${why}` : ""}. AIQ ${ver(u.running)} kept.`;
}

export function failedLine(u: Pick<Update, "message" | "reason" | "running">): string {
  const m = (u.message ?? "").trim();
  const lead = (m ? m.split(", so AIQ kept ")[0] : "an update didn't install").replace(/\.+$/, "");
  const why = u.reason?.trim().replace(/\.+$/, "");
  return `${lead.charAt(0).toUpperCase()}${lead.slice(1)}${why ? `: ${why}` : ""}. AIQ ${ver(u.running)} kept; it tries again at the next check.`;
}
