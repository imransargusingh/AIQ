// Mirrors crates/aiq-home/src/lib.rs `Snapshot` (aiq.home.v1). The UI tests load JSON that the Rust crate
// writes (tests/fixtures, from `cargo run -p aiq-home --example fixture`), so a renamed field fails them.
export interface Snapshot {
  schema: "aiq.home.v1";
  now_ms: number;
  offset_min: number;
  status: Status;
  home: Home;
  tasks: TaskRow[];
  tips: TipRow[];
  data: Data;
  settings: Settings;
  setup: Setup;
  coaching: Coaching;
  update: Update;
  /** One row per project with a task in the window, most room to grow first (design project-filter). */
  projects: Project[];
  /** Every open task's live rung trend (design live-rung-trend C), newest activity first; empty when none is open or it is off. */
  live: Live[];
  /** Sessions active within the idle gap whose first turn hasn't ended, newest activity first (the card says "starting"). */
  starting: Starting[];
  /** Each tool's newest event, newest first: the quiet Right now card says when each was last heard. */
  seen: Seen[];
  aside: Aside[];
  /** The rung guide: every next-step move in pack order (pack data, the same for everyone). */
  guide: GuideMove[];
  /** Where new tasks' tips went, today and over 7 days, and recent days with no tip (design tip-funnel). */
  tip_funnel: TipFunnels;
  /** The team tips file (aiq.team-tips.v1), read in place, and where it comes from. */
  team_tips?: TeamTips;
  /** Sync between the person's computers (aiq-core `sync::Status`); absent until the core first looked. */
  sync?: Sync;
  /** "Found for you": skills, instructions-file lines and own best examples from the last `found.window_days` days. */
  found: Found;
}

/** "Found for you" (aiq-home found.rs over aiq_domain::finds). Everything here is the person's own, on this computer. */
export interface Found {
  skills: SkillFind[];
  lines: LineFind[];
  best: BestFind[];
  /** Finds the person marked "Not useful", still found today: the page can bring each back. */
  hidden: HiddenFind[];
  sessions_read: number;
  sessions_with_steps: number;
  window_days: number;
  skill_min: number;
  skill_days: number;
  line_min: number;
  line_days: number;
}

export interface FoundStep {
  words: string;
  /** The person typed it ("You: commit"), not the agent. */
  by_you: boolean;
}

export type FindSection = "skill" | "line" | "best";

export interface HiddenFind {
  section: FindSection;
  key: string;
  title: string;
}

export interface SkillFind {
  /** What "Not useful" names; lines and best examples carry one too. */
  key: string;
  name: string;
  slug: string;
  sessions: number;
  days: number;
  steps: FoundStep[];
  usual_rung: number | null;
  /** The repo its sessions ran in. */
  repo: string | null;
  commands: string[];
  /** Newest first. */
  task_ids: string[];
  /** A SKILL.md to copy. AIQ never writes it. */
  draft: string;
}

export interface LineFind {
  key: string;
  said: string[];
  times: number;
  days: number;
  line: string;
  /** reminder: typed again and again; check: a check that kept failing in one repo. */
  source: "reminder" | "check";
  /** The repo it belongs to; null: every repo (the user-level file). */
  repo: string | null;
  /** The instructions file that repo already has ("AGENTS.md"). */
  file: string | null;
}

export interface BestFind {
  key: string;
  job: string;
  task_type: string;
  label: string;
  clean: number;
  lower: number;
  task_id: string;
  prompt: string;
  had: string[];
}

/** Mirrors aiq-core `sync::Status`: this computer, the choice, and the other computers as of the core's last pass. */
export interface Sync {
  id: string;
  name: string;
  /** on, off, or unset (never decided). */
  setting: "on" | "off" | "unset";
  /** Another computer's AIQ is reachable through Remote Desktop and the person hasn't chosen yet. */
  offer: { name: string } | null;
  /** The computer reached through Remote Desktop right now, when one is. */
  via: string | null;
  peers: SyncPeer[];
  pending: number;
  utc_ms: number;
  errors: string[];
}

