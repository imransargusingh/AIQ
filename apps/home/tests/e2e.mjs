// UI end-to-end checks over the built app (dist/) with snapshots the Rust read model wrote
// (tests/fixtures, from `cargo run -p aiq-home --example fixture`). Design aiq-home-app, Test plan.
// Run: npm run build && npm run e2e. Screenshots go to $AIQ_SHOTS (optional).
import { chromium } from "playwright";
import { createServer } from "node:http";
import { readFileSync, existsSync, mkdirSync } from "node:fs";
import { join, extname, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

const here = dirname(fileURLToPath(import.meta.url));
const dist = join(here, "..", "dist");
const fixtures = join(here, "fixtures");
const axeSrc = readFileSync(join(here, "..", "node_modules", "axe-core", "axe.min.js"), "utf8");
const shots = process.env.AIQ_SHOTS;
if (shots) mkdirSync(shots, { recursive: true });

const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };
const server = createServer((req, res) => {
  // Some Chromium builds ask for a favicon the app doesn't have; the Tauri window never does.
  if (req.url === "/favicon.ico") return res.writeHead(204).end();
  const p = join(dist, decodeURIComponent(new URL(req.url, "http://x").pathname).replace(/^\/$/, "/index.html"));
  if (!p.startsWith(dist) || !existsSync(p)) return res.writeHead(404).end();
  res.writeHead(200, { "content-type": types[extname(p)] ?? "application/octet-stream" }).end(readFileSync(p));
}).listen(0);
const base = `http://127.0.0.1:${server.address().port}/`;

const browser = await chromium.launch(process.env.PW_CHROMIUM ? { executablePath: process.env.PW_CHROMIUM } : {});
const results = [];
async function test(name, fn) {
  // AIQ_E2E_ONLY=<words>: run only tests whose name holds them (re-running a failure while fixing it).
  if (process.env.AIQ_E2E_ONLY && !name.includes(process.env.AIQ_E2E_ONLY)) return;
  try {
    await fn();
    results.push([name, "pass"]);
    console.log(`ok   ${name}`);
  } catch (e) {
    results.push([name, "FAIL"]);
    console.log(`FAIL ${name}\n     ${e.message.split("\n").slice(0, 6).join("\n     ")}`);
  }
}

async function open(fixture, { theme, hash = "", width = 1280, height = 800, forced = false, edit, editTask, fail = [], clock = false, peek, check, security } = {}) {
  const ctx = await browser.newContext({ viewport: { width, height }, forcedColors: forced ? "active" : "none" });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  const snapshot = JSON.parse(readFileSync(join(fixtures, `${fixture}.json`), "utf8"));
  const task = JSON.parse(readFileSync(join(fixtures, "task.json"), "utf8"));
  // A fixture with its own task pages (hard-tasks.json): the stand-in serves each of them.
  const pagesFile = join(fixtures, `${fixture}-tasks.json`);
  const tasks = existsSync(pagesFile) ? JSON.parse(readFileSync(pagesFile, "utf8")) : null;
  if (edit) edit(snapshot);
  if (editTask) editTask(task);
  await page.addInitScript(([s, t, ts, f, p, c, w]) => {
    window.__AIQ_FIXTURE__ = { snapshot: s, task: t, tasks: ts ?? undefined, calls: [], fail: f, peek: p, check: c, security: w ?? undefined };
  }, [snapshot, task, tasks, fail, peek ?? null, check ?? null, security ?? null]);
  if (clock) await page.clock.install();
  await page.goto(base + hash);
  if (theme) await page.evaluate((t) => (document.documentElement.dataset.theme = t), theme);
  await page.waitForSelector("main h1");
  if (theme) await settle(page);
  page.errors = errors;
  return page;
}

/** Wait out the colour fades a theme switch starts (nav links and buttons fade their background over 100 ms):
 * axe reading mid-fade sees dark ink on the old light background (PR #150's flaky dark run, 5 in 60 runs locally). */
async function settle(page) {
  await page.evaluate(() => Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {}))));
}

async function axe(page) {
  await page.evaluate(axeSrc);
  const r = await page.evaluate(() => window.axe.run(document, { runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] } }));
  return r.violations.map((v) => `${v.id}: ${v.nodes.slice(0, 3).map((n) => n.target.join(" ")).join(" | ")}`);
}

const pages = [
  ["home", "Home"],
  ["tasks", "Tasks"],
  ["milestones", "Milestones"],
  ["found", "Found for you"],
  ["guide", "Rung guide"],
  ["tips", "Habits and tips"],
  ["data", "Your data"],
  ["settings", "Settings"],
];

await test("contract: fixtures are aiq.home.v1 snapshots from the Rust read model", async () => {
  for (const f of ["full", "down", "paused", "empty", "first-run", "coaching", "progress", "live", "live-many", "tour", "no-rung", "hard", "found"]) {
    const s = JSON.parse(readFileSync(join(fixtures, `${f}.json`), "utf8"));
    assert.equal(s.schema, "aiq.home.v1");
    for (const k of ["status", "home", "tasks", "tips", "data", "settings", "setup", "coaching", "found"]) assert.ok(k in s, `${f}: ${k}`);
    assert.equal(s.setup.done, f !== "first-run", f);
  }
  const t = JSON.parse(readFileSync(join(fixtures, "task.json"), "utf8"));
  for (const k of ["task", "prompts", "analysis", "tips", "read_ms"]) assert.ok(k in t, `task: ${k}`);
});

for (const theme of ["light", "dark", "contrast"]) {
  await test(`every page renders and has no axe violations (${theme})`, async () => {
    for (const [id, title] of pages) {
      const page = await open("full", { theme: theme === "light" ? undefined : theme, hash: `#${id}` });
      assert.equal(await page.locator("main h1").first().textContent(), title);
      const v = await axe(page);
      assert.deepEqual(v, [], `${id}: ${v.join("; ")}`);
      assert.deepEqual(page.errors, []);
      if (shots) await page.screenshot({ path: join(shots, `${id}-${theme}.png`), fullPage: true });
      await page.context().close();
    }
  });
}

for (const theme of ["light", "dark", "contrast"]) {
  await test(`coaching: every page and a kind of task have no axe violations (${theme})`, async () => {
    for (const [id] of [...pages, ["kind/code_change/tests"], ["kind/code_change/fix_bug"]]) {
      const page = await open("coaching", { theme: theme === "light" ? undefined : theme, hash: `#${id}` });
      const v = await axe(page);
      assert.deepEqual(v, [], `${id}: ${v.join("; ")}`);
      assert.deepEqual(page.errors, []);
      if (shots) await page.screenshot({ path: join(shots, `coaching-${id.replaceAll("/", "-")}-${theme}.png`), fullPage: true });
      await page.context().close();
    }
  });
}

// ---- Every screen, every hard state (review gap R9, DC-183) ----
// One store the Rust read model wrote with every hard state at once (crates/aiq-home/tests/support/seed.rs `hard`):
// six open tasks, a Copilot app task, a prompt typed in a mode, 289 tasks, more stored prompts than Your data lists,
// two long project names, a deleted first prompt, tasks with no rung, analysis blocked by a signed-out Copilot, a
// task from another computer, an update waiting. Each state used to be drawn on the one screen its author opened.
const HARD_TASKS = Object.keys(JSON.parse(readFileSync(join(fixtures, "hard-tasks.json"), "utf8")));
const hardKind = (() => {
  const k = JSON.parse(readFileSync(join(fixtures, "hard.json"), "utf8")).coaching.kinds[0];
  return `kind/${k.job}/${k.task_type}`;
})();
/** The eleven screens, then each marked task's page: [name, hash, view button on Tasks]. */
const HARD_SCREENS = [
  ["Home", "#home"],
  ["Tasks: Kinds", "#tasks", "Kinds"],
  ["Tasks: All tasks", "#tasks", "All tasks"],
  ["Tasks: Day", "#tasks", "Day"],
  ["a Kind's page", `#${hardKind}`],
  ["a Task's page", `#task/${encodeURIComponent(HARD_TASKS[0])}`],
  ["Milestones", "#milestones"],
  ["Found for you", "#found"],
  ["Rung guide", "#guide"],
  ["Habits and tips", "#tips"],
  ["Your data", "#data"],
  ["Settings", "#settings"],
  ...HARD_TASKS.slice(1).map((id) => [`task ${id}`, `#task/${encodeURIComponent(id)}`]),
];
/** The banners this store must show on every screen, and no other: analysis is blocked (Copilot signed out); the core
 * runs, the store opens and AIQ is not paused. */
const HARD_BANNERS = [/^Copilot CLI is signed out, so AIQ can't analyze your tasks\./];

async function hardScreen(name, hash, view, { width, height, theme, project }) {
  const page = await open("hard", { hash, width, height, theme });
  const where = `${name} at ${width} px${theme ? ` ${theme}` : ""}${project ? ", one project" : ""}`;
  if (project) {
    const picker = page.getByLabel("Project");
    if (await picker.count()) await picker.first().selectOption({ index: 1 });
  }
  if (view) await page.getByRole("button", { name: view, exact: true }).click();
  if (hash.startsWith("#task/")) {
    // The page itself, never "isn't listed any more" or a skeleton: each marked task has its page in the fixture.
    await page.waitForSelector("main header.group", { timeout: 5000 }).catch(() => {});
    assert.equal(await page.locator("main header.group").count(), 1, `${where}: the task's page did not draw: ${(await page.locator("main").innerText()).slice(0, 120)}`);
  }
  await settle(page);
  // The banners every page draws (ui.tsx Banners): the alerts, and the paused one.
  const banners = (await page.locator("main .banner[role=alert], main .banner:has-text('AIQ is paused.')").allInnerTexts()).map((t) => t.trim());
  for (const b of banners) assert.ok(HARD_BANNERS.some((re) => re.test(b)), `${where}: a banner the store does not call for: ${b.split("\n")[0]}`);
  for (const re of HARD_BANNERS) assert.equal(banners.filter((b) => re.test(b)).length, 1, `${where}: want the banner ${re} once, got ${JSON.stringify(banners)}`);
  const over = await page.evaluate(() => {
    const m = document.querySelector("main");
    return [document.documentElement.scrollWidth - document.documentElement.clientWidth, m.scrollWidth - m.clientWidth];
  });
  if (over[0] > 0 || over[1] > 0) {
    // Name what sticks out, so a failure on another computer's fonts says where to look.
    const wide = await page.evaluate(() => {
      const right = document.querySelector("main").getBoundingClientRect().right;
      return [...document.querySelectorAll("main *")]
        .map((e) => [Math.round(e.getBoundingClientRect().right - right), e])
        .filter(([d]) => d > 0)
        .sort((a, b) => b[0] - a[0])
        .slice(0, 3)
        .map(([d, e]) => `${e.tagName.toLowerCase()}.${[...e.classList].join(".")} +${d}px "${(e.textContent || "").trim().slice(0, 40)}"`);
    });
    assert.fail(`${where}: overflows sideways by ${over.join(" / ")} px: ${wide.join("; ")}`);
  }
  const v = await axe(page);
  assert.deepEqual(v, [], `${where}: ${v.join("; ")}`);
  assert.deepEqual(page.errors, [], where);
  if (shots) await page.screenshot({ path: join(shots, `hard-${name.replace(/\W+/g, "-")}-${width}${theme ? `-${theme}` : ""}${project ? "-project" : ""}.png`), fullPage: true });
  await page.context().close();
}

await test("hard: the store holds the states this loop stands on", async () => {
  const s = JSON.parse(readFileSync(join(fixtures, "hard.json"), "utf8"));
  assert.equal(s.live.length, 6, "six open tasks");
  assert.ok(s.data.items_capped, "more stored prompts than Your data lists");
  assert.equal(s.home.analysis.state, "blocked");
  assert.ok(s.tasks.length >= 250, `${s.tasks.length} tasks`);
  assert.ok(s.tasks.some((t) => t.computer), "a task from another computer");
  assert.ok(s.update.available, "an update waits");
  assert.ok(s.projects.some((p) => p.name.length > 50), "a long project name");
  assert.ok(s.data.items.some((i) => i.deleted), "a deleted prompt");
  assert.equal(HARD_TASKS.length, 7, "seven marked tasks, each with its own page");
});

for (const [width, height, theme] of [[1280, 800, undefined], [720, 520, "dark"]]) {
  await test(`hard: every screen and every marked task's page, one store with every hard state (${width} px${theme ? `, ${theme}` : ""})`, async () => {
    for (const [name, hash, view] of HARD_SCREENS) await hardScreen(name, hash, view, { width, height, theme });
  });
}

await test("hard: the same screens with one project picked", async () => {
  for (const [name, hash, view] of HARD_SCREENS.slice(0, 5)) await hardScreen(name, hash, view, { width: 1280, height: 800, project: true });
});

await test("forced colours (Windows high contrast) has no axe violations", async () => {
  const page = await open("full", { forced: true });
  assert.deepEqual(await axe(page), []);
  await page.context().close();
});

await test("Home shows analyzed rungs, progress toward the split, and only measured counts", async () => {
  const page = await open("full", { edit: (s) => Object.assign(s.home.analysis, { state: "working" }) });
  const t = await page.locator("main").innerText();
  // Analysis under way: progress, a forecast from the daily share, nothing to do, and the first results.
  assert.match(t, /Tasks agents finished\s+Analyzing your tasks\s+3 of 6 analyzed · about 500 a day, all by today/);
  assert.match(t, /Nothing to do\. AIQ works in the background, newest first\./);
  assert.match(t, /So far, from 2 tasks: mostly Directed/);
  assert.match(t, /How much agents finish shows here from 10 analyzed tasks \(2 so far; not counted: 1 unsure\)/);
  await page.getByText("How AIQ counts").click();
  assert.match(await page.locator("details.how").innerText(), /7 tasks in the last 30 days · 1 imported task/);
  assert.doesNotMatch(t, /\d+%/, "no percentages under 10 analyzed tasks");
  assert.match(t, /Your most common rung\s+Directed\s+1 of 2 tasks on a rung · last 30 days\s+3 of 6 tasks analyzed\s+Not on a rung: 1 unsure\s/);
  assert.match(t, /1 task AIQ wasn't sure about is left out · See them/);
  assert.match(t, /Next steps\s+[^\n]*\n+Next steps show once AIQ knows the kind of each task/);
  // The rung mix: counts only under 10 judged tasks (no share), each rung's meaning on hover, the change waits.
  const mix = await page.locator("section", { has: page.locator("h2#rg") }).innerText();
  assert.match(mix, /Directed is your most common rung so far\./);
  assert.match(mix, /The change shows once the last 14 days and the 14 before each have 10 analyzed tasks\./);
  for (const r of ["Assisted", "Directed", "Delegated", "Orchestrated", "Factory"]) assert.ok(mix.includes(r), r);
  assert.match((await page.locator(".mix-r span[title]").nth(2).getAttribute("title")) ?? "", /hand the agent a whole outcome/);
  assert.equal(await page.locator(".wk-col").count(), 4);
  assert.equal(await page.locator(".mix-col").count(), 4);
  // Selecting a rung lists its kinds of task.
  const row = page.getByRole("button", { name: /^Delegated: / });
  await row.click();
  assert.equal(await row.getAttribute("aria-pressed"), "true");
  assert.match(await page.locator(".mix-kinds").innerText(), /On Delegated:/);
  await page.context().close();
});

await test("first-run analysis: says what AIQ is doing, that nothing is needed, and one action only when it can't run", async () => {
  const fresh = (a) => (s) => {
    s.settings.judge = "auto";
    Object.assign(s.home, { judged: 0, rungs: [0, 0, 0, 0, 0], most_common_rung: null, uncertain: 0 });
    Object.assign(s.coaching.split, { tasks: 0, uncertain: 0 });
    Object.assign(s.home.analysis, { state: "working", waiting: 221, analyzed: 0, today: 0, done_by_ms: s.now_ms, blocked: null }, a);
  };
  const page = await open("full", { edit: fresh({}) });
  let t = await page.locator("main").innerText();
  assert.match(t, /Your most common rung\s+Not analyzed yet\s+Analyzing 221 tasks, newest first/);
  assert.match(t, /Analyzing your tasks\s+0 of 221 analyzed · about 500 a day, all by today/);
  assert.match(t, /Nothing to do\./);
  const card = await page.locator("section", { has: page.locator("h2#kr") }).innerText();
  assert.doesNotMatch((await page.locator("section.mainrung").innerText()) + card.split("How AIQ counts")[0], /judg/i, "new text says analyze");
  assert.match(await page.locator("section[aria-labelledby=gs]").innerText(), /Analysis is on: 0 of 221 tasks\s+About 500 a day, newest first\. Nothing to do\./);
  assert.equal(await page.getByRole("button", { name: /Sign in/ }).count(), 0, "no action while it works");
  assert.deepEqual(await axe(page), []);
  if (shots) await page.screenshot({ path: join(shots, "home-analysis-working.png") });
  await page.context().close();
  // Today's share used up: the header says more come tomorrow.
  const later = await open("full", { edit: fresh({ state: "today_done", analyzed: 50, waiting: 171, today: 50, daily: 50 }) });
  t = await later.locator("main").innerText();
  assert.match(t, /Today's analysis is done[\s\S]*AIQ does the next 50 tomorrow\./);
  await later.context().close();
  // Copilot CLI signed out: the banner gives the reason and the one button, which opens the sign-in; the card says what waits.
  const blocked = await open("full", { edit: fresh({ state: "blocked", blocked: { tool: "copilot-cli", why: "not_signed_in", since_ms: 0 } }) });
  t = await blocked.locator("main").innerText();
  assert.match(await blocked.getByTestId("analysis-blocked").innerText(), /Copilot CLI is signed out, so AIQ can't analyze your tasks\./);
  assert.match(t, /Analysis can't run\s+221 tasks wait\. AIQ catches up by itself once Copilot CLI works again\./);
  assert.equal(await blocked.getByRole("button", { name: "Sign in to Copilot" }).count(), 1, "one action, in the banner");
  await blocked.getByRole("button", { name: "Sign in to Copilot" }).click();
  await blocked.waitForFunction(() => window.__AIQ_FIXTURE__.calls.some((c) => c.cmd === "open_sign_in" && c.args.tool === "copilot-cli"));
  assert.deepEqual(await axe(blocked), []);
  if (shots) await blocked.screenshot({ path: join(shots, "home-analysis-blocked.png") });
  assert.deepEqual(blocked.errors, []);
  await blocked.context().close();
});

await test("an expired sign-in shows on every page of a settled install, with since when and the one button", async () => {
  // 2026-11-12: the laptop's Claude Code sign-in expired and analysis stopped for 7 hours. Past the first 10 analyzed
  // tasks Home said so only in one grey line under the rung, so nobody saw it.
  const H = 3_600_000;
  const stuck = (b, extra = {}) => (s) => {
    s.settings.judge = "auto";
    Object.assign(s.status, { paused: false }, extra);
    Object.assign(s.home.analysis, { state: "blocked", waiting: 14, blocked: { since_ms: s.now_ms - 2 * H, ...b } });
  };
  const page = await open("progress", { edit: stuck({ tool: "claude-code", why: "not_signed_in" }) });
  const banner = page.getByTestId("analysis-blocked");
  assert.match(await banner.innerText(), /^Claude Code is signed out, so AIQ can't analyze your tasks\. Since \d\d:\d\d (today|yesterday)\. 14 tasks wait\. A window that is already open can keep working; AIQ needs a fresh sign-in\. Sign in once and AIQ catches up by itself\./);
  assert.doesNotMatch(await page.locator("section.mainrung").innerText(), /can't run/, "said once, in the banner");
  assert.doesNotMatch(await banner.innerText(), /judg/i, "users read analyze");
  await page.getByRole("button", { name: "Sign in to Claude Code" }).click();
  await page.waitForFunction(() => window.__AIQ_FIXTURE__.calls.some((c) => c.cmd === "open_sign_in" && c.args.tool === "claude-code"));
  assert.deepEqual(await axe(page), []);
  if (shots) await page.screenshot({ path: join(shots, "home-signed-out-banner.png") });
  for (const hash of ["#tasks", "#settings", "#tips"]) {
    await page.evaluate((h) => (location.hash = h), hash);
    await page.waitForTimeout(150);
    assert.equal(await page.getByTestId("analysis-blocked").count(), 1, `banner on ${hash}`);
  }
  assert.deepEqual(page.errors, []);
  await page.context().close();
  // DC-200: the hourly sign-in check found it signed out before any task waits: no "0 tasks wait".
  const early = await open("progress", {
    edit: (s) => {
      stuck({ tool: "claude-code", why: "not_signed_in" })(s);
      s.home.analysis.waiting = 0;
    },
  });
  const earlyText = await early.getByTestId("analysis-blocked").innerText();
  assert.match(earlyText, /^Claude Code is signed out, so AIQ can't analyze your tasks\. Since \d\d:\d\d (today|yesterday)\. A window that is already open/);
  assert.doesNotMatch(earlyText, /0 tasks/);
  assert.deepEqual(await axe(early), []);
  if (shots) await early.screenshot({ path: join(shots, "home-signed-out-nothing-waits.png") });
  assert.deepEqual(early.errors, []);
  await early.context().close();
  // Not found: the install page instead of a sign-in.
  const gone = await open("progress", { edit: stuck({ tool: "copilot-cli", why: "missing" }) });
  assert.match(await gone.getByTestId("analysis-blocked").innerText(), /AIQ can't run Copilot CLI, so it can't analyze your tasks\./);
  await gone.getByRole("button", { name: "Get Copilot CLI" }).click();
  await gone.waitForFunction(() => window.__AIQ_FIXTURE__.calls.some((c) => c.cmd === "open_tool_help" && c.args.tool === "copilot-cli"));
  await gone.context().close();
  // 2026-11-13, Devbox: the banner said AIQ can't find Copilot CLI while the sidebar said "Connected: Copilot, VS Code"
  // with a green dot. Every surface reads one state, so they agree: amber dot, the reason under Connected, the
  // affected tools in Settings, and the banner says the sessions still arrive.
  const devbox = (s) => {
    stuck({ tool: "copilot-cli", why: "missing" })(s);
    s.setup.tools = ["copilot", "vscode", "claude-code"].map((tool) => ({ tool, hooked: true, present: true, install: "" }));
  };
  const both = await open("progress", { edit: devbox });
  assert.match(await both.getByTestId("analysis-blocked").innerText(), /Your sessions still reach AIQ\. Open Copilot CLI once, or reinstall it, and AIQ catches up by itself\./);
  assert.equal(await both.getByTestId("side-analysis").innerText(), "Analysis stopped: can't run Copilot CLI");
  assert.match(await both.locator("nav.side .foot .dot").getAttribute("class"), /paused/, "the dot is not green while analysis is stopped");
  await both.context().close();
  const set = await open("full", { edit: devbox, hash: "#settings" });
  const rows = await set.locator('ul[aria-label="Tools AIQ connects to"]').innerText();
  assert.match(rows, /GitHub Copilot · connected · analysis stopped: can't run Copilot CLI/);
  assert.match(rows, /VS Code · connected · analysis stopped: can't run Copilot CLI/);
  assert.match(rows, /Claude Code · connected\n|Claude Code · connected$/, "a tool analyzed elsewhere stays plain connected");
  assert.deepEqual(await axe(set), []);
  if (shots) await set.screenshot({ path: join(shots, "home-analysis-stopped-settings.png") });
  assert.deepEqual(set.errors, []);
  await set.context().close();
  // Paused: the paused banner says why nothing runs; no second banner.
  const paused = await open("progress", { edit: stuck({ tool: "claude-code", why: "not_signed_in" }, { paused: true }) });
  assert.equal(await paused.getByTestId("analysis-blocked").count(), 0);
  assert.equal(await paused.getByTestId("side-analysis").count(), 0, "paused says Paused, nothing else");
  await paused.context().close();
  // Working again: no banner.
  const ok = await open("progress", { edit: (s) => Object.assign(s.home.analysis, { state: "working", blocked: null }) });
  assert.equal(await ok.getByTestId("analysis-blocked").count(), 0);
  assert.equal(await ok.getByTestId("side-analysis").count(), 0);
  assert.doesNotMatch(await ok.locator("nav.side .foot .dot").getAttribute("class"), /paused/);
  await ok.context().close();
});

await test("rung numbers are badges, never \"(n)\" beside counts; the Home ladder shows each rung's tasks (DC-077)", async () => {
  const bracket = /\b(Assisted|Directed|Delegated|Orchestrated|Factory) \([1-5]\)/;
  for (const [fixture, hash] of [["full", "#home"], ["full", "#tasks"], ["full", "#day"], ["live", "#home"]]) {
    const page = await open(fixture, { hash });
    // textContent too: the Right now chart's axis is SVG text.
    for (const t of [await page.locator("main").innerText(), await page.locator("main").textContent()]) assert.doesNotMatch(t ?? "", bracket, `${fixture} ${hash}`);
    await page.context().close();
  }
  const page = await open("full");
  const snap = JSON.parse(readFileSync(join(fixtures, "full.json"), "utf8"));
  const on = snap.home.rungs.reduce((a, b) => a + b, 0);
  const steps = page.locator(".scale.counted > span");
  assert.equal(await steps.count(), 5);
  for (let i = 0; i < 5; i++) {
    const v = snap.home.rungs[i];
    const n = `${v} ${v === 1 ? "task" : "tasks"}`;
    // Factory's step is on hold (pack held_steps): its empty count says AIQ doesn't coach it yet (review F).
    const want = v === 0 ? (i === 4 ? "not coached yet" : "none") : on >= snap.coaching.split_min ? `${n} · ${Math.round((100 * v) / on)}%` : n;
    assert.equal((await steps.nth(i).locator(".step-n").innerText()).trim(), want, `rung ${i + 1}`);
    assert.equal((await steps.nth(i).locator(".rung-no").innerText()).trim(), String(i + 1));
  }
  assert.match(await page.getByTestId("rung-share").innerText(), new RegExp(`^\\d+%? of ${on} tasks? on a rung · last 30 days$`));
  assert.deepEqual(await axe(page), []);
  await page.context().close();
});

await test("every rung name says what it means on hover: Home ladder, Tasks column, task detail", async () => {
  const page = await open("full");
  const scale = page.locator(".scale > span");
  assert.equal(await scale.count(), 5);
  assert.match((await scale.nth(2).getAttribute("title")) ?? "", /hand the agent a whole outcome/);
  await page.context().close();
  const tasks = await open("full", { hash: "#tasks" });
  assert.match((await tasks.locator("th .rung").getAttribute("title")) ?? "", /from Assisted, rung 1, to Factory, rung 5/);
  const named = tasks.locator("table[aria-label=Tasks] td .rung");
  assert.ok((await named.count()) > 0, "analyzed rows name a rung");
  for (const r of await named.all()) assert.ok(((await r.getAttribute("title")) ?? "").length > 20, await r.innerText());
  assert.deepEqual(await axe(tasks), []);
  await tasks.locator("tbody tr").first().focus();
  await tasks.keyboard.press("j");
  await tasks.keyboard.press("Enter");
  await tasks.waitForSelector("#jd");
  assert.ok(((await tasks.locator("section .chip .rung").first().getAttribute("title")) ?? "").length > 20, "task detail rung chip");
  assert.deepEqual(tasks.errors, []);
  await tasks.context().close();
});

await test("Home answers the headline without scrolling at 1280x800", async () => {
  const page = await open("coaching");
  const box = await page.locator("#kr").boundingBox();
  assert.ok(box && box.y + box.height < 800, `headline at ${box?.y}`);
  assert.equal(await page.locator("#gs").count(), 0, "no getting-started card once the numbers show");
  await page.context().close();
  // Before the first numbers, the getting-started card is the answer to "is it working?".
  const early = await open("full");
  const gs = await early.locator("#gs").boundingBox();
  assert.ok(gs && gs.y + gs.height < 800, `getting started at ${gs?.y}`);
  await early.context().close();
});

await test("Getting started ticks itself from the snapshot (item 7)", async () => {
  const page = await open("empty");
  assert.equal(await page.locator("main h1").innerText(), "AIQ is getting to know your work");
  const items = await page.locator("ul.cklist li").allInnerTexts();
  assert.equal(items.length, 5, items.join("|"));
  assert.match(items[0], /Claude Code connected[\s\S]*GitHub Copilot is on this computer but not connected\. Connect/);
  assert.match(items[1], /No prompt yet/);
  assert.match(items[2], /Analysis is off[\s\S]*Turn on in Settings/);
  assert.match(items[3], /Your first tip[\s\S]*Tips start once 3 tasks of one kind are analyzed within 30 days\./);
  assert.match(items[4], /Your first numbers[\s\S]*0 of 10 analyzed tasks/);
  assert.equal(await page.locator("ul.cklist .mark.on").count(), 1);
  assert.deepEqual(await page.locator("ul.cklist .sr").allInnerTexts(), ["Done: ", "Not yet: ", "Not yet: ", "Not yet: ", "Not yet: "].map((x) => x.trim()));
  assert.deepEqual(await axe(page), []);
  if (shots) await page.screenshot({ path: join(shots, "home-getting-started.png") });
  await page.getByRole("button", { name: "Turn on in Settings" }).click();
  await page.waitForFunction(() => location.hash === "#settings");
  await page.context().close();
  const full = await open("full");
  const card = full.locator("section[aria-labelledby=gs]");
  assert.match(await card.innerText(), /Getting started\s+2 of 5 done[\s\S]*Prompts arriving[\s\S]*11 prompts and 7 tasks so far, from Copilot CLI, Claude Code and VS Code\. Last one [\s\S]*Analysis is off[\s\S]*Your first tip[\s\S]*2 of 10 analyzed tasks/);
  assert.deepEqual(await axe(full), []);
  assert.deepEqual(full.errors, []);
  await full.context().close();
});

await test("screen readers hear clean names: nav, rung rows, skip link", async () => {
  const page = await open("full");
  // Names come from the accessibility tree, as a screen reader gets them (laptop check 2026-11-01).
  const nav = await page.getByRole("navigation", { name: "AIQ" }).ariaSnapshot();
  assert.match(nav, /link "Home"/, nav);
  assert.equal(await page.getByRole("link", { name: "Home", exact: true }).getAttribute("aria-keyshortcuts"), "G H");
  // The G-letter shortcuts still work but the nav shows no hint text (Imran 2026-11-02: "Get rid of the hints").
  assert.doesNotMatch(await page.locator("nav.side a").allInnerTexts().then((t) => t.join("|")), /\bG [A-Z]\b/);
  for (const name of ["Factory: 0 tasks", "Directed: 1 task"]) {
    assert.equal(await page.getByRole("button", { name, exact: true }).count(), 1, name);
  }
  // Focus starts on the page title; the skip link is the first stop of the window chrome, before the nav.
  assert.equal(await page.evaluate(() => document.querySelector("a[href], button")?.textContent), "Skip to content");
  await page.getByRole("link", { name: "Skip to content" }).focus();
  assert.ok((await page.getByRole("link", { name: "Skip to content" }).boundingBox()).y >= 0, "visible when focused");
  await page.keyboard.press("Enter");
  assert.equal(await page.evaluate(() => document.activeElement?.tagName), "MAIN");
  await page.context().close();
});

await test("keyboard: G-letter navigation, P pause, Ctrl+K palette", async () => {
  const page = await open("full");
  await page.keyboard.press("g");
  await page.keyboard.press("t");
  assert.equal(await page.locator("main h1").textContent(), "Tasks");
  assert.equal(await page.evaluate(() => document.activeElement?.tagName), "H1", "focus moves to the page title");
  await page.keyboard.press("p");
  await page.waitForSelector("text=AIQ is paused.");
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.includes("paused"));
  assert.equal(await page.locator(".titlebar .pausedchip").count(), 1);
  await page.keyboard.press("p");
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "AIQ resumed.");
  await page.keyboard.press("Control+k");
  await page.waitForSelector("dialog[open] [role=combobox]");
  assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("role")), "combobox");
  await page.keyboard.type("your data");
  await page.keyboard.press("Enter");
  assert.equal(await page.locator("main h1").textContent(), "Your data");
  assert.equal(await page.locator("dialog[open]").count(), 0);
  await page.keyboard.press("Control+k");
  await page.keyboard.type("zzz");
  assert.ok((await page.locator("dialog[open]").innerText()).includes("No command matches."));
  await page.keyboard.press("Escape");
  assert.equal(await page.locator("dialog[open]").count(), 0);
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.map((c) => c.cmd));
  assert.deepEqual(calls.filter((c) => c === "pause").length, 2);
  await page.context().close();
});

await test("Settings: a switch for Copilot messages sent while the agent works, on by default", async () => {
  const page = await open("full", { hash: "#settings" });
  const sw = page.getByRole("switch", { name: "Copilot messages you send while the agent is still working" });
  assert.equal(await sw.getAttribute("aria-checked"), "true");
  assert.ok((await page.locator("main").innerText()).includes("Nothing leaves your computers."));
  await sw.click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.startsWith("AIQ no longer keeps"));
  assert.equal(await sw.getAttribute("aria-checked"), "false");
  assert.deepEqual(await axe(page), []);
  await page.context().close();
});

await test("Settings: a switch for what the agent did in each turn, on by default, counts only", async () => {
  const page = await open("full", { hash: "#settings" });
  const sw = page.getByRole("switch", { name: "What the agent did in each turn" });
  assert.equal(await sw.getAttribute("aria-checked"), "true");
  assert.ok((await page.locator("main").innerText()).includes("No command text or file names."));
  await sw.click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.includes("what the agent did"));
  assert.equal(await sw.getAttribute("aria-checked"), "false");
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls);
  assert.ok(calls.some((c) => c.cmd === "set_setting" && c.args?.key === "agent_actions" && c.args?.value === "off"), JSON.stringify(calls));
  assert.deepEqual(await axe(page), []);
  await page.context().close();
});

/** Sync as the core's last pass left it (aiq-core `sync::Status`). */
function synced(s, over = {}) {
  s.sync = { id: "a1", name: "DEVBOX-07", setting: "unset", offer: null, via: null, peers: [], pending: 0, utc_ms: s.now_ms, errors: [], ...over };
}

await test("Your computers: the Devbox offers Keep in sync once it sees the laptop, one press, no code (design multi-machine-sync)", async () => {
  const page = await open("full", { edit: (s) => synced(s, { offer: { name: "LAPTOP-9" }, via: "LAPTOP-9" }) });
  const offer = page.getByTestId("sync-offer");
  assert.ok((await offer.innerText()).includes("AIQ on LAPTOP-9 is here too"));
  assert.deepEqual(await axe(page), []);
  await offer.getByRole("button", { name: "Keep in sync" }).click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.includes("Keeping DEVBOX-07 and LAPTOP-9 in sync"));
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls);
  assert.ok(calls.some((c) => c.cmd === "set_setting" && c.args?.key === "sync" && c.args?.value === "on"), JSON.stringify(calls));
  assert.equal(await page.getByTestId("sync-offer").count(), 0, "gone once chosen");
  await page.context().close();
});

