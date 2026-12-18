//! `aiq core`: single instance per OS user. One listener thread hands parsed frames to one writer thread
//! over a bounded channel; the writer owns the store.
use crate::counters::Counters;
use crate::ipc;
use crate::pack::BundledPack;
use crate::paths::{Paths, write_user_only};
use crate::service::{SETTING_TIP_HIGHLIGHT, Service, TipLineOut, VSCODE};
use crate::spool;
use crate::sysclock::SystemClock;
use aiq_contracts::codes;
use aiq_contracts::event::EventV1;
use aiq_contracts::frames::{
    MAX_FRAME_BYTES, OkReply, Request, ShowReply, SpoolLine, StatusReply, TakeCardReply, TipLineReply,
};
use aiq_domain::PackSource;
use aiq_store::Store;
use interprocess::local_socket::traits::ListenerExt as _;
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::time::{Duration, Instant};
use tracing::{error, info, warn};

pub const CHANNEL_CAPACITY: usize = 1024;
/// simplify: a thread per connection, capped. Ceiling: a same-user process holding 64 idle connections
/// makes hooks fail open (accepted threat: same-user software). Upgrade trigger: Phase 2 VS Code streams.
pub const MAX_CONNECTIONS: usize = 64;
const TICK: Duration = Duration::from_secs(30);
const CLI_TIMEOUT: Duration = Duration::from_secs(5);
/// Renderers (status line, VS Code poll) wait at most this long; they are never queued behind a full channel.
pub const RENDER_WAIT: Duration = Duration::from_millis(50);

impl Cmd {
    /// The command's name in the writer's timing line (`core.tip_line_timing`'s `before`).
    pub fn kind(&self) -> &'static str {
        match self {
            Cmd::TipFeedback { .. } => "tip_feedback",
            Cmd::GuidanceFlag { .. } => "guidance_flag",
            Cmd::Ingest { .. } => "ingest",
            Cmd::TakeCard { .. } => "take_card",
            Cmd::Shown { .. } => "shown",
            Cmd::Status { .. } => "status",
            Cmd::Show { .. } => "show",
            Cmd::TipLine { .. } => "tip_line",
            Cmd::TakeCardAny { .. } => "take_card_any",
            Cmd::Setting { .. } => "setting",
            Cmd::IncludeFolder { .. } => "include_folder",
            Cmd::ForgetItem { .. } => "forget_item",
            Cmd::KindLabel { .. } => "kind_label",
            Cmd::DrainSpool => "drain_spool",
            Cmd::Shutdown { .. } => "shutdown",
        }
    }
}

/// Where a status-line render's time went, from the request's arrival to the writer's reply. Logged as
/// `core.tip_line_timing` only when the reply missed [`RENDER_WAIT`], so `AIQ-TIP-LINE-LATE` says why: the writer was
/// still busy with another command (`queue_ms`, and that command in `before`/`before_ms`), a spool drain ran first
/// (`spool_ms`), or the render itself was slow (`line_ms`, `presence_ms`). Before (2026-12-17) a late line logged only
/// `wait_ms=50`, and 455 of 532 late lines on the laptop had no other core line within 3 s to explain them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TipLineTiming {
    /// Arrival to the writer taking the command off the queue.
    pub queue_ms: u64,
    /// The spool drain the writer ran before this command.
    pub spool_ms: u64,
    /// `Service::tip_line`: the tip, the quiet line or the trend.
    pub line_ms: u64,
    /// The update and prompts-missing files and the presence line.
    pub presence_ms: u64,
    /// Arrival to the reply sent.
    pub total_ms: u64,
    /// The writer's previous command, and how long it held the writer.
    pub before: &'static str,
    pub before_ms: u64,
}

impl TipLineTiming {
    /// The reply came after the connection thread's wait: the status line got its stand-in line.
    pub fn late(&self) -> bool {
        self.total_ms > RENDER_WAIT.as_millis() as u64
    }

    /// One `core.tip_line_timing` line when the reply was late; nothing when it came in time.
    pub fn log(&self, surface: &str) {
        if self.late() {
            info!(
                aiq.surface = surface,
                queue_ms = self.queue_ms,
                spool_ms = self.spool_ms,
                line_ms = self.line_ms,
                presence_ms = self.presence_ms,
                total_ms = self.total_ms,
                before = self.before,
                before_ms = self.before_ms,
                "core.tip_line_timing"
            );
        }
    }
}