export interface SyncPeer {
  id: string;
  name: string;
  version: string;
  /** ok, paused (off there), update (needs a newer AIQ here), waiting, error, away (out of reach now). */
  state: "ok" | "paused" | "update" | "behind" | "waiting" | "error" | "away";
  detail: string | null;
  last_ms: number | null;
  rows: number;
  /** Its change files applied here so far, and whole ones waiting to be applied (first sync: the whole history). */
  files_done?: number;
  files_left?: number;
}

/** Mirrors aiq-home `TeamTips`: one "Tool to try" per habit, from the person's team tips file. */
export interface TeamTips {
  set: boolean;
  /** Where the lines come from: download (the team's repo), chosen, off, sign_in, no_git, none. */
  state: "download" | "chosen" | "off" | "sign_in" | "no_git" | "none";
  /** This AIQ was built with a team repo to download from. */
  repo: boolean;
  /** Why the file can't be used, in AIQ's words. Tips show as usual. */
  problem: string | null;
  tools: TeamTool[];
  /** The source picked in Settings: the repo built into AIQ, a repo the person chose, a folder, or none. */
  source: "built_in" | "repo" | "folder" | "none";
  /** The repo address the person chose (never the built-in one). */
  chosen_repo: string | null;
  /** The folder the person chose. */
  folder: string | null;
  /** The last search's outcome code (downloaded, updated, unchanged, no_access, git_timeout, ...). */
  outcome?: string | null;
  /** When the last search ran (hourly or Refresh now), Unix ms. */
  checked_ms?: number | null;
  /** When AIQ's copy last reached the team's repo, Unix ms. */
  got_ms?: number | null;
}

export interface TeamTool {
  move_id: string;
  tool: string;
  how: string;
  link?: string;
}

/** Mirrors aiq-contracts `TipFunnels`. Counted from stored rows; the same reader as `aiq status`. */
export interface TipFunnels {
  today: TipFunnel;
  week: TipFunnel;
  /** Days before today, in the last 7, with 3 or more new tasks and no tip shown. Newest first. */
  droughts: TipDrought[];
}

export interface TipFunnel {
  days: number;
  tasks: number;
  kind_known: number;
  tip_found: number;
  no_tip: FunnelCount[];
  tips: number;
  held: FunnelCount[];
  waiting: number;
  expired: number;
  shown: FunnelCount[];
  opened: number;
  answered: number;
  /** Of the tip_found tasks: tip shown, and of those, opened. Never more than tip_found. */
  tip_shown: number;
  tip_opened: number;
  /** Progress checks the label recognised: no tip is due, so they are not in `tasks`. */
  no_tip_needed?: number;
  /** Other tips shown in the period: mid-task tips, and tips for tasks from before the funnel counted. */
  other_shown: number;
  /** Tasks with no tip, newest first (capped in Rust). */
  lost: FunnelTask[];
}

/** A count with its code and plain words (the words come from Rust: one definition). */
export interface FunnelCount {
  code: string;
  words: string;
  count: number;
  /** What helps, when the person can act on it; empty otherwise. */
  help?: string;
}

/** A new task that got no tip, and why. */
export interface FunnelTask {
  task_id: string;
  surface: string;
  first_ms: number;
  code: string;
  words: string;
  /** Lost at "Tip ready" (true) or at "Kind of task clear" (false). */
  kind_known: boolean;
  /** First words of the opening prompt, secrets removed; empty when not stored. */
  opening?: string;
  /** For a failed kind label: what the call ran into. */
  detail?: string;
}

export interface TipDrought {
  /** Local date, YYYY-MM-DD. */
  day: string;
  tasks: number;
  main_reason: FunnelCount | null;
}