await test("Your computers: Not now is remembered, and a store with nothing in it yet still shows the offer", async () => {
  const page = await open("empty", { edit: (s) => synced(s, { offer: { name: "LAPTOP-9" }, via: "LAPTOP-9" }) });
  await page.getByTestId("sync-offer").getByRole("button", { name: "Not now" }).click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.includes("Turn it on any time in Settings"));
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls);
  assert.ok(calls.some((c) => c.cmd === "set_setting" && c.args?.key === "sync" && c.args?.value === "off"));
  assert.equal(await page.getByTestId("sync-offer").count(), 0);
  await page.context().close();
});

await test("Your computers: Settings lists each computer with how it stands, one switch, tasks name where they ran", async () => {
  const peer = { id: "b2", name: "LAPTOP-9", version: "0.1.44", detail: null, rows: 812 };
  const page = await open("full", {
    hash: "#settings",
    edit: (s) => {
      synced(s, { setting: "on", via: "LAPTOP-9", peers: [{ ...peer, state: "ok", last_ms: s.now_ms - 60_000 }] });
      s.tasks[0].computer = "b2";
    },
  });
  const card = page.locator("section", { has: page.getByRole("heading", { name: "Your computers" }) });
  const text = await card.innerText();
  assert.ok(text.includes("DEVBOX-07") && text.includes("this computer"), text);
  assert.ok(text.includes("LAPTOP-9") && text.includes("In sync · 1 min ago"), text);
  assert.ok(!/watch|monitor|device/i.test(text), "wording rules");
  const sw = page.getByRole("switch", { name: "Keep in sync" });
  assert.equal(await sw.getAttribute("aria-checked"), "true");
  assert.deepEqual(await axe(page), []);
  await sw.click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.includes("Each computer keeps what it has"));
  assert.equal(await sw.getAttribute("aria-checked"), "false");
  await page.locator("nav.side").getByRole("link", { name: /^Tasks/ }).click();
  await page.waitForSelector("table[aria-label=Tasks]");
  assert.equal(await page.locator("table[aria-label=Tasks] .chip", { hasText: "LAPTOP-9" }).count(), 1, "one task ran on the laptop");
  await page.context().close();
});

await test("Your computers: Tasks filters by computer, and a task's page names the computer it ran on", async () => {
  const peer = { id: "b2", name: "LAPTOP-9", version: "0.1.44", detail: null, rows: 812, state: "ok" };
  const page = await open("full", {
    hash: "#tasks",
    edit: (s) => {
      synced(s, { setting: "on", peers: [{ ...peer, last_ms: s.now_ms }] });
      // The task the task-page fixture opens, and one other.
      const id = "019000000001-0000-7000-8000-000000000000";
      s.tasks.find((t) => t.task_id === id).computer = "b2";
      s.tasks.find((t) => t.task_id !== id).computer = "b2";
    },
    editTask: (t) => (t.task.computer = "b2"),
  });
  const all = await page.evaluate(() => window.__AIQ_FIXTURE__.snapshot.tasks.length);
  const rows = page.locator("table[aria-label=Tasks] tbody tr");
  if ((await rows.count()) === 0) await page.getByRole("button", { name: "All tasks" }).click();
  const pick = page.getByRole("combobox", { name: "Computer" });
  assert.deepEqual(await pick.locator("option").allInnerTexts(), ["All computers", "DEVBOX-07 (this one)", "LAPTOP-9"]);
  assert.equal(await rows.count(), all);
  await pick.selectOption({ label: "LAPTOP-9" });
  assert.equal(await rows.count(), 2);
  assert.equal(await page.locator("table[aria-label=Tasks] .chip", { hasText: "LAPTOP-9" }).count(), 2);
  await pick.selectOption({ label: "DEVBOX-07 (this one)" });
  assert.equal(await rows.count(), all - 2);
  assert.equal(await page.locator("table[aria-label=Tasks] .chip", { hasText: "LAPTOP-9" }).count(), 0);
  assert.deepEqual(await axe(page), []);
  await pick.selectOption({ label: "LAPTOP-9" });
  await page.locator(`table[aria-label=Tasks] tbody tr:has(a[href="#task/019000000001-0000-7000-8000-000000000000"])`).click();
  await page.waitForFunction(() => location.hash.startsWith("#task/"));
  await page.waitForSelector("main header .chip");
  assert.ok((await page.locator("main header").innerText()).includes("LAPTOP-9"));
  assert.deepEqual(page.errors, []);
  await page.context().close();
});

await test("Your computers: one computer only, Tasks shows no Computer filter", async () => {
  const page = await open("full", { hash: "#tasks" });
  assert.equal(await page.getByRole("combobox", { name: "Computer" }).count(), 0);
  await page.context().close();
});

await test("Your computers: paused there, newer AIQ there, older AIQ there, and out of reach each say so in plain words", async () => {
  const base = { version: "0.1.44", detail: null, rows: 3 };
  const page = await open("full", {
    hash: "#settings",
    theme: "dark",
    edit: (s) =>
      synced(s, {
        setting: "on",
        peers: [
          { ...base, id: "p", name: "PAUSED-PC", state: "paused", last_ms: s.now_ms - 3_600_000 },
          { ...base, id: "u", name: "NEWER-PC", state: "update", last_ms: s.now_ms - 60_000 },
          { ...base, id: "a", name: "AWAY-PC", state: "away", last_ms: s.now_ms - 3 * 3_600_000 },
          { ...base, id: "b", name: "OLDER-PC", version: "0.1.61", state: "behind", last_ms: s.now_ms - 28 * 3_600_000 },
        ],
      }),
  });
  const text = await page.locator("section", { has: page.getByRole("heading", { name: "Your computers" }) }).innerText();
  assert.ok(text.includes("Sync is off on PAUSED-PC"), text);
  assert.ok(text.includes("NEWER-PC runs a newer AIQ"), text);
  assert.ok(text.includes("catches up next time you connect"), text);
  // 2026-11-15: a computer still on an older AIQ read "In sync" though it could not take this one's newer files.
  assert.ok(/OLDER-PC · AIQ 0\.1\.61\s+Waiting for AIQ to update on OLDER-PC · last in sync /.test(text), text);
  assert.ok(!/watch|monitor|device|fail|behind/i.test(text), "wording rules");
  assert.deepEqual(await axe(page), []);
  await page.context().close();
});

await test("keyboard: single-key shortcuts can be turned off", async () => {
  const page = await open("full", { hash: "#settings" });
  await page.getByRole("switch", { name: /Single-key shortcuts/ }).click();
  await page.locator("body").click();
  await page.keyboard.press("g");
  await page.keyboard.press("h");
  assert.equal(await page.locator("main h1").textContent(), "Settings");
  await page.keyboard.press("Control+k");
  assert.equal(await page.locator("dialog[open]").count(), 1, "Ctrl+K still works");
  await page.context().close();
});

await test("Tasks: sort, J/K, imported and not-judged labels; prompt markup is text", async () => {
  const page = await open("full", { hash: "#tasks" });
  assert.equal(await page.locator("table[aria-label=Tasks] tbody tr").count(), 7);
  const prompts = page.getByRole("button", { name: /^Prompts/ });
  await prompts.click();
  assert.equal(await page.locator("th").nth(2).getAttribute("aria-sort"), "descending");
  assert.equal((await page.locator("table[aria-label=Tasks] tbody tr").first().locator("td").nth(2).textContent()).trim(), "3");
  await page.locator("table[aria-label=Tasks] tbody tr").first().focus();
  await page.keyboard.press("j");
  assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("aria-selected")), "true");
  assert.equal(await page.locator("tbody tr[aria-selected=true]").count(), 1);
  const t = await page.locator("table[aria-label=Tasks] tbody").innerText();
  assert.ok(t.includes("Imported"));
  assert.ok(t.includes("Not analyzed yet") && t.includes("Not classified yet"));
  assert.ok(t.includes("Uncertain"), "an Uncertain judgment says so");
  assert.ok(t.includes("Code a change") && t.includes("Write a spec or doc"), "analyzed jobs in words");
  await page.locator("a[href='#data']").click();
  assert.equal(await page.locator("main img").count(), 0, "a prompt containing <img> renders as text");
  assert.ok((await page.locator("main").innerText()).includes("<img src=x onerror=alert(1)> add tests"));
  assert.ok((await page.locator("main").innerText()).includes("Text deleted"));
  await page.context().close();
});

await test("Your data: long prompts are collapsed to a preview, full text one click away", async () => {
  // Real prompts can be many KB (laptop check 2026-11-01: the page was the slowest to check).
  const long = "start " + "word ".repeat(2000) + "end";
  const page = await open("full", { hash: "#data", edit: (s) => s.data.items.forEach((i) => i.text && (i.text = long)) });
  const first = page.locator("tbody tr").first().locator("details");
  assert.equal(await first.count(), 1);
  assert.ok(!(await first.evaluate((d) => d.open)));
  assert.ok((await first.locator("summary").innerText()).length < 320);
  assert.ok(!(await first.locator(".rest").isVisible()), "full text hidden until opened");
  await first.locator("summary").focus();
  await page.keyboard.press("Enter");
  assert.ok(await first.locator(".rest").isVisible());
  assert.ok((await first.innerText()).includes(" end"));
  assert.deepEqual(await axe(page), []);
  await page.context().close();
});

await test("Delete everything: focus on Cancel, trapped, typed forget, empty state announced", async () => {
  const page = await open("full", { hash: "#data" });
  const opener = page.getByRole("button", { name: "Delete everything…" });
  await opener.click();
  await page.waitForSelector("dialog[open]");
  assert.equal(await page.evaluate(() => document.activeElement?.textContent), "Cancel");
  const del = page.locator("dialog").getByRole("button", { name: "Delete everything" });
  assert.equal(await del.isDisabled(), true);
  for (let i = 0; i < 5; i++) await page.keyboard.press("Tab");
  assert.ok(await page.evaluate(() => !!document.activeElement?.closest("dialog")), "focus stays in the dialog");
  await page.keyboard.press("Escape");
  assert.equal(await page.locator("dialog[open]").count(), 0);
  assert.equal(await page.evaluate(() => document.activeElement?.textContent), "Delete everything…", "focus returns");
  await opener.click();
  await page.locator("#forget").fill("forge");
  assert.equal(await del.isDisabled(), true);
  await page.locator("#forget").fill("forget");
  await del.click();
  await page.waitForSelector("text=AIQ has no stored history.");
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.startsWith("Deleted."));
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "forget_all"));
  assert.deepEqual(calls.map((c) => c.args.confirm), ["forget"]);
  await page.context().close();
});

await test("Save a diagnostics file: no prompts unless ticked, the file is readable first, saved line, no axe violations", async () => {
  for (const theme of ["light", "dark"]) {
    const page = await open("full", { hash: "#data", theme });
    const opener = page.getByRole("button", { name: "Save a diagnostics file…" });
    await opener.click();
    const dlg = page.locator("dialog[open]");
    await dlg.getByText("See the file").waitFor();
    // Off by default: the file is asked for without prompts, and "Your prompts" is listed as left out.
    const box = dlg.getByRole("checkbox", { name: "Include my prompts" });
    assert.equal(await box.isChecked(), false);
    assert.ok(await dlg.getByText("Your prompts", { exact: true }).isVisible());
    await dlg.getByText("See the file").click();
    assert.ok((await dlg.locator("pre.preview").innerText()).includes('"prompts": false'));
    assert.equal(await dlg.locator(".warnline").count(), 0);
    assert.deepEqual(await axe(page), [], theme);
    // Ticked: asked again with prompts, the warning shows, and the preview holds them before anything is saved.
    await box.check();
    await dlg.locator(".warnline").waitFor();
    await dlg.getByText("See the file").click();
    await page.waitForFunction(() => document.querySelector("dialog[open] pre.preview")?.textContent?.includes('"prompt_text"'));
    assert.ok(await dlg.getByText("Your prompts, secrets removed").isVisible());
    assert.deepEqual(await axe(page), [], theme);
    await dlg.getByRole("button", { name: "Save to Downloads" }).click();
    await page.locator(".savedline").waitFor();
    assert.match(await page.locator(".savedline").innerText(), /Saved aiq-diagnostics-.*\.json in C:\\Users\\you\\Downloads\. AIQ sent it nowhere\./);
    await page.getByRole("button", { name: "Show in folder" }).click();
    const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd.includes("diagnostics")).map((c) => [c.cmd, c.args.prompts ?? null]));
    assert.deepEqual(calls, [["diagnostics", false], ["diagnostics", true], ["save_diagnostics", true], ["show_diagnostics", null]]);
    assert.deepEqual(await axe(page), [], theme);
    assert.deepEqual(page.errors, []);
    await page.context().close();
  }
  // A failed save says so in the dialog and keeps it open; the empty page still offers the file.
  const failed = await open("full", { hash: "#data", fail: ["save_diagnostics"] });
  await failed.getByRole("button", { name: "Save a diagnostics file…" }).click();
  await failed.locator("dialog[open]").getByText("See the file").waitFor();
  await failed.getByRole("button", { name: "Save to Downloads" }).click();
  await failed.locator("dialog[open] [role=alert]").waitFor();
  assert.match(await failed.locator("dialog[open] [role=alert]").innerText(), /Nothing was saved/);
  await failed.context().close();
  const empty = await open("empty", { hash: "#data" });
  assert.ok(await empty.getByRole("button", { name: "Save a diagnostics file…" }).isVisible());
  await empty.context().close();
});

await test("Settings change through the core; tips a day", async () => {
  const page = await open("full", { hash: "#settings" });
  // 5, 15, 30 and Custom (Imran 2026-11-07). The fixture's 3 isn't a button, so Custom is pressed and shows it.
  const cap = page.getByRole("group", { name: "Tips a day, across all your tools" });
  assert.deepEqual(await cap.getByRole("button").allInnerTexts(), ["5", "15", "30", "Custom"]);
  assert.equal(await cap.getByRole("button", { name: "Custom" }).getAttribute("aria-pressed"), "true");
  const box = page.getByLabel("Tips a day, 0 to 50");
  assert.equal(await box.inputValue(), "3");
  await cap.getByRole("button", { name: "5", exact: true }).click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Tips a day set to 5.");
  assert.equal(await cap.getByRole("button", { name: "5", exact: true }).getAttribute("aria-pressed"), "true");
  assert.equal(await box.count(), 0, "the number box folds away on a button value");
  // Custom: any whole number up to 50; anything else can't be set and the hint turns red.
  await cap.getByRole("button", { name: "Custom" }).click();
  await box.fill("51");
  assert.equal(await box.getAttribute("aria-invalid"), "true");
  assert.equal(await page.getByRole("button", { name: "Set", exact: true }).isDisabled(), true);
  await box.fill("12");
  await box.press("Enter");
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Tips a day set to 12.");
  assert.equal(await cap.getByRole("button", { name: "Custom" }).getAttribute("aria-pressed"), "true");
  assert.equal(await box.inputValue(), "12");
  if (shots) await page.locator("section[aria-labelledby=st1]").screenshot({ path: join(shots, "settings-tips-custom.png") });
  // Where tips show and how long they stay is folded under one line that says how it's set (item 8).
  const fold = page.locator("details.fold > summary");
  assert.equal((await fold.innerText()).replace(/\s+/g, " "), "Where tips show and how long they stay · 4 of 4 on · until your next prompt");
  await fold.click();
  await page.getByLabel("Until you open it").check();
  await page.getByRole("group", { name: /Tasks analyzed a day/ }).getByRole("button", { name: "100", exact: true }).click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Tasks analyzed a day set to 100.");
  assert.equal(await page.getByRole("group", { name: /Tasks analyzed a day/ }).getByRole("button", { name: "100", exact: true }).getAttribute("aria-pressed"), "true");
  // Judging has a switch here, not only a terminal command.
  const jsw = page.getByRole("switch", { name: "Analyze finished tasks in the background" });
  assert.equal(await jsw.getAttribute("aria-checked"), "false");
  await jsw.click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Analysis is on.");
  assert.equal(await jsw.getAttribute("aria-checked"), "true");
  assert.ok((await page.locator("main").innerText()).includes("Analysis in the background"));
  // Where tips show: three switches, on by default, each with its own off.
  for (const name of ["Show Copilot CLI tips in the conversation", "Show a Windows pop-up when a tip appears in Claude Code or Copilot CLI", "Highlight tips in yellow"]) {
    assert.equal(await page.getByRole("switch", { name }).getAttribute("aria-checked"), "true", name);
  }
  const pop = page.getByRole("switch", { name: "Show a Windows pop-up when a tip appears in Claude Code or Copilot CLI" });
  await pop.click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.endsWith(": off."));
  assert.equal(await pop.getAttribute("aria-checked"), "false");
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "set_setting").map((c) => c.args));
  assert.deepEqual(calls, [
    { key: "daily_cap", value: "5" },
    { key: "daily_cap", value: "12" },
    { key: "copilot_tip_stays", value: "until-opened" },
    { key: "judge_daily_tasks", value: "100" },
    { key: "judge", value: "auto" },
    { key: "tip_popup", value: "off" },
  ]);
  await page.context().close();
});

