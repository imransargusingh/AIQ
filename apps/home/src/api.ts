// The bridge to the Tauri shell (apps/home/src-tauri). The shell's commands; nothing else leaves the page.
// Outside Tauri (the UI tests) a fixture stands in, set on window by the test before the page loads.
import type { Diagnostics, FindSection, Outcome, Peek, PromptCheck, PromptCheckRow, SavedFile, Snapshot, TaskDetail, ToolFound, WindowsSecurity } from "./types";
import type { TeamAction } from "./teamSource";

export type SettingKey = "daily_cap" | "copilot_tip_stays" | "copilot_tip_in_chat" | "tip_popup" | "tray_icon" | "tip_highlight" | "live_trend" | "next_rung_tips" | "judge" | "judge_daily_tasks" | "copilot_mid_turn" | "agent_actions" | "update" | "sync" | `keep_on.${string}` | `project_name.${string}`;
/** The reasons the core accepts (crates/aiq-core/src/coaching.rs FLAG_REASONS). */
export type FlagReason = "evidence_wrong" | "not_useful" | "blocked" | "other";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
    __AIQ_FIXTURE__?: { snapshot: Snapshot; task?: TaskDetail; tasks?: Record<string, TaskDetail>; peek?: Record<string, Peek>; check?: PromptCheck; security?: WindowsSecurity; calls: { cmd: string; args: unknown }[]; fail?: string[]; checkFinds?: string; checkDue?: boolean };
  }
}

/** Example data only: finds a hide took out, kept so an undo can put them back. */
const hiddenFinds = new Map<string, { key: string }>();

async function invoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (window.__TAURI_INTERNALS__) {
    const core = await import("@tauri-apps/api/core");
    return core.invoke<T>(cmd, args);
  }
  return fixture<T>(cmd, args);
}