export interface GuideMove {
  move_id: string;
  /** The rung the move climbs from (1 to 4). */
  step: number;
  /** A job id, or "any". */
  job: string;
  habit: string;
  why: string;
  try_this: string;
  starter: string;
  /** What the analysis counts as doing this habit. */
  counts: string;
  /** Its step is on hold: the guide shows the step as a placeholder, not this habit (Imran 2026-12-08). */
  held: boolean;
}

/** Mirrors crates/aiq-home `Starting`: a session whose first turn hasn't ended, so no estimate yet. */
export interface Starting {
  surface: string;
  first_ms: number;
  last_ms: number;
  prompts: number;
  working: boolean;
  /** Another of the person's computers it runs on (sync id); null = this computer. */
  computer?: string | null;
}

/** Mirrors crates/aiq-contracts `AsideNow`: one tool's newest activity AIQ left out as automated (up to 5 min stale). */
export interface Aside {
  surface: string;
  last_ms: number;
  /** projects, not-typed, aiq-check, session, folder, template, burst */
  reason: string;
  /** Prompts of this tool left out today (local day). */
  left_out_today: number;
  /** Prompts of this tool counted today (local day). */
  counted_today: number;
}

/** Mirrors crates/aiq-home `Seen`: one tool's newest event. */
export interface Seen {
  surface: string;
  last_ms: number;
  /** Another of the person's computers this activity came from (sync id); null = this computer. */
  computer?: string | null;
}

/** Mirrors crates/aiq-core `live_trend::LiveTrend` plus Home's task id and kind name. An estimate from what the
 * agent did; the judge's rung replaces it when the task ends. */
export interface Live {
  /** Another of the person's computers this task is open on (sync id); null = this computer. */
  computer?: string | null;
  surface: string;
  session: string;
  first_ms: number;
  last_ms: number;
  prompts: number;
  /** The agent is working on the last prompt. */
  working: boolean;
  /** The agent's newest turn run on its own after the person's last (a sub-agent's notice, autopilot's nudge): the
   * task is open on it. null/absent when the person's own turn is the newest. */
  agent_ms?: number | null;
  job: string | null;
  task_type: string | null;
  steps: { turn: number; at_ms: number; rung: number | null; recorded: boolean }[];
  rung: number | null;
  /** The first-prompt label is sure the task only checks on running work: it has no rung of its own. */
  checks_running_work: boolean;
  could: number | null;
  did_turns: number[];
  /** The work counted is looking things up (an answer or run job), not edits. */
  did_is_lookup: boolean;
  /** The first prompt had room for a goal and context; null when its text is gone. */
  brief: boolean | null;
  unrecorded: number[];
  /** For each of `unrecorded`: no_log, read_error, too_large, unparsed, no_start or not_read. */
  unrecorded_why: string[];
  subagents: number;
  tip: { card_id: string; turn: number; try_this: string } | null;
  task_id: string;
  kind: string | null;
  /** The task's folder, so a chip names its project under any project filter. */
  folder: string | null;
}

/** One project: tasks whose session ran in one folder (crates/aiq-home `Project`, design project-filter). */
export interface Project {
  /** The folder key the tasks carry (`TaskRow.folder`); "" for tasks with no folder recorded. */
  key: string;
  name: string;
  /** The person chose the name; false when AIQ named it from the folder. */
  renamed: boolean;
  tasks_in_window: number;
  judged: number;
  uncertain: number;
  no_rung: NoRungCounts;
  rungs: [number, number, number, number, number];
  most_common_rung: number | null;
  imported_in_window: number;
  weeks: { start_ms: number; tasks: number }[];
  by_tool: [string, number][];
  coaching: Coaching;
}