await test("Settings > Team tips: choose the built-in repo, another repo or a folder; the built-in address never shows", async () => {
  const page = await open("full", {
    hash: "#settings",
    edit: (s) => {
      s.team_tips = { set: true, state: "download", repo: true, problem: null, tools: [], source: "built_in", chosen_repo: null, folder: null };
    },
  });
  const card = page.locator("section[aria-labelledby=st9]");
  const group = card.getByRole("group", { name: "Where they come from" });
  assert.equal(await group.getByRole("radio", { name: /Your team's repo/ }).isChecked(), true);
  assert.doesNotMatch(await card.innerText(), /https?:\/\//, "no address while the built-in repo is in use");
  await group.getByRole("radio", { name: "Another repo" }).check();
  const field = card.getByRole("textbox", { name: "Repo address" });
  const use = card.getByRole("button", { name: "Use this repo" });
  await field.fill("https://user:pw@example.com/team/tips.git");
  assert.equal(await use.isDisabled(), true, "a password in the address is refused");
  await field.fill("https://example.com/team/tips.git");
  await use.click();
  await page.waitForFunction(() => document.querySelector("section[aria-labelledby=st9]").innerText.includes("from the repo you chose"));
  await group.getByRole("radio", { name: "A folder on this computer" }).check();
  await card.getByRole("button", { name: "Choose folder…" }).click();
  await page.waitForFunction(() => document.querySelector("section[aria-labelledby=st9]").innerText.includes("from the folder you chose"));
  assert.match(await card.innerText(), /team-tips/);
  await page.evaluate(() => document.querySelector("main").scrollTo({ top: 0, behavior: "instant" }));
  assert.deepEqual(await axe(page), []);
  await page.close();
});

// Imran 2026-12-08: a person can get the team's file now instead of waiting for the hourly check, and sees what came of it.
await test("Settings > Team tips: Refresh now gets the file at once and says what it found and when", async () => {
  const page = await open("full", {
    hash: "#settings",
    edit: (s) => {
      s.team_tips = { set: true, state: "download", repo: true, problem: null, tools: [], source: "built_in", chosen_repo: null, folder: null, outcome: "no_access", checked_ms: s.now_ms - 30 * 60_000, got_ms: s.now_ms - 86_400_000 };
    },
  });
  const card = page.locator("section[aria-labelledby=st9]");
  const line = card.getByTestId("team-refresh-line");
  assert.match(await line.innerText(), /^Last checked 30 min ago\. AIQ couldn't reach the repo then, so it uses its copy from yesterday/);
  await card.getByRole("button", { name: "Refresh now" }).click();
  await page.waitForFunction(() => document.querySelector("[data-testid=team-refresh-line]")?.innerText === "Last checked just now. Nothing changed.");
  await page.waitForFunction(() => [...document.querySelectorAll("[role=status]")].some((e) => e.textContent === "Up to date. Nothing changed since the last check."));
  assert.doesNotMatch(await card.innerText(), /https?:\/\//);
  await page.evaluate(() => document.querySelector("main").scrollTo({ top: 0, behavior: "instant" }));
  assert.deepEqual(await axe(page), []);
  await page.close();
  // A chosen folder has nothing to download: no button.
  const folder = await open("full", {
    hash: "#settings",
    edit: (s) => {
      s.team_tips = { set: true, state: "chosen", repo: true, problem: null, tools: [], source: "folder", chosen_repo: null, folder: "C:\\t", outcome: "chosen_or_off", checked_ms: s.now_ms };
    },
  });
  assert.equal(await folder.locator("section[aria-labelledby=st9]").getByRole("button", { name: "Refresh now" }).count(), 0);
  await folder.close();
});

await test("Settings: a section index, Sharing and Keyboard folded in, analysis off says since when (item 8)", async () => {
  const page = await open("full", { hash: "#settings" });
  const nav = page.getByRole("navigation", { name: "Settings sections" });
  assert.deepEqual(await nav.getByRole("button").allInnerTexts(), ["Tips", "What AIQ keeps", "Your computers", "Analysis", "Updates", "Theme", "Tools"]);
  assert.deepEqual(await page.locator("main h2").allInnerTexts(), ["Tips", "Team tips", "What AIQ keeps", "Your computers", "Analysis", "Updates", "Theme", "Tools and keyboard"]);
  await nav.getByRole("button", { name: "Updates" }).click();
  await page.waitForFunction(() => document.activeElement?.id === "st6");
  // The index stays in view while the page scrolls.
  await page.waitForFunction(() => document.querySelector("main").scrollTop > 0 && document.querySelector(".secnav").getBoundingClientRect().top < 80);
  assert.equal(await page.evaluate(() => scrollY), 0, "only the page scrolls, not the window");
  assert.match(await page.getByTestId("privacy-line").innerText(), /^Sharing is off: AIQ shares nothing with anyone\. .*Read the privacy page/);
  assert.equal(await page.getByRole("switch", { name: /Single-key shortcuts/ }).count(), 1);
  // Off and never switched (no stored time): no invented "since", and today's counts say they're judged, not running.
  const judging = page.locator("section[aria-labelledby=st3]");
  assert.equal(await judging.locator(".chip").innerText(), "Off");
  assert.equal(await page.getByTestId("judge-today").innerText(), "AIQ analyzes no new task while this is off. Analyzed today: 3 tasks, 6 calls, $0.04 reported by Claude Code.");
  // axe's target-size rule counts a control scrolled under the sticky index as too small, so axe reads the page
  // from the top, where nothing sits under the index (CI run 41892919844 caught the 'Off' radio under it).
  await page.evaluate(() => document.querySelector("main").scrollTo({ top: 0, behavior: "instant" }));
  assert.deepEqual(await axe(page), []);
  if (shots) await page.screenshot({ path: join(shots, "settings-index.png") });
  await page.context().close();
  // Switched off this morning, after judging 3 tasks: the counts say they came before.
  const off = await open("full", {
    hash: "#settings",
    edit: (s) => {
      s.settings.judge = "off";
      s.settings.judge_since_ms = s.now_ms - 3_600_000;
      s.home.judge_today = { tasks: 3, calls: 6, failed_calls: 0, cost_usd: null };
    },
  });
  assert.match(await off.locator("section[aria-labelledby=st3] .chip").innerText(), /^Off since \d\d:\d\d$/);
  assert.equal(await off.getByTestId("judge-today").innerText(), "AIQ analyzes no new task while this is off. Earlier today, before it was off: 3 tasks, 6 calls.");
  await off.getByRole("switch", { name: "Analyze finished tasks in the background" }).click();
  await off.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Analysis is on.");
  assert.match(await off.getByTestId("judge-today").innerText(), /^Up to 500 tasks a day\. Today: 3 tasks, 6 calls\.$/);
  await off.context().close();
  for (const theme of ["dark", "contrast"]) {
    const p = await open("full", { hash: "#settings", theme });
    await p.locator("details.fold > summary").click();
    await p.evaluate(() => document.querySelector("main").scrollTo({ top: 0, behavior: "instant" }));
    assert.deepEqual(await axe(p), [], theme);
    await p.context().close();
  }
});

await test("core failed to start: one short banner with its code on every page; settings disabled", async () => {
  for (const [id] of pages) {
    const page = await open("down", { hash: `#${id}` });
    const alert = page.getByRole("alert").filter({ hasText: "AIQ couldn't start." });
    assert.equal(await alert.count(), 1);
    assert.match(await alert.innerText(), /AIQ couldn't start\. It keeps trying\. \(AIQ-STORE-OPEN\)/);
    assert.equal(await alert.getByRole("button", { name: "Try again" }).count(), 1);
    assert.doesNotMatch(await page.locator("main").innerText(), /isn't running|starts with your next prompt/);
    if (id === "settings") assert.equal(await page.getByRole("button", { name: "5", exact: true }).isDisabled(), true);
    await page.context().close();
  }
});

await test("core starting or busy: no banner, the status line says Starting", async () => {
  for (const state of ["starting", "busy"]) {
    const page = await open("full", { edit: (s) => ((s.status.core = false), (s.status.core_state = state)) });
    assert.equal(await page.getByText("AIQ couldn't start.").count(), 0);
    assert.match(await page.locator(".foot").innerText(), /Starting/);
    await page.context().close();
  }
});

await test("paused: banner with Resume on every page, and in the nav", async () => {
  for (const [id] of pages) {
    const page = await open("paused", { hash: `#${id}` });
    assert.ok((await page.locator("main").innerText()).includes("AIQ is paused."));
    assert.ok((await page.locator("nav").innerText()).includes("Paused"));
    await page.context().close();
  }
});

await test("empty store: teaching empty states, no errors", async () => {
  for (const [id, , expect] of [["home", 0, "AIQ is getting to know your work"], ["tasks", 0, "No tasks yet."], ["tips", 0, "No tips yet."], ["data", 0, "AIQ has no stored history."]]) {
    const page = await open("empty", { hash: `#${id}` });
    assert.ok((await page.locator("main").innerText()).includes(expect), id);
    assert.deepEqual(await axe(page), []);
    if (shots) await page.screenshot({ path: join(shots, `${id}-empty.png`) });
    await page.context().close();
  }
});

await test("Tasks Day view: a row per session, rung named on hover and focus, Enter opens the task, no axe violations", async () => {
  // Three sessions on one day, from the fixture's own tasks moved onto the newest task's day.
  const page = await open("full", {
    hash: "#tasks",
    edit: (s) => {
      const base = Math.max(...s.tasks.map((t) => t.first_ms));
      const day0 = base - (base % 86_400_000);
      s.tasks.forEach((t, i) => {
        const first = day0 + (8 + i) * 3_600_000;
        t.prompt_ms = t.prompt_ms.map((p) => first + (p - t.first_ms));
        t.last_ms = first + (t.last_ms - t.first_ms);
        t.first_ms = first;
      });
    },
  });
  await page.getByRole("button", { name: "Day", exact: true }).click();
  const lanes = page.getByRole("listitem");
  assert.ok((await lanes.count()) >= 3, "one row per session");
  assert.equal(await page.locator("table[aria-label=Tasks]").count(), 0, "the list is replaced by the Day view");
  // Item 5a: one line sums the day; blocks carry their rung number; rows are named by kind.
  assert.match(await page.getByTestId("day-summary").innerText(), /^7 tasks( · \d+ kinds? of task)? · mostly \s*\d\s*\w+\s*· \d+ not analyzed yet · .* inside tasks · \d+ sessions?/);
  assert.match(await page.locator(".dv-task:not(.dv-none) .dv-n").first().innerText(), /^[1-5]$/);
  assert.equal(await page.locator(".dv-task.dv-none .dv-n").first().innerText(), "–");
  const names = await page.locator(".dv-name .dv-t b").allInnerTexts();
  assert.ok(names.some((n) => n === "Not analyzed yet"), names.join("|"));
  assert.ok(await page.locator(".dv-break").count() > 0, "gaps of hours shrink to breaks");
  // Row summary on focus: tool, folder, time span, tasks, prompts.
  const name = page.locator(".dv-name").first();
  await name.focus();
  const tip = name.locator(".tip");
  assert.ok(await tip.isVisible(), "row summary shows on focus");
  assert.match(await tip.innerText(), /session in .+\n.*\d+ tasks? · \d+ prompts?/s);
  // A judged block names its rung in words.
  const judged = page.locator(".dv-task:not(.dv-none)").first();
  await judged.focus();
  assert.match(await judged.locator(".tip").innerText(), /\b\d\s+(Assisted|Directed|Delegated|Orchestrated|Factory)\b/);
  assert.match((await judged.getAttribute("aria-label")) ?? "", /Open task$/);
  assert.deepEqual(await axe(page), []);
  await page.keyboard.press("Enter");
  await page.waitForSelector("main h1");
  assert.ok(page.url().includes("#task/"), "Enter on a block opens its task");
  assert.deepEqual(page.errors, []);
  await page.context().close();
  // Narrow window: the chart scrolls inside its own box, never the page.
  const narrow = await open("full", { hash: "#tasks", width: 720, height: 520 });
  await narrow.getByRole("button", { name: "Day", exact: true }).click();
  const over = await narrow.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  assert.ok(over <= 0, `Day view overflows the page by ${over}px`);
  await narrow.context().close();
});

// A task with no rung of its own (design kinds-recut K9, K10; fixture no-rung, written by the Rust read model): two
// progress checks and a release notice. The analysis still gave each one a rung, a next rung and a next step, and
// no view may show them (DC-083: #294 took progress checks off Home's counts and the Tasks list, while the Day
// view still drew each as an Assisted block and its own page still gave a next step).
// Per reason: its name on every screen, and on the page of the fixture's newest such task its heading, its one
// line of why, the first prompt and what the analysis saw.
const NO_RUNG = {
  progress_check: {
    name: "Progress check",
    head: /Progress check\s+Job: Ask or research\s+Kind: Checking on progress/,
    why: /This checks on work already running, so it has no rung of its own and AIQ won't coach on it\./,
    prompt: "how far along is the export page?",
    saw: /You asked how far the agent had got\./,
  },
  release_notice: {
    name: "Release notice",
    head: /Release notice\s+Job: Run or ship it\s+Kind: Releasing or publishing/,
    why: /This only tells the agent that a release is out, so it has no rung of its own and AIQ won't coach on it\./,
    prompt: "0.4.2 is published",
    saw: /You told the agent the release was out\./,
  },
};
for (const theme of ["light", "dark", "contrast"]) {
  await test(`a task with no rung of its own shows no rung on any screen (${theme})`, async () => {
    const th = theme === "light" ? undefined : theme;
    const snapshot = JSON.parse(readFileSync(join(fixtures, "no-rung.json"), "utf8"));
    const off = snapshot.tasks.filter((t) => t.judgment?.no_rung);
    assert.deepEqual(off.map((t) => t.judgment.no_rung), ["release_notice", "progress_check", "progress_check"]);
    assert.ok(off.every((t) => t.judgment.current === 1 && t.judgment.potential === 2 && t.judgment.gap), "each carries a rung and a next step to leave out");
    const RUNG = /Assisted|Directed|Delegated|Orchestrated|Factory/;
    const names = off.map((t) => NO_RUNG[t.judgment.no_rung].name).sort();

    // Home: counted apart from the tasks on a rung, on the ladder card and under the split.
    const home = await open("no-rung", { theme: th });
    const front = await home.locator("main").innerText();
    assert.match(front, /of 16 tasks on a rung/);
    assert.match(front, /20 tasks analyzed in 30 days\s+Not on a rung: 1 unsure · 2 progress checks · 1 release notice\s/);
    assert.match(front, /6 of 16 analyzed tasks finished by agents · 5 could be · 5 need you\s+Not counted: 1 unsure · 2 progress checks · 1 release notice\s/);
    assert.deepEqual(await axe(home), []);
    assert.deepEqual(home.errors, []);
    if (shots) await home.screenshot({ path: join(shots, `no-rung-home-${theme}.png`), fullPage: true });
    await home.context().close();

    // Tasks, the list: the Rung cell names the reason and no rung.
    const tasks = await open("no-rung", { theme: th, hash: "#tasks" });
    await tasks.getByRole("button", { name: "All tasks", exact: true }).click();
    for (const t of off) {
      const cell = tasks.locator(`table[aria-label=Tasks] tbody tr:has(a[href="#task/${t.task_id}"]) td`).last();
      assert.equal((await cell.innerText()).trim(), NO_RUNG[t.judgment.no_rung].name);
    }
    if (shots) await tasks.screenshot({ path: join(shots, `no-rung-tasks-${theme}.png`), fullPage: true });

    // Tasks, the Day view: a block with no rung number, named on focus and to a screen reader, and in the key.
    await tasks.getByRole("button", { name: "Day", exact: true }).click();
    assert.match(await tasks.getByTestId("day-summary").innerText(), /^4 tasks · 4 kinds of task · mostly \s*3\s*Delegated/, "the day's usual rung leaves them out");
    const blocks = tasks.locator(".dv-task.dv-off");
    assert.equal(await blocks.count(), off.length, "one block each, in its own style");
    const [tips, labels] = [[], []];
    for (const b of await blocks.all()) {
      assert.equal(await b.locator(".dv-n").innerText(), "–");
      await b.focus();
      const tip = await b.locator(".tip").innerText();
      assert.doesNotMatch(tip, RUNG);
      tips.push(tip.match(/([^\n]+) · no rung of its own$/)?.[1]);
      const label = (await b.getAttribute("aria-label")) ?? "";
      assert.doesNotMatch(label, RUNG);
      labels.push(label.match(/, ([a-z ]+), no rung of its own\. Open task$/)?.[1]);
    }
    assert.deepEqual(tips.sort(), names, "each block names its reason on focus");
    assert.deepEqual(labels.sort(), names.map((n) => n.toLowerCase()), "and to a screen reader");
    assert.match(await tasks.locator(".key").innerText(), /Not analyzed yet\s+No rung of its own$/);
    assert.deepEqual(await axe(tasks), []);
    assert.deepEqual(tasks.errors, []);
    if (shots) await tasks.screenshot({ path: join(shots, `no-rung-day-${theme}.png`), fullPage: true });
    await tasks.context().close();

    // The task's own page, for the newest task of each reason: the reason in place of the rung, one line of why,
    // and no next step.
    for (const [why, on] of Object.entries(NO_RUNG)) {
      const row = off.find((t) => t.judgment.no_rung === why);
      const page = await open("no-rung", {
        theme: th,
        hash: `#task/${row.task_id}`,
        editTask: (t) => {
          t.task = row;
          t.prompts = [{ event_id: row.task_id, ts_ms: row.first_ms, text: on.prompt, deleted: false }];
          t.tips.shown = [];
        },
      });
      const said = await page.locator("section[aria-labelledby=jd]").innerText();
      assert.match(said, on.head);
      assert.match(said, on.why);
      assert.match(said, on.saw, "what the analysis saw stays");
      assert.doesNotMatch(said, /Rung:|Next step/);
      assert.doesNotMatch(said, RUNG);
      assert.deepEqual(await axe(page), []);
      assert.deepEqual(page.errors, []);
      if (shots) await page.screenshot({ path: join(shots, `no-rung-task-${why}-${theme}.png`), fullPage: true });
      await page.context().close();
    }
  });
}

// The tasks with no rung of their own are one of Home's numbers, so the Project picker swaps in the project's own
// count. All of this fixture's are in aiq and foresight has none: Home on foresight named the whole record's.
await test("one project's Home counts only its own tasks with no rung", async () => {
  const home = await open("no-rung");
  const counts = async (key) => {
    await home.getByLabel("Project").selectOption(key);
    await home.waitForSelector("[data-testid=project-note]");
    return (await home.locator(".mainrung .lbl").innerText()).split("\n").filter((line) => /analyzed in 30 days|Not on a rung/.test(line));
  };
  assert.deepEqual(await counts("c:\\users\\imran\\source\\repos\\foresight"), ["4 tasks analyzed in 30 days"]);
  assert.deepEqual(await counts("c:\\users\\imran\\source\\repos\\aiq"), ["16 tasks analyzed in 30 days", "Not on a rung: 1 unsure · 2 progress checks · 1 release notice"]);
  assert.deepEqual(home.errors, []);
  await home.context().close();
});

// Home's ladder card gave its label the width of its longest line and the ladder what was left. With the counts
// of tasks not on a rung on the analysis line, the last rung ended past the card in every window 1180 px wide or
// narrower with the test data, and in the normal 1280 px window with a month's counts (DC-085). So the test uses
// counts of the size a month of use gives, and the longest analysis line. With two reasons the line of tasks not
// on a rung is wider than the label, so it wraps: it must break between its items, never inside "21 release
// notices".
await test("Home's ladder keeps all five rungs in view at every window width, however long the lines beside it", async () => {
  for (const width of [1280, 1100, 1000, 760]) {
    const home = await open("no-rung", {
      width,
      edit: (s) => {
        Object.assign(s.home, { judged: 306, uncertain: 12, no_rung: { progress_check: 64, release_notice: 21 }, rungs: [120, 60, 29, 0, 0], most_common_rung: 1 });
        Object.assign(s.home.analysis, { state: "today_done", analyzed: 306, waiting: 194 });
      },
    });
    const seen = await home.evaluate(() => {
      const card = document.querySelector(".mainrung").getBoundingClientRect();
      const past = (el) => Math.max(0, Math.round(el.getBoundingClientRect().right - card.right));
      const main = document.querySelector("main");
      const label = document.querySelector(".mainrung .lbl");
      // How many lines the words take where the label shows them: 1 when they stay together, 0 when not shown.
      const lines = (words) => {
        const walk = document.createTreeWalker(label, NodeFilter.SHOW_TEXT);
        for (let n = walk.nextNode(); n; n = walk.nextNode()) {
          const at = n.textContent.indexOf(words);
          if (at < 0) continue;
          const r = document.createRange();
          r.setStart(n, at);
          r.setEnd(n, at + words.length);
          return new Set([...r.getClientRects()].map((box) => Math.round(box.top))).size;
        }
        return 0;
      };
      return {
        rungs: [...document.querySelectorAll(".mainrung .scale > span")].map((s) => [s.querySelector(".step-name").textContent, past(s)]),
        label: past(label),
        sideways: main.scrollWidth - main.clientWidth,
        items: ["12 unsure", "64 progress checks", "21 release notices"].map((words) => [words, lines(words)]),
      };
    });
    assert.deepEqual(
      seen,
      {
        rungs: [["1Assisted", 0], ["2Directed", 0], ["3Delegated", 0], ["4Orchestrated", 0], ["5Factory", 0]],
        label: 0,
        sideways: 0,
        items: [["12 unsure", 1], ["64 progress checks", 1], ["21 release notices", 1]],
      },
      `${width}px wide: pixels past the card's right edge, and the lines each item of the "Not on a rung" line takes`,
    );
    const said = await home.locator(".mainrung .lbl").innerText();
    assert.match(said, /^Your most common rung\s+Assisted\s+57% of 209 tasks on a rung · last 30 days\s+306 of 500 tasks analyzed · more tomorrow\s+Not on a rung: 12 unsure · 64 progress checks · 21 release notices\s+You ask AI/);
    assert.deepEqual(home.errors, []);
    if (shots) await home.locator(".mainrung").screenshot({ path: join(shots, `ladder-${width}.png`) });
    await home.context().close();
  }
});

// Hover text must be painted whole, not just present in the DOM: the Day view box scrolls (overflow-x) and once
// clipped every tip's third line (the rung) and the right half of edge tips. Measured by pixels, not text: each
// tip's rectangle sits inside the window, and the tip itself is the topmost element at its corners and centre.
for (const [fixture, width, theme] of [["full", 1280, undefined], ["tour", 1280, undefined], ["tour", 720, "dark"], ["full", 720, "contrast"]]) {
  await test(`Tasks Day view: every hover text is shown whole (${fixture}, ${width}px${theme ? `, ${theme}` : ""})`, async () => {
    const page = await open(fixture, { hash: "#tasks", width, height: 800, theme });
    await page.getByRole("button", { name: "Day", exact: true }).click();
    const cut = [];
    let shown = 0;
    for (let d = 0; d < 6; d++) {
      for (const sel of [".dv-name", ".dv-task"]) {
        const n = await page.locator(sel).count();
        for (let k = 0; k < n * 2; k++) {
          // Each anchor twice: by keyboard focus, then by mouse hover with nothing focused.
          const a = page.locator(sel).nth(k % n);
          if (k < n) await a.focus();
          else {
            await page.evaluate(() => document.activeElement?.blur());
            await a.hover();
          }
          const r = await a.evaluate((el) => {
            const tip = el.querySelector(".tip");
            tip.style.pointerEvents = "auto"; // hit-testing skips pointer-events:none, which tips carry so they never trap the mouse
            const b = tip.getBoundingClientRect();
            const vw = document.documentElement.clientWidth, vh = document.documentElement.clientHeight;
            const pts = [[b.left + 2, b.top + 2], [b.right - 2, b.top + 2], [b.left + 2, b.bottom - 2], [b.right - 2, b.bottom - 2], [(b.left + b.right) / 2, (b.top + b.bottom) / 2]];
            const hidden = pts.filter(([x, y]) => { const h = document.elementFromPoint(x, y); return !h || !tip.contains(h); }).length;
            tip.style.pointerEvents = "";
            return { w: b.width, h: b.height, out: b.left < 0 || b.top < 0 || b.right > vw || b.bottom > vh, hidden, text: tip.innerText.split("\n")[0], all: tip.innerText };
          });
          shown++;
          // Users read "analyzed" (project wording): the hover text names an unanalyzed task as its row does.
          if (/classif/i.test(r.all)) cut.push(`day ${d} ${sel} ${k % n} says "${r.text}", not "Not analyzed yet"`);
          if (r.w === 0 || r.out || r.hidden) cut.push(`day ${d} ${sel} ${k % n} ${k < n ? "focus" : "hover"} "${r.text}": ${r.w}x${r.h}${r.out ? " outside the window" : ""}${r.hidden ? `, ${r.hidden}/5 points covered` : ""}`);
        }
      }
      const earlier = page.getByRole("button", { name: "Earlier day" });
      if (await earlier.isDisabled()) break;
      await earlier.click();
    }
    assert.ok(shown > 0, "no tips checked");
    assert.deepEqual(cut, []);
    assert.deepEqual(page.errors, []);
    await page.context().close();
  });
}

for (const theme of ["light", "dark", "contrast"]) {
  await test(`Right now card: the open task's estimate per turn, rung in words, tip at its turn, no axe violations (${theme})`, async () => {
    // The stand-in serves the open task's own page, not analyzed yet, as the real core does for a live task.
    const liveSnap = JSON.parse(readFileSync(join(fixtures, "live.json"), "utf8"));
    const row = liveSnap.tasks.find((x) => x.task_id === liveSnap.live[0].task_id);
    const editTask = (d) => {
      d.task = row;
      d.analysis = { ...d.analysis, state: "open", closes_ms: liveSnap.now_ms + 30 * 60_000 };
    };
    const page = await open("live", { theme: theme === "light" ? undefined : theme, editTask });
    const card = page.getByTestId("right-now");
    const t = await card.innerText();
    assert.match(t, /Right now · Writing a spec or PRD/);
    assert.match(t, /Copilot CLI · since 11:38 · 5 prompts · 22 min · agent working/);
    assert.match(t, /Heading for \s*2\s*Directed\s*· could reach \s*3\s*Delegated/);
    assert.match(t, /Agent made the edits itself \(turns 2, 3\)/);
    assert.match(t, /Step by step: 5 prompts/);
    assert.match(t, /Turn 4: no details \(the log couldn't be read\)/);
    assert.match(t, /AIQ tip:.*from turn 3/);
    assert.match(t, /analyzed rung replaces it/);
    const img = await card.getByRole("img").getAttribute("aria-label");
    assert.equal(img, "Estimate after each turn: turn 1: Assisted; turn 2: Delegated; turn 3: Directed; turn 4: Directed (no details)");
    assert.deepEqual(await axe(page), []);
    if (shots) await page.screenshot({ path: join(shots, `right-now-${theme}.png`) });
    if (theme === "light") {
      // The task's name is a link to its page (Imran 2026-12-05), as is "See task details".
      const name = card.locator("h2").getByRole("link", { name: "Writing a spec or PRD" });
      const href = await name.getAttribute("href");
      assert.match(href ?? "", /^#task\//);
      await name.click();
      await page.waitForFunction((h) => location.hash === h, href);
      // An open task's page says when it will be analyzed: never an empty or "isn't listed" page.
      const state = await page.getByTestId("analysis-state").innerText();
      assert.match(state, /Not analyzed yet\.\s*AIQ analyzes a task once it has been quiet for 30 minutes, so this one after/);
      assert.doesNotMatch(await page.locator("body").innerText(), /isn't listed any more/);
      assert.deepEqual(await axe(page), []);
    }
    assert.deepEqual(page.errors, []);
    await page.context().close();
  });
}

// Imran 2026-11-08: the card stays when nothing is open, so Home keeps its shape and the person can tell "nothing
// in progress" from "AIQ hears nothing". Gone only when switched off.
for (const theme of ["light", "dark", "contrast"]) {
  await test(`Right now card, nothing open: stays, says so, names each connected tool's last turn, no axe violations (${theme})`, async () => {
    const page = await open("full", {
      theme: theme === "light" ? undefined : theme,
      edit: (s) => {
        s.starting = [];
        s.setup.tools = ["claude-code", "copilot", "vscode"].map((tool) => ({ tool, hooked: true, present: true, install: "" }));
        s.seen = [
          { surface: "copilot-cli", last_ms: s.now_ms - 12 * 60_000 },
          { surface: "claude-code", last_ms: s.now_ms - 26 * 3_600_000 },
        ];
      },
    });
    const card = page.getByTestId("right-now");
    assert.equal(await card.getAttribute("data-state"), "idle");
    const t = await card.innerText();
    assert.match(t, /Right now · Nothing in progress/);
    assert.match(t, /Copilot\s*your last turn 12 min ago/);
    assert.match(t, /Claude Code\s*your last turn Yesterday/);
    assert.match(t, /VS Code\s*nothing yet/);
    assert.match(await page.getByTestId("right-now-hint").innerText(), /^Using VS Code with an agent right now\? AIQ has had nothing from it lately\./);
    assert.doesNotMatch(t, /Watching|Monitoring/);
    assert.deepEqual(await axe(page), []);
    if (shots) await page.screenshot({ path: join(shots, `right-now-idle-${theme}.png`) });
    if (theme === "light") {
      // The hint opens "Is AIQ getting your prompts?" (design prompt-check), not Settings.
      await page.getByTestId("right-now-hint").getByRole("button", { name: "Check where your prompts are" }).click();
      await page.getByRole("dialog", { name: "Is AIQ getting your prompts?" }).waitFor();
    }
    assert.deepEqual(page.errors, []);
    await page.context().close();
  });
}

// Imran 2026-11-08: Claude Code read "last activity Yesterday" while he typed to it all evening, because every turn
// was set aside. Set-aside activity is activity: the card names it and says it isn't counted.
for (const theme of ["light", "dark", "contrast"]) await test(`Right now card, nothing open: a tool whose newest activity was set aside says so, no axe violations (${theme})`, async () => {
  const page = await open("full", {
    theme: theme === "light" ? undefined : theme,
    edit: (s) => {
      s.starting = [];
      s.setup.tools = ["claude-code", "copilot"].map((tool) => ({ tool, hooked: true, present: true, install: "" }));
      s.seen = [
        { surface: "copilot-cli", last_ms: s.now_ms - 12 * 60_000 },
        { surface: "claude-code", last_ms: s.now_ms - 26 * 3_600_000 },
      ];
      s.aside = [{ surface: "claude-code", last_ms: s.now_ms - 2 * 60_000, reason: "projects", left_out_today: 3, counted_today: 0 }];
    },
  });
  const card = page.getByTestId("right-now");
  const t = await card.innerText();
  // Imran 2026-11-11: the automated time sits beside the person's own last turn, never in its place.
  assert.match(t, /Claude Code\s*your last turn Yesterday \d\d:\d\d · Claude's own work 2 min ago/);
  assert.match(t, /Copilot\s*your last turn 12 min ago\n/);
  assert.equal(await page.getByTestId("right-now-hint").count(), 0, "not called silent");
  const hint = page.getByTestId("right-now-aside");
  assert.match(await hint.innerText(), /^Claude's own work in a claude\.ai project isn't counted\. Turns you type yourself count\./);
  assert.doesNotMatch(t, /Watching|Monitoring|judge/i);
  assert.deepEqual(await axe(page), []);
  if (shots) await card.screenshot({ path: join(shots, `right-now-aside-${theme}.png`) });
  await hint.getByRole("button", { name: "See what's not counted" }).click();
  assert.deepEqual(page.errors, []);
  await page.context().close();
});

// Imran 2026-11-09: 269 Claude Code prompts were left out over five days and nothing said so. When most of a tool's
// prompts today were left out, the card says so in every state, an open task included.
for (const fixture of ["full", "live"]) {
  await test(`Right now card: most of a tool's prompts left out today says so (${fixture}), no axe violations`, async () => {
    const page = await open(fixture, {
      edit: (s) => {
        if (fixture === "full") s.starting = [];
        s.aside = [{ surface: "claude-code", last_ms: s.now_ms - 60_000, reason: "not-typed", left_out_today: 18, counted_today: 2 }];
      },
    });
    const warn = page.getByTestId("right-now-left-out");
    assert.match(
      await warn.innerText(),
      /^Today AIQ left out 18 of 20 Claude Code prompts as automated, not counted: scheduled or started by an app, not typed\.\s*See what's not counted$/,
    );
    assert.equal(await page.getByTestId("right-now-aside").count(), 0, "one line, not two");
    assert.doesNotMatch(await page.getByTestId("right-now").innerText(), /Watching|Monitoring|judge|warning/i);
    assert.deepEqual(await axe(page), []);
    if (shots) await page.screenshot({ path: join(shots, `right-now-left-out-${fixture}.png`) });
    await warn.getByRole("button", { name: "See what's not counted" }).click();
    assert.deepEqual(page.errors, []);
    await page.context().close();
  });
}

await test("Right now card: a task whose first turn is running shows as starting, not as nothing", async () => {
  const page = await open("full");
  const card = page.getByTestId("right-now");
  assert.equal(await card.getAttribute("data-state"), "starting");
  const t = await card.innerText();
  assert.match(t, /Right now · Task starting/);
  assert.match(t, /Copilot CLI · since \d\d:\d\d · 1 prompt · agent working/);
  assert.match(t, /Where it is heading shows after the agent's first reply/);
  await page.context().close();
});

await test("Right now card: paused, not running and no tool connected each say so instead of hiding", async () => {
  const quiet = { starting: [] };
  const paused = await open("full", { edit: (s) => Object.assign(s, quiet, { status: { ...s.status, paused: true } }) });
  assert.match(await paused.getByTestId("right-now").innerText(), /Right now · Paused[\s\S]*AIQ records nothing new while paused/);
  await paused.getByTestId("right-now").getByRole("button", { name: "Resume" }).click();
  assert.ok((await paused.evaluate(() => window.__AIQ_FIXTURE__.calls)).some((c) => JSON.stringify(c).includes("pause")));
  await paused.context().close();
  const down = await open("full", { edit: (s) => Object.assign(s, quiet, { status: { ...s.status, core_state: "failed" } }) });
  assert.match(await down.getByTestId("right-now").innerText(), /Right now · Waiting for AIQ to start/);
  await down.context().close();
  const none = await open("full", { edit: (s) => Object.assign(s, quiet, { setup: { ...s.setup, tools: s.setup.tools.map((x) => ({ ...x, hooked: false })) } }) });
  assert.match(await none.getByTestId("right-now").innerText(), /Right now · No tool connected/);
  await none.context().close();
});

// DC-171 (one_fact "rung of its own"): a sure check on running work draws no rung, as the tip path says.
const progressCheck = (l) =>
  Object.assign(l, { kind: "Checking on progress", job: "ask_research", task_type: "progress", rung: null, could: null, checks_running_work: true, steps: l.steps.map((x) => ({ ...x, rung: null })) });
for (const theme of ["light", "dark"]) {
  await test(`Right now card: a check on running work says it needs no rung, no axe violations (${theme})`, async () => {
    const page = await open("live", { theme: theme === "light" ? undefined : theme, edit: (s) => progressCheck(s.live[0]) });
    const card = page.getByTestId("right-now");
    const t = await card.innerText();
    assert.match(t, /A check on running work\. It needs no rung of its own\./);
    assert.doesNotMatch(t, /Heading for|No estimate yet/);
    assert.equal(await card.getByRole("img").count(), 0, "no chart");
    assert.deepEqual(await axe(page), []);
    if (shots) await card.screenshot({ path: join(shots, `right-now-progress-check-${theme}.png`) });
    await page.context().close();
  });
}

await test("Right now card: gone only when switched off; the switch is in Settings > Tips", async () => {
  const unread = await open("live", {
    edit: (s) => Object.assign(s.live[0], { rung: null, could: null, did_turns: [], steps: [{ turn: 1, at_ms: s.live[0].first_ms, rung: null, recorded: false }], unrecorded: [1], unrecorded_why: ["no_start"] }),
  });
  const ut = await unread.getByTestId("right-now").innerText();
  assert.match(ut, /No estimate yet/);
  assert.match(ut, /Turn 1: no details \(AIQ restarted during the turn\)/);
  assert.equal(await unread.getByTestId("right-now").getByRole("img").count(), 0, "no empty chart");
  await unread.context().close();
  const off = await open("live", { edit: (s) => Object.assign(s, { live: [], starting: [], settings: { ...s.settings, live_trend: false } }) });
  assert.equal(await off.getByTestId("right-now").count(), 0);
  await off.context().close();
  const st = await open("live", { hash: "#settings" });
  const sw = st.getByRole("switch", { name: "Show where an open task is heading" });
  assert.equal(await sw.getAttribute("aria-checked"), "true");
  await sw.click();
  const calls = await st.evaluate(() => window.__AIQ_FIXTURE__.calls);
  assert.ok(calls.some((c) => JSON.stringify(c).includes("live_trend")), JSON.stringify(calls).slice(0, 300));
  await st.context().close();
});

for (const theme of ["light", "dark", "contrast"]) {
  await test(`Right now card, several open tasks: a chip per task, the newest activity's chart, a picked chip stays (${theme})`, async () => {
    const page = await open("live-many", { theme: theme === "light" ? undefined : theme });
    const card = page.getByTestId("right-now");
    assert.match(await card.locator("h2").innerText(), /Right now · 3 open tasks/);
    const tabs = card.getByRole("tab");
    // Chips in start order; each names the kind, project and tool and says the rung in words.
    const names = await tabs.allInnerTexts();
    assert.equal(names.length, 3);
    assert.match(names[0], /Fixing a bug, test or build error\s*aiq · VS Code · 4 prompts.*heading for Assisted, agent working/s);
    assert.match(names[1], /Writing a spec or PRD\s*aiq · Copilot CLI · 5 prompts.*heading for Directed, agent working/s);
    assert.match(names[2], /Writing tests\s*foresight · Claude Code · 1 prompt.*heading for Delegated, waiting for you/s);
    // The newest activity is chosen first: the VS Code task.
    assert.equal(await tabs.nth(0).getAttribute("aria-selected"), "true");
    const panel = card.getByRole("tabpanel");
    assert.match(await panel.innerText(), /aiq · VS Code · since 11:20 · 4 prompts · 40 min · agent working/);
    assert.deepEqual(await axe(page), []);
    if (shots) await page.screenshot({ path: join(shots, `right-now-many-${theme}.png`) });
    if (theme === "light") {
      await tabs.nth(2).click();
      assert.equal(await tabs.nth(2).getAttribute("aria-selected"), "true");
      const t = await panel.innerText();
      assert.match(t, /foresight · Claude Code · since 11:48 · 1 prompt · 12 min · waiting for you/);
      assert.match(t, /Heading for \s*3\s*Delegated/);
      // Arrow keys move between chips (tabs pattern).
      await page.keyboard.press("ArrowRight");
      assert.equal(await tabs.nth(0).getAttribute("aria-selected"), "true", "wraps to the first");
      assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("role")), "tab");
      await page.keyboard.press("ArrowLeft");
      await panel.getByRole("button", { name: "See task details" }).click();
      await page.waitForFunction(() => location.hash.startsWith("#task/"));
    }
    assert.deepEqual(page.errors, []);
    await page.context().close();
  });
}

await test("Right now card, several open tasks: the picked chip stays chosen after a refresh moves the others", async () => {
  const page = await open("live-many");
  const card = page.getByTestId("right-now");
  await card.getByRole("tab").nth(1).click();
  // A refresh where the spec task's agent went quiet and the order of activity changed.
  await page.evaluate(() => {
    const f = window.__AIQ_FIXTURE__;
    f.snapshot = { ...f.snapshot, live: [f.snapshot.live[2], f.snapshot.live[0], f.snapshot.live[1]] };
  });
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await page.waitForTimeout(300);
  const tabs = card.getByRole("tab");
  assert.equal(await tabs.nth(1).getAttribute("aria-selected"), "true");
  assert.match(await card.getByRole("tabpanel").innerText(), /Copilot CLI · since 11:38/);
  await page.context().close();
});

await test("Right now card, two chips that would read the same say when each started", async () => {
  const page = await open("live-many", {
    edit: (s) => Object.assign(s.live[2], { kind: s.live[0].kind, folder: s.live[0].folder, surface: s.live[0].surface }),
  });
  const names = await page.getByTestId("right-now").getByRole("tab").allInnerTexts();
  assert.match(names[0], /aiq · VS Code · since 11:20/);
  assert.match(names[2], /aiq · VS Code · since 11:48/);
  assert.match(names[1], /Copilot CLI · 5 prompts/, "a chip with no twin keeps its prompt count");
  await page.context().close();
});

// Imran 2026-11-14: a Copilot task open on the Devbox was missing on the laptop, and the card's last-turn line showed
// that Devbox turn as the laptop's. Each computer's task and turn is named; this computer's own stay unnamed.
const devboxSync = (s) =>
  (s.sync = { id: "a1", name: "LAPTOP-9", setting: "on", offer: null, via: null, pending: 0, utc_ms: s.now_ms, errors: [],
    peers: [{ id: "b2", name: "DEVBOX-07", version: "0.1.60", state: "ok", detail: null, last_ms: s.now_ms, rows: 1 }] });
// Imran 2026-12-26: Devbox rows reach the laptop up to 17 minutes late (measured), and a Devbox task whose agent works
// on after the person's last turn stays open, saying so.
await test("Right now card, a task open on another computer names it, says it can be behind, and that its agent works on", async () => {
  const page = await open("live-many", {
    edit: (s) => {
      devboxSync(s);
      const l = s.live.find((l) => l.surface === "copilot-cli");
      l.computer = "b2";
      l.working = false;
      l.agent_ms = s.now_ms - 3 * 60_000;
    },
  });
  const tabs = await page.getByTestId("right-now").getByRole("tab").allInnerTexts();
  assert.equal(tabs.filter((t) => /on DEVBOX-07/.test(t)).length, 1, tabs.join(" | "));
  assert.match(tabs.find((t) => /on DEVBOX-07/.test(t)), /Copilot CLI on DEVBOX-07/);
  await page.getByRole("tab", { name: /DEVBOX-07/ }).click();
  assert.match(await page.locator(".rn-meta").innerText(), /Copilot CLI on DEVBOX-07 · since \d\d:\d\d .* · agent working on its own · can be a few minutes behind/);
  if (shots) await page.getByTestId("right-now").screenshot({ path: join(shots, "right-now-devbox-agent.png") });
  await page.getByRole("tab").first().click();
  assert.doesNotMatch(await page.locator(".rn-meta").innerText(), /DEVBOX|behind/, "this computer's task is not tagged");
  await page.context().close();
});

await test("Right now card, nothing open: the other computer's newer turn is named, never shown as this computer's", async () => {
  const page = await open("live", {
    edit: (s) => {
      devboxSync(s);
      s.live = [];
      s.seen = [{ surface: "copilot-cli", last_ms: s.now_ms - 15 * 60_000, computer: "b2" }, { surface: "copilot-cli", last_ms: s.now_ms - 7 * 3_600_000, computer: null }];
      for (const t of s.setup.tools) if (t.tool === "copilot") Object.assign(t, { hooked: true, present: true });
    },
  });
  const t = await page.getByTestId("right-now").innerText();
  assert.match(t, /Nothing in progress/);
  assert.match(t, /Copilot\s+your last turn Today \d\d:\d\d · on DEVBOX-07 15 min ago/);
  await page.context().close();
});

// The core sends the pack's text, written to follow "AIQ tip:" in a terminal, so it starts lower case.
await test("Right now card: the tip starts with a capital, as the pack's lower-case text is shown alone", async () => {
  const page = await open("live", {
    edit: (s) => [s.live].flat().forEach((l) => l && l.tip && (l.tip.try_this = "end your request with: run the tests and show me what passed and failed.")),
  });
  const t = await page.getByTestId("right-now").innerText();
  assert.match(t, /AIQ tip:\s*End your request with: run the tests/);
  await page.context().close();
});

await test("Right now card at 720 px: no page scroll, with one task or several", async () => {
  for (const f of ["live", "live-many"]) {
    const page = await open(f, { width: 720, height: 520 });
    const w = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    assert.ok(w <= 0, `${f}: page scrolls by ${w}px`);
    await page.context().close();
  }
});

await test("rung guide: steps by kind of work, where you are, your next step open, copy a starter", async () => {
  const page = await open("progress", { hash: "#guide" });
  assert.equal(await page.locator("main h1").innerText(), "Rung guide");
  const grid = page.getByRole("table", { name: "Habits by rung step and kind of work" });
  // A header; steps 1 and 3 each have a band for every kind of work over their four cells; step 4 is on hold.
  assert.equal(await grid.getByRole("row").count(), 7, "a header, two band rows, three cell rows, one held row");
  // Imran 2026-12-08: every habit shows once. A habit for every kind of work used to repeat in all four columns.
  const s = JSON.parse(readFileSync(join(fixtures, "progress.json"), "utf8"));
  assert.equal(await grid.locator(".gd-pill").count(), s.guide.filter((m) => !m.held).length);
  const shown = await grid.locator(".gd-pill").evaluateAll((ps) => ps.map((p) => p.firstChild.textContent));
  assert.deepEqual(shown.filter((t, i) => shown.indexOf(t) !== i), [], "no habit twice");
  assert.equal(await grid.locator(".gd-band").count(), 2);
  // Factory is on hold: one line from the rung's own meaning, no habit to pick.
  const held = grid.getByTestId("gd-held");
  assert.match(await held.innerText(), /Factory: A saved, versioned workflow runs the work, for you and for others\.\s*AIQ can't analyze this rung yet, so it doesn't coach toward it\./);
  assert.equal(await held.locator(".gd-pill").count(), 0);
  assert.equal(await grid.getByRole("button", { name: /Save a task you repeat/ }).count(), 0);
  // Each job's cell at its most common rung says so; the first job with a coached next step opens first.
  const head = await grid.getByRole("columnheader", { name: /Write a spec or doc/ }).innerText();
  assert.match(head, /Mostly \s*2\s*Directed/);
  assert.equal(await grid.locator(".gd-cell.here").count(), 2, "one per job with analyzed kinds");
  const side = page.getByRole("complementary", { name: "The habit you picked" });
  assert.match(await side.locator("h2").innerText(), /Keep an instructions file in the repo and point to it/);
  assert.match(await side.innerText(), /Every kind of work · \s*3\s*Delegated\s*→\s*4\s*Orchestrated/);
  assert.match(await side.innerText(), /How AIQ notices it: Counts when you give the agent a written brief, spec or instructions file\./);
  // Writing tests took up this habit (seeded growing), so its next step moved on; building or adding a feature still needs it.
  assert.match(await side.innerText(), /Your next step for building or adding a feature/);
  await grid.getByRole("button", { name: /Ask for the whole draft and list what it must cover/ }).click();
  assert.match(await side.innerText(), /Your next step for writing a spec or PRD/);
  // Pick another habit: the side panel follows; the starter copies.
  await grid.getByRole("button", { name: "Send all your changes in one message, then review the draft" }).click();
  assert.match(await side.locator("h2").innerText(), /Send all your changes in one message/);
  assert.match(await side.innerText(), /Write a spec or doc · \s*2\s*Directed\s*→\s*3\s*Delegated/);
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await side.getByRole("button", { name: "Copy starter" }).click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.startsWith("Starter copied"));
  assert.deepEqual(await axe(page), []);
  assert.deepEqual(page.errors, []);
  await page.context().close();
});

// Imran 2026-12-02: every team tool gets a place in the Rung guide, not only the ones whose tip fired.
// Made-up entries only: a real team tips file never enters this repo.
await test("rung guide: a Team mark on habits with a team tool, and the picked habit's panel names it", async () => {
  const tool = (move_id, name, how, link) => ({ move_id, tool: name, how, ...(link ? { link } : {}) });
  const tools = [
    tool("written_brief", "Example Rules File", "Keeps your project rules in one file every session reads.", "https://example.com/rules"),
    tool("hand_over_doc", "Example Doc Template", "Gives the agent your team's doc outline."),
    tool("saved_workflow", "Example Prompt Library", "Shares saved prompts across the team."),
  ];
  const page = await open("progress", {
    hash: "#guide",
    edit: (s) => Object.assign(s.team_tips, { set: true, state: "download", source: "built_in", tools }),
  });
  const grid = page.getByRole("table", { name: "Habits by rung step and kind of work" });
  // "written_brief" (every kind of work, in its band) and "hand_over_doc" (one cell): one mark each.
  assert.equal(await grid.locator(".gd-pill .gd-team").count(), 2);
  // "saved_workflow" is on hold with Factory: its tool keeps a place on the placeholder line.
  assert.match(await grid.getByTestId("gd-held").innerText(), /Tool to try: Example Prompt Library: Shares saved prompts across the team\./);
  assert.match(await page.locator("main header").innerText(), /Your team has a tool that helps with this habit/);
  // The guide opens on "Keep an instructions file…" (written_brief): its panel names the team's tool.
  const side = page.getByRole("complementary", { name: "The habit you picked" });
  const box = side.getByTestId("team-tool");
  assert.match(await box.innerText(), /Your team uses\s*Example Rules File\s*Keeps your project rules in one file every session reads\.\s*Guide: https:\/\/example\.com\/rules/);
  // A habit with no team tool shows no box.
  await grid.getByRole("button", { name: "Send all your changes in one message, then review the draft" }).click();
  assert.equal(await side.getByTestId("team-tool").count(), 0);
  await grid.getByRole("button", { name: /Ask for the whole draft and list what it must cover/ }).click();
  assert.match(await side.getByTestId("team-tool").innerText(), /Example Doc Template/);
  assert.deepEqual(await axe(page), []);
  assert.deepEqual(page.errors, []);
  await page.context().close();
  // With no team file, no mark and no legend.
  const plain = await open("progress", { hash: "#guide" });
  assert.equal(await plain.locator(".gd-team").count(), 0);
  await plain.context().close();
});

await test("narrow window (720x520) has no horizontal page scroll", async () => {
  for (const [id] of pages) {
    const page = await open("full", { hash: `#${id}`, width: 720, height: 520 });
    const over = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    assert.ok(over <= 0, `${id} overflows by ${over}px`);
    await page.context().close();
  }
});

// ---- Deferred pages (design aiq-home-deferred-pages) ----

const TASK_TITLE = "refactor the login handler to return typed errors";

await test("task detail: Enter on a Tasks row opens it; prompts in order; judgment as plain text; back", async () => {
  const page = await open("full", { hash: "#tasks" });
  await page.locator("tbody tr").first().focus();
  await page.keyboard.press("j");
  await page.keyboard.press("Enter");
  await page.waitForFunction((t) => document.querySelector("main h1")?.textContent === t, TASK_TITLE);
  assert.equal(await page.evaluate(() => document.activeElement?.tagName), "H1", "focus moves to the title");
  assert.ok(page.url().endsWith("#task/019000000001-0000-7000-8000-000000000000"), page.url());
  const t = await page.locator("main").innerText();
  assert.match(t, /Claude Code · started 2 days ago|Claude Code · started/);
  assert.match(t, /3 prompts/);
  assert.match(t, /Rung: \s*2\s*Directed\s+Job: Code a change/);
  assert.ok(t.includes("You checked the diff before keeping it <b>bold</b>."), "model text renders as text");
  assert.equal(await page.locator("ul.evidence b").count(), 0);
  assert.match(t, /Next step \(\s*2\s*Directed\s*→\s*3\s*Delegated\s*\): Hand the agent the whole change/);
  assert.match(t, /by your Claude Code/);
  const items = page.locator("ol.prompts li");
  assert.equal(await items.count(), 3);
  assert.ok((await items.nth(2).innerText()).includes("please refactor the login handler, typed errors returned"));
  assert.equal(await page.locator("nav a[aria-current=page]").innerText().then((x) => x.split("\n")[0]), "Tasks");
  assert.deepEqual(page.errors, []);
  await page.keyboard.press("Escape");
  assert.equal(await page.locator("main h1").textContent(), "Tasks", "Esc goes back");
  // A click on a row opens it too, and the link goes back.
  await page.locator("tbody tr").nth(1).click();
  await page.waitForFunction((t) => document.querySelector("main h1")?.textContent === t, TASK_TITLE);
  await page.getByRole("link", { name: "← Tasks" }).click();
  assert.equal(await page.locator("main h1").textContent(), "Tasks");
  await page.context().close();
});

// Laptop 2026-11-12: a task analyzed as "Investigating a bug or problem" (label 0.99, analysis 0.91) showed only its
// job here, so it read as unclassified. The kind shows beside the job when the analysis named one, and not otherwise.
await test("task detail: the kind shows beside the job when the analysis named one", async () => {
  const hash = "#task/019000000001-0000-7000-8000-000000000000";
  const page = await open("full", {
    hash,
    editTask: (t) => Object.assign(t.task.judgment, { job: "ask_research", task_type: "troubleshoot", task_type_label: "Investigating a bug or problem" }),
  });
  await page.waitForSelector("ol.prompts");
  assert.match(await page.locator("main").innerText(), /Job: Ask or research\s+Kind: Investigating a bug or problem/);
  assert.deepEqual(page.errors, []);
  await page.context().close();
  const none = await open("full", { hash });
  await none.waitForSelector("ol.prompts");
  assert.doesNotMatch(await none.locator("main").innerText(), /Kind:/, "no kind named: no chip");
  await none.context().close();
});

for (const theme of ["light", "dark", "contrast"]) {
  await test(`task detail has no axe violations (${theme})`, async () => {
    const page = await open("full", { theme: theme === "light" ? undefined : theme, hash: "#task/019000000001-0000-7000-8000-000000000000" });
    await page.waitForSelector("ol.prompts");
    assert.deepEqual(await axe(page), []);
    if (shots) await page.screenshot({ path: join(shots, `task-${theme}.png`), fullPage: true });
    await page.context().close();
  });
}

// DC-055: an unanalyzed task says which state it is in, never one "Not analyzed yet" for all of them. A second
// install failed 2,100 of 2,100 calls while every task page there read the same as a busy queue.
const TASK_HASH = "#task/019000000001-0000-7000-8000-000000000000";
const unanalyzed = (analysis) => (t) => {
  t.task.judgment = null;
  t.task.tool = "copilot-cli";
  t.analysis = { closes_ms: null, next_try_ms: null, tries: 0, last_try_ms: null, reply: null, ahead: 0, blocked: null, ...analysis };
};
const ANALYSIS_STATES = [
  ["open", { closes_ms: 1793523600000 }, /quiet for 30 minutes, so this one after/],
  ["queued", { ahead: 12 }, /Waiting to be analyzed\. 12 newer tasks go first\./],
  ["retrying", { next_try_ms: 1793527200000, tries: 1, last_try_ms: 1793520000000, reply: "It couldn't reach the network." }, /tries again .*Try 1 of 3.*What happened: It couldn't reach the network\./],
  ["gave_up", { tries: 3, last_try_ms: 1793520000000, reply: "It didn't answer in time." }, /stopped trying.*3 tries.*What happened on the last try: It didn't answer in time\./],
  ["today_done", {}, /Waiting for tomorrow\./],
  // DC-171 (one_fact "waiting for analysis"): another computer's task is analyzed there, never "queued" here.
  ["elsewhere", {}, /Your other computer analyzes this task\. It ran there/],
  ["blocked", { blocked: { tool: "copilot-cli", why: "missing", since_ms: 0 } }, /AIQ can't run Copilot CLI on this computer\./],
];
for (const theme of ["light", "dark", "contrast"]) {
  await test(`task detail: each analysis state says where the task stands, no axe violations (${theme})`, async () => {
    for (const [state, rest, words] of ANALYSIS_STATES) {
      const page = await open("full", { theme: theme === "light" ? undefined : theme, hash: TASK_HASH, editTask: unanalyzed({ state, ...rest }) });
      const box = page.getByTestId("analysis-state");
      await box.waitFor();
      assert.match((await box.innerText()).replace(/\s+/g, " "), words, state);
      assert.deepEqual(await axe(page), [], state);
      assert.deepEqual(page.errors, [], state);
      if (shots) await box.screenshot({ path: join(shots, `task-analysis-${state}-${theme}.png`) });
      await page.context().close();
    }
  });
}

await test("task detail: Try now analyzes the task and reloads it; a busy run says so", async () => {
  const page = await open("full", { hash: TASK_HASH, editTask: unanalyzed({ state: "retrying", next_try_ms: 1793527200000, tries: 1, last_try_ms: 1793520000000 }) });
  await page.getByRole("button", { name: "Try now" }).click();
  await page.waitForFunction(() => window.__AIQ_FIXTURE__.calls.some((c) => c.cmd === "analyze_task"));
  const call = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.find((c) => c.cmd === "analyze_task"));
  assert.deepEqual(call.args, { taskId: "019000000001-0000-7000-8000-000000000000" });
  await page.context().close();
  const busy = await open("full", { hash: TASK_HASH, fail: ["analyze_task"], editTask: unanalyzed({ state: "gave_up", tries: 3, last_try_ms: 1793520000000 }) });
  await busy.getByRole("button", { name: "Try again" }).click();
  await busy.waitForSelector("text=already analyzing in the background", { state: "attached" });
  await busy.context().close();
});

await test("task detail: a task no longer listed says so, with a way back", async () => {
  const page = await open("full", { hash: "#task/nope" });
  await page.waitForSelector("text=This task isn't listed any more.");
  assert.deepEqual(await axe(page), []);
  await page.getByRole("link", { name: "← Tasks" }).click();
  assert.equal(await page.locator("main h1").textContent(), "Tasks");
  await page.context().close();
});

await test("setup: first run walks five steps with Back; Start only after I understand; then Home", async () => {
  const page = await open("first-run");
  const h1 = () => page.locator("main h1").textContent();
  const current = () => page.locator(".steps li[aria-current=step]").innerText();
  assert.equal(await h1(), "Your coach, on your computer only");
  assert.equal(await page.locator("nav").count(), 0, "no nav during first-run setup");
  assert.match(await current(), /Privacy/);
  assert.ok((await page.locator("main").innerText()).includes("No manager or team view exists."));
  assert.deepEqual(await axe(page), []);
  const cont = page.getByRole("button", { name: "Continue" });
  await cont.click();
  assert.equal(await h1(), "Tools AIQ connects to");
  assert.equal(await page.evaluate(() => document.activeElement?.tagName), "H1", "focus moves to the step's heading");
  assert.match(await page.locator(".steps li.done").innerText(), /Privacy\s*\(done\)/);
  // First run connects the tool it found by itself, and says how to undo it.
  await page.waitForFunction(() => document.querySelector("main")?.innerText.includes("GitHub Copilot · connected just now"));
  let t = await page.locator("main").innerText();
  assert.match(t, /Claude Code · connected\n/);
  assert.ok(t.includes("To undo, use Disconnect in Settings."));
  assert.deepEqual(await page.getByRole("list", { name: "Files AIQ changed" }).locator("li").allInnerTexts(), ["C:\\Users\\you\\.copilot\\hooks\\aiq.json"]);
  assert.ok(!t.includes("aiq uninstall claude-code"), "only the tool connected just now shows the undo");
  assert.equal(await page.getByRole("button", { name: /^Connect/ }).count(), 0);
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Connected GitHub Copilot.");
  assert.deepEqual(await axe(page), []);
  await page.getByRole("button", { name: "Back" }).click();
  assert.equal(await h1(), "Your coach, on your computer only");
  await cont.click();
  await cont.click();
  assert.equal(await h1(), "How AIQ will analyze your tasks");
  t = await page.locator("main").innerText();
  assert.ok(!t.includes("later version"), "the rung model is here, not coming");
  assert.ok(t.includes("Analysis is on. AIQ turned it on when it connected your tools"), t);
  assert.ok(t.includes("Up to 500 tasks a day"), t);
  assert.ok(t.includes("AIQ never reads or stores your sign-in."));
  const jsw = page.getByRole("switch", { name: "Analyze finished tasks in the background" });
  assert.equal(await jsw.getAttribute("aria-checked"), "true");
  await jsw.click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Analysis is off. AIQ analyzes no new tasks.");
  assert.equal(await jsw.getAttribute("aria-checked"), "false");
  assert.ok((await page.locator("main").innerText()).includes("Analysis is off. Without it AIQ can't tell the rung"));
  await jsw.click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Analysis is on.");
  assert.deepEqual(await axe(page), []);
  assert.ok(t.includes("On a work account, your organisation's policies apply"));
  await cont.click();
  assert.equal(await h1(), "How many tips a day?");
  // Reported 2026-11-09: setup kept 1 / 3 / 5 after Settings moved to 5 / 15 / 30 / Custom. Both use one picker now.
  const capGroup = page.getByRole("group", { name: "Tips a day, across all your tools" });
  assert.deepEqual(await capGroup.getByRole("button").allInnerTexts(), ["5", "15", "30", "Custom"]);
  t = await page.locator("main").innerText();
  assert.ok(t.includes("5 is the default."), t);
  assert.ok(t.includes("at most one a session and never within 30 minutes of another."), t);
  assert.ok(!t.includes("3 days") && !t.includes("same tip"), "no same-tip repeat rule is promised");
  assert.ok(!t.includes("when the agent pauses"), t);
  await page.getByRole("button", { name: "15", exact: true }).click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Tips a day set to 15.");
  await page.getByRole("button", { name: "Custom", exact: true }).click();
  await page.getByLabel("Tips a day, 0 to 50").fill("8");
  await page.getByRole("button", { name: "Set", exact: true }).click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Tips a day set to 8.");
  assert.deepEqual(await axe(page), []);
  await cont.click();
  assert.equal(await h1(), "One thing to know before you start");
  const start = page.getByRole("button", { name: "Start AIQ" });
  assert.equal(await start.isDisabled(), true);
  await page.getByLabel("I understand").check();
  assert.equal(await start.isDisabled(), false);
  assert.deepEqual(await axe(page), []);
  if (shots) await page.screenshot({ path: join(shots, "setup-last.png"), fullPage: true });
  await start.click();
  // The empty store's Home is its teaching state.
  await page.waitForFunction(() => document.querySelector("main h1")?.textContent === "AIQ is getting to know your work");
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Setup done. AIQ is on.");
  assert.equal(await page.locator("nav").count(), 1);
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => !String(c.args?.action ?? "").startsWith("check_")).map((c) => c.cmd).filter((c) => c !== "snapshot" && c !== "windows_security"));
  assert.deepEqual(calls, ["connect_tools", "set_setting", "set_setting", "set_setting", "set_setting", "finish_setup"], "connected once, not again on Back");
  await page.context().close();
});

for (const theme of ["dark", "contrast"]) {
  await test(`setup has no axe violations (${theme})`, async () => {
    const page = await open("first-run", { theme });
    for (let i = 0; i < 5; i++) {
      assert.deepEqual(await axe(page), [], `step ${i + 1}`);
      if (i < 4) await page.getByRole("button", { name: "Continue" }).click();
    }
    await page.context().close();
  });
}

await test("setup: core down keeps the default tips a day and says so; keys don't leave setup", async () => {
  const page = await open("first-run", { edit: (s) => ((s.status.core = false), (s.status.core_state = "starting")) });
  await page.keyboard.press("g");
  await page.keyboard.press("d");
  await page.keyboard.press("Control+k");
  assert.equal(await page.locator("main h1").textContent(), "Your coach, on your computer only");
  assert.equal(await page.locator("dialog[open]").count(), 0);
  for (let i = 0; i < 3; i++) await page.getByRole("button", { name: "Continue" }).click();
  assert.ok((await page.locator("main").innerText()).includes("AIQ is starting, so this stays at 5 for now."));
  assert.equal(await page.getByRole("button", { name: "5", exact: true }).isDisabled(), true);
  assert.deepEqual(await axe(page), []);
  await page.context().close();
});

await test("setup: connecting fails, says why and offers Connect again", async () => {
  const page = await open("first-run", { fail: ["connect_tools"] });
  await page.getByRole("button", { name: "Continue" }).click();
  await page.waitForSelector("[role=alert]");
  const t = await page.locator("main").innerText();
  assert.ok(t.includes("AIQ couldn't connect your tools."), t);
  assert.match(t, /GitHub Copilot · found, not connected yet/);
  assert.ok(t.includes("aiq install copilot"));
  assert.equal(await page.getByRole("button", { name: "Connect GitHub Copilot" }).count(), 1);
  assert.deepEqual(await axe(page), []);
  await page.context().close();
});

// Reported 2026-11-05: setup said "Claude Code · connected" on a computer without Claude Code, because 0.1.4
// counted a bare ~/.claude folder and wrote its hooks there. A tool that isn't installed is "not installed" in
// setup, Settings and the side panel, even when an earlier AIQ left its hooks in that tool's settings.
await test("setup: a tool that isn't installed says so, even with AIQ's hooks in its settings", async () => {
  const page = await open("full", {
    hash: "#settings",
    edit: (s) => {
      Object.assign(s.setup.tools.find((x) => x.tool === "claude-code"), { hooked: true, present: false });
      Object.assign(s.setup.tools.find((x) => x.tool === "copilot"), { hooked: true, present: true });
    },
  });
  const settings = await page.locator("main").innerText();
  assert.match(settings, /Claude Code · not installed, AIQ's hooks still in its settings/);
  assert.equal(await page.getByRole("button", { name: "Disconnect Claude Code" }).count(), 1, "the hooks can still be removed");
  const foot = await page.locator("nav .foot").innerText();
  assert.ok(!foot.includes("Claude Code"), foot);
  assert.ok(foot.includes("Connected: Copilot"), foot);
  await page.getByRole("button", { name: "Run setup again" }).click();
  await page.getByRole("button", { name: "Continue" }).click();
  const t = await page.locator("main").innerText();
  assert.match(t, /Claude Code · not installed/);
  assert.ok(!/Claude Code · connected/.test(t), t);
  assert.ok(t.includes("They do nothing until you install it."), t);
  if (shots) await page.screenshot({ path: join(shots, "setup-hooks-left-not-installed.png") });
  assert.deepEqual(await axe(page), []);
  await page.context().close();
});

await test("setup: a tool never installed says AIQ connects it once it is", async () => {
  const page = await open("first-run", { edit: (s) => Object.assign(s.setup.tools.find((x) => x.tool === "claude-code"), { hooked: false, present: false }) });
  await page.getByRole("button", { name: "Continue" }).click();
  await page.waitForFunction(() => document.querySelector("main")?.innerText.includes("GitHub Copilot · connected just now"));
  const t = await page.locator("main").innerText();
  assert.match(t, /Claude Code · not installed/);
  assert.ok(t.includes("If you install it later, AIQ connects it the next time AIQ starts."), t);
  if (shots) await page.screenshot({ path: join(shots, "setup-not-installed.png") });
  await page.context().close();
});

// VS Code found: setup adds AIQ's extension with the other tools, says where its tips show (Agent mode, target
// Copilot: the "Local" target sends AIQ nothing), and Settings can remove it.
await test("setup: VS Code gets AIQ's extension, says where tips show, and Settings can remove it", async () => {
  const vscode = { tool: "vscode", hooked: false, present: true, install: "aiq install vscode" };
  const page = await open("first-run", { edit: (s) => s.setup.tools.push({ ...vscode }) });
  await page.getByRole("button", { name: "Continue" }).click();
  await page.waitForFunction(() => document.querySelector("main")?.innerText.includes("VS Code · connected just now"));
  const t = await page.locator("main").innerText();
  assert.ok(t.includes("Tips show in VS Code after a Copilot agent turn, when Copilot Chat is in Agent mode with the session target set to Copilot."), t);
  assert.deepEqual(await axe(page), []);
  await page.context().close();

  const s2 = await open("full", { hash: "#settings", edit: (s) => s.setup.tools.push({ ...vscode, hooked: true }) });
  assert.match(await s2.locator("main").innerText(), /VS Code · connected/);
  assert.ok((await s2.locator("nav .foot").innerText()).includes("VS Code"));
  await s2.getByRole("button", { name: "Disconnect VS Code" }).click();
  await s2.waitForFunction(() => document.querySelector("main")?.innerText.includes("VS Code · not connected"));
  assert.ok((await s2.locator("main").innerText()).includes("extensions.json"));
  await s2.context().close();

  // Before connecting, the offer names VS Code's own command, not hooks or a backup.
  const s3 = await open("full", { hash: "#settings", edit: (s) => s.setup.tools.push({ ...vscode }) });
  await s3.getByRole("button", { name: "Run setup again" }).click();
  await s3.getByRole("button", { name: "Continue" }).click();
  const offer = await s3.locator("main").innerText();
  assert.ok(offer.includes("AIQ adds its extension with VS Code's own command. Or run aiq install vscode"), offer);
  await s3.context().close();
});

await test("setup: run again never reconnects by itself; Connect does", async () => {
  const page = await open("full", { hash: "#settings", edit: (s) => (s.setup.tools.find((x) => x.tool === "copilot").hooked = false) });
  await page.getByRole("button", { name: "Run setup again" }).click();
  await page.getByRole("button", { name: "Continue" }).click();
  assert.match(await page.locator("main").innerText(), /GitHub Copilot · found, not connected yet/);
  const calls = () => page.evaluate(() => window.__AIQ_FIXTURE__.calls.map((c) => c.cmd).filter((c) => c === "connect_tools"));
  assert.deepEqual(await calls(), []);
  await page.getByRole("button", { name: "Connect GitHub Copilot" }).click();
  await page.waitForFunction(() => document.querySelector("main")?.innerText.includes("GitHub Copilot · connected just now"));
  assert.deepEqual(await calls(), ["connect_tools"]);
  await page.context().close();
});

await test("setup: Run setup again from Settings, and Close returns", async () => {
  const page = await open("full", { hash: "#settings" });
  await page.getByRole("button", { name: "Run setup again" }).click();
  assert.equal(await page.locator("main h1").textContent(), "Your coach, on your computer only");
  await page.getByRole("button", { name: "Close" }).click();
  assert.equal(await page.locator("main h1").textContent(), "Settings");
  await page.context().close();
});

await test("narrow window (720x520): setup and task detail have no horizontal page scroll", async () => {
  for (const [f, hash] of [["first-run", ""], ["full", "#task/019000000001-0000-7000-8000-000000000000"]]) {
    const page = await open(f, { hash, width: 720, height: 520 });
    const over = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    assert.ok(over <= 0, `${f} overflows by ${over}px`);
    await page.context().close();
  }
});

await test("delete one prompt: names it, focus on Cancel, deleted text everywhere, focus kept on the table", async () => {
  const page = await open("full", { hash: "#data" });
  const firstDelete = page.locator("tbody").getByRole("button", { name: /^Delete prompt from/ }).first();
  const label = await firstDelete.getAttribute("aria-label");
  await firstDelete.click();
  await page.waitForSelector("dialog[open]");
  assert.equal(await page.evaluate(() => document.activeElement?.textContent), "Cancel");
  const dlg = await page.locator("dialog[open]").innerText();
  assert.ok(dlg.includes("draft the release notes"), dlg);
  assert.ok(dlg.includes("AIQ keeps only that a prompt was sent"));
  assert.ok(dlg.includes("with its imported copy and what the analysis wrote about its task"), "names every copy it deletes");
  assert.deepEqual(await axe(page), []);
  await page.keyboard.press("Escape");
  assert.equal(await page.locator("dialog[open]").count(), 0);
  assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("aria-label")), label, "focus returns to Delete");
  await firstDelete.click();
  await page.locator("dialog").getByRole("button", { name: "Delete prompt" }).click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.startsWith("Prompt deleted."));
  assert.equal(await page.locator("dialog[open]").count(), 0);
  assert.ok(!(await page.locator("tbody").innerText()).includes("draft the release notes"));
  await page.waitForFunction(() => document.activeElement?.tagName === "TABLE");
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "forget_item").map((c) => Object.keys(c.args)));
  assert.deepEqual(calls, [["eventId"]]);
  await page.context().close();
});

await test("coaching Home: finished and could be, the rule, uncertain left out, top kinds with a next step", async () => {
  const page = await open("coaching");
  const t = await page.locator("main").innerText();
  assert.match(t, /Tasks agents finished\s+33%\s+could be 67%/);
  assert.equal(await page.getByRole("img", { name: "Agents finished 33%, could be 67%" }).count(), 1);
  // Outcome first, then the measured counts on one line; how it is counted stays folded away until asked for.
  assert.match(t, /47% have an easy next step, most often to \s*3\s*Delegated\s*\.\s+5 of 15 analyzed tasks finished by agents · 5 could be · 5 need you\s+Not counted: 1 unsure\s/);
  assert.ok(!t.includes("A task counts as finished"), "the rule is folded away");
  await page.getByText("How AIQ counts").click();
  const how = await page.locator("details.how").innerText();
  assert.match(how, /A task counts as finished when it was analyzed as Delegated or higher and you sent no re-prompt correcting the agent\./);
  assert.match(how, /"Could be" adds the tasks of kinds whose next step would let agents finish them\./);
  assert.match(how, /Analyzed by your Copilot CLI/);
  // The weekly chart says what its two shades mean (dark = agents finished, light = the rest).
  assert.match(t, /Tasks each week\s+Finished by agents\s+Other tasks/);
  const rows = page.getByRole("list", { name: "Kinds of task with a next step" }).getByRole("listitem");
  assert.equal(await rows.count(), 2);
  const first = await rows.first().innerText();
  assert.match(first, /Writing tests\s+Keep an instructions file in the repo and point to it\s+→ \s*4\s*Orchestrated/);
  // The rung mix: 15 judged tasks, so shares show; the kinds on the highest rung reached are listed.
  const mix = await page.locator("section", { has: page.locator("h2#rg") }).innerText();
  assert.match(mix, /Delegated\s+40%\s+6 tasks/);
  // Shades alone can't tell five rungs apart: every swatch and bar segment also carries the rung number.
  assert.deepEqual(await page.locator(".mix-r i").allInnerTexts(), ["1", "2", "3", "4", "5"]);
  assert.deepEqual(await page.locator(".rmix span").allInnerTexts(), ["1", "2", "3"]);
  assert.match(await page.locator(".mix-kinds").innerText(), /On Delegated:\s+Writing tests · 6/);
  assert.ok(!(await page.locator("main").innerHTML()).includes("Give the agent <b>"), "analyze text is not on Home");
  // A week with fewer than 3 judged tasks says so instead of a share.
  assert.ok((await page.locator(".wk-col").first().getAttribute("aria-label")).includes("too few analyzed tasks to say"));
  await rows.first().getByRole("button").click();
  await page.waitForSelector("main h1:text('Writing tests')");
  assert.ok(page.url().endsWith("#kind/code_change/tests"));
  await page.context().close();
});

await test("progress Home: kinds that moved up or down beyond chance, counts behind them, too few said plainly, the habits line, no axe violations", async () => {
  for (const theme of ["light", "dark", "contrast"]) {
    const page = await open("progress", { theme: theme === "light" ? undefined : theme });
    const sec = page.locator("section", { has: page.locator("h2#pg") });
    const t = await sec.innerText();
    assert.match(t, /Is each kind of task moving up\?\s+1\s+of 4 kinds moved up a rung · 1 at a lower rung/);
    assert.match(t, /Last 30 days\s+The 30 before, when it moved\s+Where the next step gets you/);
    const rows = page.getByRole("list", { name: "Rung progress by kind of task" }).getByRole("button");
    assert.equal(await rows.count(), 4, "too-few kinds are one line, not rows");
    // Movers first in their pack; the row's name carries what the dots show.
    assert.equal(await rows.nth(0).getAttribute("aria-label"), "Writing tests, Delegated in the last 30 days, moved up from Directed, next step reaches Orchestrated, 5 tasks in the last 30 days, 5 before");
    assert.match(await rows.nth(0).innerText(), /Writing tests\s+↑ up/);
    // Its typical rung went from Assisted to Delegated, but only by chance: drawn where it is, no ring, no arrow.
    assert.equal(await rows.nth(1).getAttribute("aria-label"), "Building or adding a feature, Delegated in the last 30 days, same rung, next step reaches Orchestrated, 3 tasks in the last 30 days, 3 before");
    assert.equal(await rows.nth(2).getAttribute("aria-label"), "Fixing a bug, test or build error, Assisted in the last 30 days, same rung, 3 tasks in the last 30 days, 3 before");
    assert.match(await rows.nth(3).innerText(), /Writing a spec or PRD\s+↓ down/);
    // Habit changes are one line under the map; the habits themselves live in Habits and tips.
    assert.match(t, /1 habit is growing: the steps that move a kind of task up\. See them in Habits and tips/);
    assert.match(t, /1 more kind of task: too few to say if it moved\. Each needs at least 3 analyzed tasks in both halves\. Show/);
    await page.getByRole("button", { name: "Show", exact: true }).click();
    assert.equal(await page.getByRole("list", { name: "Kinds of task with too few tasks to say" }).getByRole("button").count(), 1);
    const v = await axe(page);
    assert.deepEqual(v, [], v.join("; "));
    assert.deepEqual(page.errors, []);
    if (shots) await page.screenshot({ path: join(shots, `progress-home-${theme}.png`), fullPage: true });
    if (theme === "light") {
      await rows.first().click();
      await page.waitForSelector("main h1:text('Writing tests')");
      assert.ok(page.url().endsWith("#kind/code_change/tests"));
    }
    await page.context().close();
  }
  // Nothing moved yet, and no kinds: the empty wording, never a guessed trend.
  const same = await open("coaching");
  // Nothing has a reading in both halves: no headline number, kinds with a next step still on the ladder.
  const st = await same.locator("section", { has: same.locator("h2#pg") }).innerText();
  assert.doesNotMatch(st, /moved up a rung/);
  assert.match(st, /2 more kinds of task: too few to say if they moved/);
  await same.context().close();
  const none = await open("coaching", { edit: (s) => ((s.coaching.progress = []), (s.coaching.kinds = [])) });
  assert.match(await none.locator("main").innerText(), /Progress shows once AIQ knows the kind of your tasks from the last 60 days\./);
  await none.context().close();
});

await test("Milestones: steps that held, newest first, the biggest step marked, the Home line, the empty state, no axe violations", async () => {
  for (const theme of ["light", "dark", "contrast"]) {
    const page = await open("tour", { theme: theme === "light" ? undefined : theme, hash: "#milestones" });
    assert.equal(await page.locator("main h1").first().textContent(), "Milestones");
    const t = await page.locator("main").innerText();
    assert.match(t, /\d kinds? of task reached Delegated: handed to the agent as a whole outcome\./);
    assert.match(t, /Before \d+ \w+, none had\./);
    // A move counts once it has held MOVE_HOLD_DAYS (review P): the tour's older Comparing options move has; Writing
    // tests' 9-day-old move has not yet.
    assert.match(t, /Comparing options moved up to Directed\s*(New\s*)?Biggest step/);
    assert.doesNotMatch(t, /Writing tests moved up/);
    // ...it shows at once as moving up, with the days it still needs (Imran 2026-12-11).
    assert.match(t, /Moving up\s*Writing tests is moving up to Delegated from Directed\. A milestone if it holds 3 more days\./);
    assert.equal(await page.getByRole("img", { name: "Held 7 of 10 days" }).count(), 1);
    assert.match(t, /3 tasks within 30 days went to the agent as a whole outcome, with done criteria\./);
    assert.doesNotMatch(t, /badge|streak|score|judge/i, "informational, never a prize; analysis, never judging");
    // One entry per kind for its highest rung: Directed folds into the Delegated entry's way here.
    assert.equal(await page.getByText("Writing tests reached Directed", { exact: true }).count(), 0);
    const v = await axe(page);
    assert.deepEqual(v, [], v.join("; "));
    assert.deepEqual(page.errors, []);
    if (shots) await page.screenshot({ path: join(shots, `milestones-${theme}.png`), fullPage: true });
    if (theme === "light") {
      await page.getByRole("button", { name: "Writing tests reached Delegated" }).click();
      await page.waitForSelector("main h1:text('Writing tests')");
      assert.ok(page.url().endsWith("#kind/code_change/tests"));
      // A milestone whose kind has no task in the last 30 days opens its kind, not "not found" (review P, P-61).
      await page.locator("nav.side").getByRole("link", { name: /^Milestones/ }).click();
      await page.waitForSelector("main h1:text('Milestones')");
      await page.getByRole("button", { name: "Comparing options moved up to Directed" }).click();
      await page.waitForSelector("main h1:text('Comparing options')");
      const old = await page.locator("main").innerText();
      assert.doesNotMatch(old, /not found/);
      assert.match(old, /No tasks of this kind in the last 30 days, so there is nothing current to show\. Its 2 milestones stay on the Milestones page\./);
      await page.getByRole("button", { name: "Back to Milestones" }).click();
      await page.waitForSelector("main h1:text('Milestones')");
    }
    await page.context().close();
  }
  // Home: one line under the ladder map, the latest milestone, a way to all of them.
  const home = await open("tour");
  const line = home.locator("p.ms-home");
  assert.match(await line.innerText(), /^\d\s*Moving up: Writing tests to Delegated\. A milestone if it holds 3 more days\.\s*See all \d+ milestones$/);
  await line.getByRole("button").click();
  await home.waitForSelector("main h1:text('Milestones')");
  await home.context().close();
  // Before the first: the closest ones with how far along, never an empty promise.
  for (const theme of ["light", "dark"]) {
    const near = await open("coaching", { theme: theme === "light" ? undefined : theme, hash: "#milestones", edit: (s) => (s.coaching.milestones = []) });
    const nt = await near.locator("main").innerText();
    assert.match(nt, /Your first milestone is close\./);
    assert.match(nt, /A milestone comes when 3 tasks of one kind reach a higher rung within 30 days\. Here is where you stand\./);
    assert.equal(await near.getByRole("list", { name: "Closest milestones" }).getByRole("img", { name: /of 3 tasks/ }).count(), 1);
    assert.deepEqual(await axe(near), []);
    if (shots) await near.screenshot({ path: join(shots, `milestones-near-${theme}.png`), fullPage: true });
    await near.context().close();
  }
  const none = await open("full", { hash: "#milestones" });
  assert.match(await none.locator("main").innerText(), /No milestones yet\./);
  assert.equal(await none.locator("p.ms-home").count(), 0);
  await none.context().close();
});

await test("Found for you: a skill with its steps and draft, lines to copy, an own best example, the empty state, no axe violations", async () => {
  for (const theme of ["light", "dark", "contrast"]) {
    const page = await open("found", { theme: theme === "light" ? undefined : theme, hash: "#found" });
    assert.equal(await page.locator("main h1").first().textContent(), "Found for you");
    const t = await page.locator("main").innerText();
    assert.match(t, /Recently, AIQ noticed things in your own sessions from the last 60 days/);
    assert.match(t, /A skill is steps you repeat, written down once\./);
    assert.match(t, /You did this in 6 sessions, on 6 different days\./);
    assert.match(t, /You said this 5 times, on 5 days/i, "an eyebrow, upper case on screen");
    assert.match(t, /Use Edge, not the browser in VS Code\./);
    assert.doesNotMatch(t, /Always:/, "the person's words, as they said them");
    assert.match(t, /A check that kept failing in shop-api, on 6 days/i, "a check line names its repo");
    assert.match(t, /Run `dotnet test` after each change, not only at the end\./);
    assert.match(t, /Add to the instructions file in shop-api/);
    assert.doesNotMatch(t, /commit without waiting/, "a next step is a skill's end, not a line");
    assert.match(t, /1 of your 4 tasks of this kind went well in one go\./);
    assert.doesNotMatch(t, /judge|watch|monitor|track/i, "analysis words, no surveillance words");
    const flow = page.getByRole("list", { name: "The steps, in their usual order" });
    assert.equal(await flow.locator("li").first().innerText(), "Look around the code");
    assert.equal(await flow.locator("li.you").count(), 1, "the step the person typed stands apart");
    const v = await axe(page);
    assert.deepEqual(v, [], v.join("; "));
    assert.deepEqual(page.errors, []);
    if (shots) await page.screenshot({ path: join(shots, `found-${theme}.png`), fullPage: true });
    if (theme === "light") {
      await page.getByRole("button", { name: "See the draft skill" }).click();
      const d = page.getByRole("dialog");
      assert.match(await d.innerText(), /AIQ doesn't save it for you\./);
      const draft = await d.locator("pre").innerText();
      assert.match(draft, /^---\nname: making-a-change-in-shop-api\n/);
      assert.match(draft, /`dotnet test` failed in 6 of 6 sessions\./);
      assert.doesNotMatch(draft, /Make the change|Look around first/, "no generic step");
      assert.deepEqual(await axe(page), []);
      if (shots) await page.screenshot({ path: join(shots, `found-draft-${theme}.png`) });
      await d.getByRole("button", { name: "Close" }).click();
      await page.getByRole("button", { name: "Show the prompt" }).click();
      assert.match(await page.locator("main").innerText(), /Add a coupon field to checkout\./);
      await page.getByRole("button", { name: "Open the task" }).click();
      await page.waitForSelector("main h1");
      assert.ok(page.url().includes("#task/"), page.url());
    }
    await page.context().close();
  }
  const none = await open("full", { hash: "#found" });
  assert.match(await none.locator("main").innerText(), /Nothing to save yet\./);
  assert.deepEqual(await axe(none), []);
  await none.context().close();
});

await test("Found for you: Not useful hides a find, Undo and Show again bring it back, the hide is stored", async () => {
  const page = await open("found", { hash: "#found" });
  const lines = () => page.locator("section[aria-labelledby=fd-lines] .fd-line");
  assert.equal(await lines().count(), 2);
  await page.getByRole("button", { name: 'Not useful: hide the line "Use Edge, not the browser in VS Code."' }).click();
  await page.waitForFunction(() => document.querySelectorAll(".fd-line").length === 1);
  const status = page.locator(".fd-hidden-now");
  assert.match(await status.innerText(), /Hidden: Use Edge, not the browser in VS Code\. It stays hidden on all your computers\./);
  assert.equal(await page.evaluate(() => document.activeElement?.textContent), "Undo", "focus moves to Undo, not lost");
  const calls = () => page.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "guidance_flag").map((c) => c.args));
  assert.deepEqual((await calls())[0], { job: "found", taskType: "line", moveId: "use edge, not the browser in vs code", action: "flag", reason: "not_useful" });
  assert.deepEqual(await axe(page), []);
  if (shots) await page.screenshot({ path: join(shots, "found-hidden-light.png"), fullPage: true });
  await page.getByRole("button", { name: "Undo" }).click();
  await page.waitForFunction(() => document.querySelectorAll(".fd-line").length === 2);
  assert.equal(await status.count(), 0);
  assert.equal((await calls())[1].action, "undo");
  // Hide the skill, leave the page and come back: it stays out, listed under Hidden by you, until Show again.
  await page.getByRole("button", { name: /^Not useful: hide Making a change/ }).click();
  await page.waitForFunction(() => !document.querySelector("section[aria-labelledby=fd-skills]"));
  await page.getByRole("button", { name: "OK" }).click();
  await page.locator("nav").getByText("Home", { exact: true }).click();
  await page.waitForFunction(() => document.querySelector("main h1")?.textContent !== "Found for you");
  await page.locator("nav").getByText("Found for you", { exact: true }).click();
  await page.waitForFunction(() => document.querySelector("main h1")?.textContent === "Found for you");
  assert.equal(await page.locator("section[aria-labelledby=fd-skills]").count(), 0);
  await page.getByRole("button", { name: "Hidden by you (1)" }).click();
  assert.deepEqual(await axe(page), []);
  await page.getByRole("button", { name: "Show again" }).click();
  await page.waitForSelector("section[aria-labelledby=fd-skills]");
  assert.equal(await page.locator("section[aria-labelledby=fd-hidden]").count(), 0);
  assert.deepEqual(page.errors, []);
  await page.context().close();
});

await test("kind of task: the pack's step, copy starter, analyze words as text, This doesn't fit with a reason, Undo", async () => {
  const page = await open("coaching", { hash: "#kind/code_change/tests" });
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"], { origin: base });
  const t = await page.locator("main").innerText();
  assert.match(t, /Next step: Keep an instructions file in the repo and point to it/);
  assert.match(t, /1 task AIQ isn't sure about is left out of this\./);
  assert.match(t, /For your last task\s+Give the agent <b>a brief<\/b>\./, "model text rendered literally");
  assert.equal(await page.locator("main b:text('a brief')").count(), 0);
  const starter = await page.locator("pre.starter").innerText();
  assert.ok(starter.length > 0 && /</.test(starter), "starter has placeholders");
  await page.getByRole("button", { name: "Copy starter" }).click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.startsWith("Starter copied."));
  await page.getByRole("button", { name: "This doesn't fit" }).click();
  const stop = page.getByRole("button", { name: "Stop suggesting it" });
  assert.equal(await stop.isDisabled(), true, "a reason is required");
  await page.getByLabel("The step isn't useful for this work").check();
  await stop.click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.startsWith("AIQ won't suggest this step for Writing tests"));
  await page.waitForSelector(`main h2:text("You said this step doesn't fit")`);
  await page.getByRole("button", { name: "Undo" }).click();
  await page.waitForSelector("main h2:text('Next step: Keep an instructions file in the repo and point to it')");
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "guidance_flag").map((c) => c.args));
  assert.deepEqual(calls, [
    { job: "code_change", taskType: "tests", moveId: "written_brief", action: "flag", reason: "not_useful" },
    { job: "code_change", taskType: "tests", moveId: "written_brief", action: "undo", reason: null },
  ]);
  // Other states say why there is no step; an unknown kind has a way back.
  const fix = await open("coaching", { hash: "#kind/code_change/fix_bug" });
  assert.match(await fix.locator("main").innerText(), /This is the right rung for this task\./);
  assert.equal(await fix.getByRole("button", { name: "This doesn't fit" }).count(), 0);
  await fix.context().close();
  const few = await open("coaching", { hash: "#kind/code_change/refactor" });
  assert.match(await few.locator("main").innerText(), /AIQ isn't sure yet/);
  await few.context().close();
  const none = await open("coaching", { hash: "#kind/code_change/deps" });
  assert.match(await none.locator("main").innerText(), /Kind of task not found[\s\S]*Back to Tasks/);
  await none.context().close();
  await page.context().close();
});

await test("kind of task: a step flagged for this kind is skipped, the next one shows, and the flagged one keeps its Undo (review T)", async () => {
  const skipped = { move_id: "split_and_check", habit: "Give each separate part to a sub-agent, with a check between parts", why: "w", try_this: "t", starter: "s" };
  const page = await open("coaching", {
    hash: "#kind/code_change/tests",
    edit: (s) => (s.coaching.kinds.find((k) => k.job === "code_change" && k.task_type === "tests").flagged = [skipped]),
  });
  const t = await page.locator("main").innerText();
  assert.match(t, /Next step: Keep an instructions file in the repo and point to it/, "the kind still has a step");
  assert.match(t, /You said “Give each separate part to a sub-agent, with a check between parts” doesn't fit Writing tests, so AIQ suggests the next step instead\./);
  assert.deepEqual(await axe(page), []);
  await page.getByRole("button", { name: "Undo" }).click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.startsWith("The step for Writing tests is back."));
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "guidance_flag").map((c) => c.args));
  assert.deepEqual(calls, [{ job: "code_change", taskType: "tests", moveId: "split_and_check", action: "undo", reason: null }]);
  assert.doesNotMatch(await page.locator("main").innerText(), /doesn't fit Writing tests/);
  await page.context().close();
});

await test("analysis: a tool failing task after task says so on every page, with nothing to press (review T)", async () => {
  for (const theme of ["light", "dark"]) {
    const page = await open("coaching", {
      theme,
      hash: "#home",
      edit: (s) => {
        s.home.analysis.state = "blocked";
        s.home.analysis.waiting = 12;
        s.home.analysis.blocked = { tool: "copilot-cli", why: "failing", since_ms: s.now_ms - 2 * 3600000 };
      },
    });
    const b = page.getByTestId("analysis-blocked");
    const text = await b.innerText();
    assert.match(text, /Copilot CLI keeps failing, so AIQ paused analysis\./);
    assert.match(text, /12 tasks wait\. This often means a usage limit\. AIQ tries one task an hour and catches up by itself, and the waiting tasks keep their tries\./);
    assert.equal(await b.getByRole("button").count(), 0, "nothing for the person to do");
    assert.deepEqual(await axe(page), [], theme);
    await page.context().close();
  }
});

await test("analysis: a tool failing for days says how long, not a usage limit (2026-12-02, a Devbox failing 22 days)", async () => {
  const page = await open("coaching", {
    hash: "#home",
    edit: (s) => {
      s.home.analysis.state = "blocked";
      s.home.analysis.waiting = 5;
      s.home.analysis.blocked = { tool: "copilot-cli", why: "failing", since_ms: s.now_ms - 22 * 86400000 - 3600000 };
    },
  });
  const text = await page.getByTestId("analysis-blocked").innerText();
  assert.match(text, /5 tasks wait\. It has kept failing for 22 days\. AIQ tries one task an hour/);
  assert.doesNotMatch(text, /usage limit/);
  await page.context().close();
});

await test("sync: a computer that just joined says its history is still arriving, on Home and in Settings", async () => {
  for (const theme of ["light", "dark"]) {
    const peer = (s, id, name, done, left) => ({ id, name, version: "0.1.74", state: "ok", detail: null, last_ms: s.now_ms, rows: 10, files_done: done, files_left: left });
    const edit = (s) => {
      s.sync = { id: "a1", name: "NEW-DEVBOX", setting: "on", offer: null, via: "LAPTOP", pending: 0, utc_ms: s.now_ms, errors: [],
        peers: [peer(s, "b2", "LAPTOP", 412, 526), peer(s, "c3", "DEVBOX-1", 0, 1424)] };
    };
    let page = await open("full", { theme, hash: "#home", edit });
    const card = page.getByTestId("sync-catchup");
    assert.match(await card.innerText(), /Bringing in your work from LAPTOP and DEVBOX-1[\s\S]*412 of 2,362 files[\s\S]*Nothing to do/);
    assert.equal(await card.getByRole("progressbar").getAttribute("aria-label"), "412 of 2,362 files");
    assert.deepEqual(await axe(page), [], theme);
    await page.context().close();
    page = await open("full", { theme, hash: "#settings", edit });
    assert.match(await page.locator("main").innerText(), /Bringing in its work · 412 of 938 files/);
    await page.context().close();
  }
  // Once every file is in, the card goes and the computer reads "In sync".
  const page = await open("full", { hash: "#home", edit: (s) => {
    s.sync = { id: "a1", name: "NEW-DEVBOX", setting: "on", offer: null, via: null, pending: 0, utc_ms: s.now_ms, errors: [],
      peers: [{ id: "b2", name: "LAPTOP", version: "0.1.74", state: "ok", detail: null, last_ms: s.now_ms, rows: 10, files_done: 938, files_left: 0 }] };
  } });
  assert.equal(await page.getByTestId("sync-catchup").count(), 0);
  await page.context().close();
});

await test("Tasks opens on kinds of task: rung today, could be, a week, the 30-day move; a row opens the kind (item 4)", async () => {
  const page = await open("progress", { hash: "#tasks" });
  assert.equal(await page.getByRole("button", { name: "Kinds", exact: true }).getAttribute("aria-pressed"), "true", "Kinds is the default");
  const table = page.getByRole("table", { name: "Kinds of task" });
  const rows = table.locator("tbody tr");
  assert.equal(await rows.count(), 5);
  const t = await table.innerText();
  assert.match(t, /Writing tests[\s\S]*Code a change[\s\S]*↑ up from Directed/);
  assert.match(t, /Writing a spec or PRD[\s\S]*↓ down from Delegated/);
  assert.match(t, /Fixing a bug, test or build error[\s\S]*– same rung/);
  assert.match(t, /Refactoring or cleaning up[\s\S]*Too few tasks to say/);
  assert.match(await page.locator("main header.head").innerText(), /Kinds\s+All tasks\s+Day/);
  assert.equal(await page.locator("table[aria-label=Tasks]").count(), 0, "the task list waits under All tasks");
  assert.deepEqual(await axe(page), []);
  await rows.first().click();
  await page.waitForFunction(() => location.hash.startsWith("#kind/"));
  await page.context().close();

  const c = await open("coaching", { hash: "#tasks" });
  const ct = await c.getByRole("table", { name: "Kinds of task" }).innerText();
  for (const k of ["Writing tests", "Writing a spec or PRD", "Fixing a bug, test or build error", "Right rung", "Refactoring or cleaning up", "Too few tasks yet"]) assert.ok(ct.includes(k), k);
  assert.equal(await c.getByRole("list", { name: "Kinds of task" }).count(), 0, "no second kinds list below");
  // The chosen view sits directly under the switch.
  const afterHeader = () => c.evaluate(() => {
    const n = document.querySelector("main header.head")?.nextElementSibling;
    return n ? (n.matches(".tablewrap") ? n.querySelector("table")?.getAttribute("aria-label") : n.querySelector("#dayhd") ? "day" : n.outerHTML.slice(0, 80)) : "none";
  });
  assert.equal(await afterHeader(), "Kinds of task");
  await c.getByRole("button", { name: "All tasks", exact: true }).click();
  assert.equal(await afterHeader(), "Tasks");
  assert.match(await c.locator("tbody").innerText(), /Code a change · Writing tests/);
  await c.getByRole("button", { name: "Day", exact: true }).click();
  assert.equal(await afterHeader(), "day");
  assert.ok((await c.locator("#dayhd").boundingBox()).y < 800, "Day view starts on screen");
  await c.context().close();

  // No kinds yet: no Kinds button, the list first.
  const f = await open("full", { hash: "#tasks" });
  assert.equal(await f.getByRole("button", { name: "Kinds", exact: true }).count(), 0);
  assert.equal(await f.locator("table[aria-label=Tasks]").count(), 1);
  await f.context().close();
});

await test("Habits grouped by the rung they help you reach, with an adopted bar; a habit two jobs share is one line; tips name their rung and fold with what happened after (item 6, option B)", async () => {
  const page = await open("coaching", { hash: "#tips" });
  const t = await page.locator("main").innerText();
  // One section per rung a habit helps you reach, lowest first, each with what the rung means and how many are adopted.
  const heads = await page.locator("main h2").allInnerTexts();
  assert.deepEqual(heads.map((h) => h.replace(/\s+/g, " ").trim()), ["2 Directed habits 4", "3 Delegated habits 5", "4 Orchestrated habits 4", "Tip history"]);
  assert.match(t, /Directed habits[\s\S]*?4 of 4 adopted\s+You give the agent a clear goal/);
  assert.match(t, /Orchestrated habits[\s\S]*?0 of 4 adopted/);
  const adopted = await page.getByRole("list", { name: "Delegated habits" }).innerText();
  assert.match(adopted, /Hand over the whole task and list what done looks like\s+Code a change · Adopted[\s\S]*?Seen in 6 of 6 tasks/);
  const notYet = await page.getByRole("list", { name: "Orchestrated habits" }).innerText();
  assert.match(notYet, /Keep an instructions file in the repo and point to it\s+Code a change, Write a spec or doc · Not yet[\s\S]*?Seen in 0 of 9 tasks/, "one line for both jobs, counts added");
  assert.equal(await page.locator(".banner.info").count(), 0, "no banners repeating the rows");
  assert.match(adopted, /Adopted \w{3} \d+ \w{3}/, "a recent move shows its date on the row");
  // Tip history: what happened after each next-step tip.
  const tips = await page.getByRole("table", { name: "Tip history" }).innerText();
  assert.match(tips, /2\s*Directed\s+This looks like a kind of task you repeat\.\s+Try this: Check the diff or run the tests before using the result\.[\s\S]*Did it in 3 of the next 3 tasks/);
  assert.match(tips, /3\s*Delegated\s+This looks like a kind of task you repeat\.\s+Try this: Ask for the whole draft with what done means\.[\s\S]*Did it in 0 of the next 3 tasks/);
  assert.deepEqual(await axe(page), []);
  // Stop tips like this goes through the core.
  await page.getByRole("button", { name: "Stop tips like this" }).first().click();
  await page.waitForFunction(() => window.__AIQ_FIXTURE__.calls.some((c) => c.cmd === "tip_off"));
  const call = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.find((c) => c.cmd === "tip_off").args);
  assert.deepEqual(call, { tipId: "next_rung.check_code" });
  assert.ok(!t.includes("Includes tasks AIQ imported"), "no imported tasks in this fixture");
  await page.context().close();

  // A tip shown twice is one row; a tip with no habit says so.
  const full = await open("full", { hash: "#tips" });
  const ft = await full.getByRole("table", { name: "Tip history" }).innerText();
  assert.equal(await full.locator("table[aria-label='Tip history'] tbody tr").count(), 1);
  assert.match(ft, /Shown 2 times[\s\S]*×2[\s\S]*You opened it[\s\S]*Copilot CLI, Claude Code[\s\S]*No habit to follow/);
  await full.context().close();

  const imp = await open("coaching", { hash: "#tips", edit: (s) => (s.coaching.habits_imported = true) });
  assert.match(await imp.locator("main").innerText(), /Includes tasks AIQ imported from your history\./);
  await imp.context().close();
  const lapse = await open("coaching", {
    hash: "#tips",
    edit: (s) => {
      s.coaching.habits = [{ ...s.coaching.habits[0], state: "tried", moved_to: "tried", moved_ms: s.now_ms - 86_400_000, moved_back: true, seen: 1, eligible: 4 }];
    },
  });
  const lt = await lapse.getByRole("list", { name: "Directed habits" }).innerText();
  assert.match(lt, /Trying · Back to trying since \w{3} \d+ \w{3}[\s\S]*Seen in 1 of 4 tasks/);
  await lapse.context().close();
  const empty = await open("empty", { hash: "#tips" });
  assert.match(await empty.locator("main").innerText(), /No habits to show yet\./);
  await empty.context().close();
});

await test("Kind page: Moving up? draws each analyzed task's rung, says the 30-day move, names every dot for screen readers (item 9)", async () => {
  const page = await open("progress", { hash: "#kind/code_change/tests" });
  const card = page.locator("section", { has: page.locator("#km") });
  assert.match(await card.innerText(), /Moved up\s*Directed → Delegated, last 30 days against the 30 before\./);
  const label = await page.getByRole("img", { name: /Rung of each analyzed task/ }).getAttribute("aria-label");
  const dots = await page.locator(".km-dot").count();
  assert.equal(label.split(";").length, dots, "every dot is named in the label");
  // Both halves the move compares are drawn (it drew only the 30-day window): the earlier half sits left of the split.
  assert.ok(dots >= 11, `${dots} dots: 5 earlier, 5 recent and 1 Uncertain`);
  assert.equal(await card.locator(".km-split").count(), 1, "the split between the halves");
  assert.match(await card.locator(".km-x").innerText(), /30 days ago/);
  const lefts = await card.locator(".km-dot").evaluateAll((ds) => ds.map((d) => parseFloat(d.style.left)));
  assert.equal(lefts.filter((l) => l < 50).length, 5, "the earlier half's 5 tasks");
  assert.deepEqual(await axe(page), []);
  await page.context().close();
  const c = await open("coaching", { hash: "#kind/code_change/tests" });
  assert.match(await c.locator("section", { has: c.locator("#km") }).innerText(), /Too few tasks to say/);
  assert.equal(await c.locator(".km-dot.unsure").count(), 1, "the Uncertain task is a hollow dot");
  assert.equal(await c.locator(".km-could").count(), 1, "dashed line where the kind could reach");
  await c.context().close();
});

await test("Settings: next-step tips auto/on/off, AIQ's self-check stop with Turn back on, a switch per tip", async () => {
  const page = await open("coaching", { hash: "#settings" });
  assert.equal(await page.getByLabel(/On, unless AIQ's guesses are often wrong/).isChecked(), true);
  await page.getByLabel("Off", { exact: true }).check();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Next-step tips: off.");
  // Every next-step tip has its own switch, by job; one turned off earlier shows unchecked. A habit on a step on
  // hold (Factory, Imran 2026-12-08) is never coached, so it has no switch: 28 habits, 27 switches.
  await page.getByText("Choose which next-step tips AIQ may show").click();
  const tips = page.getByRole("group", { name: "Next-step tips AIQ may show" });
  const checks = tips.getByRole("checkbox");
  assert.equal(await checks.count(), 27);
  assert.equal(await tips.getByLabel(/Save a task you repeat/).count(), 0);
  assert.equal(await tips.getByRole("group", { name: "Run or ship it" }).getByRole("checkbox").count(), 6);
  const agentChecks = tips.getByLabel("Put the test command in your instructions file");
  assert.equal(await agentChecks.isChecked(), false);
  await agentChecks.check();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.endsWith("tip turned back on."));
  const docBrief = tips.getByRole("group", { name: "Write a spec or doc" }).getByLabel("Name the reader, and give an example doc to copy");
  await docBrief.uncheck();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent?.endsWith("tip turned off."));
  assert.equal(await docBrief.isChecked(), false);
  assert.equal(await page.getByRole("list", { name: "Tips you turned off" }).count(), 0, "next-step tips are not listed twice");
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => ["set_setting", "tip_on", "tip_off"].includes(c.cmd)).map((c) => [c.cmd, c.args]));
  assert.deepEqual(calls, [
    ["set_setting", { key: "next_rung_tips", value: "off" }],
    ["tip_on", { tipId: "next_rung.agent_checks" }],
    ["tip_off", { tipId: "next_rung.brief_doc" }],
  ]);
  assert.deepEqual(await axe(page), []);
  await page.context().close();
  const stopped = await open("coaching", {
    hash: "#settings",
    edit: (s) => Object.assign(s.settings, { guess_checked: 10, guess_right: 7, guess_auto_off: true, next_rung_on: false }),
  });
  assert.match(await stopped.locator("main").innerText(), /AIQ guessed the kind of task right 7 of 10 times, so it stopped these tips\./);
  await stopped.getByRole("button", { name: "Turn back on" }).first().click();
  await stopped.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Next-step tips are back on.");
  assert.deepEqual(await axe(stopped), []);
  await stopped.context().close();
});