/// What the writer knew when it took a command: when, the spool drain it ran first, and its work before that.
#[derive(Debug, Clone, Copy)]
pub struct Writer {
    pub picked: Instant,
    pub spool_ms: u64,
    pub before: (&'static str, u64),
}

/// The writer's answer to a status-line refresh, and where its time went (`TipLineTiming`, logged by the caller).
pub fn answer_tip_line<C: aiq_domain::clock::Clock>(
    svc: &mut Service<C>,
    paths: &Paths,
    surface: &str,
    session: Option<&str>,
    received: Instant,
    at: Writer,
    reply: mpsc::Sender<TipLineReply>,
) -> TipLineTiming {
    let t = Instant::now();
    let plain = !svc.switch_on(SETTING_TIP_HIGHLIGHT);
    let out = svc.tip_line(surface, session);
    let line_ms = ms(t.elapsed());
    let t = Instant::now();
    let (waiting, gaps) = presence_facts(paths, svc);
    let out = svc.with_presence(out, surface, session, waiting, &gaps);
    let presence_ms = ms(t.elapsed());
    // Copilot CLI may name the team's tool (team tips file); it shows only when the line still fits.
    let tool = match &out {
        Some(TipLineOut::Full(c)) => {
            crate::team_tips::load(paths).and_then(|t| crate::team_tips::tool_for_tip(&t, &c.tip_id).map(str::to_owned))
        }
        _ => None,
    };
    let _ = reply.send(tip_line_reply(out, plain, tool.as_deref()));
    TipLineTiming {
        queue_ms: ms(at.picked.saturating_duration_since(received)),
        spool_ms: at.spool_ms,
        line_ms,
        presence_ms,
        total_ms: ms(received.elapsed()),
        before: at.before.0,
        before_ms: at.before.1,
    }
}

fn ms(d: Duration) -> u64 {
    d.as_millis() as u64
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoreError {
    pub code: &'static str,
    pub detail: String,
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

pub enum Cmd {
    TipFeedback {
        card_id: Option<String>,
        tip_id: Option<String>,
        answer: String,
        surface: String,
        reply: mpsc::Sender<Result<(), String>>,
    },
    GuidanceFlag {
        job: String,
        task_type: String,
        move_id: String,
        action: String,
        reason: Option<String>,
        note: Option<String>,
        reply: mpsc::Sender<Result<(), String>>,
    },
    Ingest {
        event: EventV1,
        trace_id: Option<String>,
    },
    TakeCard {
        event: EventV1,
        trace_id: Option<String>,
        received: Instant,
        wait_ms: u64,
        reply: mpsc::Sender<TakeCardReply>,
    },
    /// The turn-end hook printed the tip it took (DC-022).
    Shown {
        card_id: String,
        surface: String,
        session: String,
    },
    Status {
        reply: mpsc::Sender<StatusReply>,
    },
    Show {
        card_id: String,
        opened_on: String,
        reply: mpsc::Sender<ShowReply>,
    },
    TipLine {
        surface: String,
        session: Option<String>,
        /// When the connection thread read the request: the writer's queue wait is measured from here.
        received: Instant,
        reply: mpsc::Sender<TipLineReply>,
    },
    TakeCardAny {
        surface: String,
        received: Instant,
        reply: mpsc::Sender<TakeCardReply>,
    },
    Setting {
        key: String,
        value: String,
        reply: mpsc::Sender<Result<(), String>>,
    },
    IncludeFolder {
        folder: String,
        reply: mpsc::Sender<Result<(), String>>,
    },
    ForgetItem {
        event_id: String,
        reply: mpsc::Sender<Result<(), String>>,
    },
    KindLabel {
        task_id: String,
    },
    DrainSpool,
    Shutdown {
        reply: mpsc::Sender<()>,
    },
}

/// Run the core until it is killed or told to forget everything.
pub fn run(paths: &Paths) -> Result<(), CoreError> {
    run_with(paths, None, None)
}

/// `run`, with the background kind labeller (design kind-label) and the one list of counted tasks (DC-171) the `aiq`
/// binary provides.
pub fn run_with(
    paths: &Paths,
    labeller: Option<crate::service::LabelRequester>,
    task_list: Option<crate::coaching::TaskList>,
) -> Result<(), CoreError> {
    let fail = |code: &'static str| move |e: std::io::Error| CoreError { code, detail: e.to_string() };
    paths.ensure_dirs().map_err(fail(codes::STORE_OPEN))?;
    let mut lock_opts = std::fs::OpenOptions::new();
    lock_opts.create(true).truncate(false).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        lock_opts.mode(0o600);
    }
    let lock = lock_opts.open(paths.core_lock()).map_err(fail(codes::CORE_ALREADY_RUNNING))?;
    if lock.try_lock().is_err() {
        return Err(CoreError { code: codes::CORE_ALREADY_RUNNING, detail: "another aiq core holds the lock".into() });
    }
    crate::logging::init(&paths.log());
    let counters = Arc::new(Counters::default());
    let started = (|| {
        let pack = BundledPack.load().map_err(|d| CoreError { code: codes::STORE_OPEN, detail: d })?;
        let store = Store::open(&paths.db()).map_err(|e| CoreError { code: e.code, detail: e.detail })?;
        let mut svc = Service::new(store, pack, SystemClock, counters.clone())
            .map_err(|e| CoreError { code: e.code, detail: e.detail })?;
        svc.set_copilot_home(crate::copilot_seen::log_home(paths));
        Ok::<_, CoreError>(svc)
    })();
    let mut svc = match started {
        Ok(mut s) => {
            s.set_popup(Box::new(crate::popup::show));
            s
        }
        Err(e) => {
            error!(error.code = e.code, "core failed to start");
            let _ = write_user_only(&paths.core_error(), format!("{e}\n").as_bytes());
            return Err(e);
        }
    };
    let _ = std::fs::remove_file(paths.core_error());
    // A core is running again, so AIQ is no longer quit: the next core-down prompt starts one as before.
    crate::autostart::clear_quit(paths);
    if let Some(l) = labeller {
        svc.set_label_requester(l);
    }
    svc.set_pause_flag(paths.pause_flag());
    svc.set_data_dir(paths.data.clone());
    if let Some(t) = task_list {
        svc.set_task_list(t);
    }

    let token = ipc::new_token();
    write_user_only(&paths.token(), token.as_bytes()).map_err(fail(codes::STORE_OPEN))?;
    let listener = ipc::listen(paths).map_err(fail(codes::CORE_ALREADY_RUNNING))?;
    // The version is read from here after an update (a read-only check cannot run `aiq --version`).
    // app_package: the app this core counts as part of (DC-201): Windows closes it when that app updates.
    let app_package = crate::autostart::app_package();
    info!(
        pid = std::process::id(),
        version = env!("CARGO_PKG_VERSION"),
        app_package = app_package.as_deref().unwrap_or("none"),
        "core started"
    );
    // Windows starts AIQ at sign-in from here on (design aiq-home-app, "Core down"). Off the start path.
    let login_paths = paths.clone();
    std::thread::spawn(move || match crate::autostart::ensure_login_start(&login_paths) {
        Ok(true) => info!("AIQ now starts when you sign in to Windows"),
        Ok(false) => {}
        Err(e) => warn!(error.code = codes::CORE_LOGIN_START, error = %e, "could not set AIQ to start at sign-in"),
    });

    // Team tips: download the team's file at start and every hour, so nobody runs a step (Imran 2026-11-08). A file
    // in a code folder is never used by itself (Imran 2026-12-02).
    let tips_paths = paths.clone();
    std::thread::spawn(move || {
        loop {
            let outcome = crate::team_tips::refresh_found(&tips_paths);
            info!(team_tips.outcome = outcome, "team_tips.search");
            std::thread::sleep(Duration::from_secs(3600));
        }
    });

    // Sync between the person's computers (design multi-machine-sync): its own thread and store connection, a pass a
    // minute. Does nothing until the person chooses "Keep in sync" (or another of their computers joins this one).
    let sync_paths = paths.clone();
    std::thread::spawn(move || crate::sync::run(sync_paths));

    let (tx, rx) = mpsc::sync_channel::<Cmd>(CHANNEL_CAPACITY);
    let writer_paths = paths.clone();
    let writer_counters = counters.clone();
    let writer = std::thread::spawn(move || writer_loop(svc, rx, &writer_paths, &writer_counters));
    // Drain what hooks spooled while the core was down before serving new frames.
    let _ = tx.send(Cmd::DrainSpool);

    let active = Arc::new(AtomicUsize::new(0));
    for conn in listener.incoming() {
        let Ok(stream) = conn else { continue };
        if active.load(Ordering::SeqCst) >= MAX_CONNECTIONS {
            drop(stream);
            continue;
        }
        active.fetch_add(1, Ordering::SeqCst);
        let (tx, token, counters, active, paths) =
            (tx.clone(), token.clone(), counters.clone(), active.clone(), paths.clone());
        std::thread::spawn(move || {
            handle(stream, &token, &tx, &counters, &paths);
            active.fetch_sub(1, Ordering::SeqCst);
        });
        if writer.is_finished() {
            break;
        }
    }
    Ok(())
}

fn writer_loop(mut svc: Service<SystemClock>, rx: Receiver<Cmd>, paths: &Paths, counters: &Counters) {
    let mut rechecked = std::time::Instant::now();
    // Before the first drain: what the last core was holding goes back into the spool.
    let mut held = HeldKeep::start(paths, counters);
    // The writer's last piece of work and how long it took, for a late status line's timing (`TipLineTiming`).
    let mut before: (&'static str, u64) = ("none", 0);
    let shutdown = loop {
        // A prompt waiting for its transcript record is re-read soon, not at the next hook (`Service::held_wait`),
        // whether the core is idle or busy.
        let wait = svc.held_wait();
        if let Some(w) = wait
            && rechecked.elapsed() >= w
        {
            let t = Instant::now();
            svc.recheck_held();
            rechecked = std::time::Instant::now();
            held.sync(&svc, counters);
            before = ("recheck_held", ms(t.elapsed()));
        }
        let cmd = match rx.recv_timeout(wait.unwrap_or(TICK)) {
            Ok(c) => c,
            Err(mpsc::RecvTimeoutError::Timeout) if wait.is_some() => continue,
            Err(mpsc::RecvTimeoutError::Timeout) => Cmd::DrainSpool,
            Err(mpsc::RecvTimeoutError::Disconnected) => break None,
        };
        // A frame a hook spooled while the core was busy (its 20 ms send missed) goes in before the next
        // command, not at the idle tick: steady traffic (a status poll, a busy session) never lets the
        // tick fire, and the spooled prompt would wait behind later ones (Windows runner flake, 2026-11-03).
        let picked = Instant::now();
        let kind = cmd.kind();
        if !matches!(cmd, Cmd::DrainSpool) && (paths.spool().exists() || spool::pending(&paths.spool_dir()) > 0) {
            drain_spool(paths, &mut svc, counters, &mut held);
        }
        let spool_ms = ms(picked.elapsed());
        match cmd {
            Cmd::Ingest { event, trace_id } => svc.ingest(&event, trace_id.as_deref()),
            Cmd::TakeCard { event, trace_id, received, wait_ms, reply } => {
                answer_take_card(&mut svc, paths, &event, trace_id.as_deref(), received, wait_ms, reply)
            }
            Cmd::Shown { card_id, surface, session } => svc.card_shown(&card_id, &surface, &session),
            Cmd::Status { reply } => {
                let _ = reply.send(svc.status());
            }
            Cmd::Show { card_id, opened_on, reply } => {
                let mut r = svc.show(&card_id, &opened_on);
                if let Some(c) = &r.card {
                    // Only VS Code's own details view; `aiq show` renders its line in the CLI (never in Claude Code).
                    r.team_tool = crate::team_tips::line_on(paths, &opened_on, &c.tip_id);
                }
                let _ = reply.send(r);
            }
            Cmd::TipLine { surface, session, received, reply } => {
                let at = Writer { picked, spool_ms, before };
                answer_tip_line(&mut svc, paths, &surface, session.as_deref(), received, at, reply).log(&surface);
            }
            Cmd::TakeCardAny { surface, received, reply } => {
                answer_take_card_any(&mut svc, paths, &surface, received, reply)
            }
            Cmd::Setting { key, value, reply } => {
                let _ = reply.send(svc.set(&key, &value));
            }
            Cmd::IncludeFolder { folder, reply } => {
                let r = match svc.include_folder(&folder) {
                    Ok(true) => Ok(()),
                    Ok(false) => Err("that folder is already counted".into()),
                    Err(e) => Err(e.code.into()),
                };
                let _ = reply.send(r);
            }
            Cmd::ForgetItem { event_id, reply } => {
                let r = svc.forget_item(&event_id);
                let ok = r.is_ok();
                let _ = reply.send(r);
                // And out of the change files sync keeps on disk (DC-130), after the reply so Home is not kept waiting.
                if ok {
                    crate::sync::scrub(svc.store(), paths);
                }
            }
            Cmd::TipFeedback { card_id, tip_id, answer, surface, reply } => {
                let _ = reply.send(svc.tip_feedback(card_id.as_deref(), tip_id.as_deref(), &answer, &surface));
            }
            Cmd::GuidanceFlag { job, task_type, move_id, action, reason, note, reply } => {
                let _ = reply.send(svc.guidance_flag(
                    &job,
                    &task_type,
                    &move_id,
                    &action,
                    reason.as_deref(),
                    note.as_deref(),
                ));
            }
            Cmd::KindLabel { task_id } => {
                if let Err(e) = svc.on_kind_label(&task_id) {
                    counters.inc(e.code);
                }
            }
            Cmd::DrainSpool => {
                drain_spool(paths, &mut svc, counters, &mut held);
                svc.on_idle();
            }
            Cmd::Shutdown { reply } => break Some(reply),
        }
        held.sync(&svc, counters);
        before = (kind, ms(picked.elapsed()));
    };
    drop(svc); // closes the store before anyone deletes it
    if let Some(r) = shutdown {
        let _ = r.send(());
    }
}

pub fn drain_spool<C: aiq_domain::clock::Clock>(
    paths: &Paths,
    svc: &mut Service<C>,
    counters: &Counters,
    held: &mut HeldKeep,
) {
    // Frames an older hook appended to the single file, then the frame files (DC-048). Frame files are removed only
    // after their frames are ingested (DC-122), so a drain that stops part way loses nothing.
    let mut lines = Vec::new();
    match spool::take(&paths.spool(), &paths.spool_draining()) {
        Ok(l) => lines.extend(l),
        Err(e) => warn!(error = %e, "spool drain failed"),
    }
    let taken = match spool::take_frames(&paths.spool_dir()) {
        Ok(t) => t,
        Err(e) => {
            warn!(error = %e, "spool drain failed");
            spool::Taken::default()
        }
    };
    lines.extend(taken.lines.iter().cloned());
    for _ in 0..taken.unreadable {
        counters.inc(codes::SPOOL_UNREADABLE);
    }
    if lines.is_empty() {
        return;
    }
    let (frames, bad) = spool::parse(&lines);
    for _ in 0..bad {
        counters.inc(codes::SPOOL_BAD_LINE);
    }
    info!(lines = frames.len(), bad, unreadable = taken.unreadable, "spool drained");
    for f in frames {
        svc.ingest(&f.event, f.trace_id.as_deref());
    }
    // A drained prompt that now waits for its record is kept before its spool file goes.
    held.sync(svc, counters);
    for _ in 0..taken.remove() {
        counters.inc(codes::SPOOL_UNREADABLE);
    }
}

/// The prompts the service is keeping in memory for their record in the tool's own log (`Service::held_frames`), each
/// also kept as a file beside the spool while it waits. The hook has handed such a prompt over, so it is in no spool,
/// and a core stopped in that time lost it: an update ends the core with no warning (DC-174). The next core hands the
/// files back to the spool before its first drain, so they are decided like any frame a hook spooled while the core was
/// down. Only the writer thread uses this.
pub struct HeldKeep {
    dir: std::path::PathBuf,
    /// Events whose file this core wrote and has not removed yet.
    kept: std::collections::HashSet<String>,
    /// Of those, the ones whose removal failed and was counted: tried again at each `sync`, counted once.
    stuck: std::collections::HashSet<String>,
}

impl HeldKeep {
    /// At core start, before the first drain: what an earlier core was holding goes back into the spool.
    pub fn start(paths: &Paths, counters: &Counters) -> Self {
        let dir = paths.spool_dir();
        match spool::restore_held(&dir) {
            Ok(0) => {}
            Ok(n) => {
                (0..n).for_each(|_| counters.inc(codes::INGEST_HELD_RESTORED));
                info!(prompts = n, "prompts the last core was holding are taken up again");
            }
            Err(e) => {
                counters.inc(codes::INGEST_HELD_KEEP);
                warn!(error.code = codes::INGEST_HELD_KEEP, error = %e, "held prompts could not be read back");
            }
        }
        Self { dir, kept: Default::default(), stuck: Default::default() }
    }

    /// After the service worked: write the prompts it holds now, remove those it has decided. A write that fails is
    /// counted and not tried again (the prompt is still decided from memory); a removal that fails is counted once
    /// and tried again at each call, since a file left behind is read again at the next start.
    pub fn sync<C: aiq_domain::clock::Clock>(&mut self, svc: &Service<C>, counters: &Counters) {
        let mut holding = svc.held_frames().peekable();
        if self.kept.is_empty() && holding.peek().is_none() {
            return;
        }
        let mut now = std::collections::HashSet::new();
        for ev in holding {
            now.insert(ev.event_id.as_str());
            if self.kept.contains(&ev.event_id) {
                continue;
            }
            let written = serde_json::to_string(&SpoolLine { trace_id: None, event: ev.clone() })
                .map_err(std::io::Error::other)
                .and_then(|line| spool::keep_held(&self.dir, &ev.event_id, &line));
            if let Err(e) = written {
                counters.inc(codes::INGEST_HELD_KEEP);
                warn!(error.code = codes::INGEST_HELD_KEEP, error = %e, "a waiting prompt could not be kept on disk");
            }
            self.kept.insert(ev.event_id.clone());
        }
        let decided: Vec<String> = self.kept.iter().filter(|id| !now.contains(id.as_str())).cloned().collect();
        for id in decided {
            match spool::drop_held(&self.dir, &id) {
                Ok(()) => {
                    self.kept.remove(&id);
                    self.stuck.remove(&id);
                }
                Err(e) if self.stuck.insert(id) => {
                    counters.inc(codes::INGEST_HELD_KEEP);
                    warn!(error.code = codes::INGEST_HELD_KEEP, error = %e, "a decided prompt's file was not removed");
                }
                Err(_) => {}
            }
        }
    }
}

/// The writer's answer to a turn end's hook (Claude Code Stop, Copilot CLI agentStop): the tip, else a milestone
/// note or, at a Claude Code session's first turn end, the line that says AIQ is here. A request taken after the
/// hook's wait was over gets neither: the reply says `late`, and the tip and note wait for the next turn end.
pub fn answer_take_card<C: aiq_domain::clock::Clock>(
    svc: &mut Service<C>,
    paths: &Paths,
    event: &EventV1,
    trace_id: Option<&str>,
    received: Instant,
    wait_ms: u64,
    reply: mpsc::Sender<TakeCardReply>,
) {
    let fresh = received.elapsed() <= Duration::from_millis(wait_ms);
    let card = svc.take_card(event, trace_id, fresh);
    let id = card.as_ref().map(|c| c.card_id.clone());
    // No tip this turn: a milestone just earned is said once instead (Claude Code only).
    // Else, at a Claude Code session's first turn end, one line that says AIQ is here (`presence`).
    let note = if card.is_none() && fresh {
        svc.stop_note(event).or_else(|| {
            let (waiting, gaps) = presence_facts(paths, svc);
            svc.greet_note(event, waiting, &gaps)
        })
    } else {
        None
    };
    if card.is_some() || note.is_some() {
        svc.mark_greeted(event);
    }
    let plain = !svc.switch_on(SETTING_TIP_HIGHLIGHT);
    let text = note.as_ref().map(|n| n.text.clone());
    let note_attention = note.as_ref().is_some_and(|n| n.attention);
    let sent = reply.send(TakeCardReply { card, plain, team_tool: None, note: text, note_attention, late: !fresh });
    if sent.is_err() {
        // The hook's wait ended before the reply: it will never print this tip or note.
        if let Some(id) = id {
            svc.hand_back(&id);
        }
        if let Some(n) = &note {
            svc.unclaim_note(n);
        }
    }
    svc.after_stop(event, trace_id);
}

/// The writer's answer to a poll for a tip from a renderer that cannot name its session (the VS Code extension).
/// The tip counts as shown only when the reply could be handed to the waiting poll; a poll that stopped waiting
/// (its [`RENDER_WAIT`] ran out during a slow store write) leaves the tip ready for the next one. Before (DC-173) the
/// tip was recorded as shown before the reply was sent, so it was used up unseen.
pub fn answer_take_card_any<C: aiq_domain::clock::Clock>(
    svc: &mut Service<C>,
    paths: &Paths,
    surface: &str,
    received: Instant,
    reply: mpsc::Sender<TakeCardReply>,
) {
    // A card handed to a poller that already gave up would be lost; offer one only while it waits.
    let waiting = received.elapsed() <= RENDER_WAIT;
    let offered = if waiting { svc.offer_card_any(surface) } else { None };
    // VS Code may name the team's tool (team tips file); the hook surfaces render their own line.
    let team_tool = offered.as_ref().and_then(|(c, _)| crate::team_tips::line_on(paths, surface, &c.tip_id));
    // No tip waiting: a milestone just earned, said once in VS Code.
    let note = if offered.is_none() && waiting && surface == VSCODE { svc.vscode_note() } else { None };
    let text = note.as_ref().map(|n| n.text.clone());
    let plain = !svc.switch_on(SETTING_TIP_HIGHLIGHT);
    let card = offered.as_ref().map(|(c, _)| c.clone());
    let sent =
        reply.send(TakeCardReply { card, plain, team_tool, note: text, note_attention: false, late: !waiting }).is_ok();
    match offered {
        Some((c, session)) if sent => svc.card_shown(&c.card_id, surface, &session),
        Some((c, _)) => svc.hand_back(&c.card_id),
        None => {}
    }
    if !sent && let Some(n) = &note {
        svc.unclaim_note(n);
    }
}

/// The status line each (surface, session) last showed, for a refresh the writer answers late.
type LastLines = std::collections::HashMap<(String, Option<String>), TipLineReply>;
static LAST_LINES: std::sync::Mutex<Option<LastLines>> = std::sync::Mutex::new(None);
/// simplify: the remembered lines are cleared past this many sessions. Ceiling: one late refresh of an older session
/// says "connected" instead of its last line. Upgrade trigger: AIQ-TIP-LINE-LATE counts rising on real computers.
const LAST_LINES_MAX: usize = 256;

/// The writer's status line when it came within [`RENDER_WAIT`]; otherwise never a blank on the Copilot status line
/// (design presence: "never blank while AIQ runs"): the line this session last showed, so nothing flickers, or the
/// "connected" line before it showed any. A busy writer (a slow store write on Windows, DC-172) used to blank it.
fn tip_line_or_last(key: (String, Option<String>), r: Option<TipLineReply>, counters: &Counters) -> TipLineReply {
    let mut last = LAST_LINES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let last = last.get_or_insert_with(LastLines::new);
    if let Some(r) = r {
        if last.len() >= LAST_LINES_MAX && !last.contains_key(&key) {
            last.clear();
        }
        last.insert(key, r.clone());
        return r;
    }
    if key.0 != crate::service::COPILOT_CLI {
        return TipLineReply::default();
    }
    counters.inc(codes::TIP_LINE_LATE);
    warn!(error.code = codes::TIP_LINE_LATE, wait_ms = RENDER_WAIT.as_millis() as u64, "status line rendered late");
    last.get(&key).cloned().unwrap_or_else(|| {
        let now = aiq_domain::clock::Clock::now(&SystemClock);
        let gaps = crate::presence::Gaps::default();
        let f = crate::presence::Facts {
            family: crate::service::COPILOT_CLI,
            paused: false,
            last_prompt_ms: None,
            waiting: None,
            gaps: &gaps,
            now,
        };
        let text = crate::presence::line(&f, crate::presence::Place::CopilotStatusLine).0;
        tip_line_reply(Some(TipLineOut::Presence(text)), false, None)
    })
}

fn to_line(v: &impl serde::Serialize) -> String {
    serde_json::to_string(v).map(|s| format!("{s}\n")).unwrap_or_default()
}

/// Parse a frame and check its token. A bad frame or token is counted and gets no reply.
pub fn authorize(line: &str, token: &str, counters: &Counters) -> Option<Request> {
    let req: Request = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(_) => {
            counters.inc(codes::INGEST_SHAPE);
            return None;
        }
    };
    if !ipc::token_eq(req.token(), token) {
        counters.inc(codes::API_AUTH);
        return None; // closed without reply, nothing stored
    }
    Some(req)
}

#[derive(Debug, PartialEq)]
pub enum Dispatch {
    NoReply,
    Reply(String),
    Forget,
    Quit,
}

/// Route one authorized request to the writer and build the reply line.
pub fn dispatch(req: Request, tx: &SyncSender<Cmd>, counters: &Counters, received: Instant) -> Dispatch {
    fn ask<T>(tx: &SyncSender<Cmd>, mk: impl FnOnce(mpsc::Sender<T>) -> Cmd) -> Option<T> {
        let (rtx, rrx) = mpsc::channel();
        tx.send(mk(rtx)).ok()?;
        rrx.recv_timeout(CLI_TIMEOUT).ok()
    }
    match req {
        Request::Ingest { event, trace_id, .. } => {
            if let Err(TrySendError::Full(_)) = tx.try_send(Cmd::Ingest { event, trace_id }) {
                counters.inc(codes::INGEST_BACKPRESSURE);
            }
            Dispatch::NoReply
        }
        Request::Shown { card_id, surface, session, .. } => {
            // Blocking: this connection's hook has already gone, and a lost note would show the tip again.
            let _ = tx.send(Cmd::Shown { card_id, surface, session });
            Dispatch::NoReply
        }
        Request::TakeCard { event, trace_id, wait_ms, .. } => {
            let (rtx, rrx) = mpsc::channel();
            let card = match tx.try_send(Cmd::TakeCard { event, trace_id, received, wait_ms, reply: rtx }) {
                Ok(()) => rrx.recv_timeout(Duration::from_millis(wait_ms.max(1))).unwrap_or_default(),
                Err(_) => TakeCardReply::default(), // never queued behind a full channel
            };
            Dispatch::Reply(to_line(&card))
        }
        // The connection thread answers: a liveness check never waits behind, or holds up, the writer.
        Request::Ping { .. } => Dispatch::Reply(to_line(&OkReply { ok: true, message: None })),
        Request::Status { .. } => {
            ask(tx, |reply| Cmd::Status { reply }).map_or(Dispatch::NoReply, |s| Dispatch::Reply(to_line(&s)))
        }
        Request::Show { card_id, opened_on, .. } => {
            let opened_on = opened_on.filter(|s| s == "vscode").unwrap_or_else(|| "cli".into());
            ask(tx, |reply| Cmd::Show { card_id, opened_on, reply })
                .map_or(Dispatch::NoReply, |s| Dispatch::Reply(to_line(&s)))
        }
        Request::TipLine { surface, session, .. } => {
            let (rtx, rrx) = mpsc::channel();
            let key = (surface.clone(), session.clone());
            let r = match tx.try_send(Cmd::TipLine { surface, session, received, reply: rtx }) {
                Ok(()) => rrx.recv_timeout(RENDER_WAIT).ok(),
                Err(_) => None,
            };
            Dispatch::Reply(to_line(&tip_line_or_last(key, r, counters)))
        }
        Request::TakeCardAny { surface, .. } => {
            let (rtx, rrx) = mpsc::channel();
            let card = match tx.try_send(Cmd::TakeCardAny { surface, received, reply: rtx }) {
                Ok(()) => rrx.recv_timeout(RENDER_WAIT).unwrap_or_default(),
                Err(_) => TakeCardReply::default(),
            };
            Dispatch::Reply(to_line(&card))
        }
        Request::Setting { key, value, .. } => {
            let r = ask(tx, |reply| Cmd::Setting { key, value, reply })
                .unwrap_or_else(|| Err("core did not answer".into()));
            Dispatch::Reply(to_line(&OkReply { ok: r.is_ok(), message: r.err() }))
        }
        Request::IncludeFolder { folder, .. } => {
            let r = ask(tx, |reply| Cmd::IncludeFolder { folder, reply })
                .unwrap_or_else(|| Err("core did not answer".into()));
            Dispatch::Reply(to_line(&OkReply { ok: r.is_ok(), message: r.err() }))
        }
        Request::ForgetItem { event_id, .. } => {
            let r = ask(tx, |reply| Cmd::ForgetItem { event_id, reply })
                .unwrap_or_else(|| Err("core did not answer".into()));
            Dispatch::Reply(to_line(&OkReply { ok: r.is_ok(), message: r.err() }))
        }
        Request::TipFeedback { card_id, tip_id, answer, surface, .. } => {
            let r = ask(tx, |reply| Cmd::TipFeedback { card_id, tip_id, answer, surface, reply })
                .unwrap_or_else(|| Err("core did not answer".into()));
            Dispatch::Reply(to_line(&OkReply { ok: r.is_ok(), message: r.err() }))
        }
        Request::GuidanceFlag { job, task_type, move_id, action, reason, note, .. } => {
            let r = ask(tx, |reply| Cmd::GuidanceFlag { job, task_type, move_id, action, reason, note, reply })
                .unwrap_or_else(|| Err("core did not answer".into()));
            Dispatch::Reply(to_line(&OkReply { ok: r.is_ok(), message: r.err() }))
        }
        Request::KindLabel { task_id, .. } => {
            if let Err(TrySendError::Full(_)) = tx.try_send(Cmd::KindLabel { task_id }) {
                counters.inc(codes::INGEST_BACKPRESSURE);
            }
            Dispatch::NoReply
        }
        Request::Forget { .. } => Dispatch::Forget,
        Request::Quit { .. } => Dispatch::Quit,
    }
}

fn handle(
    mut stream: interprocess::local_socket::Stream,
    token: &str,
    tx: &SyncSender<Cmd>,
    counters: &Counters,
    paths: &Paths,
) {
    let received = Instant::now();
    let Ok(Some(line)) = ipc::read_line_capped(&mut stream, MAX_FRAME_BYTES) else { return };
    let Some(req) = authorize(&line, token, counters) else { return };
    match dispatch(req, tx, counters, received) {
        Dispatch::NoReply => {}
        Dispatch::Reply(l) => {
            let _ = stream.write_all(l.as_bytes());
            let _ = stream.flush();
        }
        Dispatch::Forget => {
            let (rtx, rrx) = mpsc::channel();
            let stopped = tx.send(Cmd::Shutdown { reply: rtx }).is_ok() && rrx.recv_timeout(CLI_TIMEOUT).is_ok();
            crate::sync::stop();
            let r =
                if stopped { forget_files(paths).map_err(|e| e.to_string()) } else { Err("core did not stop".into()) };
            let _ = stream.write_all(to_line(&OkReply { ok: r.is_ok(), message: r.err() }).as_bytes());
            let _ = stream.flush();
            info!("forget --all done; core exiting");
            std::process::exit(0);
        }
        Dispatch::Quit => {
            // The flag first: a prompt that finds the core gone from here on waits in the spool (`quit_holds`).
            let marked = crate::autostart::mark_quit(paths);
            let (rtx, rrx) = mpsc::channel();
            let stopped = tx.send(Cmd::Shutdown { reply: rtx }).is_ok() && rrx.recv_timeout(CLI_TIMEOUT).is_ok();
            crate::sync::stop();
            let r = marked.map_err(|e| e.to_string());
            let _ = stream.write_all(to_line(&OkReply { ok: r.is_ok(), message: r.err() }).as_bytes());
            let _ = stream.flush();
            info!(stopped, "core.quit");
            std::process::exit(0);
        }
    }
}

/// `forget --all`: delete the store, the spool and the sync folder, whose change files hold every synced prompt as
/// plain JSON (DC-130). A computer that synced also leaves sync, so the new store does not load it all back.
/// Logs hold no prompt text and are kept.
pub fn forget_files(paths: &Paths) -> std::io::Result<()> {
    aiq_store::delete_store_files(&paths.db())?;
    crate::sync::leave(paths)?;
    for p in [paths.spool(), paths.spool_draining(), paths.token()] {
        match std::fs::remove_file(&p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    match std::fs::remove_dir_all(paths.spool_dir()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    Ok(())
}

/// What the "AIQ is here" line reads from files beside the store: an update waiting (`update.json`) and the prompt
/// check's last result (`prompt-check.json`). Two small reads per status-line refresh.
fn presence_facts<C: aiq_domain::clock::Clock>(
    paths: &Paths,
    svc: &Service<C>,
) -> (Option<crate::presence::Waiting>, crate::presence::Gaps) {
    let mode = svc.setting_value(crate::update::SETTING_UPDATE);
    let waiting = crate::presence::waiting_update(&crate::update::read_state(paths), mode.as_deref());
    (waiting, crate::presence::read_gaps(paths, svc.now_ms()))
}

/// The status line's reply: what to show, plus the line itself rendered here, with and without colour, so the
/// status-line program only prints it (design auto-update U5n). `plain`: the person turned the highlight off.
pub fn tip_line_reply(out: Option<TipLineOut>, plain: bool, tool: Option<&str>) -> TipLineReply {
    use aiq_contracts::card::{
        render_attention_line, render_status_line_with_tool, render_trend_line, render_waiting_marker,
    };
    let lines = |f: &dyn Fn(bool) -> String| (Some(f(!plain)), Some(f(false)));
    match out {
        Some(TipLineOut::Full(c)) => {
            let (line, line_plain) = lines(&|color| render_status_line_with_tool(&c, color, tool));
            TipLineReply { card: Some(c), plain, line, line_plain, ..Default::default() }
        }
        Some(TipLineOut::Waiting(id)) => {
            let (line, line_plain) = lines(&|color| render_waiting_marker(color));
            TipLineReply { waiting_card_id: Some(id), plain, line, line_plain, ..Default::default() }
        }
        // The trend is not a tip: its own cyan, no badge, so a yellow tip still stands out when one comes.
        Some(TipLineOut::Trend(t)) => {
            let (line, line_plain) = lines(&|color| render_trend_line(&t, color));
            TipLineReply { trend: Some(t), plain, line, line_plain, ..Default::default() }
        }
        // A milestone is not a tip either: the trend's cyan, so a yellow tip still stands out.
        Some(TipLineOut::Milestone(m)) => {
            let (line, line_plain) = lines(&|color| render_trend_line(&m, color));
            TipLineReply { milestone: Some(m), plain, line, line_plain, ..Default::default() }
        }
        // Not a tip: the trend's cyan, so it reads as AIQ's own state, never as coaching.
        Some(TipLineOut::Notice(n)) => {
            let (line, line_plain) = lines(&|color| render_trend_line(&n, color));
            TipLineReply { notice: Some(n), plain, line, line_plain, ..Default::default() }
        }
        // Prompts missing asks the person to look: orange, never the tips' yellow.
        Some(TipLineOut::Gap(g)) => {
            let (line, line_plain) = lines(&|color| render_attention_line(&g, color));
            TipLineReply { presence: Some(g), plain, line, line_plain, ..Default::default() }
        }
        Some(TipLineOut::Presence(p)) => {
            let (line, line_plain) = lines(&|color| render_trend_line(&p, color));
            TipLineReply { presence: Some(p), plain, line, line_plain, ..Default::default() }
        }
        None => TipLineReply::default(),
    }
}
