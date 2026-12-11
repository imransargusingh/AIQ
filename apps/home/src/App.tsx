// The shell (DESIGN.md §4–5, spec Part B IA): titlebar, left nav with key hints, status block, command
// palette (Ctrl+K), G-letter navigation, P to pause, one status region for every announced outcome.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api } from "./api";
import { singleFlight } from "./refresh";
import type { Snapshot } from "./types";
import { scoped } from "./project";
import { Guide } from "./pages/Guide";
import { Dialog, PAGES, Sk, UpdateChip, stuck, type Ctx, type Page } from "./ui";
import { Home } from "./pages/Home";
import { Tasks } from "./pages/Tasks";
import { Tips } from "./pages/Tips";
import { Milestones } from "./pages/Milestones";
import { Found } from "./pages/Found";
import { Data } from "./pages/Data";
import { Settings } from "./pages/Settings";
import { Task } from "./pages/Task";
import { Setup } from "./pages/Setup";
import { Kind } from "./pages/Kind";
import { PromptCheck } from "./promptCheck";
import { STEPS, Tour, TourOffer, exampleSnapshot } from "./tour";
import { THEMES, readTheme, saveTheme, type Theme } from "./theme";
import { CHECK_POLL_MS, CHECK_WAIT_MS, checkOutcome, minuteAsk, outcomeText, ver, type UpdatePhase } from "./updateNow";

const REFRESH_MS = 15_000;
/** While the core starts (Home started it, or it is opening its store), look again soon. */
const STARTING_MS = 2_000;
/** How often Home asks the shell whether an update check is due (update::CHECK_EVERY_MS decides; the ask is a file read). */
const UPDATE_ASK_MS = 60_000;
const KEYS_PREF = "aiq.singleKeys";

function readPref(): boolean {
  try {
    return localStorage.getItem(KEYS_PREF) !== "off";
  } catch {
    return true;
  }
}

interface Route {
  page: Page;
  /** The task id (page task), or "job/type" (page kind). */
  task: string | null;
}

function hashRoute(): Route {
  const h = location.hash.slice(1);
  if (h.startsWith("task/")) return { page: "task", task: decodeURIComponent(h.slice(5)) };
  if (h.startsWith("kind/")) return { page: "kind", task: h.slice(5).split("/").map(decodeURIComponent).join("/") };
  if (h === "setup") return { page: "setup", task: null };
  return { page: PAGES.some((p) => p.id === h) ? (h as Page) : "home", task: null };
}