await test("Accuracy pause (K6b): Home and Settings say why, Keep showing and Let AIQ decide go through the core", async () => {
  const paused = (s) => {
    s.settings.accuracy_paused = [
      { scope: "run_ship", label: "Run or ship it", agreed: 6, checked: 10, kept_on: false },
      { scope: "code_change/fix_bug", label: "Code a change: Fixing a bug", agreed: 4, checked: 6, kept_on: true },
      { scope: "ask_research/find", label: "Ask or research: Looking up a fact", agreed: 4, checked: 9, kept_on: false },
    ];
  };
  const home = await open("coaching", { edit: paused });
  const ht = await home.locator("main").innerText();
  assert.match(ht, /Run or ship it: AIQ paused these next-step tips\. A second model agreed with AIQ's analysis only 6 of 10 times, under 8 in 10\./);
  assert.match(ht, /Code a change: Fixing a bug: next-step tips stay on because you chose to keep them/);
  // A paused job comes back after a check the person runs; a paused Kind is read again by AIQ each week (K17).
  assert.match(ht, /6 of 10 times, under 8 in 10\. They come back by themselves when a later accuracy check clears the bar\./);
  assert.match(ht, /4 of 9 times, under 8 in 10\. AIQ reads some of these tasks again each week, and the tips come back by themselves when a check clears the bar\./);
  await home.getByRole("button", { name: "Keep showing" }).first().click();
  await home.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Run or ship it: next-step tips kept on.");
  assert.deepEqual(await axe(home), []);
  await home.context().close();
  const st = await open("coaching", { hash: "#settings", edit: paused });
  await st.getByRole("button", { name: "Let AIQ decide" }).click();
  await st.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Code a change: Fixing a bug: AIQ decides again.");
  const calls = await st.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "set_setting").map((c) => c.args));
  assert.deepEqual(calls, [{ key: "keep_on.code_change/fix_bug", value: "auto" }]);
  assert.deepEqual(await axe(st), []);
  await st.context().close();
  // "Always on" ignores pauses, so nothing is shown; with none paused Settings says the rule exists.
  const on = await open("coaching", { hash: "#settings", edit: (s) => (paused(s), (s.settings.next_rung_tips = "on")) });
  assert.equal(await on.getByRole("button", { name: "Keep showing" }).count(), 0);
  await on.context().close();
  const none = await open("coaching", { hash: "#settings" });
  assert.match(await none.locator("main").innerText(), /AIQ also pauses the tips for a job or kind of task by itself/);
  await none.context().close();
});

