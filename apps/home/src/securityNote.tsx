// Home's Windows Security note and its "What this means" explanation (design windows-security-note). The words are
// in security.ts; this file only lays them out. The same explanation opens from the note, Settings and the prompt
// check; the tray opens the install page's answers instead, as AIQ home may be the file Windows stopped.
import { useEffect, useState } from "react";
import { api } from "./api";
import { DISMISSED, explain, note, type Mark } from "./security";
import type { WindowsSecurity } from "./types";
import { Dialog } from "./ui";

/** One read per Home session and 10 minutes: a `wevtutil` run, not worth repeating on every page change. */
let cache: { at: number; r: WindowsSecurity | null } | null = null;
const FRESH_MS = 10 * 60_000;

export function useWindowsSecurity(): WindowsSecurity | null {
  const [r, setR] = useState<WindowsSecurity | null>(cache?.r ?? null);
  useEffect(() => {
    if (cache && Date.now() - cache.at < FRESH_MS) return;
    let live = true;
    api.windowsSecurity().then(
      (x) => {
        cache = { at: Date.now(), r: x };
        if (live) setR(x);
      },
      () => {
        cache = { at: Date.now(), r: null };
      },
    );
    return () => {
      live = false;
    };
  }, []);
  return r;
}

const dismissedMs = () => Number(localStorage.getItem(DISMISSED) ?? 0) || 0;

export function SecurityNote({ offsetMin }: { offsetMin: number }) {
  const r = useWindowsSecurity();
  const [gone, setGone] = useState(0);
  const [open, setOpen] = useState(false);
  const n = note(r, Math.max(gone, dismissedMs()));
  if (!n && !open) return null;
  return (
    <>
      {n && (
        <div className="banner info" role="status" data-testid="security-note">
          <svg className="secshield" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M12 2 4 5v6c0 5 3.4 9.4 8 11 4.6-1.6 8-6 8-11V5z" fill="none" stroke="currentColor" strokeWidth="2" />
            <path d="M12 8v5M12 16v.5" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
          </svg>
          <div className="grow">
            <b>{n.head}</b>
            <span className="meta secsub">{n.sub}</span>
          </div>
          <button className="btn pri" onClick={() => setOpen(true)}>What this means</button>
          <button
            className="btnlink"
            onClick={() => {
              const at = r?.newest_ms ?? 0;
              localStorage.setItem(DISMISSED, String(at));
              setGone(at);
            }}
          >
            Dismiss
          </button>
        </div>
      )}
      {open && <SecurityExplain report={r} offsetMin={offsetMin} onClose={() => setOpen(false)} />}
    </>
  );
}

const GLYPH: Record<Mark, string> = { ok: "✓", next: "→", no: "✕", warn: "!" };

export function SecurityExplain({ report, offsetMin, onClose }: { report?: WindowsSecurity | null; offsetMin: number; onClose: () => void }) {
  const read = useWindowsSecurity();
  const e = explain(report ?? read, offsetMin);
  return (
    <Dialog label={e.title} onClose={onClose} className="sec-dlg">
      <div className="dialog sec" data-testid="security-explain">
        <h2>{e.title}</h2>
        <section>
          <h3>What happened</h3>
          <p>{e.happened}</p>
        </section>
        <section>
          <h3>What it affected</h3>
          <p>{e.affected}</p>
          {e.files && (
            <p className={`secfact ${e.files.mark}`} data-testid="security-files">
              <span className="secmark" aria-hidden="true">{GLYPH[e.files.mark]}</span>
              <span>{e.files.text}</span>
            </p>
          )}
        </section>
        <section>
          <h3>Your choices</h3>
          <ul className="secchoices">
            {e.choices.map((c) => (
              <li key={c.lead}>
                <span className={`secmark ${c.mark}`} aria-hidden="true">{GLYPH[c.mark]}</span>
                <span>
                  <b>{c.lead}</b>
                  {c.rest}
                </span>
              </li>
            ))}
          </ul>
        </section>
        <div className="row">
          <button className="btn pri" data-autofocus onClick={onClose}>Got it</button>
        </div>
      </div>
    </Dialog>
  );
}
