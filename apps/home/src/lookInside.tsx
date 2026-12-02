// "Look inside" a folder AIQ set aside as automated (thread "Let users inspect set-aside folders", 2026-12-02):
// what the left-out runs started with, when they start next to the person's counted tasks there, and the newest
// runs, so "Count this folder" is a choice made on evidence. The prompts come from `aiq aside <folder> --json`,
// read just now from each tool's own history with secrets removed; AIQ stores none of it.
import { useEffect, useState } from "react";
import { api } from "./api";
import { plural, toolName, when } from "./format";
import type { Ctx } from "./ui";
import type { Peek, SetAside, TaskRow } from "./types";

/** "last today 13:08": `when` inside a sentence. */
const lastAt = (ms: number, nowMs: number, offsetMin: number) =>
  `last ${when(ms, nowMs, offsetMin).replace(/^(Today|Yesterday)/, (w) => w.toLowerCase())}`;

/** Why one run was left out, in a few words (the core's reason or the import's strongest signal). */
export const RUN_WHY: Record<string, string> = {
  template: "Same first prompt",
  burst: "Many at once",
  folder: "Folder mostly runs by an app",
  program: "Started by a program",
  projects: "Claude's own session",
  "aiq-check": "AIQ's own test",
};

const GROUPS_SHOWN = 5;
const RUNS_SHOWN = 3;
const RUNS_MORE = 20;

/** Each task's local start hour (0 = midnight), counted per hour, for tasks in `folder`. */
export function taskHours(tasks: TaskRow[], folder: string, offsetMin: number): number[] {
  const h = Array<number>(24).fill(0);
  for (const t of tasks) {
    if (t.folder !== folder) continue;
    const min = (((Math.floor(t.first_ms / 60_000) + offsetMin) % 1440) + 1440) % 1440;
    h[Math.floor(min / 60)] += 1;
  }
  return h;
}

const hh = (h: number) => `${String(h % 24).padStart(2, "0")}:00`;

/** When runs start, in words: "around the clock, night included" when 20+ hours of the day have runs, else the
 * span from the first to the last hour with any. Null when there are none. */
export function hoursText(hours: number[]): string | null {
  const used = hours.map((n, i) => (n > 0 ? i : -1)).filter((i) => i >= 0);
  if (used.length === 0) return null;
  if (used.length >= 20) return "around the clock, night included";
  return `${hh(used[0])} to ${hh(used[used.length - 1] + 1)}`;
}

function Strip({ label, hours, tone }: { label: string; hours: number[]; tone: "out" | "in" }) {
  const max = Math.max(1, ...hours);
  const text = hoursText(hours);
  return (
    <div className="peek-hrow">
      <span className="meta">{label}</span>
      <div className={`peek-hours ${tone}`} role="img" aria-label={`${label}: ${text ?? "none"}`}>
        {hours.map((n, i) => (
          <i key={i} style={{ height: n === 0 ? 0 : `${Math.max(8, Math.round((n / max) * 100))}%` }} />
        ))}
      </div>
    </div>
  );
}