await test("auto-update: the titlebar marker, one-press Update now, Go back, the Settings switch (design auto-update U5, U5h)", async () => {
  const none = await open("full");
  assert.equal(await none.getByTestId("update-line").count(), 0, "nothing waiting: no line");
  assert.equal(await none.getByTestId("update-chip").count(), 0, "nothing waiting: no marker");
  // Home asks the shell on open (10-minute bar) and hourly whether a check is due, so a new release shows soon (U5c).
  await none.waitForFunction(() => window.__AIQ_FIXTURE__.calls.some((c) => c.cmd === "run_update" && c.args.action === "check_on_open"));
  await none.context().close();
  const waiting = (s) => Object.assign(s.update, { note: "waiting", available: "v0.2.0", blocked: "AIQ home is open" });
  const upd = (p) => p.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "run_update" && !c.args.action.startsWith("check_")).map((c) => c.args));
  // A waiting update: a marker in the titlebar on every page, not a banner in the page; one press installs.
  for (const hash of ["", "#tasks", "#settings"]) {
    const p = await open("full", { hash, edit: waiting, width: 800 });
    assert.equal(await p.getByTestId("update-chip").innerText(), "Update to 0.2.0", `marker on ${hash || "#home"}, narrow window`);
    assert.equal(await p.getByTestId("update-line").count(), 0, "no Home banner for a waiting update");
    await p.context().close();
  }
  // The same ready update beside the version, bottom left (Imran 2026-11-05, option B): a small box replaces the
  // version line on every page ("AIQ x.y.z is ready", "You have", Update); one press installs. Nothing waiting: the plain link (checked below).
  for (const hash of ["", "#tasks", "#settings"]) {
    const p = await open("full", { hash, edit: waiting });
    const nav = p.locator("nav .foot");
    assert.match(await nav.getByTestId("update-ready").innerText(), /^AIQ 0\.2\.0 is ready\s+You have 0\.1\.0\s+Update\s+Or it installs after 10 min in the background$/, `bottom-left notice on ${hash || "#home"}`);
    assert.equal(await nav.getByRole("button", { name: "Check for updates" }).count(), 0, "the ready button replaces the link");
    await p.context().close();
  }
  const side = await open("full", { edit: waiting });
  await side.locator("nav").getByRole("button", { name: "Update", exact: true }).click();
  await side.waitForFunction(() => window.__AIQ_FIXTURE__.calls.some((c) => c.cmd === "run_update" && c.args.action === "install"));
  assert.deepEqual(await upd(side), [{ action: "install" }]);
  await side.context().close();
  for (const theme of ["light", "dark"]) {
    const p = await open("full", { theme, edit: waiting });
    assert.deepEqual(await axe(p), [], `ready box contrast, ${theme}`);
    if (shots) await p.locator("nav.side").screenshot({ path: join(shots, `update-ready-${theme}.png`) });
    await p.context().close();
  }
  const home = await open("full", { edit: waiting });
  assert.match(await home.getByTestId("update-chip").getAttribute("title"), /installs by itself when AIQ home has been in the background for 10 minutes, or when you close it\. Last try waited: AIQ home is open\./);
  await home.getByTestId("update-chip").click();
  await home.waitForFunction(() => document.querySelector("[data-testid=update-chip]")?.textContent === "Installing AIQ 0.2.0. AIQ home closes and opens again.");
  assert.deepEqual(await upd(home), [{ action: "install" }]);
  assert.deepEqual(await axe(home), []);
  await home.context().close();
  // Away install (design U5n; laptop 2026-11-08: Home open for hours, 0.1.19 to 0.1.21 downloaded, none
  // installed): 10 minutes in the background, Home asks the shell to install; not while the person is in it,
  // and never under Ask first, where the box says nothing about installing by itself.
  const background = (p, out) =>
    p.evaluate((o) => {
      document.hasFocus = () => !o;
      window.dispatchEvent(new Event(o ? "blur" : "focus"));
    }, out);
  const aways = (p) => p.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "run_update" && c.args.action === "install_if_away").length);
  const left = await open("full", { edit: waiting, clock: true });
  await background(left, false);
  await left.clock.runFor(30 * 60_000);
  assert.equal(await aways(left), 0, "in the window: no away install");
  await background(left, true);
  await left.clock.runFor(9 * 60_000);
  assert.equal(await aways(left), 0, "9 minutes away: not yet");
  const minuteAsks = (p) =>
    p.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "run_update" && ["check_if_due", "install_if_away"].includes(c.args.action)).length);
  const beforeDue = await minuteAsks(left);
  await left.clock.runFor(2 * 60_000);
  assert.ok((await aways(left)) >= 1, "10 minutes away: Home asks for the install");
  // One ask a minute (DC-045, laptop 2026-11-09 02:52:28Z): the install replaces that minute's check, never both.
  assert.equal((await minuteAsks(left)) - beforeDue, 2, "two minutes: two update asks, not a check and an install each");
  const asked = await aways(left);
  await background(left, false);
  await left.clock.runFor(30 * 60_000);
  assert.equal(await aways(left), asked, "back in the window: no more asks");
  await left.context().close();
  const ask = await open("full", { edit: (s) => (waiting(s), (s.update.mode = "ask")), clock: true });
  assert.equal(await ask.locator("nav .foot").getByTestId("update-when").count(), 0, "Ask first: no line about installing by itself");
  await background(ask, true);
  await ask.clock.runFor(30 * 60_000);
  assert.equal(await aways(ask), 0, "Ask first: never installs by itself");
  await ask.context().close();
  // A newer release while one waits (laptop 2026-11-05: 0.1.8 waited from 18:58Z; 0.1.9 at 20:32Z never showed):
  // Home's timed check still runs, the newer download replaces the waiting one, and the box names it.
  const newer = await open("full", { edit: (s) => Object.assign(s.update, { note: "waiting", available: "v0.1.8", latest: "v0.1.8", blocked: "AIQ home is open" }) });
  const box = newer.locator("nav .foot").getByTestId("update-ready");
  assert.match(await box.innerText(), /^AIQ 0\.1\.8 is ready/);
  await newer.evaluate(() => Object.assign(window.__AIQ_FIXTURE__, { checkDue: true, checkFinds: "v0.1.9" }));
  await newer.evaluate(() => window.dispatchEvent(new Event("focus")));
  await newer.waitForFunction(() => /^AIQ 0\.1\.9 is ready/.test(document.querySelector("nav .foot [data-testid=update-ready]")?.textContent ?? ""), null, { timeout: 20000 });
  await box.getByRole("button", { name: "Update", exact: true }).click();
  await newer.waitForFunction(() => window.__AIQ_FIXTURE__.calls.some((c) => c.cmd === "run_update" && c.args.action === "install"));
  await newer.context().close();
  // Nothing known yet: Update now checks with Home open, shows each step, and installs once the download lands.
  const found = await open("full", { edit: (s) => (s.update.latest = "v0.1.0") });
  await found.evaluate(() => (window.__AIQ_FIXTURE__.checkFinds = "v0.2.0"));
  await found.getByRole("button", { name: "Check for updates" }).click();
  assert.equal(await found.getByTestId("update-chip").innerText(), "Checking for a newer AIQ…");
  assert.equal(await found.getByRole("button", { name: "Check for updates" }).isDisabled(), true, "a second press while checking does nothing");
  await found.waitForFunction(() => document.querySelector("[data-testid=update-chip]")?.textContent.startsWith("Installing AIQ 0.2.0."), null, { timeout: 8000 });
  assert.deepEqual(await upd(found), [{ action: "check" }, { action: "install" }]);
  await found.context().close();
  // Up to date, and can't reach GitHub: said on screen, nothing installed.
  for (const [finds, text] of [["none", "You have the newest AIQ (0.1.0)."], ["error", "Couldn't reach GitHub. Try again in a few minutes."]]) {
    const p = await open("full", { hash: "#settings" });
    await p.evaluate((f) => (window.__AIQ_FIXTURE__.checkFinds = f), finds);
    await p.locator("main").getByRole("button", { name: "Check for updates" }).click();
    assert.equal(await p.getByTestId("update-progress").innerText(), "Checking for a newer AIQ…", "Settings shows the check at once");
    await p.waitForFunction((t) => document.querySelector("[data-testid=update-progress]")?.textContent === t, text, { timeout: 8000 });
    assert.equal(await p.getByTestId("update-chip").innerText(), text);
    assert.deepEqual(await upd(p), [{ action: "check" }]);
    await p.context().close();
  }
  // From the command palette too (the nav foot is hidden in a narrow window).
  const pal = await open("full", { width: 800, edit: waiting });
  await pal.keyboard.press("Control+k");
  await pal.getByRole("combobox", { name: "Type a page or action" }).fill("update");
  await pal.keyboard.press("Enter");
  await pal.waitForFunction(() => window.__AIQ_FIXTURE__.calls.some((c) => c.cmd === "run_update" && c.args.action === "install"));
  await pal.context().close();
  const applied = (s) => Object.assign(s.update, { note: "applied", from: "0.0.9", at_ms: s.now_ms - 3_600_000 });
  const done = await open("full", { edit: applied });
  const line = done.getByTestId("update-line");
  assert.equal(await line.evaluate((e) => e.tagName), "P", "a slim line, not a banner (U5g)");
  assert.match(await line.innerText(), /^Updated to AIQ 0\.1\.0\./);
  assert.ok((await line.boundingBox()).height <= 40, "one line high");
  assert.deepEqual(await axe(done), []);
  await done.getByRole("button", { name: "Go back to 0.0.9" }).click();
  const back = await upd(done);
  assert.deepEqual(back, [{ action: "rollback" }]);
  await done.getByRole("button", { name: "Dismiss update note" }).click();
  assert.equal(await done.getByTestId("update-line").count(), 0, "dismissed");
  // Seen once: the next time Home opens it says nothing.
  await done.reload();
  await done.waitForSelector("main h1");
  assert.equal(await done.getByTestId("update-line").count(), 0, "seen on an earlier Home session: gone");
  await done.context().close();
  // A failed install says why, in the error's own words, and when it tries again; never "tomorrow" (devbox, 2026-11-13).
  const failed = await open("full", {
    edit: (s) => Object.assign(s.update, { note: "failed", at_ms: s.now_ms - 60_000, message: "installing v0.1.55 failed", reason: "aiq.exe was in use by another program" }),
  });
  const fl = failed.getByTestId("update-line");
  assert.equal(
    await fl.locator("span").first().innerText(),
    "Installing v0.1.55 failed: aiq.exe was in use by another program. AIQ 0.1.0 kept; it tries again at the next check.",
  );
  assert.ok((await fl.boundingBox()).height <= 40, "one line high at 1280 px");
  assert.equal(await failed.getByRole("button", { name: /Go back/ }).count(), 0, "nothing to go back from");
  assert.deepEqual(await axe(failed), []);
  await failed.context().close();
  // No previous version known: no Go back that names nothing.
  const nofrom = await open("full", { edit: (s) => (applied(s), (s.update.from = null)) });
  assert.equal(await nofrom.getByRole("button", { name: /Go back/ }).count(), 0);
  await nofrom.context().close();
  const st = await open("full", { hash: "#settings" });
  assert.equal(await st.getByTestId("app-version").innerText(), "AIQ 0.1.0");
  assert.equal(await st.locator("nav").getByRole("button", { name: "Check for updates" }).count(), 1, "Check for updates beside the version");
  assert.equal(await st.getByTestId("update-ready").count(), 0, "nothing waiting: no ready box");
  assert.equal(await st.getByRole("radio", { name: /Update automatically/ }).isChecked(), true);
  assert.equal(await st.locator("main").getByRole("button", { name: "Check for updates" }).count(), 1, "Check for updates is offered under every choice");
  await st.getByRole("radio", { name: "Tell me first" }).check();
  await st.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Updates: tell me first.");
  const set = await st.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "set_setting").map((c) => c.args));
  assert.deepEqual(set, [{ key: "update", value: "ask" }]);
  await st.getByRole("radio", { name: "Don't check for updates" }).check();
  await st.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Updates: don't check for updates.");
  assert.match(await st.locator("main").innerText(), /AIQ doesn't check for updates and makes no network call of its own\. You're on AIQ 0\.1\.0\./);
  const set2 = await st.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "set_setting").map((c) => c.args));
  assert.deepEqual(set2.at(-1), { key: "update", value: "off" });
  await st.locator("main").getByRole("button", { name: "Check for updates" }).click();
  await st.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Checking for a newer AIQ…");
  const chk = await upd(st);
  assert.deepEqual(chk, [{ action: "check" }]);
  assert.deepEqual(await axe(st), []);
  await st.context().close();
  const dev = await open("full", { hash: "#settings", edit: (s) => (s.update.supported = false) });
  assert.match(await dev.locator("main").innerText(), /wasn't installed from a release, so it doesn't update itself/);
  assert.equal(await dev.getByRole("radio", { name: "Tell me first" }).count(), 0);
  assert.equal(await dev.getByRole("button", { name: "Check for updates" }).count(), 0, "a dev copy offers no Check for updates");
  await dev.context().close();
});