/** Auto-update (crates/aiq-core/src/update.rs `View`, design auto-update U5). */
export interface Update {
  /** False for a copy not installed with install.ps1: it never updates itself. */
  supported: boolean;
  mode: "auto" | "ask" | "off";
  running: string;
  note: "none" | "waiting" | "applied" | "failed" | "rolled_back" | "back_refused";
  available: string | null;
  blocked: string | null;
  from: string | null;
  at_ms: number | null;
  message: string | null;
  /** Why the last install failed, in the error's own words (folders cut); null from a script before 0.1.56. */
  reason: string | null;
  checked_ms: number | null;
  check_error: string | null;
  /** The newest release the last good check saw. */
  latest: string | null;
  can_rollback: boolean;
}

export interface Status {
  core: boolean;
  /** Only "failed" shows a banner; Home starts the core itself when none runs. */
  core_state: "running" | "busy" | "starting" | "failed";
  core_error: string | null;
  paused: boolean;
  store_found: boolean;
  last_event_ms: number | null;
  read_ms: number;
  error: string | null;
}

export interface Home {
  window_days: number;
  tasks_in_window: number;
  judged: number;
  /** Judged Uncertain: shown, never coached, not in `rungs`. */
  uncertain: number;
  /** Judged tasks with no rung of their own, by reason: not in `uncertain` or `rungs`. */
  no_rung: NoRungCounts;
  /** Judged, not-Uncertain tasks per current rung; index 0 = Assisted. */
  rungs: [number, number, number, number, number];
  most_common_rung: number | null;
  judge_today: JudgeToday;
  /** Where background analysis stands, for the first-run state (design first-run-analysis). */
  analysis: Analysis;
  imported_in_window: number;
  weeks: { start_ms: number; tasks: number }[];
  by_tool: [string, number][];
  set_aside: SetAside[];
  tips_today: number;
}

/** "Look inside" a set-aside folder (`aiq aside <folder> --json`): read just now from each tool's own history,
 * secrets removed, nothing stored. */
export interface Peek {
  folder: string;
  /** Every run left out here. */
  total: number;
  /** Runs read, newest first (at most 1,000). */
  read: number;
  /** Of those, runs whose history the tool has cleared. */
  cleared: number;
  /** Runs that started with the same first prompt, busiest first. */
  groups: { text: string; runs: number; surfaces: string[]; last_ms: number | null }[];
  /** The runs read, newest first. */
  runs: { at_ms: number | null; surface: string; why: string; group: number | null; found: boolean }[];
  /** Every run's start by local hour (0 = midnight). */
  hours: number[];
}

/** A folder AIQ leaves out of coaching (design aiq-home-app D11). */
export interface SetAside {
  /** The full folder path (key). */
  folder: string;
  /** aiq-check, template, burst. */
  reason: string;
  since_ms: number;
  /** AIQ's own check and probe folders: folded into one line. */
  own: boolean;
  /** Sessions AIQ left out here (live and imported). */
  runs: number;
  /** The newest of them; null when none is recorded. */
  last_ms: number | null;
  /** The person's own tasks here in the window, which AIQ kept. */
  kept: number;
}

export interface TaskRow {
  task_id: string;
  tool: string;
  folder: string | null;
  first_ms: number;
  last_ms: number;
  prompts: number;
  origin: "live" | "imported";
  /** The tool's session the task's first prompt came from (Day view lanes). */
  session: string;
  /** Times of the task's prompts, in order (Day view ticks). */
  prompt_ms: number[];
  /** code_change, write_doc, ask_research, run_ship or unclassified once judged. */
  job: string | null;
  rung: number | null;
  judgment: TaskJudgment | null;
  /** Another of the person's computers this task ran on (sync id); null = this computer. */
  computer?: string | null;
  /** The Copilot client that ran the task's session, as Copilot names it ("github/autopilot" is the GitHub Copilot
   *  app); absent when not recorded. Name the tool with `taskTool`. */
  client?: string;
  /** The kind from the task's first-prompt label, the estimate Home's Right now card names; absent without a sure
   *  label. Shown only until the analysis names the job (`job`). `kind` is in words. */
  so_far?: { job: string; kind: string | null };
}

