// Found for you (thread "Explore mining sessions for skills", Imran 2026-12-11, "Go ahead and implement it"): things
// the person repeats across whole sessions that could be saved once. Three sections, each saying what it saves and
// which rung it helps reach: a skill (steps repeated across sessions), lines for the instructions file (the same
// follow-up typed again and again), and the person's own best example of a kind. Read from their own sessions on
// this computer; AIQ never changes their files, the page offers text to copy.
import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { plural, rungLabel } from "../format";
import type { BestFind, FindSection, HiddenFind, LineFind, SkillFind } from "../types";
import { Banners, Dialog, Title, type Ctx } from "../ui";


function useCopy(announce: (m: string) => void) {
  const [done, setDone] = useState<string | null>(null);
  const copy = async (key: string, text: string, said: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setDone(key);
      announce(said);
    } catch {
      announce("Couldn't copy. Select the text and copy it yourself.");
    }
  };
  return { done, copy };
}

// "Not useful" (Imran 2026-12-12: a way to discard a suggestion). Stored as a hide AIQ keeps and syncs to the
// person's other computers; the find stays out of the page until they choose Show again. Undo right after.
type Hide = (section: FindSection, key: string, title: string) => void;

function useHide({ announce, refresh }: Pick<Ctx, "announce" | "refresh">) {
  const [last, setLast] = useState<HiddenFind | null>(null);
  const set = async (h: HiddenFind, action: "flag" | "undo") => {
    const r = await api.guidanceFlag("found", h.section, h.key, action, action === "flag" ? "not_useful" : null);
    if (!r.ok) {
      announce(r.message);
      return;
    }
    setLast(action === "flag" ? h : null);
    announce(action === "flag" ? `Hidden: ${h.title}` : `Back on the page: ${h.title}`);
    refresh();
  };
  const hide: Hide = (section, key, title) => set({ section, key, title }, "flag");
  const show = (h: HiddenFind) => set(h, "undo");
  return { last, hide, show, dismiss: () => setLast(null) };
}

function NotUseful({ onClick, what }: { onClick: () => void; what: string }) {
  return (
    <button className="btnlink fd-hide" onClick={onClick} aria-label={`Not useful: hide ${what}`}>
      Not useful
    </button>
  );
}

function JustHidden({ h, undo, dismiss }: { h: HiddenFind; undo: () => void; dismiss: () => void }) {
  const ref = useRef<HTMLButtonElement>(null);
  // The card the focus was on is gone: focus moves to Undo, so the keyboard isn't left at the top of the page.
  useEffect(() => ref.current?.focus(), [h]);
  return (
    <div className="card fd-hidden-now" role="status">
      <span>
        Hidden: <b>{h.title.replace(/\.$/, "")}</b>. It stays hidden on all your computers.
      </span>
      <button ref={ref} className="btn" onClick={undo}>
        Undo
      </button>
      <button className="btnlink" onClick={dismiss}>
        OK
      </button>
    </div>
  );
}