await test("Home drops 'could be' when no kind of task is one step from agents finishing it, and says how many could move up a rung", async () => {
  const page = await open("coaching", { edit: (s) => { s.coaching.split = { ...s.coaching.split, finished: 1, could: 0, needs: 14, up: 13, up_to: 2 }; } });
  const t = await page.locator("main").innerText();
  assert.ok(!t.includes("could be"), "no 'could be' figure");
  assert.match(t, /1 of 15 analyzed tasks finished by agents · 14 need you\s+Not counted: 1 unsure\s/);
  assert.match(t, /87% have an easy next step, most often to \s*2\s*Directed\s*\./);
  assert.equal(await page.getByRole("img", { name: "Agents finished 7%" }).count(), 1);
  await page.context().close();
});

// Look inside a set-aside folder (thread "Let users inspect set-aside folders"): made-up prompts, no real data.
const FS = "c:\\users\\imran\\source\\repos\\foresight";
const H = 3_600_000;
function lookFixture(s) {
  const kept = s.tasks.filter((t) => t.folder === FS).length;
  s.home.set_aside.unshift({ folder: FS, reason: "template", since_ms: s.now_ms - 30 * 24 * H, own: false, runs: 1005, last_ms: s.now_ms - H, kept });
}
const PEEK = (() => {
  const now = 1793534400000;
  const groups = [
    { text: "Read the open pull requests in the board repo and write a status note. Token: [secret removed]", runs: 18, surfaces: ["copilot-cli"], last_ms: now - H },
    ...Array.from({ length: 6 }, (_, i) => ({ text: `Run nightly check ${i + 1} and post the result`, runs: 1, surfaces: ["claude-code"], last_ms: now - (30 + i) * H })),
  ];
  const runs = Array.from({ length: 25 }, (_, i) => ({ at_ms: now - (i + 1) * H, surface: i < 18 ? "copilot-cli" : "claude-code", why: i < 18 ? "template" : "folder", group: i < 18 ? 0 : i < 24 ? i - 17 : null, found: i < 24 }));
  return { [FS]: { folder: FS, total: 1005, read: 25, cleared: 1, groups, runs, hours: Array(24).fill(40) } };
})();