/** One task's current judgment. Model-written text (evidence, gap, blockers) is plain text: render as text only. */
export interface TaskJudgment {
  judged_ms: number;
  state: "judged" | "uncertain" | "right_rung" | "blocked";
  current: number;
  potential: number;
  ceiling: number;
  current_confidence: number;
  potential_confidence: number;
  job: string;
  coachable: boolean;
  evidence: string[];
  gap: string;
  blockers: string[];
  provider: "claude-code" | "copilot-cli";
  model: string | null;
  read_prompts: number;
  read_chars: number;
  read_actions: boolean;
  versions: string;
  task_type: string | null;
  task_type_label: string | null;
  /** Why the task has no rung of its own and is never coached; null when it keeps its rung. `current`, `potential`
   *  and `state` keep what the analysis said, so no view may show them for such a task. */
  no_rung: NoRung | null;
}

/** Why a task has no rung of its own (the ids of aiq-domain `coach::NoRung`). */
export type NoRung = "progress_check" | "release_notice";

/** How many tasks have no rung of their own, by reason (aiq-domain `coach::NoRungCounts`). Home, each project
 *  and the split carry one beside their `uncertain` count. */
export type NoRungCounts = Record<NoRung, number>;

/** Coaching from rung results (design coaching-from-rungs). Every number is derived from judgments. */
export interface Coaching {
  /** up: not finished, with a next step at least one rung up; up_to: the rung those steps reach most often. */
  split: { tasks: number; finished: number; could: number; needs: number; uncertain: number; no_rung: NoRungCounts; up: number; up_to: number | null };
  /** The split shows with at least this many judged, not-Uncertain tasks. */
  split_min: number;
  /** The rule shown under "Tasks agents finished". */
  rule: string;
  weeks: { start_ms: number; tasks: number; finished: number }[];
  week_min: number;
  /** At most 3 kinds of task with a next step, ranked. */
  opportunities: KindRow[];
  kinds: KindRow[];
  habits: HabitRow[];
  habits_imported: boolean;
  /** Judged before kinds of task existed. */
  untyped: number;
  /** Each kind's typical rung, last `progress_days` against the `progress_days` before. Moved up first. */
  progress: ProgressRow[];
  progress_days: number;
  /** Judged tasks each half needs before AIQ says a kind moved. */
  progress_min: number;
  /** Habits whose use in one kind of task changed by more than chance, same halves as `progress`. Growing first. */
  habit_changes: HabitChange[];
  /** Tasks where a habit fits, in each half, before AIQ says it changed. */
  habit_change_min: number;
  /** The rung mix's change and the kind chart's split: last `shift_days` against the `shift_days` before. */
  shift_days: number;
  /** Steps up each kind of task took over the whole history, newest first. Whole record: the same under a project. */
  milestones: Milestone[];
  /** Kinds partway to their next milestone, closest first. */
  milestones_near: NearMilestone[];
  /** Moves still holding, highest rung first. Whole record only. */
  milestones_moving: MovingUp[];
  /** A rung counts as reached with `milestone_tasks` tasks at it within `milestone_days`. */
  milestone_tasks: number;
  milestone_days: number;
  /** Days in a row a typical-rung move must hold before it is a "moved up" milestone. */
  milestone_hold_days: number;
}

export interface Milestone {
  job: string;
  task_type: string;
  label: string;
  /** reached: `milestone_tasks` tasks at `rung` or higher within `milestone_days`; moved_up: the typical rung rose by more than chance and held `milestone_hold_days`. */
  kind: "reached" | "moved_up";
  rung: number;
  from_rung: number | null;
  earned_ms: number;
  /** The kind's first task at `rung` or higher. */
  first_ms: number;
}

