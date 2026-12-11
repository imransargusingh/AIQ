// Getting started (UI review 2026-11-04, item 7): until Home has its first numbers, a short list that ticks
// itself from the snapshot, so "is it working?" has an answer without asking the person to do anything. Every
// line is measured: tools connected now, prompts captured, analysis on, off or blocked, analyzed tasks against the minimum.
import { plural, toolName, when } from "../format";
import { Title, type Ctx } from "../ui";
import type { Snapshot } from "../types";
import { analysisLine } from "./Analysis";

const TOOL = { "claude-code": "Claude Code", copilot: "GitHub Copilot", vscode: "VS Code" } as const;

interface Step {
  done: boolean;
  title: string;
  detail: string;
  action?: { label: string; run: () => void };
}

export function steps({ snap, go }: Pick<Ctx, "snap" | "go">): Step[] {
  const tools = snap.setup.tools.filter((t) => t.present);
  const on = tools.filter((t) => t.hooked).map((t) => TOOL[t.tool]);
  const off = tools.filter((t) => !t.hooked).map((t) => TOOL[t.tool]);
  const h = snap.home;
  const c = snap.coaching;
  const seen = snap.data.prompts > 0;
  const tools_seen = h.by_tool.map(([t]) => toolName(t));
  const vscodeQuiet = on.includes(TOOL.vscode) && !h.by_tool.some(([t]) => t === "vscode");
  return [
    {
      done: on.length > 0,
      title: on.length ? `${on.join(" and ")} connected` : "No tool connected yet",
      detail: off.length ? `${off.join(" and ")} ${off.length === 1 ? "is" : "are"} on this computer but not connected.` : on.length ? "Every tool AIQ found is connected." : "AIQ didn't find Claude Code or GitHub Copilot on this computer.",
      action: off.length ? { label: "Connect", run: () => go("setup") } : undefined,
    },
    {
      done: seen,
      title: seen ? "Prompts arriving" : "No prompt yet",
      detail: (seen
        ? `${plural(snap.data.prompts, "prompt")} and ${plural(h.tasks_in_window, "task")} so far${tools_seen.length ? `, from ${listed(tools_seen)}` : ""}.${snap.status.last_event_ms ? ` Last one ${when(snap.status.last_event_ms, snap.now_ms, snap.offset_min).replace(/^(Today|Yesterday)/, (w) => w.toLowerCase())}.` : ""}`
        : "Your next prompt in a connected tool shows here.") + (vscodeQuiet ? VSCODE_MODE : ""),
    },
    analysisStep(snap, go),
    firstTipStep(snap),
    {
      done: c.split.tasks >= c.split_min,
      title: "Your first numbers",
      detail: `${c.split.tasks} of ${c.split_min} analyzed tasks. Home shows how much agents finish from ${c.split_min}, so a few tasks can't swing it.`,
    },
  ];
}

/** VS Code sends AIQ only Agent mode turns (review F, 2026-12-01): said while nothing has arrived. */
export const VSCODE_MODE = " In VS Code, AIQ sees Copilot Chat in Agent mode. Ask and Edit modes don't reach AIQ.";

/** Tips need `progress_min` analyzed tasks of one kind within the window (pack `recurring_min`, review F). Names the
 *  kind closest to it, so "when do tips start?" has an answer in the first week. */
function firstTipStep(snap: Snapshot): Step {
  const min = snap.coaching.progress_min;
  const days = snap.home.window_days;
  const top = [...snap.coaching.kinds].sort((a, b) => b.tasks - a.tasks)[0];
  const done = top != null && top.tasks >= min;
  return {
    done,
    title: done ? "Enough tasks for tips" : "Your first tip",
    detail: done
      ? `${top.label} has ${plural(top.tasks, "analyzed task")}, enough for AIQ to suggest a next step.`
      : `Tips start once ${min} tasks of one kind are analyzed within ${days} days.${top ? ` Closest: ${top.label}, ${top.tasks} of ${min}.` : ""}`,
  };
}

/** One step for analysis, saying the same as Home's card: on and how far, or why it can't run. */
function analysisStep(snap: Snapshot, go: Ctx["go"]): Step {
  const a = snap.home.analysis;
  const total = a.analyzed + a.waiting;
  if (a.state === "off")
    return { done: false, title: "Analysis is off", detail: "Without it AIQ can't place your tasks on a rung. Tips still work.", action: { label: "Turn on in Settings", run: () => go("settings") } };
  if (a.state === "blocked" && a.blocked)
    return { done: false, title: "Analysis can't run", detail: analysisLine(a) ?? "", action: undefined };
  return {
    done: true,
    title: total ? `Analysis is on: ${a.analyzed} of ${plural(total, "task")}` : "Analysis is on",
    detail: a.state === "paused" ? "It waits while AIQ is paused." : `About ${a.daily} a day, newest first. Nothing to do.`,
  };
}

function List({ items }: { items: Step[] }) {
  return (
    <ul className="cklist" aria-label="Getting started">
      {items.map((s) => (
        <li key={s.title} className="ck">
          <span className={`mark${s.done ? " on" : ""}`} aria-hidden="true">
            {s.done ? "✓" : ""}
          </span>
          <span className="group" style={{ gap: "var(--s1)" }}>
            <span>
              <span className="sr">{s.done ? "Done: " : "Not yet: "}</span>
              <b>{s.title}</b>
            </span>
            <span className="meta">
              {s.detail}
              {s.action && (
                <>
                  {" "}
                  <button className="btnlink" onClick={s.action.run}>{s.action.label}</button>
                </>
              )}
            </span>
          </span>
        </li>
      ))}
    </ul>
  );
}

/** The whole of Home before anything is captured. */
export function GettingStartedPage(ctx: Pick<Ctx, "snap" | "go" | "startTour">) {
  return (
    <>
      <header className="group">
        <Title>AIQ is getting to know your work</Title>
        <p className="mute">Keep working as usual. Nothing here needs you: this list ticks itself.</p>
      </header>
      <section className="card">
        <List items={steps(ctx)} />
      </section>
      <p className="meta">
        <button className="btnlink" onClick={() => ctx.go("data")}>See what AIQ has saved</button>
        {" · "}
        <button className="btnlink" onClick={ctx.startTour}>Take the tour</button>
      </p>
    </>
  );
}

/** A card at the top of Home until the first numbers show. */
export function GettingStartedCard(ctx: Pick<Ctx, "snap" | "go">) {
  const items = steps(ctx);
  const done = items.filter((s) => s.done).length;
  return (
    <section className="card" aria-labelledby="gs">
      <div className="head">
        <h2 id="gs">Getting started</h2>
        <span className="meta">
          {done} of {items.length} done · this goes once Home has its first numbers
        </span>
      </div>
      <List items={items} />
    </section>
  );
}

/** "A", "A and B", "A, B and C". */
function listed(xs: string[]): string {
  return xs.length < 2 ? xs.join("") : `${xs.slice(0, -1).join(", ")} and ${xs[xs.length - 1]}`;
}