/** Test stand-in: behaves like the shell over a fixed snapshot, and records each call. */
function fixture<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const f = window.__AIQ_FIXTURE__;
  if (!f) return Promise.reject(new Error("AIQ home must run inside the AIQ app."));
  f.calls.push({ cmd, args });
  const s = f.snapshot;
  let out: unknown;
  switch (cmd) {
    case "snapshot":
      out = s;
      break;
    case "pause":
      s.status.paused = Boolean(args.on);
      out = s;
      break;
    case "team_tips":
      if (s.team_tips) {
        const t = s.team_tips;
        if (args.action === "use_repo") [t.source, t.chosen_repo, t.folder] = ["repo", String(args.value), null];
        if (args.action === "use_built_in") [t.source, t.chosen_repo, t.folder] = ["built_in", null, null];
        if (args.action === "choose_folder") [t.source, t.folder] = ["folder", "C:\\Users\\you\\team-tips"];
        t.state = args.action === "off" ? "off" : args.action === "choose_folder" ? "chosen" : "download";
        if (args.action === "refresh") [t.outcome, t.checked_ms] = ["unchanged", s.now_ms];
      }
      out = s;
      break;
    case "set_setting":
      if (!s.status.core) out = { ok: false, message: "AIQ is starting, so this can't change yet. Try again in a moment." };
      else {
        if (args.key === "daily_cap") s.settings.daily_cap = Number(args.value);
        if (args.key === "judge") [s.settings.judge, s.settings.judge_since_ms] = [args.value as Snapshot["settings"]["judge"], s.now_ms];
        if (args.key === "judge_daily_tasks") s.settings.judge_daily_tasks = Number(args.value);
        if (args.key === "copilot_mid_turn") s.settings.copilot_mid_turn = args.value as Snapshot["settings"]["copilot_mid_turn"];
        if (args.key === "agent_actions") s.settings.agent_actions = args.value as Snapshot["settings"]["agent_actions"];
        if (args.key === "update") s.update.mode = args.value as Snapshot["update"]["mode"];
        if (args.key === "sync" && s.sync) [s.sync.setting, s.sync.offer] = [args.value as "on" | "off", null];
        if (args.key === "copilot_tip_stays") s.settings.copilot_tip_stays = args.value as Snapshot["settings"]["copilot_tip_stays"];
        if (args.key === "copilot_tip_in_chat" || args.key === "tip_popup" || args.key === "tray_icon" || args.key === "tip_highlight" || args.key === "live_trend") s.settings[args.key] = args.value === "on";
        const keep = String(args.key).startsWith("keep_on.") ? s.settings.accuracy_paused.find((p) => `keep_on.${p.scope}` === args.key) : undefined;
        if (String(args.key).startsWith("keep_on.") && !keep) {
          out = { ok: false, message: "Not changed: AIQ hasn't paused tips for that." };
          break;
        }
        if (keep) keep.kept_on = args.value === "on";
        if (String(args.key).startsWith("project_name.")) {
          const p = s.projects.find((x) => `project_name.${x.key}` === args.key);
          const v = String(args.value).trim();
          if (p) [p.name, p.renamed] = v ? [v, true] : [p.key.split(/[\\/]/).filter(Boolean).pop() ?? p.key, false];
        }
        if (args.key === "next_rung_tips") {
          s.settings.next_rung_tips = args.value as Snapshot["settings"]["next_rung_tips"];
          s.settings.next_rung_on = args.value === "on" || (args.value === "auto" && !s.settings.guess_auto_off);
        }
        out = { ok: true };
      }
      break;
    case "forget_all":
      if (args.confirm !== "forget") out = { ok: false, message: "Type forget to confirm." };
      else {
        s.data = { ...s.data, events: 0, prompts: 0, turn_ends: 0, imported_events: 0, imported_sessions: 0, items: [], store_bytes: 0 };
        s.tasks = [];
        s.tips = [];
        s.home = { ...s.home, tasks_in_window: 0, imported_in_window: 0, by_tool: [], tips_today: 0, weeks: s.home.weeks.map((w) => ({ ...w, tasks: 0 })) };
        s.status.last_event_ms = null;
        out = { ok: true };
      }
      break;
    case "task":
      // A fixture with a page for each of several tasks (hard-tasks.json), else the one task.json page.
      out = f.tasks?.[args.taskId as string] ?? (f.task && f.task.task.task_id === args.taskId ? f.task : null);
      break;
    case "forget_item": {
      const item = s.data.items.find((i) => i.event_id === args.eventId && i.text != null);
      if (!item) out = { ok: false, message: "Not deleted: that item has no stored text to delete." };
      else {
        item.text = null;
        item.deleted = true;
        for (const p of f.task?.prompts ?? []) if (p.event_id === args.eventId) [p.text, p.deleted] = [null, true];
        out = { ok: true };
      }
      break;
    }
    case "guidance_flag": {
      if (args.job === "found") {
        // "Not useful" on Found for you, or its undo: a hide moves the find to the hidden list, an undo moves it
        // back (the example keeps what it took out, to put back).
        const [sec, key] = [args.taskType as FindSection, args.moveId as string];
        const list = ({ skill: s.found.skills, line: s.found.lines, best: s.found.best } as Record<string, { key: string }[]>)[sec];
        const id = `${sec}/${key}`;
        if (!list) out = { ok: false, message: "Not changed: no such kind of find." };
        else if (args.action === "flag") {
          const i = list.findIndex((x) => x.key === key);
          if (i >= 0) {
            const [item] = list.splice(i, 1);
            hiddenFinds.set(id, item);
            const it = item as { name?: string; line?: string; label?: string };
            s.found.hidden.push({ section: sec, key, title: it.name ?? it.line ?? `Best example: ${it.label}` });
          }
          out = { ok: true };
        } else {
          const item = hiddenFinds.get(id);
          if (item) list.push(item);
          hiddenFinds.delete(id);
          s.found.hidden = s.found.hidden.filter((h) => !(h.section === sec && h.key === key));
          out = { ok: true };
        }
        break;
      }
      // Written to the store even while the core is down (control falls back to a direct write).
      const k = s.coaching.kinds.find((x) => x.job === args.job && x.task_type === args.taskType);
      const other = k?.flagged?.find((f) => f.move_id === args.moveId);
      if (k && other && args.action === "undo") {
        k.flagged = k.flagged!.filter((f) => f !== other);
        out = { ok: true };
      } else if (!k || !k.next || k.next.move_id !== args.moveId) out = { ok: false, message: "Not changed: no such next step." };
      else {
        k.state = args.action === "flag" ? "flagged" : "coach";
        s.coaching.opportunities = s.coaching.kinds.filter((x) => x.state === "coach").slice(0, 3);
        out = { ok: true };
      }
      break;
    }
    case "tip_on":
      s.settings.tips_off = s.settings.tips_off.filter((t) => t !== args.tipId);
      out = { ok: true };
      break;
    case "tip_off":
      if (!s.settings.tips_off.includes(args.tipId as string)) s.settings.tips_off.push(args.tipId as string);
      out = { ok: true };
      break;
    case "connect_tools":
      if (f.fail?.includes(cmd)) {
        out = { ok: false, message: "AIQ couldn't connect your tools. Could not write the settings file. Run aiq install in a terminal to see why.", changed: [] };
        break;
      }
      for (const t of s.setup.tools) if (t.present) t.hooked = true;
      // aiq install turns background judging on when it was never set (the fixtures' "off" stands for unset here).
      s.settings.judge = "auto";
      out = { ok: true, changed: ["C:\\Users\\you\\.copilot\\hooks\\aiq.json"] };
      break;
    case "run_update":
      // The real shell closes the window after replying; the fixture only records the call. A "check" behaves
      // like upgrade.ps1 when the test sets `checkFinds`: a version stages it (waiting), "none" finds nothing,
      // "error" can't reach GitHub; it writes its check time. With `checkDue` set, Home's own timed asks
      // (check_if_due, check_on_open) run that check too, as the shell does once one is due.
      out = f.fail?.includes(cmd) ? { ok: false, message: "Could not start: updates run only for AIQ installed with install.ps1 on Windows." } : { ok: true };
      const asked = args.action === "check" || (f.checkDue && String(args.action).startsWith("check_"));
      if (asked && f.checkFinds !== undefined && !f.fail?.includes(cmd)) {
        const found = f.checkFinds;
        setTimeout(() => {
          s.update.checked_ms = Date.now();
          s.update.check_error = found === "error" ? "Unable to connect to the remote server" : null;
          if (found !== "none" && found !== "error") Object.assign(s.update, { note: "waiting", available: found, latest: found });
          else if (found === "none") s.update.latest = `v${s.update.running}`;
        }, 300);
      }
      break;
    case "disconnect_tool": {
      const t = s.setup.tools.find((x) => x.tool === args.tool);
      if (!t || !t.hooked) out = { ok: false, message: "Not changed: AIQ isn't connected to that tool.", changed: [] };
      else {
        t.hooked = false;
        const file = { copilot: "C:\\Users\\you\\.copilot\\hooks\\aiq.json", "claude-code": "C:\\Users\\you\\.claude\\settings.json", vscode: "C:\\Users\\you\\.vscode\\extensions\\extensions.json" };
        out = { ok: true, changed: [file[t.tool]] };
      }
      break;
    }
    case "include_folder":
      if (!s.status.core) out = { ok: false, message: "AIQ is starting, so this can't change yet. Try again in a moment." };
      else if (!s.home.set_aside.some((x) => x.folder === args.folder)) out = { ok: false, message: "Not changed: that folder is already counted." };
      else {
        s.home.set_aside = s.home.set_aside.filter((x) => x.folder !== args.folder);
        out = { ok: true };
      }
      break;
    case "set_aside_peek": {
      if (f.fail?.includes(cmd)) return Promise.reject(new Error("Couldn't look inside that folder. (AIQ-STORE-OPEN: the store is locked)"));
      const p = f.peek?.[String(args.folder)];
      out = p ?? { folder: args.folder, total: 0, read: 0, cleared: 0, groups: [], runs: [], hours: Array(24).fill(0) };
      break;
    }
    case "prompt_check":
    case "prompt_check_fix": {
      if (f.fail?.includes(cmd)) return Promise.reject(new Error("AIQ couldn't read the tools' history. (AIQ-STORE-OPEN: the store is locked)"));
      if (!f.check) return Promise.reject(new Error("No check in this fixture."));
      if (cmd === "prompt_check_fix") {
        const r = f.check.rows.find((x) => x.tool === args.tool);
        if (r) Object.assign(r, { state: "ok", connected: true, fix: null, say: "Your prompts are coming in.", missed: { sessions: 0, prompts: 0, first_ms: null, last_ms: null } });
        if (!f.check.rows.some((x) => x.state === "missing" || x.state === "off")) Object.assign(f.check, { state: "ok", head: "Every connected tool is reaching AIQ", sub: "Nothing is missing from the tools' own history in the last 7 days." });
      }
      out = structuredClone(f.check);
      break;
    }
    case "windows_security":
      if (f.fail?.includes(cmd)) return Promise.reject(new Error("AIQ couldn't read Windows Security's log."));
      out = f.security ?? { read: true, blocked: 0, flagged: 0, first_ms: null, newest_ms: null, home_flagged_ms: null, prompts_arrived: null, files: { state: "unknown", version: "", checked_at: null } };
      break;
    case "judge_preview":
      out = { ok: true, text: "AIQ analyzes each task you finish with AI.\n\n1 task is waiting to be analyzed. Nothing was sent.\n\nThe next task would be sent to your Copilot CLI like this:\n\n<task>refactor the login handler</task>" };
      break;
    case "open_privacy":
      out = { ok: true };
      break;
    case "diagnostics": {
      if (f.fail?.includes(cmd)) return Promise.reject(new Error("AIQ-STORE-OPEN: the store is locked"));
      const prompts = Boolean(args.prompts);
      const tasks = s.tasks.slice(0, 2).map((t) => ({
        task: t.task_id, tool: t.tool, folder: "A", prompts: t.prompts,
        ...(prompts ? { prompt_text: ["fix the flaky retry test in <path>"] } : {}),
        labels: [{ tool: t.tool, outcome: "error", model: "gpt-6.1-sol", ms: 1790, message: "error: unknown option '--x'" }],
        tip_path: [{ step: "label_asked" }, { step: "label_failed" }],
      }));
      const text = JSON.stringify({ about: { format: "aiq.diagnostics.v1", days: 14, prompts }, aiq: { version: s.update.running }, tasks }, null, 2) + "\n";
      out = { text, tasks: s.tasks.length, prompts: prompts ? tasks.length : 0, bytes: text.length, name: "aiq-diagnostics-2026-11-10-1640.json" };
      break;
    }
    case "save_diagnostics":
      out = f.fail?.includes(cmd)
        ? { ok: false, name: "", folder: "C:\\Users\\you\\Downloads", message: "Couldn't save the file in C:\\Users\\you\\Downloads. Nothing was saved. (Access is denied.)" }
        : { ok: true, name: "aiq-diagnostics-2026-11-10-1640.json", folder: "C:\\Users\\you\\Downloads", message: null };
      break;
    case "show_diagnostics":
      out = { ok: true };
      break;
    case "analyze_task":
      out = f.fail?.includes(cmd) ? { ok: false, message: "AIQ is already analyzing in the background. Try again in a few minutes." } : { ok: true };
      break;
    case "open_sign_in":
    case "open_tool_help":
      out = f.fail?.includes(cmd) ? { ok: false, message: "Couldn't open it. Open a terminal and run copilot, then /login." } : { ok: true };
      break;
    case "finish_setup":
      s.setup.done = true;
      out = s;
      break;
    case "tour_seen":
      s.setup.tour_seen = true;
      out = s;
      break;
    default:
      return Promise.reject(new Error(`unknown command ${cmd}`));
  }
  return Promise.resolve(structuredClone(out) as T);
}