/** A typical-rung move that shows today but hasn't held `milestone_hold_days` yet: "moving up", not a milestone. */
export interface MovingUp {
  job: string;
  task_type: string;
  label: string;
  rung: number;
  from_rung: number;
  /** Days in a row it has held, today included. */
  held_days: number;
}

export interface NearMilestone {
  job: string;
  task_type: string;
  label: string;
  rung: number;
  have: number;
}

export interface HabitChange {
  job: string;
  task_type: string;
  label: string;
  move_id: string;
  habit: string;
  earlier_seen: number;
  earlier_eligible: number;
  recent_seen: number;
  recent_eligible: number;
  /** "up": growing; "down": less often lately. */
  dir: "up" | "down";
}

export type Trend = "up" | "down" | "same" | "too_few";

export interface ProgressRow {
  job: string;
  task_type: string;
  label: string;
  /** Judged, not-Uncertain tasks in the last `progress_days`, and in the `progress_days` before. */
  recent: number;
  earlier: number;
  uncertain: number;
  recent_rung: number | null;
  earlier_rung: number | null;
  trend: Trend;
  /** Each analyzed task of this kind in both halves, oldest first: the Kind page's "Moving up?" chart. Older
   *  snapshots omit it. */
  points?: ProgressPoint[];
}

export interface ProgressPoint {
  task_id: string;
  first_ms: number;
  rung: number;
  uncertain: boolean;
}

export type KindState = "coach" | "too_few" | "right_rung" | "blocked" | "not_sure" | "flagged";

export interface KindRow {
  job: string;
  task_type: string;
  label: string;
  tasks: number;
  uncertain: number;
  per_week: number;
  today: number | null;
  potential: number | null;
  state: KindState;
  next: MoveOut | null;
  /** Steps flagged "This doesn't fit" for this kind that `next` skipped, each with its own Undo. */
  flagged?: MoveOut[];
  ranked_last: boolean;
  last_task_id: string | null;
  /** The judge's own words: plain text only (TR-5). */
  last_gap: string | null;
  task_ids: string[];
}

export interface MoveOut {
  move_id: string;
  habit: string;
  why: string;
  try_this: string;
  starter: string;
}

export interface HabitRow {
  job: string;
  move_id: string;
  name: string;
  state: "not_yet" | "tried" | "adopted";
  eligible: number;
  seen: number;
  moved_to: "tried" | "adopted" | null;
  moved_ms: number | null;
  /** The move was back from Adopted to Tried. */
  moved_back: boolean;
}

/** Background analysis, all measured from the store and the run lock; nothing estimated except `done_by_ms`. */
export interface Analysis {
  /** off: the person turned analysis off · paused: AIQ is paused · blocked: the last call to a tool failed so
   *  that no task of that tool can be analyzed · working: tasks wait and today's share is not used up ·
   *  today_done: tasks wait for tomorrow's share · done: nothing waits. */
  state: "off" | "paused" | "blocked" | "working" | "today_done" | "done";
  /** Finished tasks with no analysis yet (any age), that AIQ will analyze. */
  waiting: number;
  /** Tasks with a current analysis (any age). */
  analyzed: number;
  /** Tasks analyzed since local midnight, and the daily share. */
  today: number;
  daily: number;
  /** A run holds the lock right now. */
  running: boolean;
  /** The day the waiting tasks are all analyzed at `daily` a day; null when nothing waits. */
  done_by_ms: number | null;
  /** Why analysis can't run, and for which tool. Null unless state is blocked. */
  blocked: { tool: "claude-code" | "copilot-cli"; why: "missing" | "not_signed_in" | "failing"; since_ms: number } | null;
}

export interface JudgeToday {
  tasks: number;
  calls: number;
  failed_calls: number;
  /** Sum the tool reported; null = not recorded (Copilot reports none). */
  cost_usd: number | null;
}

