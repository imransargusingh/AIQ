// Rung guide (Imran 2026-11-05, option B): every habit AIQ coaches, as a grid. Rung steps run down, kinds of work
// across; pick a habit to read why, what to try and its starter beside the grid. The habits are the pack's moves
// (pack text only, never model text), each with what the analysis counts as doing it (Imran 2026-11-06). Where
// you are comes from the kinds of task (`coaching.kinds`): a job's cell at its most common rung is marked
// "You're here", and a habit that is a kind's current next step says so. A habit the team tips file has a tool for
// carries a "Team" mark, and its panel names the tool (Imran 2026-12-02: every team tool gets a place, not only
// the ones whose tip fired). Home is AIQ's own window, so it may name the tool; Claude Code never does.
// Imran 2026-12-08: a habit for every kind of work shows once per step, in a band over the four columns (it
// used to repeat in each), and a step on hold (Factory) shows one line saying AIQ doesn't coach it yet.
import { useState } from "react";
import { RUNGS, jobName, sentence } from "../format";
import type { GuideMove, Snapshot } from "../types";
import { Banners, Rung, Title, type Ctx } from "../ui";
import { TeamToolBox, TeamToolLine, teamTool } from "../team";

const JOBS = ["code_change", "write_doc", "ask_research", "run_ship"];
const STEPS = [1, 2, 3, 4];
/** The band's job id: a habit for every kind of work. */
const ANY = "any";

/** One step of the guide: its shared habits (shown once), each job's own habits, or on hold with its habits. */
export interface GuideRow {
  step: number;
  held: boolean;
  shared: GuideMove[];
  own: Record<string, GuideMove[]>;
  heldMoves: GuideMove[];
}

/** The guide's rows. A habit lands in exactly one place: the band, its job's cell, or a held step. */
export function guideRows(g: GuideMove[]): GuideRow[] {
  return STEPS.map((step) => {
    const at = g.filter((m) => m.step === step);
    const heldMoves = at.filter((m) => m.held);
    const live = at.filter((m) => !m.held);
    return {
      step,
      held: at.length > 0 && heldMoves.length === at.length,
      shared: live.filter((m) => m.job === ANY),
      own: Object.fromEntries(JOBS.map((j) => [j, live.filter((m) => m.job === j)])),
      heldMoves,
    };
  });
}

/** Said wherever a step on hold shows (the guide, Home's ladder): one text (review F, 2026-12-01). */
export const HELD_RUNG = "AIQ can't analyze this rung yet, so it doesn't coach toward it.";

/** Whether the step up to `RUNGS[step]` (step 4 = Factory) is on hold. */
export const heldStep = (g: GuideMove[], step: number) => guideRows(g).some((r) => r.step === step && r.held);

/** Habits that apply to `job` at `step`: its own and the shared ones, never a held one. */
const fits = (g: GuideMove[], job: string, step: number) =>
  g.filter((m) => !m.held && m.step === step && (m.job === job || m.job === ANY));

/** A job's most common rung over its analyzed kinds of task (weighted by tasks; ties go lower), or null. */
export function jobRung(snap: Snapshot, job: string): number | null {
  const n = [0, 0, 0, 0, 0];
  for (const k of snap.coaching.kinds) if (k.job === job && k.today != null) n[k.today - 1] += k.tasks;
  const max = Math.max(...n);
  return max === 0 ? null : n.indexOf(max) + 1;
}

/** Kinds of task in `job` (every job for a shared habit) whose next step today is this habit. */
export const nextFor = (snap: Snapshot, m: GuideMove, job: string) =>
  snap.coaching.kinds.filter((k) => (job === ANY || k.job === job) && k.state === "coach" && k.next?.move_id === m.move_id);

const lower = (s: string) => s.charAt(0).toLowerCase() + s.slice(1);
const where = (j: string) => (j === ANY ? "Every kind of work" : jobName(j));