export function App() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [loadErr, setLoadErr] = useState<string | null>(null);
  const [route, setRoute] = useState<Route>(hashRoute);
  const page = route.page;
  const [palette, setPalette] = useState(false);
  const [check, setCheck] = useState(false);
  const openCheck = useCallback(() => setCheck(true), []);
  const [said, setSaid] = useState("");
  const [singleKeys, setSingleKeysState] = useState(readPref);
  const [theme, setThemeState] = useState<Theme>(readTheme);
  // The project Home, Tasks and a kind's page show; all until the person picks one (design project-filter P3).
  const [project, setProjectState] = useState<string | null>(null);
  const gPending = useRef(0);
  // "Check for updates" (U5h, renamed U5l): one press checks, downloads and installs; its state shows in the titlebar and beside it.
  const [upd, setUpd] = useState<{ phase: UpdatePhase; since: number; msg: string | null }>({ phase: "idle", since: 0, msg: null });
  // The tour (design home-tour): its step and the example snapshot the views show meanwhile; null when off.
  const [tour, setTour] = useState<{ step: number; snap: Snapshot } | null>(null);

  const announce = useCallback((m: string) => {
    setSaid("");
    requestAnimationFrame(() => setSaid(m));
  }, []);
  const refresh = useMemo(
    () =>
      singleFlight(() =>
        api.snapshot().then(
          (s) => {
            setSnap(s);
            setLoadErr(null);
          },
          (e) => setLoadErr(String(e?.message ?? e)),
        ),
      ),
    [],
  );
  const go = useCallback((p: Page) => {
    setRoute({ page: p, task: null });
    history.replaceState(null, "", `#${p}`);
  }, []);
  const openTask = useCallback((id: string) => {
    setRoute({ page: "task", task: id });
    history.replaceState(null, "", `#task/${encodeURIComponent(id)}`);
  }, []);
  const openKind = useCallback((job: string, type: string) => {
    setRoute({ page: "kind", task: `${job}/${type}` });
    history.replaceState(null, "", `#kind/${encodeURIComponent(job)}/${encodeURIComponent(type)}`);
  }, []);
  const togglePause = useCallback(() => {
    if (!snap) return;
    const on = !snap.status.paused;
    api.pause(on).then(
      (s) => {
        setSnap(s);
        announce(on ? "AIQ is paused. It saves nothing new and shows no tips." : "AIQ resumed.");
      },
      () => announce("Could not change the pause setting."),
    );
  }, [snap, announce]);
  const markSeen = useCallback(() => {
    api.tourSeen().then(setSnap, () => undefined);
  }, []);
  const startTour = useCallback(() => {
    if (!snap) return;
    if (!snap.setup.tour_seen) markSeen();
    exampleSnapshot(snap).then(
      (ex) => {
        setTour({ step: 0, snap: ex });
        setRoute({ page: STEPS[0].page, task: null });
        announce("Tour started, on example data. Esc closes it.");
      },
      () => announce("The tour couldn't load."),
    );
  }, [snap, markSeen, announce]);
  const tourStep = useCallback((n: number) => {
    setTour((t) => t && { ...t, step: n });
    setRoute({ page: STEPS[n].page, task: null });
  }, []);
  const endTour = useCallback(() => {
    setTour(null);
    go("home");
    announce("Tour closed. Your own data is back.");
    requestAnimationFrame(() => document.getElementById("main")?.focus());
  }, [go, announce]);
  const say = useCallback(
    (phase: UpdatePhase, msg: string | null, since = 0) => {
      setUpd({ phase, since, msg });
      if (msg) announce(msg);
    },
    [announce],
  );
  const install = useCallback(
    async (available: string | null) => {
      say("installing", `Installing AIQ ${ver(available)}. AIQ home closes and opens again.`);
      const r = await api.runUpdate("install");
      if (!r.ok) say("idle", r.message);
    },
    [say],
  );
  const updateNow = useCallback(async () => {
    if (!snap || !snap.update.supported || upd.phase !== "idle") return;
    if (snap.update.note === "waiting") return install(snap.update.available);
    const since = Date.now();
    say("checking", "Checking for a newer AIQ…", since);
    const r = await api.runUpdate("check");
    if (!r.ok) say("idle", r.message);
    else refresh();
  }, [snap, upd.phase, install, say, refresh]);
  // While a check runs, read the snapshot every 2 s; install the moment the download is checked.
  useEffect(() => {
    if (upd.phase !== "checking") return;
    const t = setInterval(refresh, CHECK_POLL_MS);
    return () => clearInterval(t);
  }, [upd.phase, refresh]);
  useEffect(() => {
    if (upd.phase !== "checking" || !snap) return;
    const o = checkOutcome(snap.update, upd.since);
    if (o === "found") void install(snap.update.available);
    else if (o !== "pending") say("idle", outcomeText(o, snap.update));
    else if (Date.now() - upd.since > CHECK_WAIT_MS) say("idle", "Still checking. Update to the new version shows here once it's downloaded.");
  }, [snap, upd.phase, upd.since, install, say]);
  // A result line clears itself after 20 s.
  useEffect(() => {
    if (upd.phase !== "idle" || !upd.msg) return;
    const t = setTimeout(() => setUpd((u) => (u.phase === "idle" ? { ...u, msg: null } : u)), 20_000);
    return () => clearTimeout(t);
  }, [upd]);

  const setSingleKeys = (on: boolean) => {
    setSingleKeysState(on);
    try {
      localStorage.setItem(KEYS_PREF, on ? "on" : "off");
    } catch {
      /* private storage off: the choice lasts this session */
    }
    announce(on ? "Single-key shortcuts on." : "Single-key shortcuts off.");
  };

  const setTheme = (t: Theme) => {
    setThemeState(t);
    saveTheme(t);
    announce(t === "system" ? "Theme matches Windows." : `Theme: ${t}.`);
  };

  useEffect(() => {
    refresh();
    // No reads while the window is minimised or hidden; catch up as soon as it shows again.
    const tick = () => document.visibilityState === "visible" && refresh();
    const t = setInterval(tick, REFRESH_MS);
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", tick);
    return () => {
      clearInterval(t);
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", tick);
    };
  }, [refresh]);
  const coreState = snap && !snap.status.core ? snap.status.core_state : null;
  useEffect(() => {
    if (coreState !== "starting" && coreState !== "busy") return;
    const t = setTimeout(refresh, STARTING_MS);
    return () => clearTimeout(t);
  }, [coreState, snap, refresh]);

  // A newer AIQ shows on Home within about 15 minutes (design auto-update U5c, U5j): on open, every minute, and
  // when the window gets focus, ask the shell to check. It checks only when one is due (15 minutes since the last,
  // an hour after a failed check or one that needed GitHub's API; never with updates off), so the ask is a file
  // read; the next snapshot read shows the update box once the download is checked.
  // The minute's ask itself is in the away-install effect below: one ask a minute, so a check and an install never
  // start together (laptop 2026-11-09 02:52:28Z: they did, 18 ms apart, and the install gave up on the lock).
  useEffect(() => {
    const ask = () => void api.runUpdate("check_if_due").catch(() => undefined);
    // On open the bar is 10 minutes since the last check, not 15 (update::HOME_OPEN_MS).
    void api.runUpdate("check_on_open").catch(() => undefined);
    window.addEventListener("focus", ask);
    return () => window.removeEventListener("focus", ask);
  }, []);

  // Away install (design auto-update U5n): under "Update automatically", a waiting update installs once this
  // window has been in the background (no focus, or minimised) for 10 minutes. AIQ home closes, upgrade.ps1 swaps
  // and reopens it minimised. Before, it waited for Home to close, and a person who keeps Home open never got an
  // update (laptop 2026-11-08: 0.1.19 to 0.1.21 downloaded, 0.1.18 still running). The shell checks the setting
  // again and tries at most once in 30 minutes (a busy AIQ reopens Home without installing).
  const away = useRef<number | null>(null);
  const live = useRef({ snap, phase: upd.phase, tour: !!tour });
  live.current = { snap, phase: upd.phase, tour: !!tour };
  useEffect(() => {
    const mark = () => {
      const out = document.visibilityState === "hidden" || !document.hasFocus();
      if (!out) away.current = null;
      else if (away.current === null) away.current = Date.now();
    };
    mark();
    const ask = () => {
      const { snap: s, phase, tour: touring } = live.current;
      void api.runUpdate(minuteAsk(s?.update ?? null, away.current, Date.now(), phase, touring)).catch(() => undefined);
    };
    const t = setInterval(ask, UPDATE_ASK_MS);
    window.addEventListener("focus", mark);
    window.addEventListener("blur", mark);
    document.addEventListener("visibilitychange", mark);
    return () => {
      clearInterval(t);
      window.removeEventListener("focus", mark);
      window.removeEventListener("blur", mark);
      document.removeEventListener("visibilitychange", mark);
    };
  }, []);

  // First run: setup until the person finishes it once; re-run from Settings (#setup).
  const inSetup = !!snap && (!snap.setup.done || page === "setup");

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (inSetup || tour) return;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPalette((p) => !p);
        return;
      }
      if (!singleKeys || palette || e.ctrlKey || e.metaKey || e.altKey) return;
      const t = e.target as HTMLElement;
      if (t.closest("input,textarea,select,[contenteditable='true'],dialog")) return;
      const k = e.key.toLowerCase();
      if (gPending.current && Date.now() - gPending.current < 1500) {
        gPending.current = 0;
        const p = PAGES.find((x) => x.key.toLowerCase() === k);
        if (p) {
          e.preventDefault();
          go(p.id);
        }
        return;
      }
      if (k === "g") {
        gPending.current = Date.now();
      } else if (k === "p") {
        e.preventDefault();
        togglePause();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [singleKeys, palette, go, togglePause, inSetup, tour]);

  const setProject = useCallback(
    (key: string | null) => {
      setProjectState(key);
      const name = key === null ? null : snap?.projects.find((p) => p.key === key)?.name;
      announce(name ? `Showing ${name}.` : "Showing all projects.");
    },
    [snap, announce],
  );
  const update = useMemo(() => ({ phase: upd.phase, msg: upd.msg, run: updateNow }), [upd.phase, upd.msg, updateNow]);
  const ctx: Ctx | null = snap && { snap: tour?.snap ?? snap, go, openTask, openKind, announce, togglePause, refresh, project, setProject, update, startTour, openCheck, theme, setTheme };
  // The tour shows every project of the example; the person's project choice is back after it.
  const one: Ctx | null = ctx && { ...ctx, snap: tour ? ctx.snap : scoped(ctx.snap, project), project: tour ? null : project };
  const step = tour ? STEPS[tour.step] : null;
  // The tools AIQ is connected to and that are installed, not the tools it holds tasks from (an imported or
  // disconnected tool doesn't count).
  const halted = snap ? stuck(snap) : null;
  const connected = snap?.setup.tools.filter((t) => t.hooked && t.present).map((t) => ({ copilot: "Copilot", "claude-code": "Claude Code", vscode: "VS Code" })[t.tool]) ?? [];

  if (ctx && inSetup) {
    return (
      <div className="app">
        <div className="titlebar">
          <b style={{ color: "var(--ink)" }}>AIQ</b>
        </div>
        <main id="main" tabIndex={-1}>
          <Setup
            {...ctx}
            rerun={snap!.setup.done}
            finish={(s) => {
              setSnap(s);
              go("home");
              announce("Setup done. AIQ is on.");
            }}
            close={() => go("settings")}
          />
        </main>
        <p className="sr" role="status" aria-live="polite">{said}</p>
      </div>
    );
  }

  return (
    <div className="app">
      <a
        className="skip"
        href="#main"
        onClick={(e) => {
          e.preventDefault();
          document.getElementById("main")?.focus();
        }}
      >
        Skip to content
      </a>
      <div className="titlebar">
        <b style={{ color: "var(--ink)" }}>AIQ</b>
        {tour && <span className="chip examplechip">Example data</span>}
        {snap?.status.paused && <span className="chip pausedchip">Paused</span>}
        {ctx && <UpdateChip {...ctx} />}
        <button className="search" onClick={() => setPalette(true)} aria-label="Command palette (Ctrl+K)">
          Search or jump to… <kbd>Ctrl K</kbd>
        </button>
      </div>
      {/* inert while the tour is open: the page under it can't be clicked, focused or read out. */}
      <div className="shell" inert={!!tour}>
        <nav className="side" aria-label="AIQ">
          {PAGES.map((p) => (
            <a
              key={p.id}
              href={`#${p.id}`}
              aria-current={page === p.id || ((page === "task" || page === "kind") && p.id === "tasks") ? "page" : undefined}
              aria-keyshortcuts={singleKeys ? `G ${p.key}` : undefined}
              onClick={(e) => {
                e.preventDefault();
                go(p.id);
              }}
            >
              <span>{p.label}</span>
            </a>
          ))}
          <div className="foot">
            {snap && (
              <>
                <span>
                  <span className={`dot${snap.status.paused || !snap.status.core || halted ? " paused" : ""}`} aria-hidden="true" />
                  {snap.status.paused ? "Paused" : snap.status.core_state === "failed" ? "Not running" : !snap.status.core ? "Starting" : connected.length ? (
                    <button className="btnlink sidecheck" title="Is AIQ getting your prompts?" onClick={openCheck}>
                      Connected: {connected.join(", ")}
                    </button>
                  ) : (
                    "No tool connected"
                  )}
                </span>
                {halted && snap.status.core && (
                  <span className="halted" data-testid="side-analysis">
                    Analysis stopped: {halted.short}
                  </span>
                )}
                <span>
                  Tips today: {snap.home.tips_today} of {snap.settings.daily_cap}
                </span>
                {singleKeys && <span>P to {snap.status.paused ? "resume" : "pause"}</span>}
                {snap.update.supported && update.phase === "idle" && snap.update.note === "waiting" ? (
                  // A ready update shows here too, not only in the titlebar (Imran 2026-11-05, option B; design U5i).
                  <div className="updbox" data-testid="update-ready">
                    <b>
                      <span className="newdot" aria-hidden="true" />
                      AIQ {ver(snap.update.available)} is ready
                    </b>
                    <span className="updrow">
                      <span data-testid="app-version">You have {ver(snap.update.running)}</span>
                      <button className="updbtn" onClick={update.run} title={`AIQ home closes, installs AIQ ${ver(snap.update.available)} and opens again.`}>
                        Update
                      </button>
                    </span>
                    {snap.update.mode === "auto" && (
                      // Design U5n: say when it installs without a press, so the box is not a chore.
                      <span className="updwhen" data-testid="update-when">
                        Or it installs after 10 min in the background
                      </span>
                    )}
                  </div>
                ) : (
                  <span>
                    <span data-testid="app-version">AIQ {snap.update.running}</span>
                    {snap.update.supported && (
                      <>
                        {" · "}
                        <button className="btnlink" onClick={update.run} disabled={update.phase !== "idle"} title="Check for a newer AIQ and install it">
                          Check for updates
                        </button>
                      </>
                    )}
                  </span>
                )}
              </>
            )}
          </div>
        </nav>
        <main id="main" tabIndex={-1}>
          {loadErr && !snap && (
            <div className="page">
              <div className="banner bad" role="alert">
                <div className="grow">
                  <b>AIQ home can't read its data.</b> {loadErr}
                </div>
                <button className="btn" onClick={refresh}>Try again</button>
              </div>
            </div>
          )}
          {!snap && !loadErr && (
            <div className="page" aria-busy="true">
              <Sk w="200px" h="12px" />
              <div className="top">
                <div className="card">
                  <Sk w="60%" />
                  <Sk w="140px" h="44px" />
                </div>
                <div className="card">
                  <Sk w="40%" />
                  <Sk w="90%" />
                </div>
              </div>
            </div>
          )}
          {one && page === "home" && <Home key="home" {...one} />}
          {one && page === "tasks" && <Tasks key={`tasks-${step?.view ?? ""}`} {...one} start={step?.view} />}
          {ctx && page === "milestones" && <Milestones key="milestones" {...ctx} />}
          {ctx && page === "found" && <Found key="found" {...ctx} />}
          {ctx && page === "guide" && <Guide key="guide" {...ctx} />}
          {ctx && page === "tips" && <Tips key="tips" {...ctx} />}
          {ctx && page === "data" && <Data key="data" {...ctx} />}
          {ctx && page === "settings" && <Settings key="settings" {...ctx} singleKeys={singleKeys} setSingleKeys={setSingleKeys} />}
          {ctx && page === "task" && route.task && <Task key={`task-${route.task}`} {...ctx} taskId={route.task} />}
          {one && page === "kind" && route.task && <Kind key={`kind-${route.task}`} {...one} kindId={route.task} />}
        </main>
      </div>
      <p className="sr" role="status" aria-live="polite">{said}</p>
      {palette && ctx && <Palette ctx={ctx} onClose={() => setPalette(false)} />}
      {check && ctx && !tour && <PromptCheck ctx={ctx} onClose={() => setCheck(false)} />}
      {tour && <Tour snap={tour.snap} step={tour.step} setStep={tourStep} end={endTour} />}
      {snap && !tour && page === "home" && snap.setup.done && !snap.setup.tour_seen && <TourOffer start={startTour} decline={markSeen} />}
    </div>
  );
}