await test("Look inside a set-aside folder: its first prompts, when they start next to counted tasks, every run, and its counted tasks", async () => {
  for (const theme of ["light", "dark"]) {
    const home = await open("full", { theme, edit: lookFixture, peek: PEEK, height: 2400 });
    const look = home.getByRole("button", { name: "Look inside foresight" });
    assert.equal(await look.getAttribute("aria-expanded"), "false");
    assert.equal(await home.locator(".peek").count(), 0, "closed until asked");
    await look.click();
    const panel = home.getByRole("region", { name: `Inside ${FS}` });
    await panel.locator(".peek-fp").waitFor();
    assert.equal(await look.getAttribute("aria-expanded"), "true");
    if (shots) await home.locator("section[aria-labelledby=hb]").screenshot({ path: join(shots, `look-inside-${theme}.png`) });
    const calls = await home.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "set_aside_peek").map((c) => c.args));
    assert.deepEqual(calls, [{ folder: FS }]);
    let t = await panel.innerText();
    assert.match(t, /FIRST PROMPTS LEFT OUT\n18\nRead the open pull requests in the board repo and write a status note\. Token: \[secret removed\]\nCopilot CLI · last today \d\d:\d\d\n/);
    assert.match(t, /From the newest 25 runs of 1,005\. 1 run: the tool has cleared its history\./);
    assert.match(t, /Left out: around the clock, night included\. Counted: \d\d:00 to \d\d:00\./);
    assert.equal(await panel.getByRole("img", { name: /^Counted: / }).count(), 1);
    // Five groups, then all of them.
    assert.equal(await panel.locator(".peek-fp li").count(), 5);
    await panel.getByRole("button", { name: "Show all 7" }).click();
    assert.equal(await panel.locator(".peek-fp li").count(), 7);
    // Three runs, then twenty more at a time, through every run read.
    assert.equal(await panel.locator(".peek-runs li").count(), 3);
    await panel.getByRole("button", { name: "Show 20 more" }).click();
    await panel.getByRole("button", { name: "Show 2 more" }).click();
    assert.equal(await panel.locator(".peek-runs li").count(), 25);
    t = await panel.innerText();
    assert.match(t, /Copilot CLI\s+Same first prompt\s+Read the open pull requests/);
    assert.match(t, /Claude Code\s+Folder mostly runs by an app\s+History cleared by the tool/);
    assert.match(t, /Read just now from each tool's own history\. AIQ keeps none of it, and secrets are removed\./);
    assert.ok(!/judge|watch|monitor/i.test(t), "wording rules");
    assert.deepEqual(await axe(home), []);
    assert.deepEqual(home.errors, []);
    if (theme === "light") {
      // Its counted tasks open on Tasks, scoped to the folder.
      const kept = await home.evaluate((fs) => window.__AIQ_FIXTURE__.snapshot.tasks.filter((x) => x.folder === fs).length, FS);
      await panel.getByRole("button", { name: `${kept} tasks counted here ›` }).click();
      await home.waitForFunction(() => document.querySelector("main h1")?.textContent === "Tasks");
      assert.equal(await home.getByLabel("Project").inputValue(), FS);
    } else {
      await look.click();
      assert.equal(await home.locator(".peek").count(), 0, "closes again");
    }
    await home.context().close();
  }
});

await test("Look inside says plainly when it can't read, and tries again", async () => {
  const home = await open("full", { edit: lookFixture, peek: PEEK, fail: ["set_aside_peek"] });
  await home.getByRole("button", { name: "Look inside foresight" }).click();
  const panel = home.getByRole("region", { name: `Inside ${FS}` });
  await panel.getByRole("button", { name: "Try again" }).waitFor();
  assert.match(await panel.innerText(), /Couldn't look inside that folder\./);
  await home.evaluate(() => (window.__AIQ_FIXTURE__.fail = []));
  await panel.getByRole("button", { name: "Try again" }).click();
  await panel.locator(".peek-fp").waitFor();
  // A folder with nothing recorded says so.
  await home.getByRole("button", { name: "Look inside pipeline" }).click();
  await home.getByRole("region", { name: /pipeline$/ }).getByText("No left-out runs are recorded here yet.").waitFor();
  assert.deepEqual(home.errors, []);
  await home.context().close();
});

await test("no terminal needed: Include a set-aside folder, Disconnect a tool, see what analysis sends, open the privacy page", async () => {
  const home = await open("full");
  // Set aside says what it is for, which folder (path), how much and when; AIQ's own test folders fold away.
  const aside = await home.locator("section[aria-labelledby=hb]").innerText();
  assert.match(aside, /AIQ leaves out runs an app or script started here\. A session where you send a second prompt still counts\./);
  assert.match(aside, /pipeline ~\\source\\repos\\pipeline\nMany sessions at once · 12 runs left out · last /);
  assert.match(aside, /AIQ's own test folders \(2, 2 runs\)/);
  assert.equal(await home.locator("section[aria-labelledby=hb] details").getAttribute("open"), null, "folded by default");
  assert.equal(await home.getByRole("button", { name: "Count run0" }).first().isVisible(), false);
  await home.getByRole("button", { name: "Count pipeline" }).click();
  await home.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "AIQ will include sessions in pipeline again.");
  const inc = await home.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "include_folder").map((c) => c.args));
  assert.deepEqual(inc, [{ folder: "c:\\users\\imran\\source\\repos\\pipeline" }]);
  assert.ok(!(await home.locator("main").innerText()).includes("aiq include"));
  await home.context().close();

  const st = await open("full", { hash: "#settings" });
  assert.ok(!(await st.locator("main").innerText()).includes("In a terminal"));
  await st.getByRole("button", { name: "See what would be sent" }).click();
  await st.waitForSelector("pre.preview");
  assert.match(await st.locator("pre.preview").innerText(), /Nothing was sent/);
  await st.getByRole("button", { name: "Disconnect Claude Code" }).click();
  await st.waitForFunction(() => document.querySelector("[role=status]")?.textContent.startsWith("Disconnected Claude Code."));
  assert.match(await st.getByRole("list", { name: "Files AIQ changed" }).innerText(), /settings\.json/);
  assert.equal(await st.getByRole("button", { name: "Disconnect Claude Code" }).count(), 0);
  await st.getByRole("button", { name: "Read the privacy page" }).click();
  const cmds = await st.evaluate(() => window.__AIQ_FIXTURE__.calls.map((c) => c.cmd));
  for (const c of ["judge_preview", "disconnect_tool", "open_privacy"]) assert.ok(cmds.includes(c), c);
  assert.deepEqual(await axe(st), []);
  await st.context().close();
});

await test("projects: Your projects ranks folders on Tasks, the picker scopes Home and Tasks, rename saves", async () => {
  const home = await open("coaching");
  assert.equal(await home.getByRole("table", { name: "Your projects" }).count(), 0, "Your projects moved from Home to Tasks");
  await home.context().close();
  const page = await open("coaching", { hash: "#tasks" });
  const table = page.getByRole("table", { name: "Your projects" });
  const rows = table.locator("tbody tr");
  assert.equal(await rows.count(), 2);
  assert.match(await rows.nth(0).innerText(), /aiq[\s\S]*12[\s\S]*3\s*Delegated[\s\S]*45%[\s\S]*3 \(27%\)/);
  assert.match(await rows.nth(1).innerText(), /foresight[\s\S]*4[\s\S]*2\s*Directed[\s\S]*Too few analyzed/);
  // Selecting a name scopes Tasks, and the table goes.
  await page.getByRole("button", { name: "Show foresight only" }).click();
  await page.waitForFunction(() => !document.querySelector("table[aria-label='Your projects']"));
  assert.equal(await page.getByLabel("Project").inputValue(), "c:\\users\\imran\\source\\repos\\foresight");
  assert.deepEqual(await axe(page), []);
  // The choice carries to Home.
  await page.locator("nav a", { hasText: "Home" }).click();
  await page.waitForSelector("[data-testid=project-note]");
  const t = await page.locator("main").innerText();
  assert.match(t, /Showing foresight only\. Tips and Automated, not counted cover all projects\./);
  // This fixture has analysis off, which holds for every project.
  assert.match(t, /Tasks agents finished\s+Analysis is off/);
  // On Tasks: only foresight's four tasks.
  await page.locator("nav a", { hasText: "Tasks" }).click();
  await page.getByRole("button", { name: "All tasks", exact: true }).click();
  await page.waitForSelector("table[aria-label=Tasks]");
  assert.equal(await page.locator("table[aria-label=Tasks] tbody tr").count(), 4);
  assert.match(await page.locator("main").innerText(), /4 tasks in the last 30 days/);
  await page.getByRole("button", { name: "Show all projects" }).click();
  assert.equal(await page.locator("table[aria-label=Tasks] tbody tr").count(), 16);
  await page.context().close();

  const r = await open("coaching", { hash: "#tasks" });
  await r.getByRole("button", { name: "Rename aiq" }).click();
  await r.getByLabel("New name for aiq").fill("AI coach");
  await r.getByRole("button", { name: "Save" }).click();
  await r.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Renamed to AI coach.");
  const set = await r.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd === "set_setting").map((c) => c.args));
  assert.deepEqual(set, [{ key: "project_name.c:\\users\\imran\\source\\repos\\aiq", value: "AI coach" }]);
  await r.context().close();

  // One project: no picker, no table.
  const solo = await open("full", { hash: "#tasks", edit: (s) => (s.projects = s.projects.slice(0, 1)) });
  assert.equal(await solo.getByLabel("Project").count(), 0);
  assert.equal(await solo.getByRole("table", { name: "Your projects" }).count(), 0);
  await solo.context().close();
});

// The tour (design home-tour): offered once after setup, ten steps on the example snapshot, Esc on any step.
const TOUR = ["Right now", "How you work with agents", "Is each kind of task moving up?", "Automated, not counted", "Tasks, by kind", "Your day", "Milestones", "Found for you", "Habits", "Tips show where you work", "Settings"];
const READS = new Set(["snapshot", "run_update", "task", "windows_security"]);

await test("tour: offered once after setup; Not now means never again", async () => {
  const page = await open("empty");
  await page.waitForSelector(".tour-offer");
  assert.match(await page.locator(".tour-offer").innerText(), /New to AIQ\?/);
  assert.deepEqual(await axe(page), []);
  await page.getByRole("button", { name: "Not now" }).click();
  await page.waitForFunction(() => !document.querySelector(".tour-offer"));
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.map((c) => c.cmd));
  assert.ok(calls.includes("tour_seen"), "Not now saves that the tour was seen");
  // The getting-started list is still the whole of empty Home, and still starts the tour.
  assert.match(await page.locator("main").innerText(), /AIQ is getting to know your work/);
  assert.equal(await page.getByRole("button", { name: "Take the tour" }).count(), 1);
  await page.context().close();

  const seen = await open("full", { edit: (s) => (s.setup.tour_seen = true) });
  await seen.waitForTimeout(200);
  assert.equal(await seen.locator(".tour-offer").count(), 0, "no offer once seen");
  await seen.context().close();

  const setup = await open("first-run");
  assert.equal(await setup.locator(".tour-offer").count(), 0, "no offer during setup");
  await setup.context().close();

  // Only on Home: another page never carries it.
  const other = await open("full", { hash: "#tasks" });
  await other.waitForTimeout(200);
  assert.equal(await other.locator(".tour-offer").count(), 0);
  await other.context().close();
});