export function LookInside({ ctx, row, id }: { ctx: Ctx; row: SetAside; id: string }) {
  const { snap, go, setProject } = ctx;
  const [peek, setPeek] = useState<Peek | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [allGroups, setAllGroups] = useState(false);
  const [runsShown, setRunsShown] = useState(RUNS_SHOWN);
  const [tries, setTries] = useState(0);

  useEffect(() => {
    let live = true;
    setError(null);
    api.setAsidePeek(row.folder).then(
      (p) => live && setPeek(p),
      (e: unknown) => live && setError(e instanceof Error ? e.message : String(e)),
    );
    return () => {
      live = false;
    };
  }, [row.folder, tries]);

  if (error) {
    return (
      <div className="peek" id={id} role="region" aria-label={`Inside ${row.folder}`}>
        <p className="meta">{error}</p>
        <div>
          <button className="btn small" onClick={() => setTries((n) => n + 1)}>Try again</button>
        </div>
      </div>
    );
  }
  if (!peek) {
    return (
      <div className="peek" id={id} role="region" aria-label={`Inside ${row.folder}`} aria-busy="true">
        <p className="meta">Reading each tool's own history…</p>
      </div>
    );
  }

  const counted = taskHours(snap.tasks, row.folder, snap.offset_min);
  const hasCounted = counted.some((n) => n > 0);
  const outText = hoursText(peek.hours);
  const inText = hasCounted ? hoursText(counted) : null;
  const groups = allGroups ? peek.groups : peek.groups.slice(0, GROUPS_SHOWN);
  const runs = peek.runs.slice(0, runsShown);
  const olderUnread = peek.total - peek.read;

  return (
    <div className="peek" id={id} role="region" aria-label={`Inside ${row.folder}`}>
      {peek.total === 0 ? (
        <p className="meta">No left-out runs are recorded here yet.</p>
      ) : (
        <>
          <div>
            <h3 className="peek-label">First prompts left out</h3>
            {peek.groups.length === 0 ? (
              <p className="meta">The tools have cleared the history of these runs, so their prompts can't be shown.</p>
            ) : (
              <ul className="peek-fp">
                {groups.map((g, i) => (
                  <li key={i}>
                    <span className="n">{g.runs.toLocaleString("en-GB")}</span>
                    <span>
                      <q className="peek-text">{g.text}</q>
                      <span className="meta">{g.surfaces.map(toolName).join(", ")}{g.last_ms !== null ? ` · ${lastAt(g.last_ms, snap.now_ms, snap.offset_min)}` : ""}</span>
                    </span>
                  </li>
                ))}
              </ul>
            )}
            {peek.groups.length > GROUPS_SHOWN && (
              <button className="btnlink" aria-expanded={allGroups} onClick={() => setAllGroups((v) => !v)}>
                {allGroups ? "Show fewer" : `Show all ${peek.groups.length}`}
              </button>
            )}
            {(peek.cleared > 0 || olderUnread > 0) && (
              <p className="meta">
                {[
                  olderUnread > 0 ? `From the newest ${plural(peek.read, "run")} of ${peek.total.toLocaleString("en-GB")}.` : null,
                  peek.cleared > 0 ? `${plural(peek.cleared, "run")}: the tool has cleared its history.` : null,
                ].filter(Boolean).join(" ")}
              </p>
            )}
          </div>
          <div>
            <h3 className="peek-label">When they start</h3>
            <Strip label="Left out" hours={peek.hours} tone="out" />
            {hasCounted && <Strip label="Counted" hours={counted} tone="in" />}
            <div className="peek-axis meta" aria-hidden="true"><span>00</span><span>06</span><span>12</span><span>18</span><span>24</span></div>
            {outText && (
              <p className="meta">
                Left out: {outText}.{inText ? ` Counted: ${inText}.` : ""}
              </p>
            )}
          </div>
          <div>
            <h3 className="peek-label">Latest runs</h3>
            <ul className="peek-runs">
              {runs.map((r, i) => (
                <li key={i}>
                  <span>{r.at_ms !== null ? when(r.at_ms, snap.now_ms, snap.offset_min) : "Time unknown"}</span>
                  <span className="meta">{toolName(r.surface)}</span>
                  <span className="meta">{RUN_WHY[r.why] ?? r.why}</span>
                  <span className="meta peek-one">{r.group !== null ? peek.groups[r.group].text : r.found ? "No typed prompt" : "History cleared by the tool"}</span>
                </li>
              ))}
            </ul>
            {peek.runs.length > runsShown && (
              <button className="btnlink" onClick={() => setRunsShown((n) => n + RUNS_MORE)}>
                Show {Math.min(RUNS_MORE, peek.runs.length - runsShown)} more
              </button>
            )}
          </div>
        </>
      )}
      <div className="peek-foot">
        <span className="meta">Read just now from each tool's own history. AIQ keeps none of it, and secrets are removed.</span>
        {row.kept > 0 && (
          <button
            className="btnlink"
            onClick={() => {
              setProject(row.folder);
              go("tasks");
            }}
          >
            {plural(row.kept, "task")} counted here ›
          </button>
        )}
      </div>
    </div>
  );
}
