// The Kind page's "Moving up?" chart (whole-product review, smaller items): it draws the two halves the trend
// compares, the last `progress_days` against the `progress_days` before, with the split between them. It drew only
// the 30-day task window, so the earlier half and the split were never on it.
import type { ProgressPoint, ProgressRow, TaskRow } from "./types";

const DAY = 86_400_000;

export interface MovingUpChart {
  /** The chart's left edge: 2 × `progress_days` ago, or the task window when that is longer. */
  from: number;
  /** Where the two halves meet: `progress_days` ago. */
  split: number;
  /** Analyzed tasks of the kind inside the chart, oldest first. */
  points: ProgressPoint[];
}

/** The chart's points: the progress row's own tasks (both halves); a kind with no row (or an older snapshot) falls
 *  back to its analyzed tasks in the window. */
export function movingUpChart(p: ProgressRow | undefined, tasks: TaskRow[], now: number, progressDays: number, windowDays: number): MovingUpChart {
  const from = now - Math.max(windowDays, 2 * progressDays) * DAY;
  const all =
    p?.points ??
    tasks
      .filter((t) => t.judgment)
      .map((t) => ({ task_id: t.task_id, first_ms: t.first_ms, rung: t.judgment!.current, uncertain: t.judgment!.state === "uncertain" }));
  const points = all.filter((x) => x.first_ms >= from && x.first_ms <= now).sort((a, b) => a.first_ms - b.first_ms || a.task_id.localeCompare(b.task_id));
  return { from, split: now - progressDays * DAY, points };
}