await test("tour: eleven steps on example data, every view found, own data back after", async () => {
  const page = await open("empty");
  await page.getByRole("button", { name: "Take the tour" }).first().click();
  for (let i = 0; i < TOUR.length; i++) {
    await page.waitForFunction((t) => document.querySelector("#tourhd")?.textContent === t, TOUR[i]);
    // The spotlight found the step's view (no centred fallback on the example data).
    await page.waitForSelector(".tour-spot", { timeout: 2000 });
    assert.equal(await page.locator(".titlebar .examplechip").innerText(), "Example data");
    assert.match(await page.locator(".tour-pop").innerText(), new RegExp(`${i + 1} of ${TOUR.length}`));
    if (i === 0 || i === 3 || i === 5) assert.deepEqual(await axe(page), [], `step ${i + 1}`);
    // The example data fills what each step names: a growing habit under the ladder map and on Habits, and a
    // script-driven folder with its Count this folder button.
    if (TOUR[i] === "Is each kind of task moving up?") assert.match(await page.locator(".hc-line").innerText(), /1 habit is growing/);
    // The example fills Tips this week (it showed all zeros before): the step's card says why tasks had no tip.
    if (TOUR[i] === "Tips show where you work") assert.match(await page.locator("section[aria-labelledby=tf]").innerText(), /Why tasks had no tip/);
    if (TOUR[i] === "Found for you") assert.match(await page.locator("section[aria-labelledby=fd-skills]").innerText(), /Making a change in aiq/);
    if (TOUR[i] === "Milestones") assert.match(await page.locator("main").innerText(), /Comparing options moved up to Directed/);
    if (TOUR[i] === "Automated, not counted") assert.equal(await page.getByRole("button", { name: "Count nightly-report" }).count(), 1);
    if (TOUR[i] === "Habits") {
      assert.match(await page.locator(".hc-sum").innerText(), /1 growing/);
      assert.match(await page.locator("section[aria-labelledby^=hab-]:has(.hc)").innerText(), /Growing in Writing tests/, "the spotlit rung has the growing habit");
    }
    if (shots) await page.screenshot({ path: join(shots, `tour-${i + 1}.png`) });
    await page.getByRole("button", { name: i === TOUR.length - 1 ? "Done" : "Next", exact: true }).click();
  }
  await page.waitForFunction(() => !document.querySelector(".tour-pop"));
  assert.equal(await page.locator(".examplechip").count(), 0);
  assert.match(await page.locator("main").innerText(), /AIQ is getting to know your work/, "the person's own (empty) Home is back");
  assert.equal(await page.locator(".tour-offer").count(), 0, "taking the tour counts as seen");
  const writes = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.map((c) => c.cmd));
  assert.deepEqual([...new Set(writes.filter((c) => !READS.has(c)))], ["tour_seen"], "the tour writes nothing but its flag");
  assert.deepEqual(page.errors, []);
  await page.context().close();
});

await test("Windows Security: Home's note says what happened, the explanation gives choices with no IT follow-up, Dismiss holds until a newer block", async () => {
  const now = JSON.parse(readFileSync(join(fixtures, "coaching.json"), "utf8")).now_ms;
  const security = { read: true, blocked: 3, flagged: 0, first_ms: now - 4 * 86_400_000, newest_ms: now - 3_600_000, home_flagged_ms: null, prompts_arrived: true, files: { state: "match", version: "0.1.100", checked_at: "2026-12-15T05:00:00Z" } };
  const page = await open("coaching", { edit: (s) => (s.setup.tour_seen = true), security });
  const note = page.getByTestId("security-note");
  await note.waitFor();
  assert.match(await note.innerText(), /Windows Security stopped part of AIQ 3 times in the last 7 days/);
  await note.getByRole("button", { name: "What this means" }).click();
  const dlg = page.getByTestId("security-explain");
  await dlg.waitFor();
  const text = await dlg.innerText();
  assert.match(text, /Why Windows showed "Risky action blocked"/);
  assert.match(text, /match AIQ 0\.1\.100 as published on GitHub/);
  assert.match(text, /Nothing to do\./);
  assert.doesNotMatch(text, /note for IT|ask (your )?IT|exception|help ?desk/i);
  assert.deepEqual(await axe(page), []);
  await dlg.getByRole("button", { name: "Got it" }).click();
  await note.getByRole("button", { name: "Dismiss" }).click();
  assert.equal(await note.count(), 0, "dismissed");
  await page.reload();
  await page.waitForSelector("main h1");
  await page.waitForTimeout(300);
  assert.equal(await page.getByTestId("security-note").count(), 0, "stays dismissed for the same block");
  const writes = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.map((c) => c.cmd));
  assert.ok(writes.includes("windows_security"));
  assert.deepEqual(page.errors, []);
  await page.context().close();
});

await test("tour: Esc on any step, arrows move, focus stays in the coach mark, the page can't be clicked", async () => {
  const page = await open("full", { edit: (s) => (s.setup.tour_seen = true) });
  await page.keyboard.press("Control+k");
  await page.getByLabel("Type a page or action").fill("tour");
  await page.keyboard.press("Enter");
  await page.waitForSelector("#tourhd");
  // The tour focuses Next a frame after it opens (tour.tsx), so the closing palette can't take focus back:
  // wait for that frame instead of reading focus the moment the heading exists (ui flake on main 69ad8fe).
  await page
    .waitForFunction(() => document.activeElement?.textContent === "Next", null, { timeout: 2000 })
    .catch(() => {});
  assert.equal(await page.evaluate(() => document.activeElement?.textContent), "Next", "focus on Next");
  await page.keyboard.press("ArrowRight");
  await page.waitForFunction((t) => document.querySelector("#tourhd")?.textContent === t, TOUR[1]);
  await page.keyboard.press("ArrowLeft");
  await page.waitForFunction((t) => document.querySelector("#tourhd")?.textContent === t, TOUR[0]);
  for (let n = 0; n < 4; n++) {
    await page.keyboard.press("Tab");
    assert.ok(await page.evaluate(() => !!document.activeElement?.closest(".tour-pop")), "Tab stays in the coach mark");
  }
  // Single-key shortcuts are off while the tour is open.
  await page.keyboard.press("g");
  await page.keyboard.press("s");
  assert.equal(await page.locator("#tourhd").innerText(), TOUR[0]);
  // A click on the side nav lands on the blocking layer.
  await page.mouse.click(60, 160);
  assert.equal(await page.locator("#tourhd").innerText(), TOUR[0]);
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.waitForFunction((t) => document.querySelector("#tourhd")?.textContent === t, TOUR[3]);
  assert.match(page.url(), /#$|\/$|#home$/, "the tour moves pages without rewriting the address");
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => !document.querySelector(".tour-pop"));
  assert.equal(await page.locator("nav a[aria-current=page]").innerText(), "Home");
  const calls = await page.evaluate(() => window.__AIQ_FIXTURE__.calls.map((c) => c.cmd));
  assert.ok(!calls.includes("tour_seen"), "already seen: nothing written");
  await page.context().close();

  // From Settings, in dark and high contrast.
  for (const theme of ["dark", "contrast"]) {
    const s = await open("full", { hash: "#settings", theme });
    await s.getByRole("button", { name: "Take the tour" }).click();
    await s.waitForSelector(".tour-spot");
    assert.deepEqual(await axe(s), [], theme);
    await s.getByRole("button", { name: "Close the tour" }).click();
    await s.waitForFunction(() => !document.querySelector(".tour-pop"));
    await s.context().close();
  }
});

await test("Theme: Match Windows by default, Light or Dark win over Windows, kept after a restart, also in Ctrl K", async () => {
  // Windows set to dark: the default follows it.
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 }, colorScheme: "dark" });
  const page = await ctx.newPage();
  const snapshot = JSON.parse(readFileSync(join(fixtures, "full.json"), "utf8"));
  await page.addInitScript((s) => (window.__AIQ_FIXTURE__ = { snapshot: s, calls: [] }), snapshot);
  const bg = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  const attr = () => page.evaluate(() => document.documentElement.dataset.theme ?? null);
  const DARK = "rgb(27, 29, 30)";
  const LIGHT = "rgb(243, 244, 244)";
  await page.goto(base + "#settings");
  await page.waitForSelector("main h1");
  const group = page.getByRole("group", { name: "Theme" });
  assert.deepEqual(await group.getByRole("button").allInnerTexts(), ["Match Windows", "Light", "Dark"]);
  assert.equal(await group.getByRole("button", { name: "Match Windows" }).getAttribute("aria-pressed"), "true");
  assert.equal(await attr(), null);
  assert.equal(await bg(), DARK);
  // Light wins over a dark Windows, at once, and says so.
  await group.getByRole("button", { name: "Light" }).click();
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Theme: light.");
  assert.equal(await attr(), "light");
  assert.equal(await bg(), LIGHT);
  assert.equal(await group.getByRole("button", { name: "Light" }).getAttribute("aria-pressed"), "true");
  await settle(page);
  assert.deepEqual(await axe(page), []);
  if (shots) await page.screenshot({ path: join(shots, "theme-light.png") });
  // Dark, kept after AIQ home opens again: set before React draws, so no light flash.
  await group.getByRole("button", { name: "Dark" }).click();
  assert.equal(await attr(), "dark");
  await page.reload();
  assert.equal(await attr(), "dark");
  await page.waitForSelector("main h1");
  assert.equal(await page.getByRole("group", { name: "Theme" }).getByRole("button", { name: "Dark" }).getAttribute("aria-pressed"), "true");
  if (shots) await page.screenshot({ path: join(shots, "theme-dark.png") });
  // Ctrl K offers the other two; Match Windows goes back to following Windows and clears the saved choice.
  await page.keyboard.press("Control+k");
  await page.keyboard.type("theme");
  const opts = await page.locator(".pal-dlg [role=option]").allInnerTexts();
  assert.ok(opts.some((o) => o.includes("Theme: match Windows")) && opts.some((o) => o.includes("Theme: light")) && !opts.some((o) => o.includes("Theme: dark")), opts.join(" | "));
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.querySelector("[role=status]")?.textContent === "Theme matches Windows.");
  assert.equal(await attr(), null);
  assert.equal(await page.evaluate(() => localStorage.getItem("aiq.theme")), null);
  await page.emulateMedia({ colorScheme: "light" });
  assert.equal(await bg(), LIGHT, "follows Windows again");
  assert.deepEqual(page.errors ?? [], []);
  await ctx.close();
});

// Tip funnel (design tip-funnel): the full fixture's yesterday had six tasks and no tip shown.
for (const theme of ["light", "dark"]) {
  await test(`tip funnel: Tips shows where tips went; Home notes a dry day once (${theme})`, async () => {
    const page = await open("full", { theme: theme === "light" ? undefined : theme, hash: "#tips" });
    const card = page.locator("section[aria-labelledby=tf]");
    const insight = await card.locator(".tf-insight").textContent();
    assert.match(insight, /^\d+ of \d+ new tasks had a tip ready this week\. Most common reason: kind of task not recognised \(\d+\)\.$/);
    assert.match(await card.locator(".tf-help").textContent(), /^AIQ reads how a task starts\./, "what helps sits under the headline");
    assert.equal(await card.locator(".tf-loss .tf-label").textContent(), "Kind of task clear", "most were lost before the kind was clear");
    const ns = (await card.locator(".tf-bars .tf-n").allTextContents()).map(Number);
    ns.slice(1).forEach((n, i) => assert.ok(n <= ns[i], `bar ${i + 1} (${n}) passes the one above (${ns[i]})`));
    const more = card.locator("button.tf-more");
    assert.equal(await more.textContent(), "Most lost here: see the 5 tasks");
    assert.equal(await more.getAttribute("aria-expanded"), "false");
    await more.click();
    assert.equal(await more.getAttribute("aria-expanded"), "true");
    assert.equal(await card.locator("#tf-lost li").count(), 5);
    assert.equal(await card.locator("#tf-lost h4").first().innerText(), "Kind of task not recognised (4)", "grouped by reason, biggest first");
    // The seeded tip-path tasks have no stored prompt: the row says so rather than showing nothing or a guess.
    assert.match(await card.locator("#tf-lost li").first().innerText(), /Prompt not stored/);
    assert.equal(await card.locator(".tf-why", { hasText: "Why tasks had no tip" }).count(), 0, "the summary hides while the list is open");
    assert.deepEqual(await axe(page), [], "the open list passes accessibility checks");
    if (shots) await card.screenshot({ path: join(shots, `tips-funnel-open-${theme}.png`) });
    await more.click();
    const why = await card.locator(".tf-why", { hasText: "Why tasks had no tip" }).innerText();
    assert.ok(why.includes("Kind labels on hold") && why.includes("Too few tasks of this kind"), why);
    assert.ok(!(await card.innerText()).toLowerCase().includes("judge"));
    assert.deepEqual(await axe(page), []);
    if (shots) await card.screenshot({ path: join(shots, `tips-funnel-${theme}.png`) });
    await page.context().close();

    // A failed label says what the call ran into (2026-11-09 devbox: 15 rows of a bare "Kind label failed").
    const failed = await open("full", {
      hash: "#tips",
      edit: (s) => Object.assign(s.tip_funnel.week.lost[0], { code: "label_failed", words: "kind label failed", detail: "Copilot CLI isn't signed in for AIQ's label call" }),
    });
    await failed.locator("button.tf-more").click();
    assert.match(await failed.locator(".tf-detail").first().textContent(), /^Copilot CLI isn't signed in for AIQ's label call$/);
    await failed.context().close();

    // A row opens the task's page (the rendered page, not just the address: 0.1.31 changed only the hash).
    const real = await open("full", {
      theme: theme === "light" ? undefined : theme,
      hash: "#tips",
      edit: (s) => (s.tip_funnel.week.lost[0].task_id = s.tasks[0].task_id),
    });
    const rc = real.locator("section[aria-labelledby=tf]");
    await rc.locator("button.tf-more").click();
    await rc.locator("#tf-lost a").first().click();
    await real.waitForSelector(".backlink");
    assert.notEqual(await real.locator("main h1").first().textContent(), "Habits and tips", "the task page replaced Tips");
    assert.deepEqual(real.errors ?? [], []);
    await real.context().close();

    const home = await open("full", { theme: theme === "light" ? undefined : theme, hash: "#home" });
    const note = home.locator(".banner.drought");
    assert.match(await note.locator(".grow").textContent(), /^No tips yesterday across 6 tasks\. Most common reason \(\d+ of 6\): kind of task not recognised\.$/);
    assert.deepEqual(await axe(home), []);
    if (shots) await home.screenshot({ path: join(shots, `home-drought-${theme}.png`) });
    await note.getByRole("button", { name: "See why" }).click();
    assert.equal(await home.locator("main h1").first().textContent(), "Habits and tips");
    await home.locator('a[href="#home"]').first().click();
    await home.waitForSelector(".banner.drought");
    await home.getByRole("button", { name: "Close this note" }).click();
    assert.equal(await home.locator(".banner.drought").count(), 0);
    await home.reload();
    await home.waitForSelector("main h1");
    assert.equal(await home.locator(".banner.drought").count(), 0, "closed stays closed for that day");
    assert.deepEqual(home.errors, []);
    await home.context().close();
  });
}

await test("tip funnel: nothing shows with no task on the tip path", async () => {
  const page = await open("full", { hash: "#tips", edit: (s) => { s.tip_funnel.week = { ...s.tip_funnel.today, tasks: 0, tips: 0 }; s.tip_funnel.droughts = []; } });
  assert.equal(await page.locator("section[aria-labelledby=tf]").count(), 0);
  await page.context().close();
});

// Design task-tips (Imran 2026-11-12): the task page says which tip showed for the task, the one held back, or why none.
for (const theme of ["light", "dark", "contrast"]) {
  await test(`task page: tip for this task, held tip and no tip (${theme})`, async () => {
    const th = theme === "light" ? undefined : theme;
    const id = JSON.parse(readFileSync(join(fixtures, "task.json"), "utf8")).task.task_id;
    const shown = await open("full", { theme: th, hash: `#task/${id}`, editTask: (t) => (t.tips.shown[0].answer = "helpful") });
    const card = shown.locator("section[aria-labelledby=tt]");
    await card.waitFor();
    assert.match(
      (await card.innerText()).replace(/\s+/g, " "),
      /^Tip for this task Shown in Claude Code · .+ This request went round 3 times\. .*Try this: Say what is wrong with the last answer and add the one fact it lacked\. You opened it You said: Helpful$/,
    );
    assert.deepEqual(await axe(shown), []);
    assert.deepEqual(shown.errors, []);
    await shown.context().close();

    const held = await open("full", {
      theme: th,
      hash: `#task/${id}`,
      editTask: (t) => {
        t.tips.shown = [];
        t.tips.held = { card_id: "h", decided_ms: 0, noticed: "this looks like a kind of task you repeat.", try_this: "Check the diff.", tip_id: "next_rung.check_code", outcome: "hold", reason: "daily_cap", reason_words: "daily tip limit reached", reason_help: "You can change Tips a day in Settings." };
      },
    });
    const hc = held.locator("section[aria-labelledby=tt]");
    await hc.waitFor();
    assert.match((await hc.innerText()).replace(/\s+/g, " "), /Ready, not shown This looks like .* Not shown: daily tip limit reached\. You can change Tips a day in Settings\.$/);
    assert.deepEqual(await axe(held), []);
    await held.context().close();

    const none = await open("full", {
      theme: th,
      hash: `#task/${id}`,
      editTask: (t) => Object.assign(t.tips, { shown: [], held: null, step: "no_match", step_words: "kind of task not recognised", step_help: "AIQ reads how a task starts." }),
    });
    const nc = none.locator("section[aria-labelledby=tt]");
    await nc.waitFor();
    assert.equal((await nc.innerText()).replace(/\s+/g, " ").trim(), "Tip for this task No tip: Kind of task not recognised. AIQ reads how a task starts.");
    assert.deepEqual(await axe(none), []);
    await none.context().close();
  });
}

await test("tip history: a row opens the task the tip came from", async () => {
  // The fixture serves task.json's page only, so the row's newest showing points there.
  const id = JSON.parse(readFileSync(join(fixtures, "task.json"), "utf8")).task.task_id;
  const page = await open("full", { hash: "#tips", edit: (s) => (s.tips[0].task_id = id) });
  const row = page.locator("table[aria-label='Tip history'] tbody tr").first();
  await row.getByRole("button", { name: "Open its task" }).click();
  await page.waitForSelector("section[aria-labelledby=tt]");
  assert.match(await page.locator("main").innerText(), /Tip for this task/);
  assert.deepEqual(page.errors, []);
  await page.context().close();
  // A tip whose task left the Tasks list offers no link (its page would not open).
  const gone = await open("full", { hash: "#tips", edit: (s) => s.tips.forEach((t) => (t.task_id = "not-in-the-list")) });
  assert.equal(await gone.getByRole("button", { name: "Open its task" }).count(), 0);
  await gone.context().close();
});

// "Is AIQ getting your prompts?" (design prompt-check): the rows `aiq check --json` writes, made up here.
const CHECK = (now) => ({
  checked_ms: now,
  days: 7,
  state: "warn",
  head: "GitHub Copilot isn't reaching AIQ",
  sub: "AIQ found 6 prompts in the tools' own history that never arrived. Reconnect and AIQ adds them.",
  rows: [
    { tool: "copilot", name: "GitHub Copilot", state: "missing", say: "6 prompts in its own history since Thu 29 Oct never reached AIQ.", installed: true, connected: true, last_ms: now - 80 * H, missed: { sessions: 2, prompts: 6, first_ms: now - 80 * H, last_ms: now - H }, left_out_today: 0, maybe_automated: 2, fix: "reconnect" },
    { tool: "claude-code", name: "Claude Code", state: "ok", say: "Your prompts are coming in. 14 runs an app started today aren't counted.", installed: true, connected: true, last_ms: now - 240_000, missed: { sessions: 0, prompts: 0, first_ms: null, last_ms: null }, left_out_today: 14, maybe_automated: 0, fix: null },
    { tool: "vscode", name: "VS Code", state: "ok", say: "Tips show in VS Code. Its prompts come through GitHub Copilot.", installed: true, connected: true, last_ms: now - 3 * H, missed: { sessions: 0, prompts: 0, first_ms: null, last_ms: null }, left_out_today: 0, maybe_automated: 0, fix: null },
  ],
  not_read: ["GitHub Copilot app", "Claude on the web and phone", "cloud agents"],
  defender_blocks: null,
  save_errors: 0,
});
const quietHome = (s) => {
  s.live = [];
  s.starting = [];
  s.setup.tools = s.setup.tools.map((t) => ({ ...t, present: true, hooked: true }));
};

await test("prompt check: says which tool's prompts never arrived, fixes it in one press, and names what AIQ can't read", async () => {
  for (const theme of ["light", "dark"]) {
    const now = JSON.parse(readFileSync(join(fixtures, "full.json"), "utf8")).now_ms;
    const home = await open("full", { theme, edit: quietHome, check: CHECK(now), height: 1000 });
    await home.getByTestId("prompt-check-open").click();
    const dlg = home.getByRole("dialog", { name: "Is AIQ getting your prompts?" });
    await dlg.getByTestId("pc-copilot").waitFor();
    if (shots) await home.screenshot({ path: join(shots, `prompt-check-${theme}.png`) });
    const t = await dlg.innerText();
    assert.match(t, /GitHub Copilot isn't reaching AIQ\s+AIQ found 6 prompts in the tools' own history that never arrived\. Reconnect and AIQ adds them\./);
    assert.match(await dlg.getByTestId("pc-copilot").innerText(), /GitHub Copilot\s+Missing prompts\s+6 prompts in its own history since Thu 29 Oct never reached AIQ\.\s+✓Installed\s+✓Connected\s+Last prompt /);
    assert.match(await dlg.getByTestId("pc-claude-code").innerText(), /Coming in[\s\S]*Last prompt 4 min ago/);
    assert.match(t, /Not read\s+GitHub Copilot app · Claude on the web and phone · cloud agents\. AIQ can't see these yet, so work there won't show\./);
    assert.match(t, /Nothing was sent anywhere\./);
    assert.ok(!/judge|watch|monitor/i.test(t), "wording rules");
    assert.deepEqual(await axe(home), []);
    if (theme === "light") {
      await dlg.getByRole("button", { name: "Reconnect and add them" }).click();
      await dlg.getByText("Every connected tool is reaching AIQ").waitFor();
      const calls = await home.evaluate(() => window.__AIQ_FIXTURE__.calls.filter((c) => c.cmd.startsWith("prompt_check")).map((c) => [c.cmd, c.args]));
      assert.deepEqual(calls, [["prompt_check", {}], ["prompt_check_fix", { tool: "copilot" }]]);
      assert.equal(await dlg.getByRole("button", { name: "Reconnect and add them" }).count(), 0);
      // See what's not counted closes the check and goes to the list on Home.
      await dlg.getByRole("button", { name: "See what's not counted" }).click();
      assert.equal(await home.getByRole("dialog", { name: "Is AIQ getting your prompts?" }).count(), 0);
    }
    assert.deepEqual(home.errors, []);
    await home.context().close();
  }
});

await test("prompt check: opens from the sidebar's Connected line and Ctrl K on any page, says when it can't read, and saves a diagnostics file", async () => {
  const now = JSON.parse(readFileSync(join(fixtures, "full.json"), "utf8")).now_ms;
  const page = await open("full", { hash: "#tasks", edit: quietHome, check: CHECK(now), fail: ["prompt_check"] });
  await page.locator("nav.side .sidecheck").click();
  const dlg = page.getByRole("dialog", { name: "Is AIQ getting your prompts?" });
  await dlg.getByRole("button", { name: "Try again" }).waitFor();
  assert.match(await dlg.innerText(), /AIQ couldn't finish the check/);
  await page.evaluate(() => (window.__AIQ_FIXTURE__.fail = []));
  await dlg.getByRole("button", { name: "Try again" }).click();
  await dlg.getByTestId("pc-copilot").waitFor();
  await dlg.getByRole("button", { name: "Save a diagnostics file…" }).click();
  await page.getByRole("dialog", { name: "Save a diagnostics file" }).waitFor();
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+k");
  await page.keyboard.type("getting your prompts");
  await page.keyboard.press("Enter");
  await page.getByRole("dialog", { name: "Is AIQ getting your prompts?" }).getByTestId("pc-copilot").waitFor();
  assert.deepEqual(page.errors, []);
  await page.context().close();
});

// Imran 2026-12-23: users saw two vertical scroll bars on the Rung guide. The window fills with the app shell and
// only <main> (and the sidebar) scroll, so the document itself must never scroll. The cause was screen-reader-only
// text (.sr, position:absolute with no offsets) left at its place in the long page, outside <main>'s scroll box,
// which stretched the whole window. Every page, narrow and wide, light and dark.
await test("one scroll bar: the window never scrolls, only main does, on every page at every size", async () => {
  for (const theme of [undefined, "dark"]) {
    for (const [width, height] of [[1600, 900], [1280, 800], [1100, 700], [900, 700], [700, 600]]) {
      for (const [id] of [...pages, ["kind/code_change/tests"]]) {
        for (const fixture of ["progress", "full"]) {
          const page = await open(fixture, { theme, hash: `#${id}`, width, height });
          await page.waitForSelector("main h1");
          const doc = await page.evaluate(() => {
            const e = document.scrollingElement;
            return { scroll: e.scrollHeight, view: e.clientHeight, wide: e.scrollWidth, across: e.clientWidth };
          });
          assert.ok(doc.scroll <= doc.view, `${fixture} #${id} ${width}x${height} ${theme ?? "light"}: window scrolls ${doc.scroll} > ${doc.view}`);
          assert.ok(doc.wide <= doc.across, `${fixture} #${id} ${width}x${height} ${theme ?? "light"}: window scrolls sideways ${doc.wide} > ${doc.across}`);
          await page.context().close();
        }
      }
    }
  }
});

await browser.close();
server.close();
const failed = results.filter((r) => r[1] !== "pass").length;
console.log(`\n${results.length - failed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