function HiddenList({ hidden, show }: { hidden: HiddenFind[]; show: (h: HiddenFind) => void }) {
  const [open, setOpen] = useState(false);
  return (
    <section className="group fd-hidden" aria-labelledby="fd-hidden">
      <h2 id="fd-hidden">
        <button className="btnlink" aria-expanded={open} onClick={() => setOpen(!open)}>
          Hidden by you ({hidden.length})
        </button>
      </h2>
      {open && (
        <ul className="fd-rows">
          {hidden.map((h) => (
            <li key={`${h.section}/${h.key}`}>
              <span>{h.title}</span>
              <button className="btnlink" onClick={() => show(h)}>
                Show again
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function Toward({ r, why }: { r: number; why: string }) {
  return (
    <p className="fd-toward">
      <span className={`fd-rung rg-${r}`}>Toward {rungLabel(r)}</span> <span className="mute">{why}</span>
    </p>
  );
}

function Steps({ s }: { s: SkillFind }) {
  return (
    <ol className="fd-flow" aria-label="The steps, in their usual order">
      {s.steps.map((st, i) => (
        <li key={i} className={st.by_you ? "you" : undefined}>
          {st.words}
        </li>
      ))}
    </ol>
  );
}

function Draft({ s, onClose, copy, open }: { s: SkillFind; onClose: () => void; copy: ReturnType<typeof useCopy>; open: (id: string) => void }) {
  return (
    <Dialog label={`Draft skill: ${s.name}`} onClose={onClose} className="fd-dialog">
      <h2>Draft skill: {s.name}</h2>
      <p className="mute">
        Written from what your {s.sessions} sessions{s.repo ? ` in ${s.repo}` : ""} had in common: the commands, checks, folders and requests. Read it,
        change what you like, and save it where your AI tool reads skills. AIQ doesn't save it for you.
      </p>
      <pre className="fd-draft" tabIndex={0}>
        {s.draft}
      </pre>
      <div className="row">
        <button className="btn pri" data-autofocus onClick={() => copy.copy(`d-${s.slug}`, s.draft, "Draft skill copied.")}>
          {copy.done === `d-${s.slug}` ? "Copied" : "Copy the draft"}
        </button>
        <button className="btn" onClick={() => open(s.task_ids[0])}>
          Open the latest session
        </button>
        <button className="btn" onClick={onClose}>
          Close
        </button>
      </div>
    </Dialog>
  );
}

function SkillCard({ s, show, hide }: { s: SkillFind; show: () => void; hide: Hide }) {
  return (
    <section className="card fd-skill" aria-labelledby={`sk-${s.slug}`}>
      <p className="fd-eyebrow">Your most repeated way of working{s.repo ? ` in ${s.repo}` : ""}</p>
      <h3 id={`sk-${s.slug}`}>{s.name}</h3>
      <p className="mute">
        You did this in {plural(s.sessions, "session")}, on {s.days} different days.
      </p>
      <p className="fd-lbl">The steps you and the agent usually take</p>
      <Steps s={s} />
      <div className="fd-cols">
        <div>
          <h4>Today</h4>
          <p>You start from scratch each time and steer it step by step.</p>
          {s.usual_rung != null && <p className="mute">Most of these are at {rungLabel(s.usual_rung)}.</p>}
        </div>
        <div>
          <h4>With a saved skill</h4>
          <p>One line starts it, and the agent takes every step, checks included, before it hands back.</p>
          <Toward r={4} why="a written brief the agent follows" />
        </div>
      </div>
      <div className="row">
        <button className="btn pri" onClick={show}>
          See the draft skill
        </button>
        <span className="mute fd-note">AIQ writes the draft from your sessions. You decide whether to save it.</span>
        <NotUseful what={s.name} onClick={() => hide("skill", s.key, s.name)} />
      </div>
    </section>
  );
}

/** Where a line goes: the repo's own file when it has one, else the repo or the person's user-level file. */
function lineWhere(l: LineFind): string {
  if (l.repo && l.file) return `Add to ${l.file} in ${l.repo}.`;
  if (l.repo) return `Add to the instructions file in ${l.repo} (AGENTS.md, or CLAUDE.md for Claude Code).`;
  return "You typed it in several repos: add it to your user-level instructions file.";
}

function LineCard({ l, i, copy, hide }: { l: LineFind; i: number; copy: ReturnType<typeof useCopy>; hide: Hide }) {
  return (
    <section className="card fd-line" aria-label={`Line to add: ${l.line}`}>
      {l.source === "check" ? (
        <p className="fd-eyebrow">
          A check that kept failing{l.repo ? ` in ${l.repo}` : ""}, on {l.days} days
        </p>
      ) : (
        <>
          <p className="fd-eyebrow">
            You said {l.said.length > 1 ? "these" : "this"} {l.times} times, on {l.days} days
          </p>
          <p className="fd-said">{l.said.map((s) => `"${s}"`).join(" · ")}</p>
        </>
      )}
      <p className="fd-lbl">Line to add</p>
      <p className="fd-add">{l.line}</p>
      <p className="mute fd-note">{lineWhere(l)}</p>
      <div className="row">
        <button className="btn pri" onClick={() => copy.copy(`l-${i}`, l.line, "Line copied. Paste it into your instructions file.")}>
          {copy.done === `l-${i}` ? "Copied" : "Copy line"}
        </button>
        <NotUseful what={`the line "${l.line}"`} onClick={() => hide("line", l.key, l.line)} />
      </div>
      <Toward r={4} why="an instructions file the agent reads every time" />
    </section>
  );
}

function BestCard({ b, copy, open, hide }: { b: BestFind; copy: ReturnType<typeof useCopy>; open: (id: string) => void; hide: Hide }) {
  const [shown, setShown] = useState(false);
  const total = b.clean + b.lower;
  return (
    <section className="card fd-best" aria-labelledby={`b-${b.job}-${b.task_type}`}>
      <p className="fd-eyebrow">{b.label}</p>
      <h3 id={`b-${b.job}-${b.task_type}`}>
        {b.clean} of your {total} tasks of this kind went well in one go.
      </h3>
      <p className="mute">Handed over whole, with no corrections. The other {b.lower} needed more steering.</p>
      <div className="fd-bar" role="img" aria-label={`${b.clean} of ${total}`}>
        <span style={{ width: `${(100 * b.clean) / total}%` }} />
      </div>
      {b.had.length > 0 && (
        <>
          <p className="fd-lbl">What your best prompt had</p>
          <ul className="fd-flow plain">
            {b.had.map((h) => (
              <li key={h}>{h}</li>
            ))}
          </ul>
        </>
      )}
      {shown && <pre className="fd-draft">{b.prompt}</pre>}
      <div className="row">
        <button className="btn pri" onClick={() => copy.copy(`b-${b.task_id}`, b.prompt, "Prompt copied. Change the task details before you send it.")}>
          {copy.done === `b-${b.task_id}` ? "Copied" : "Copy it as a starter"}
        </button>
        <button className="btn" aria-expanded={shown} onClick={() => setShown(!shown)}>
          {shown ? "Hide the prompt" : "Show the prompt"}
        </button>
        <button className="btnlink" onClick={() => open(b.task_id)}>
          Open the task
        </button>
        <NotUseful what={`the best example for ${b.label}`} onClick={() => hide("best", b.key, `Best example: ${b.label}`)} />
      </div>
      <Toward r={3} why="hand over the whole outcome, as you did here" />
    </section>
  );
}

export function Found(ctx: Ctx) {
  const { snap, openTask, announce } = ctx;
  const f = snap.found;
  const copy = useCopy(announce);
  const hides = useHide(ctx);
  const [draft, setDraft] = useState<SkillFind | null>(null);
  const none = f.skills.length === 0 && f.lines.length === 0 && f.best.length === 0;
  const [top, ...more] = f.skills;
  return (
    <div className="page">
      <Banners {...ctx} />
      <header className="group">
        <Title>Found for you</Title>
        <p className="mute">
          Recently, AIQ noticed things in your own sessions from the last {f.window_days} days that you could save once and reuse. AIQ never changes your
          files: copy what you want to keep.
        </p>
      </header>
      {hides.last && <JustHidden h={hides.last} undo={() => hides.show(hides.last!)} dismiss={hides.dismiss} />}
      {none && (
        <section className="card" aria-labelledby="fd-none">
          <h2 id="fd-none">Nothing to save yet.</h2>
          <p className="mute">
            AIQ looks for a way of working you repeat in {f.skill_min} sessions on {f.skill_days} different days in one repo, with its own commands,
            checks, folders or requests; a follow-up you type {f.line_min} times on {f.line_days} days, or a check that keeps failing; and a kind of
            task you once handed over whole. It read {plural(f.sessions_read, "session")}
            {f.sessions_read > 0 && f.sessions_with_steps < f.sessions_read
              ? `; the agent's steps were recorded in ${f.sessions_with_steps} of them`
              : ""}
            .{f.hidden.length > 0 && ` You marked ${plural(f.hidden.length, "find")} not useful; they're listed below.`}
          </p>
        </section>
      )}
      {top && (
        <section className="group" aria-labelledby="fd-skills">
          <h2 id="fd-skills">Skills you could save</h2>
          <p className="mute">
            <b>A skill is steps you repeat, written down once.</b> Next time you name the skill, and the agent follows the steps on its own.
          </p>
          <SkillCard s={top} show={() => setDraft(top)} hide={hides.hide} />
          {more.length > 0 && (
            <section className="card" aria-label="More skills you could save">
              <p className="fd-eyebrow">More skills you could save</p>
              <ul className="fd-rows">
                {more.map((s) => (
                  <li key={s.slug}>
                    <span>{s.name}</span>
                    <span className="mute">{plural(s.sessions, "session")}</span>
                    <button className="btnlink" onClick={() => setDraft(s)}>
                      See the draft
                    </button>
                    <NotUseful what={s.name} onClick={() => hides.hide("skill", s.key, s.name)} />
                  </li>
                ))}
              </ul>
            </section>
          )}
        </section>
      )}
      {f.lines.length > 0 && (
        <section className="group" aria-labelledby="fd-lines">
          <h2 id="fd-lines">Lines for your instructions file</h2>
          <p className="mute">
            Things you keep telling the agent, and checks it keeps failing. Put them in your instructions file once and the agent reads them every time. A line your
            file already says is left out.
          </p>
          <div className="fd-pair">
            {f.lines.map((l, i) => (
              <LineCard key={l.key} l={l} i={i} copy={copy} hide={hides.hide} />
            ))}
          </div>
        </section>
      )}
      {f.best.length > 0 && (
        <section className="group" aria-labelledby="fd-best">
          <h2 id="fd-best">Your own best examples</h2>
          <p className="mute">Kinds of task where you once handed the whole job over, while most still need steering. Your own prompt is the best starting point.</p>
          {f.best.map((b) => (
            <BestCard key={b.key} b={b} copy={copy} open={openTask} hide={hides.hide} />
          ))}
        </section>
      )}
      {f.hidden.length > 0 && <HiddenList hidden={f.hidden} show={hides.show} />}
      <p className="mute fd-foot">Found on this computer from your own sessions. Nothing is saved or shared unless you choose to.</p>
      {draft && <Draft s={draft} onClose={() => setDraft(null)} copy={copy} open={openTask} />}
    </div>
  );
}
