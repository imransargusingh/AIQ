// "Is AIQ getting your prompts?" (design prompt-check): one row per connected tool, read just now by `aiq check`
// against each tool's own history on this computer, with the one thing to do when prompts don't arrive. Opened from
// the Right now card, the sidebar's "Connected:" line and Ctrl K. The sentences come from Rust, so Home and the CLI
// say the same; Home adds only times in its own words.
import { useEffect, useState } from "react";
import { api } from "./api";
import { DiagnosticsDialog } from "./pages/Data";
import { ago } from "./pages/RightNow";
import type { PromptCheck as Check, PromptCheckRow } from "./types";
import { SecurityExplain } from "./securityNote";
import { Dialog, type Ctx } from "./ui";

const WORD: Record<PromptCheckRow["state"], string> = {
  ok: "Coming in",
  quiet: "Nothing yet",
  missing: "Missing prompts",
  off: "Not connected",
  absent: "Not installed",
};
const CHIP: Record<PromptCheckRow["state"], string> = { ok: "ok", quiet: "", missing: "warn", off: "warn", absent: "" };
const FIX: Record<"reconnect" | "connect", string> = { reconnect: "Reconnect and add them", connect: "Connect" };

/** The head's tone: green only when every connected tool is fine. */
export function tone(c: Check): "ok" | "warn" {
  return c.state === "ok" ? "ok" : "warn";
}

export function PromptCheck({ ctx, onClose }: { ctx: Ctx; onClose: () => void }) {
  const { snap, announce, go } = ctx;
  const [c, setC] = useState<Check | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [diag, setDiag] = useState(false);
  const [sec, setSec] = useState(false);
  const run = () => {
    setErr(null);
    setC(null);
    api.promptCheck().then(setC, (e) => setErr(String(e?.message ?? e)));
  };
  useEffect(run, []);
  const fix = async (r: PromptCheckRow) => {
    setBusy(r.tool);
    try {
      const next = await api.promptCheckFix(r.tool);
      setC(next);
      const after = next.rows.find((x) => x.tool === r.tool);
      announce(after?.state === "ok" ? `${r.name} is connected again.` : `${r.name}: ${after?.say ?? "AIQ tried."}`);
      ctx.refresh();
    } catch (e) {
      setErr(String((e as Error)?.message ?? e));
    } finally {
      setBusy(null);
    }
  };
  const when = (ms: number) => ago(ms, snap.now_ms, snap.offset_min);
  const seeAside = () => {
    onClose();
    go("home");
    requestAnimationFrame(() => document.getElementById("hb")?.scrollIntoView({ behavior: "smooth" }));
  };
  if (sec) return <SecurityExplain offsetMin={snap.offset_min} onClose={() => setSec(false)} />;
  if (diag)
    return (
      <DiagnosticsDialog
        onClose={() => setDiag(false)}
        onSaved={(name, folder) => {
          setDiag(false);
          announce(`Saved ${name} in ${folder}. AIQ sent it nowhere.`);
        }}
      />
    );
  return (
    <Dialog label="Is AIQ getting your prompts?" onClose={onClose} className="pc-dlg">
      <div className="dialog pc" data-testid="prompt-check">
        <div className="pc-top">
          <h2>Is AIQ getting your prompts?</h2>
          <button className="btnlink meta" onClick={onClose}>Close</button>
        </div>
        {err ? (
          <div className="pc-head warn" role="alert">
            <span className="pc-mark warn" aria-hidden="true">!</span>
            <div>
              <b>AIQ couldn't finish the check</b>
              <p className="meta">{err}</p>
              <button className="btn small" onClick={run}>Try again</button>
            </div>
          </div>
        ) : !c ? (
          <p className="meta" role="status">Checking each tool's history on this computer…</p>
        ) : (
          <>
            <div className={`pc-head ${tone(c)}`} role="status">
              <span className={`pc-mark ${tone(c)}`} aria-hidden="true">{tone(c) === "ok" ? "✓" : "!"}</span>
              <div>
                <b>{c.head}</b>
                <p className="meta">{c.sub}</p>
                {c.state === "paused" && (
                  <button className="btn small" onClick={() => { ctx.togglePause(); run(); }}>Resume AIQ</button>
                )}
              </div>
            </div>
            <ul className="pc-rows" aria-label="Each tool">
              {c.rows.map((r) => (
                <li key={r.tool} className={`pc-row ${r.state}`} data-testid={`pc-${r.tool}`}>
                  <div className="pc-name">
                    <b>{r.name}</b>
                    <span className={`chip ${CHIP[r.state]}`}>{WORD[r.state]}</span>
                  </div>
                  <p>{r.say}</p>
                  <p className="meta pc-facts">
                    <span className={r.installed ? "yes" : "no"}><i aria-hidden="true">{r.installed ? "✓" : "–"}</i>{r.installed ? "Installed" : "Not installed"}</span>
                    <span className={r.connected ? "yes" : "no"}><i aria-hidden="true">{r.connected ? "✓" : "–"}</i>{r.connected ? "Connected" : "Not connected"}</span>
                    {r.last_ms !== null && <span>Last prompt {when(r.last_ms)}</span>}
                  </p>
                  {(r.fix || r.left_out_today > 0) && (
                    <div className="pc-acts">
                      {(r.fix === "reconnect" || r.fix === "connect") && (
                        <button className="btn pri small" disabled={busy !== null} onClick={() => fix(r)}>
                          {busy === r.tool ? "Connecting…" : FIX[r.fix]}
                        </button>
                      )}
                      {r.fix === "diagnostics" && (
                        <button className="btn small" onClick={() => setSec(true)}>What this means</button>
                      )}
                      {r.left_out_today > 0 && r.state === "ok" && (
                        <button className="btnlink" onClick={seeAside}>See what's not counted</button>
                      )}
                    </div>
                  )}
                </li>
              ))}
            </ul>
            <div className="pc-none">
              <span className="chip">Not read</span>
              <span className="meta">{c.not_read.join(" · ")}. AIQ can't see these yet, so work there won't show.</span>
            </div>
            <div className="pc-foot meta">
              <span>Checked just now, against each tool's own history on this computer. Nothing was sent anywhere.</span>
              <span className="row">
                <button className="btn small" onClick={run}>Check again</button>
                <button className="btn small" onClick={() => setDiag(true)}>Save a diagnostics file…</button>
              </span>
            </div>
          </>
        )}
      </div>
    </Dialog>
  );
}
