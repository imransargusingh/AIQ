// Pure formatting and ordering helpers. No DOM, so vitest covers them directly.
import type { NoRung, NoRungCounts, TaskRow } from "./types";

export const RUNGS: { name: string; means: string }[] = [
  { name: "Assisted", means: "You ask AI for answers or pieces, and you do the work." },
  { name: "Directed", means: "You give the agent a clear goal, the context and the limits, and check what it gives you." },
  { name: "Delegated", means: "You hand the agent a whole outcome with done criteria. It makes the changes; you review." },
  { name: "Orchestrated", means: "A written spec drives several agents or steps, with automated checks between them." },
  { name: "Factory", means: "A saved, versioned workflow runs the work, for you and for others." },
];

/** A rung's name for text (aria labels, titles, sentences). On screen the rung's number is a badge before the
 *  name (`Rung` in ui.tsx), never "(2)" after it: beside counts a bracketed number reads as a count (DC-077). */
export const rungLabel = (rung: number) => RUNGS[rung - 1].name;

const JOBS: Record<string, string> = { code_change: "Code a change", write_doc: "Write a spec or doc", ask_research: "Ask or research", run_ship: "Run or ship it", unclassified: "No job fits" };
/** The job a task was judged to be. */
export const jobName = (j: string | null) => (j ? JOBS[j] ?? j : "Not analyzed yet");

const STATES: Record<string, string> = {
  judged: "",
  uncertain: "Uncertain",
  right_rung: "Right rung",
  blocked: "Capped by a blocker",
};
/** The text label every non-default judgment state carries (spec: never by colour alone). */
export const stateLabel = (s: string) => STATES[s] ?? s;

/** A task with no rung of its own (`TaskJudgment.no_rung`): what every view shows in place of a rung, and what
 *  the task does, which opens the task page's one line of explanation. */
export const NO_RUNG: Record<NoRung, { name: string; does: string }> = {
  progress_check: { name: "Progress check", does: "This checks on work already running" },
  release_notice: { name: "Release notice", does: "This only tells the agent that a release is out" },
};

/** The analyzed tasks a count leaves out, in words, one item each: the unsure ones, then each reason for no rung
 *  that has any (["1 unsure", "2 progress checks"]). Empty when there are none. Every place that names them
 *  shows these items (`LeftOut`). */
export const leftOut = (unsure: number, noRung: NoRungCounts) => [
  ...(unsure > 0 ? [`${unsure.toLocaleString("en-GB")} unsure`] : []),
  ...(Object.keys(NO_RUNG) as NoRung[]).filter((why) => noRung[why] > 0).map((why) => plural(noRung[why], NO_RUNG[why].name.toLowerCase())),
];

const TOOLS: Record<string, string> = { "claude-code": "Claude Code", "copilot-cli": "Copilot CLI", vscode: "VS Code" };
export const toolName = (t: string) => TOOLS[t] ?? t;

/** Copilot clients that run through the Copilot hooks under their own name (`TaskRow.client`). */
const CLIENTS: Record<string, string> = { "github/autopilot": "Copilot app" };
/** The tool a task ran in: the GitHub Copilot app by its own name, else its surface's (`toolName`). */
export const taskTool = (t: { tool: string; client?: string }) => (t.client && CLIENTS[t.client]) || toolName(t.tool);

/** The folder's own name, for a table cell. The full path is the title. */
export function folderName(path: string | null): string {
  if (!path) return "—";
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

/** A path for a row: the user folder as `~`, so the distinguishing part fits. The full path is the title. */
export function shortPath(path: string): string {
  return path.replace(/^[a-z]:[\\/]users[\\/][^\\/]+(?=[\\/]|$)/i, "~").replace(/^\/(home|Users)\/[^/]+(?=\/|$)/, "~");
}

const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const pad = (n: number) => String(n).padStart(2, "0");
const DAY = 86_400_000;

/** Local time as the core sees it: UTC ms plus the snapshot's offset. */
function local(ms: number, offsetMin: number) {
  return new Date(ms + offsetMin * 60_000);
}

export function clock(ms: number, offsetMin: number): string {
  const d = local(ms, offsetMin);
  return `${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())}`;
}

export function day(ms: number, offsetMin: number): string {
  const d = local(ms, offsetMin);
  return `${DAYS[d.getUTCDay()]} ${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]}`;
}

/** "3 Nov": the day without its weekday. */
export const shortDay = (ms: number, offsetMin: number) => day(ms, offsetMin).replace(/^\w+ /, "");

/** "Today 14:05", "Yesterday 09:12", "Sat 31 Oct 18:40". */
export function when(ms: number, nowMs: number, offsetMin: number): string {
  const dayOf = (x: number) => Math.floor((x + offsetMin * 60_000) / DAY);
  const diff = dayOf(nowMs) - dayOf(ms);
  const prefix = diff === 0 ? "Today" : diff === 1 ? "Yesterday" : day(ms, offsetMin);
  return `${prefix} ${clock(ms, offsetMin)}`;
}

export function bytes(b: number): string {
  if (b >= 1 << 20) return `${(b / (1 << 20)).toFixed(1)} MB`;
  if (b >= 1 << 10) return `${Math.round(b / (1 << 10))} KB`;
  return `${b} bytes`;
}

/** Tip text is written to follow "AIQ tip:" in a terminal, so it starts lower case; shown alone it needs a capital. */
export const sentence = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

export const plural = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString("en-GB")} ${n === 1 ? one : many}`;

export type SortKey = "when" | "prompts" | "tool";
export type Dir = 1 | -1;

export function sortTasks(tasks: TaskRow[], key: SortKey, dir: Dir): TaskRow[] {
  const by: Record<SortKey, (t: TaskRow) => number | string> = {
    when: (t) => t.first_ms,
    prompts: (t) => t.prompts,
    tool: (t) => toolName(t.tool),
  };
  const f = by[key];
  return [...tasks].sort((a, b) => {
    const x = f(a), y = f(b);
    const c = x < y ? -1 : x > y ? 1 : 0;
    return c !== 0 ? c * dir : b.first_ms - a.first_ms;
  });
}

export const NOT_CLASSIFIED = "Not classified yet";
/** The task's job in words: the analysis's, else the first-prompt label's (the Right now card's estimate), so the list
 *  and the card never name one task two ways (Imran 2026-12-04). */
export const jobOf = (t: TaskRow) => {
  const job = t.job ?? t.so_far?.job;
  return job ? jobName(job) : NOT_CLASSIFIED;
};
/** The task's kind in words: the analysis's, else the first-prompt label's; null when neither names one. */
export const kindOf = (t: TaskRow) => (t.job ? (t.judgment?.task_type_label ?? null) : (t.so_far?.kind ?? null));
/** Hover text for a job named from the first prompt only. */
export const SO_FAR = "From the first prompt. The analysis replaces it when the task ends.";

/** Job filter options: "All" plus each job present. Buttons up to 4 jobs, a dropdown beyond (spec). */
export function jobOptions(tasks: TaskRow[]): { options: string[]; dropdown: boolean } {
  const jobs = [...new Set(tasks.map(jobOf))].sort();
  return { options: ["All", ...jobs], dropdown: jobs.length > 4 };
}

/** Times a week for a table cell: "1.6", or "under 1". */
export const perWeekShort = (n: number) => (n < 1 ? "under 1" : Number.isInteger(n) ? String(n) : n.toFixed(1));