export const api = {
  snapshot: () => invoke<Snapshot>("snapshot"),
  pause: (on: boolean) => invoke<Snapshot>("pause", { on }),
  teamTips: (action: TeamAction, value?: string) => invoke<Snapshot>("team_tips", { action, value: value ?? null }),
  setSetting: (key: SettingKey, value: string) => invoke<Outcome>("set_setting", { key, value }),
  forgetAll: (confirm: string) => invoke<Outcome>("forget_all", { confirm }),
  task: (taskId: string) => invoke<TaskDetail | null>("task", { taskId }),
  forgetItem: (eventId: string) => invoke<Outcome>("forget_item", { eventId }),
  finishSetup: () => invoke<Snapshot>("finish_setup"),
  /** The tour was taken, skipped or declined: Home stops offering it. */
  tourSeen: () => invoke<Snapshot>("tour_seen"),
  /** Connect every tool found but not hooked yet (runs `aiq install --yes`). */
  connectTools: () => invoke<{ ok: boolean; message?: string; changed: string[] }>("connect_tools"),
  /** "This doesn't fit" (flag, with a reason) or its undo, for one kind of task's next step. */
  guidanceFlag: (job: string, taskType: string, moveId: string, action: "flag" | "undo", reason: FlagReason | null) =>
    invoke<Outcome>("guidance_flag", { job, taskType, moveId, action, reason }),
  /** Turn a tip back on after "Don't show this again". */
  tipOn: (tipId: string) => invoke<Outcome>("tip_on", { tipId }),
  /** Settings' per-tip switch: turn a tip off before it shows (same as "Don't show this again"). */
  tipOff: (tipId: string) => invoke<Outcome>("tip_off", { tipId }),
  /** Settings' Disconnect: `aiq uninstall <tool> --yes`, which restores the tool's settings from AIQ's backup. */
  disconnectTool: (tool: ToolFound["tool"]) => invoke<{ ok: boolean; message?: string; changed: string[] }>("disconnect_tool", { tool }),
  /** Home's Include: AIQ watches a folder it set aside as automated again. */
  includeFolder: (folder: string) => invoke<Outcome>("include_folder", { folder }),
  /** Home's "Look inside": a set-aside folder's runs and their first prompts, read now with secrets removed. */
  setAsidePeek: (folder: string) => invoke<Peek>("set_aside_peek", { folder }),
  /** "Is AIQ getting your prompts?": each tool against its own history (`aiq check --json`). Reads only. */
  promptCheck: () => invoke<PromptCheck>("prompt_check"),
  /** The check's Reconnect / Connect: `aiq check --fix <tool>`, then the check again. */
  promptCheckFix: (tool: PromptCheckRow["tool"]) => invoke<PromptCheck>("prompt_check_fix", { tool }),
  /** What Windows Security did to AIQ in the last 7 days, and whether AIQ's files match the release (`aiq security --json`). Reads only. */
  windowsSecurity: () => invoke<WindowsSecurity>("windows_security"),
  /** What judging would send for the next task (`aiq judge --dry-run`). Nothing is sent. */
  judgePreview: () => invoke<{ ok: boolean; text: string }>("judge_preview"),
  /** The diagnostics file as it would be saved, for the dialog's preview. Nothing is saved or sent. */
  diagnostics: (prompts: boolean) => invoke<Diagnostics>("diagnostics", { prompts }),
  /** Save the file the dialog showed into Downloads. AIQ sends it nowhere. */
  saveDiagnostics: (prompts: boolean) => invoke<SavedFile>("save_diagnostics", { prompts }),
  /** Open the folder of the file just saved, with it selected (the shell knows which; no path is passed). */
  showDiagnostics: () => invoke<Outcome>("show_diagnostics"),
  /** Open the privacy page in the default browser (a fixed address). */
  openPrivacy: () => invoke<Outcome>("open_privacy"),
  /** Open the tool in a new terminal so the person can sign in (fixed command per tool). */
  openSignIn: (tool: "claude-code" | "copilot-cli") => invoke<Outcome>("open_sign_in", { tool }),
  /** Analyze one task now, whatever its retry wait says (`aiq judge --task`). Resolves when the run ends. */
  analyzeTask: (taskId: string) => invoke<Outcome>("analyze_task", { taskId }),
  /** Open the tool's install page in the default browser (a fixed address per tool). */
  openHelp: (tool: "claude-code" | "copilot-cli") => invoke<Outcome>("open_tool_help", { tool }),
  /** Install the waiting update or go back (AIQ home closes and reopens), or check now (it stays open);
   * `check_if_due` checks only when 15 minutes have passed since the last check (Home asks every minute);
   * `install_if_away` installs the waiting update after Home was in the background 10 minutes (design U5n). */
  runUpdate: (action: "install" | "install_if_away" | "rollback" | "check" | "check_if_due" | "check_on_open") => invoke<Outcome>("run_update", { action }),
};