export interface TipRow {
  card_id: string;
  tool: string;
  delivered_ms: number;
  noticed: string;
  why: string;
  try_this: string;
  opened: boolean;
  /** The pack's tip id: `next_rung.<move>` for a next-step tip; "" when the card couldn't be read. */
  tip_id: string;
  /** A next-step tip's habit in the first judged tasks after it where it fits; null for tips with no habit. */
  after: { seen: number; checked: number } | null;
  /** The task the tip came from (its page); null when not recorded. */
  task_id: string | null;
  /** The person's newest answer to the tip; null when not answered. */
  answer: "helpful" | "not_helpful" | "snooze" | "off" | null;
}

export interface Data {
  events: number;
  prompts: number;
  turn_ends: number;
  imported_sessions: number;
  imported_events: number;
  store_bytes: number;
  items: Item[];
  items_capped: boolean;
  location: string;
}

export interface Item {
  event_id: string;
  ts_ms: number;
  tool: string;
  kind: "prompt" | "stop";
  text: string | null;
  deleted: boolean;
}

export interface Settings {
  daily_cap: number;
  copilot_tip_stays: "next-prompt" | "two-prompts-or-5-min" | "until-opened";
  /** Where tips show; each on unless the person turned it off. */
  copilot_tip_in_chat: boolean;
  tip_popup: boolean;
  /** AIQ's icon next to the Windows clock. */
  tray_icon: boolean;
  tip_highlight: boolean;
  /** Show where the open task is heading: Home's Right now card and the Copilot CLI status line. */
  live_trend: boolean;
  judge: "auto" | "off";
  judge_daily_tasks: number;
  /** When judging was last switched on or off; null when it was never switched. */
  judge_since_ms: number | null;
  /** Read Copilot's own history file for messages sent while the agent works. */
  copilot_mid_turn: "on" | "off";
  /** At each turn's end, count what the agent did (tool calls, commands, files, sub-agents). */
  agent_actions: "on" | "off";
  next_rung_tips: "auto" | "on" | "off";
  /** Next-step tips may show now. */
  next_rung_on: boolean;
  guess_checked: number;
  guess_right: number;
  guess_auto_off: boolean;
  /** Tips turned off with "Don't show this again". */
  tips_off: string[];
  /** Every next-step tip AIQ can show, in pack order. */
  next_tips: NextTip[];
  /** Jobs and kinds of task whose next-step tips the accuracy check paused (still paused first). */
  accuracy_paused: PausedScope[];
}

/** A job or kind of task the accuracy check paused: a second model agreed with the judge under 8 in 10. */
export interface PausedScope {
  /** run_ship or code_change/fix_bug. */
  scope: string;
  /** "Run or ship it" or "Code a change: Fixing a bug". */
  label: string;
  agreed: number;
  checked: number;
  /** The person chose "Keep showing" for this evidence. */
  kept_on: boolean;
}

export interface NextTip {
  tip_id: string;
  habit: string;
  /** code_change, write_doc, ask_research, run_ship or any. */
  job: string;
}

/** A command's answer: done, or a sentence the person can act on. */
export type Outcome = { ok: true } | { ok: false; message: string };

/** First-run setup (design aiq-home-deferred-pages E5–E7). */
export interface Setup {
  done: boolean;
  /** The tour was taken, skipped or declined once, so Home doesn't offer it again. */
  tour_seen: boolean;
  tools: ToolFound[];
}

export interface ToolFound {
  /** vscode: AIQ's VS Code extension (it shows tips; Copilot's hooks see the prompts). */
  tool: "claude-code" | "copilot" | "vscode";
  hooked: boolean;
  present: boolean;
  install: string;
}

/** One task with its prompts, from the `task` command (crates/aiq-home/src/detail.rs). */
export interface TaskDetail {
  task: TaskRow;
  prompts: TaskPromptText[];
  /** Where this task's analysis stands (DC-055): read from the store and judge.log, never forecast. */
  analysis: TaskAnalysis;
  /** The tip shown for this task, the one AIQ held back, or why there was none (design task-tips). */
  tips: TaskTips;
  read_ms: number;
}