interface Cmd {
  label: string;
  hint?: string;
  run: () => void;
}

function Palette({ ctx, onClose }: { ctx: Ctx; onClose: () => void }) {
  const [q, setQ] = useState("");
  const [i, setI] = useState(0);
  const cmds: Cmd[] = useMemo(
    () => [
      ...PAGES.map((p) => ({ label: `Go to ${p.label}`, hint: `G ${p.key}`, run: () => ctx.go(p.id) })),
      { label: ctx.snap.status.paused ? "Resume AIQ" : "Pause AIQ", hint: "P", run: ctx.togglePause },
      { label: "Delete everything…", run: () => ctx.go("data") },
      { label: "Run setup again", run: () => ctx.go("setup") },
      { label: "Is AIQ getting your prompts?", run: ctx.openCheck },
      { label: "Take the tour", run: ctx.startTour },
      ...THEMES.filter((t) => t.v !== ctx.theme).map((t) => ({ label: t.v === "system" ? "Theme: match Windows" : `Theme: ${t.label.toLowerCase()}`, run: () => ctx.setTheme(t.v) })),
      { label: "Refresh", run: ctx.refresh },
      ...(ctx.snap.update.supported ? [{ label: ctx.snap.update.note === "waiting" ? "Update AIQ now" : "Check for updates", run: ctx.update.run }] : []),
    ],
    [ctx],
  );
  const items = cmds.filter((c) => c.label.toLowerCase().includes(q.trim().toLowerCase()));
  const pick = (c: Cmd | undefined) => {
    if (!c) return;
    onClose();
    c.run();
  };
  return (
    <Dialog label="Command palette" onClose={onClose} className="pal-dlg">
      <div className="pal">
        <input
          data-autofocus
          role="combobox"
          aria-expanded="true"
          aria-controls="palList"
          aria-activedescendant={items.length ? `opt${Math.min(i, items.length - 1)}` : undefined}
          aria-label="Type a page or action"
          placeholder="Type a page or action"
          value={q}
          onChange={(e) => {
            setQ(e.target.value);
            setI(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") {
              e.preventDefault();
              setI((x) => Math.min(items.length - 1, x + 1));
            } else if (e.key === "ArrowUp") {
              e.preventDefault();
              setI((x) => Math.max(0, x - 1));
            } else if (e.key === "Enter") {
              e.preventDefault();
              pick(items[Math.min(i, items.length - 1)]);
            }
          }}
        />
        <ul id="palList" role="listbox" aria-label="Commands">
          {items.length === 0 && <li className="mute" role="presentation">No command matches.</li>}
          {items.map((c, n) => (
            <li
              key={c.label}
              id={`opt${n}`}
              role="option"
              aria-selected={n === i}
              tabIndex={-1}
              className={n === i ? "act" : undefined}
              onMouseEnter={() => setI(n)}
              onClick={() => pick(c)}
            >
              <span>{c.label}</span>
              {c.hint && <kbd>{c.hint}</kbd>}
            </li>
          ))}
        </ul>
      </div>
    </Dialog>
  );
}
