// The team's "Tool to try" line (team tips file, aiq.team-tips.v1). Home is AIQ's own window, so it shows the
// line for every tip; Claude Code never does (that rule lives in the terminal renderers).
import type { Snapshot, TeamTips, TeamTool } from "./types";
import { when } from "./format";

const NEXT = "next_rung.";

/** The team's tool for a habit, by move id or by a next-step tip's id; undefined for other tips. */
export function teamTool(snap: Pick<Snapshot, "team_tips">, id: string): TeamTool | undefined {
  const moveId = id.startsWith(NEXT) ? id.slice(NEXT.length) : id;
  return snap.team_tips?.tools.find((t) => t.move_id === moveId);
}

export function TeamToolLine({ t }: { t: TeamTool | undefined }) {
  if (!t) return null;
  return (
    <div className="team-tool">
      <b>Tool to try:</b> {t.tool}: {t.how}
      {t.link && <div className="meta">Guide: {t.link}</div>}
      <div className="meta">From your team tips file</div>
    </div>
  );
}

/** Rung guide panel: the team's tool for the picked habit, named large enough to find. */
export function TeamToolBox({ t }: { t: TeamTool | undefined }) {
  if (!t) return null;
  return (
    <div className="team-tool gd-teambox" data-testid="team-tool">
      <span className="gd-team">Team</span>
      <span className="meta">Your team uses</span>
      <b className="gd-teamname">{t.tool}</b>
      <span>{t.how}</span>
      {t.link && <span className="meta">Guide: {t.link}</span>}
    </div>
  );
}

/** Settings > Team tips: where the lines come from, in words, and the one action that fits. Never the repo address. */
export function teamTipsText(t: TeamTips): { line: string; action?: { label: string; does: "off" | "auto" | "sign_in" } } {
  const n = t.tools.length;
  const habits = `${n} ${n === 1 ? "habit has" : "habits have"} a Tool to try line`;
  switch (t.state) {
    case "download":
      if (t.source === "repo")
        return { line: `${habits}. AIQ gets them from the repo you chose every hour.`, action: { label: "Stop using", does: "off" } };
      return { line: `${habits}. AIQ gets them from your team's repo every hour.`, action: { label: "Stop using", does: "off" } };
    case "chosen":
      return { line: `${habits}, from the folder you chose.`, action: { label: "Stop using", does: "off" } };
    case "off":
      return { line: "Off. Tips show without your team's tools.", action: { label: "Use again", does: "auto" } };
    case "sign_in":
      return { line: "Sign in to your team's GitHub once, and tips can name the tools your team uses.", action: { label: "Sign in", does: "sign_in" } };
    case "no_git":
      return { line: "Install Git for Windows, and tips can name the tools your team uses." };
    default:
      return { line: "No team tool suggestions." };
  }
}

/** Refresh now fits only when AIQ downloads the lines from a repo and nothing else is in the way (off, a chosen folder,
 * Git missing, or a sign-in, whose own button already retries). */
export function canRefresh(t: TeamTips): boolean {
  return (t.source === "built_in" || t.source === "repo") && (t.state === "download" || t.state === "none");
}

const FAILED = new Set(["no_access", "git_timeout", "git_failed"]);

/** Under the row: when AIQ last checked the repo and, after a failed check, how old the copy in use is. */
export function refreshLine(t: TeamTips, nowMs: number, offsetMin: number): string | null {
  if (t.source !== "built_in" && t.source !== "repo") return null;
  if (t.state === "off" || t.state === "chosen" || t.checked_ms == null) return null;
  const checked = `Last checked ${since(t.checked_ms, nowMs, offsetMin)}.`;
  if (t.outcome === "unchanged") return `${checked} Nothing changed.`;
  if (t.outcome === "updated" || t.outcome === "downloaded") return `${checked} Got your team's latest tips.`;
  if (!FAILED.has(t.outcome ?? "")) return checked;
  return t.got_ms != null
    ? `${checked} AIQ couldn't reach the repo then, so it uses its copy from ${lower(when(t.got_ms, nowMs, offsetMin))}.`
    : `${checked} AIQ couldn't reach the repo then.`;
}

/** What Refresh now found, said once after the click. */
export function refreshSaid(t: TeamTips | undefined): string {
  switch (t?.outcome) {
    case "downloaded":
      return "Got your team's tips.";
    case "updated":
      return "Got your team's latest tips.";
    case "unchanged":
      return "Up to date. Nothing changed since the last check.";
    case "no_access":
      return "AIQ couldn't reach your team's repo. If you're online, try Sign in.";
    case "git_timeout":
      return "Your team's repo took too long to answer. Try again later.";
    case "git_missing":
      return "AIQ needs Git for Windows to get your team's tips.";
    default:
      return "AIQ couldn't get your team's tips just now. Try again later.";
  }
}

const lower = (s: string) => s.replace(/^(Today|Yesterday)/, (w) => w.toLowerCase());

/** "just now", "12 min ago", else "today 09:14" / "yesterday 18:40" / "Sat 31 Oct 18:40". */
function since(ms: number, nowMs: number, offsetMin: number): string {
  const m = Math.round((nowMs - ms) / 60_000);
  if (m < 1) return "just now";
  if (m < 60) return `${m} min ago`;
  return lower(when(ms, nowMs, offsetMin));
}