export interface TaskTips {
  /** Tip history's rows for this task, newest first. */
  shown: TipRow[];
  /** The newest tip decided for this task and never shown; null when none. */
  held: HeldTip | null;
  /** The tip funnel's last step for this task; null when not recorded (before 8 Nov, imported, still running). */
  step: string | null;
  step_words: string;
  step_help: string;
}

export interface HeldTip {
  card_id: string;
  decided_ms: number;
  noticed: string;
  try_this: string;
  tip_id: string;
  outcome: "show_ready" | "hold" | "drop";
  reason: string;
  reason_words: string;
  reason_help: string;
}

export interface TaskAnalysis {
  state: "analyzed" | "elsewhere" | "off" | "paused" | "no_tool" | "blocked" | "open" | "gave_up" | "retrying" | "today_done" | "queued";
  /** open: when the task counts as finished. */
  closes_ms: number | null;
  /** retrying: when AIQ tries again. */
  next_try_ms: number | null;
  tries: number;
  last_try_ms: number | null;
  /** What went wrong on the newest failed try, in AIQ's words; null when not recorded. */
  reply: string | null;
  /** queued: newer waiting tasks AIQ analyzes first. */
  ahead: number;
  blocked: { tool: "claude-code" | "copilot-cli"; why: "missing" | "not_signed_in" | "failing"; since_ms: number } | null;
}

export interface TaskPromptText {
  event_id: string;
  ts_ms: number | null;
  text: string | null;
  deleted: boolean;
}

/** The diagnostics file as the dialog previews it (crates/aiq-home/src/diagnostics.rs `Diagnostics`). */
export interface Diagnostics {
  text: string;
  tasks: number;
  /** Prompts written into the file: 0 unless the person ticked "Include my prompts". */
  prompts: number;
  bytes: number;
  name: string;
}

/** What "Save to Downloads" did (apps/home/src-tauri `Saved`). */
export interface SavedFile {
  ok: boolean;
  name: string;
  folder: string;
  message: string | null;
}

/** "Is AIQ getting your prompts?" (`aiq check --json`, crates/aiq/src/check.rs `Check`): each connected tool against
 *  its own history on this computer. The sentences are written in Rust once, so Home and the CLI say the same. */
export interface PromptCheck {
  checked_ms: number;
  days: number;
  state: "ok" | "warn" | "paused" | "stopped";
  head: string;
  sub: string;
  rows: PromptCheckRow[];
  not_read: string[];
  /** Windows Defender blocks naming AIQ in the window; null when not read. */
  defender_blocks: number | null;
  save_errors: number;
}

/** What Windows Security did to AIQ in the last 7 days (`aiq security --json`, crates/aiq/src/security.rs `Report`). */
export interface WindowsSecurity {
  /** False when Defender's log couldn't be read: Home says nothing. */
  read: boolean;
  /** "Risky action blocked" (event 1121) naming AIQ. */
  blocked: number;
  /** Antivirus detections naming an AIQ file (1116/1117, once per detection). */
  flagged: number;
  first_ms: number | null;
  newest_ms: number | null;
  home_flagged_ms: number | null;
  /** From the last prompt check: true every prompt arrived, false some didn't, null no fresh check. */
  prompts_arrived: boolean | null;
  files: { state: "match" | "differ" | "unknown"; version: string; checked_at: string | null };
}

export interface PromptCheckRow {
  tool: "claude-code" | "copilot" | "vscode";
  name: string;
  state: "ok" | "quiet" | "missing" | "off" | "absent";
  say: string;
  installed: boolean;
  connected: boolean;
  last_ms: number | null;
  missed: { sessions: number; prompts: number; first_ms: number | null; last_ms: number | null };
  left_out_today: number;
  maybe_automated: number;
  fix: "reconnect" | "connect" | "diagnostics" | null;
}