export function Guide(ctx: Ctx) {
  const { snap, announce } = ctx;
  const g = snap.guide;
  const rows = guideRows(g);
  // Open on your own next step if there is one, else the first habit of a step you're on, else the first habit.
  // A shared habit opens as itself (job "any"), so its panel says "Every kind of work".
  const as = (m: GuideMove, j: string): [GuideMove, string] => [m, m.job === ANY ? ANY : j];
  const first = (): [GuideMove, string] | null => {
    for (const j of JOBS) for (const s of STEPS) for (const m of fits(g, j, s)) if (nextFor(snap, m, j).length) return as(m, j);
    for (const j of JOBS) {
      const r = jobRung(snap, j);
      const m = r != null && r < 5 ? fits(g, j, r)[0] : undefined;
      if (m) return as(m, j);
    }
    const m = g.find((x) => !x.held);
    return m ? as(m, JOBS[0]) : null;
  };
  const [sel, setSel] = useState(first);
  const [copied, setCopied] = useState(false);
  const pick = (m: GuideMove, j: string) => {
    setSel([m, j]);
    setCopied(false);
  };
  const copy = async () => {
    if (!sel) return;
    try {
      await navigator.clipboard.writeText(sel[0].starter);
      setCopied(true);
      announce("Starter copied. Fill in the parts in angle brackets before you send it.");
    } catch {
      announce("Couldn't copy. Select the starter text and copy it yourself.");
    }
  };
  const [m, mj] = sel ?? [null, ""];
  const yours = m ? nextFor(snap, m, mj) : [];
  return (
    <div className="page wide">
      <Banners {...ctx} />
      <header className="group">
        <Title>Rung guide</Title>
        <p className="mute">The habits that move work up each rung, for each kind of work. Pick one to see how to try it.</p>
        {(snap.team_tips?.tools.length ?? 0) > 0 && (
          <p className="meta" style={{ margin: 0 }}><span className="gd-team" aria-hidden="true">Team</span> Your team has a tool that helps with this habit.</p>
        )}
      </header>
      {g.length === 0 ? (
        <p className="mute">The guide shows once AIQ's core has started.</p>
      ) : (
        <div className="gd">
          <div className="card gd-grid" role="table" aria-label="Habits by rung step and kind of work">
            <div role="row" className="gd-gr gd-gh">
              <span role="columnheader" className="meta">Step</span>
              {JOBS.map((j) => {
                const r = jobRung(snap, j);
                return (
                  <span role="columnheader" key={j} className="gd-jh">
                    <b>{jobName(j)}</b>
                    <span className="meta">{r ? <>Mostly <Rung r={r} /></> : "Not analyzed yet"}</span>
                  </span>
                );
              })}
            </div>
            {rows.map((row) => {
              const s = row.step;
              const label = (
                <span aria-hidden="true">
                  <span className={`gd-r rg-${s}`}>{s}</span> → <span className={`gd-r rg-${s + 1}`}>{s + 1}</span>
                </span>
              );
              const head = (sub?: string) => (
                <span role="rowheader" className="gd-sh">
                  {label}
                  <span className="meta">To {RUNGS[s].name}</span>
                  <span className="sr">{RUNGS[s - 1].name} to {RUNGS[s].name}{sub ? `, ${sub}` : ""}</span>
                </span>
              );
              const pills = (ms: GuideMove[], j: string) =>
                ms.map((x) => {
                  const on = m?.move_id === x.move_id && mj === j;
                  const next = nextFor(snap, x, j).length > 0;
                  return (
                    <button
                      key={x.move_id}
                      className={`gd-pill${on ? " on" : ""}${next ? " next" : ""}`}
                      aria-pressed={on}
                      aria-controls="gd-detail"
                      onClick={() => pick(x, j)}
                    >
                      {x.habit}
                      {teamTool(snap, x.move_id) && <span className="gd-team" title="Your team has a tool for this">Team</span>}
                      {next && <span className="gd-tag">Your next step</span>}
                    </button>
                  );
                });
              if (row.held) {
                const here = JOBS.filter((j) => jobRung(snap, j) === s);
                const tools = row.heldMoves.map((x) => teamTool(snap, x.move_id)).filter((t) => t != null);
                return (
                  <div role="row" className="gd-gr" key={s}>
                    {head()}
                    <span role="cell" aria-colspan={JOBS.length} className="gd-held" data-testid="gd-held">
                      <span>
                        <b>{RUNGS[s].name}:</b> {RUNGS[s].means}
                      </span>
                      <span className="meta">
                        {HELD_RUNG} Its habits come in a later version.
                      </span>
                      {here.length > 0 && <span className="gd-here meta">You're here for {here.map((j) => lower(jobName(j))).join(", ")}</span>}
                      {tools.map((t) => <TeamToolLine key={t.move_id} t={t} />)}
                    </span>
                  </div>
                );
              }
              const cells = JOBS.map((j) => {
                const here = jobRung(snap, j) === s;
                return (
                  <span role="cell" key={j} className={here ? "gd-cell here" : "gd-cell"}>
                    <span className="gd-jn meta" aria-hidden="true">{jobName(j)}</span>
                    {here && <span className="gd-here meta">You're here</span>}
                    {pills(row.own[j], j)}
                  </span>
                );
              });
              if (row.shared.length === 0)
                return (
                  <div role="row" className="gd-gr" key={s}>
                    {head()}
                    {cells}
                  </div>
                );
              return [
                <div role="row" className="gd-gr gd-bandrow" key={`${s}-any`}>
                  {head("every kind of work")}
                  <span role="cell" aria-colspan={JOBS.length} className="gd-band">
                    <span className="meta gd-bandh">Every kind of work</span>
                    <span className="gd-bandp">{pills(row.shared, ANY)}</span>
                  </span>
                </div>,
                <div role="row" className="gd-gr gd-sub" key={s}>
                  <span role="rowheader" className="gd-sh">
                    <span className="sr">{RUNGS[s - 1].name} to {RUNGS[s].name}, by kind of work</span>
                  </span>
                  {cells}
                </div>,
              ];
            })}
          </div>
          {m && (
            <aside id="gd-detail" className="card gd-side" aria-label="The habit you picked" aria-live="polite">
              <span className="meta">
                {where(mj)} · <Rung r={m.step} /> → <Rung r={m.step + 1} />
              </span>
              <h2 style={{ margin: 0 }}>{m.habit}</h2>
              <p style={{ margin: 0 }}>{sentence(m.why)}</p>
              <p style={{ margin: 0 }}>
                <b>Try this:</b> {m.try_this}
              </p>
              <TeamToolBox t={teamTool(snap, m.move_id)} />
              {m.counts && (
                <p className="gd-counts">
                  <b>How AIQ notices it:</b> {m.counts}
                </p>
              )}
              <span id="gd-st" className="meta">A starter prompt. Fill in the parts in angle brackets; AIQ never sends it.</span>
              <pre className="starter" aria-labelledby="gd-st">{m.starter}</pre>
              <div className="row">
                <button className="btn pri" onClick={copy}>{copied ? "Copied" : "Copy starter"}</button>
              </div>
              {yours.length > 0 && (
                <p className="meta" style={{ margin: 0 }}>
                  Your next step for {yours.map((k) => lower(k.label)).join(", ")}.{" "}
                  {yours.length === 1 && (
                    <button className="btnlink" onClick={() => ctx.openKind(yours[0].job, yours[0].task_type)}>Open it</button>
                  )}
                </p>
              )}
            </aside>
          )}
        </div>
      )}
    </div>
  );
}
