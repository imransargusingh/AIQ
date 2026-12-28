//! Keep the person's computers in sync through a folder only their own computers hold (design multi-machine-sync).
//!
//! Every computer keeps its own change files in `<aiq home>/sync/<its id>/` (numbered `00000001.jsonl`, …, plus a
//! `computer.json` saying who it is and whether sync is on there). A computer that can see another computer's AIQ
//! home (today: the laptop's drive inside a Remote Desktop session, `\\tsclient\c\Users\<name>\.aiq`) copies its own
//! files there and applies the files it finds there. So the laptop needs no network, port or relay: the Devbox does
//! the moving whenever the person is connected, and both catch up the next time. Nothing goes anywhere else.
//!
//! The setting `sync` is `on` or `off`; unset = never decided. The laptop turns on by itself the first time a
//! computer the person connected from joins (its folder appears) — the person chose "Keep in sync" there.
use crate::paths::Paths;
use aiq_store::Store;
use aiq_store::sync::{Applied, Segment};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SETTING_SYNC: &str = "sync";
/// Lines per change file: the first sync of an 18 MB store (measured 2026-11-12) is a handful of files.
pub const MAX_LINES: usize = 5000;
/// How often the core looks for new files when sync is on, or for another computer when it is not decided.
pub const EVERY: std::time::Duration = std::time::Duration::from_secs(60);
/// How long one pass applies files before it writes the status and lets the next pass go on, so a computer that just
/// joined shows its catch-up as it goes rather than one status at the end of a long first pass.
pub const APPLY_BUDGET: std::time::Duration = std::time::Duration::from_secs(5);
/// How soon a changed setting is noticed.
const NOTICE: std::time::Duration = std::time::Duration::from_secs(3);
const SELF_FILE: &str = "computer.json";

/// What a computer says about itself, in its own folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Computer {
    pub id: String,
    /// Windows' computer name; the person sees it in Settings.
    pub name: String,
    pub version: String,
    pub schema: i64,
    /// False when the person turned sync off on that computer: the others stop and show "Paused there".
    pub on: bool,
    pub utc_ms: i64,
    /// How analysis is going there, so any computer can say why it fails there (DC-161). None from an AIQ before
    /// 0.1.78, or before that computer ran analysis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analysis: Option<crate::analysis_health::Health>,
}

/// One other computer as this one sees it, for Settings > Your computers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub version: String,
    /// ok, paused (off on that computer), update (its files need a newer AIQ here), behind (it runs an older store
    /// format than this computer, so this computer's newer files wait there until AIQ updates on it; its own files
    /// still arrive here), waiting (an earlier file has not arrived), error (a file could not be read or applied;
    /// tried again next time), away (synced before, out of reach now).
    pub state: String,
    pub detail: Option<String>,
    /// When a file from it was last applied here; None = nothing yet.
    pub last_ms: Option<i64>,
    /// Rows from it here, in all.
    pub rows: i64,
    /// Its change files applied here (the newest one's number), and whole ones this computer can see but has not
    /// applied yet: a computer that just joined sees its whole history waiting, so Home can say it is still arriving.
    #[serde(default)]
    pub files_done: i64,
    #[serde(default)]
    pub files_left: i64,
    /// How analysis is going there, from its `computer.json` (DC-161).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analysis: Option<crate::analysis_health::Health>,
}

/// The status file Home reads (`sync-status.json`): written by the core after a pass that changed what it says
/// (`utc_ms` is when it last changed).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Status {
    pub id: String,
    pub name: String,
    /// on, off, or unset (never decided).
    pub setting: String,
    /// Another computer's AIQ can be reached right now (Remote Desktop) and the person has not decided yet.
    pub offer: Option<Offer>,
    /// The other computer reached through Remote Desktop, when one is: Home names the link.
    pub via: Option<String>,
    pub peers: Vec<Peer>,
    /// Rows recorded here and not yet in a change file.
    pub pending: u64,
    pub utc_ms: i64,
    /// Codes of what failed this pass (never text from the files).
    pub errors: Vec<String>,
    /// Computers whose files this computer holds a copy of that is not whole (found by `broken_copies`): a computer
    /// that copies their files here reads this and copies them again (DC-224). Ids only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub broken: Vec<String>,
}

/// Another computer's AIQ found over Remote Desktop, before the person chose: what the offer card shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    /// Its computer name, when it already has a sync folder; else the Windows user folder it was found in.
    pub name: String,
}

impl Status {
    /// Another computer's files wait here that the last pass stopped short of: run the next pass straight away.
    pub fn catching_up(&self) -> bool {
        self.setting == "on" && self.peers.iter().any(|p| p.state == "ok" && p.files_left > 0)
    }
}

pub fn status_file(paths: &Paths) -> PathBuf {
    paths.data.join("sync-status.json")
}

pub fn read_status(paths: &Paths) -> Option<Status> {
    serde_json::from_slice(&std::fs::read(status_file(paths)).ok()?).ok()
}

/// This computer's name as Windows (or the OS) gives it.
pub fn computer_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "This computer".to_owned())
}

/// Other computers' AIQ homes this computer can see right now. Inside a Remote Desktop session on Windows: every
/// `\\tsclient\c\Users\*\.aiq` holding a store. Outside one, nothing is probed (a `\\tsclient` lookup outside a
/// session can take seconds). `AIQ_SYNC_REMOTE` (paths split by `;`) stands in for tests and other setups.
pub fn reachable_homes(paths: &Paths) -> Vec<PathBuf> {
    if let Some(v) = std::env::var_os("AIQ_SYNC_REMOTE") {
        return std::env::split_paths(&v).filter(|p| p.join("aiq.db").exists() && p != &paths.data).collect();
    }
    #[cfg(windows)]
    {
        if !remote_session() {
            return Vec::new();
        }
        let users = Path::new(r"\\tsclient\c\Users");
        let Ok(rd) = std::fs::read_dir(users) else { return Vec::new() };
        rd.filter_map(Result::ok).map(|e| e.path().join(".aiq")).filter(|p| p.join("aiq.db").exists()).collect()
    }
    #[cfg(not(windows))]
    Vec::new()
}

#[cfg(windows)]
fn remote_session() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};
    // SAFETY: a plain query with no pointers.
    unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
}

fn seg_name(seq: i64) -> String {
    format!("{seq:08}.jsonl")
}

/// Write a whole file: a temp file beside it, then one rename, so a reader normally never sees half a file.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_whole_with(path, bytes, |a, b| std::fs::rename(a, b))
}

/// Tries a rename this many times, waiting a little longer each time, before writing in place.
const RENAME_TRIES: u32 = 5;

/// Names of files written in place because a rename was refused, since the last `sync.pass` line (which reports and
/// clears them): names only, never paths or contents.
static IN_PLACE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The files written in place since the last call, as `name:count`, comma-separated; empty when none.
fn take_in_place() -> String {
    let mut v = std::mem::take(&mut *IN_PLACE.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    v.sort();
    let mut out: Vec<String> = Vec::new();
    for (i, n) in v.iter().enumerate() {
        if i == 0 || v[i - 1] != *n {
            out.push(format!("{n}:{}", v.iter().filter(|m| *m == n).count()));
        }
    }
    out.join(",")
}

/// Write a file that a pass rewrites every time (`computer.json`, `sync-status.json`) only when what it says changed.
/// Windows refuses to rename over a file another program holds open without delete sharing — Remote Desktop's drive
/// link reading it for the other computer, a virus scan. Rewriting both unchanged files every minute gave that race
/// a chance every minute (2026-11-15, laptop on 0.1.67: four `AIQ-SYNC-WRITE` warnings in 41 minutes; which file
/// was not logged then, so `sync.pass` now names it).
fn write_if_changed(path: &Path, bytes: &[u8], unchanged: impl FnOnce(&[u8]) -> bool) -> std::io::Result<()> {
    if std::fs::read(path).is_ok_and(|old| unchanged(&old)) {
        return Ok(());
    }
    write_whole(path, bytes)
}

/// Write this computer's `computer.json`, unless the one there says the same apart from its time stamp.
fn write_self(path: &Path, c: &Computer) -> std::io::Result<()> {
    let bytes = serde_json::to_vec_pretty(c).unwrap_or_default();
    write_if_changed(path, &bytes, |old| {
        serde_json::from_slice::<Computer>(old).is_ok_and(|o| Computer { utc_ms: c.utc_ms, ..o } == *c)
    })
}

fn write_whole_with(
    path: &Path,
    bytes: &[u8],
    rename: impl Fn(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("part");
    {
        let mut o = std::fs::OpenOptions::new();
        o.create(true).write(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        let mut f = o.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    // Over Remote Desktop's drive link a fresh file can refuse a rename for a while (2026-11-12: a Devbox's
    // third file stayed `.part` on the laptop pass after pass). Try again briefly, then write the file in place:
    // readers check each change file's line count against its header, so a half-written one is tried again next
    // pass and never applied, and a half-written `computer.json` does not parse.
    // A whole file written in place is the same result, so it is counted on the `sync.pass` line rather than
    // warned about; only a write that fails is an error (the caller reports it).
    let mut last = None;
    for i in 0..RENAME_TRIES {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(100 * u64::from(i)));
        }
        match rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => last = Some(e),
        }
    }
    std::fs::write(path, bytes)?;
    let _ = std::fs::remove_file(&tmp);
    let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(e) = last {
        tracing::debug!(error.code = aiq_contracts::codes::SYNC_WRITE, error = %e, sync.file = %file, "sync rename refused; wrote in place");
    }
    IN_PLACE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(file);
    Ok(())
}

fn read_computer(dir: &Path) -> Option<Computer> {
    serde_json::from_slice(&std::fs::read(dir.join(SELF_FILE)).ok()?).ok()
}

/// The other computers' folders in one sync folder (not this computer's own, nor one this computer left: an
/// identity whose store was deleted with "Delete everything", `LEFT_FILE`).
fn peer_dirs(sync: &Path, me: &str, left: &[String]) -> Vec<(PathBuf, Computer)> {
    let Ok(rd) = std::fs::read_dir(sync) else { return Vec::new() };
    let mut v: Vec<(PathBuf, Computer)> = rd
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n != me))
        .filter_map(|p| read_computer(&p).map(|c| (p, c)))
        .filter(|(_, c)| c.id != me && !left.contains(&c.id))
        .collect();
    v.sort_by(|a, b| a.1.id.cmp(&b.1.id));
    v
}

/// A change file that is whole: its header parses and names as many rows as follow it, each one JSON. Checked
/// without knowing its store format, so a computer passes on files from a newer AIQ than its own.
fn whole(bytes: &[u8]) -> bool {
    whole_rows(bytes).is_some()
}

/// The rows a whole change file holds; None when it is not whole.
fn whole_rows(bytes: &[u8]) -> Option<u64> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut it = text.lines().filter(|l| !l.trim().is_empty());
    let head = serde_json::from_str::<serde_json::Value>(it.next()?).ok()?;
    let rows = head["rows"].as_u64()?;
    let mut n = 0u64;
    for l in it {
        serde_json::from_str::<serde_json::Value>(l).ok()?;
        n += 1;
    }
    (n == rows).then_some(rows)
}

/// This computer's change files that its store has not marked: the core was stopped between writing a file and
/// marking it, or the store is older than the folder. Another computer may hold such a file, so its number is used:
/// the store skips past the newest whole one, and the next cut carries everything not marked under the number after
/// it. Before (DC-176) the file was cut again under its number with the newer rows added; a computer that had applied
/// the first one said "already", and the newer rows never arrived there. A file after the newest whole one is not
/// whole (a write in place that stopped), so no computer applied it: it is removed, and the next file takes its number.
fn settle_unmarked(store: &mut Store, mine: &Path, now_ms: i64) -> Result<(), &'static str> {
    settle_unmarked_with(store, mine, now_ms, |p| std::fs::read(p))
}

fn settle_unmarked_with(
    store: &mut Store,
    mine: &Path,
    now_ms: i64,
    read: impl Fn(&Path) -> std::io::Result<Vec<u8>>,
) -> Result<(), &'static str> {
    let marked = store.sync_last_export().map_err(|e| e.code)?;
    let rd = match std::fs::read_dir(mine) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(aiq_contracts::codes::SYNC_WRITE),
    };
    let mut unmarked: Vec<(i64, PathBuf)> = Vec::new();
    for entry in rd {
        let entry = entry.map_err(|_| aiq_contracts::codes::SYNC_WRITE)?;
        let seq = entry.file_name().to_str().and_then(|n| n.strip_suffix(".jsonl")?.parse::<i64>().ok());
        unmarked.extend(seq.filter(|seq| *seq > marked).map(|seq| (seq, entry.path())));
    }
    unmarked.sort_unstable_by_key(|(seq, _)| std::cmp::Reverse(*seq));
    for (seq, path) in unmarked {
        // A folder or file that cannot be read now may hold a whole file: nothing is cut or removed on a guess.
        let bytes = read(&path).map_err(|_| aiq_contracts::codes::SYNC_WRITE)?;
        let Some(rows) = whole_rows(&bytes) else {
            remove_file(&path).map_err(|_| aiq_contracts::codes::SYNC_WRITE)?;
            continue;
        };
        // One line each time it happens: how often a file was left unmarked is read from the core's log.
        tracing::info!(sync.seq = seq, sync.rows = rows, "sync.unmarked");
        return store.sync_skip_to(seq, rows, now_ms).map_err(|e| e.code);
    }
    Ok(())
}

/// Cut every new change file into `mine` (this computer's own folder), once no file there is unmarked: a number is
/// never cut twice. The settling and the cut are one step so that no caller can cut without settling first: a cut
/// over an unmarked file reuses its number, and a computer that applied the first file under that number never reads
/// the second, so the rows only the second holds never reach it (DC-188). `after` runs once each file is whole and
/// before its mark; the pass gives a no-op, and a test gives the faults the field showed (the core stopping there,
/// another connection committing there). Returns how many files were cut, or the first error's code.
pub fn cut_files(
    store: &mut Store,
    mine: &Path,
    now_ms: i64,
    mut after: impl FnMut(&Segment) -> std::io::Result<()>,
) -> Result<u32, &'static str> {
    settle_unmarked(store, mine, now_ms)?;
    let mut n = 0;
    while store
        .sync_export(
            MAX_LINES,
            |seg| {
                write_whole(&mine.join(seg_name(seg.seq)), seg.to_jsonl(env!("CARGO_PKG_VERSION")).as_bytes())?;
                after(seg)
            },
            now_ms,
        )
        .map_err(|e| e.code)?
        .is_some()
    {
        n += 1;
    }
    Ok(n)
}

/// What copying change files asks of a folder. Over Remote Desktop's drive link every call is a trip to the other
/// computer, so a pass makes one listing per folder and reads only the files it copies (DC-195).
trait Drive {
    /// The change files in `dir`, each with its size in bytes, from one listing.
    fn list(&self, dir: &Path) -> std::io::Result<Vec<(String, u64)>>;
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>>;
    /// One file's size, or None when it is not there: one trip, however many files the folder holds.
    fn size(&self, path: &Path) -> std::io::Result<Option<u64>> {
        match std::fs::metadata(path) {
            Ok(m) => Ok(Some(m.len())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
}

/// The real folders.
struct Disk;

impl Drive for Disk {
    fn list(&self, dir: &Path) -> std::io::Result<Vec<(String, u64)>> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir)?.filter_map(Result::ok) {
            let Ok(name) = e.file_name().into_string() else { continue };
            if name.ends_with(".jsonl") {
                // On Windows the size comes with the listing itself: no trip per file.
                out.push((name, e.metadata()?.len()));
            }
        }
        Ok(out)
    }

    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        std::fs::read(path)
    }
}

/// Copy the whole change files in `from` (one computer's folder) that `to` lacks, or holds cut short, oldest first.
/// A file still being written is left for the next pass, so a half file is never passed on and then kept.
fn mirror(from: &Path, to: &Path) -> std::io::Result<u32> {
    mirror_on(&Disk, from, to)
}

/// How far one copy (`from` to `to`) is known whole: every change file of `from` up to `seq` is in `to` at the same
/// size, and `to`'s file `seq` is `len` bytes. Change files are numbered in order and never change once whole, so a
/// pass checks that one file and asks only for the numbers after it (DC-224).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Mark {
    seq: i64,
    len: u64,
}

/// The marks of every copy this core made, by (from, to); kept in `MARKS_FILE` between starts (`load_marks`).
static MARKS: std::sync::Mutex<Vec<(PathBuf, PathBuf, Mark)>> = std::sync::Mutex::new(Vec::new());
/// Folders listed in full since the last `sync.pass` line (a copy with no mark, or one a check found broken).
static LISTED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn marks() -> std::sync::MutexGuard<'static, Vec<(PathBuf, PathBuf, Mark)>> {
    MARKS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn mark_of(from: &Path, to: &Path) -> Option<Mark> {
    marks().iter().find(|(f, t, _)| f == from && t == to).map(|(.., m)| *m)
}

fn set_mark(from: &Path, to: &Path, m: Mark) {
    let mut all = marks();
    match all.iter_mut().find(|(f, t, _)| f == from && t == to) {
        Some(e) => e.2 = m,
        None => all.push((from.to_path_buf(), to.to_path_buf(), m)),
    }
}

/// Forget the marks of every copy into `to`: the next copy there lists both folders and replaces what is cut short.
fn forget_marks_into(to: &Path) {
    marks().retain(|(_, t, _)| t != to);
}

/// `mirror` on any `Drive`. Before DC-195 it asked both folders for each file's size, one file at a time: a pass cost
/// two trips per file ever synced. The laptop's folder held about 2,850 change files on 2026-12-07, and the Devbox
/// copied a new file only every 13 minutes (1 minute on 2026-11-12, when the folders were young). DC-195 listed each
/// folder once instead, but Remote Desktop's drive link answers a listing about one file per trip: on 2026-12-28, with
/// about 7,500 files, a Devbox's pass took 29 to 45 minutes (DC-224). So a copy with a mark that still holds lists
/// nothing: it checks its newest file and asks for each number after it, two trips per number and two more to find
/// that nothing is new. A copy with no mark, or one whose newest file changed, lists both folders as before.
fn mirror_on(drive: &impl Drive, from: &Path, to: &Path) -> std::io::Result<u32> {
    std::fs::create_dir_all(to)?;
    let Some(mut m) = mark_of(from, to) else { return mirror_listed(drive, from, to) };
    if drive.size(&to.join(seg_name(m.seq)))? != Some(m.len) {
        return mirror_listed(drive, from, to);
    }
    let mut n = 0;
    loop {
        let name = seg_name(m.seq + 1);
        let Some(len) = drive.size(&from.join(&name))? else { break };
        if drive.size(&to.join(&name))? != Some(len) {
            let bytes = drive.read(&from.join(&name))?;
            // A file still being written waits for the next pass, and so do the ones after it: they apply in order.
            if !whole(&bytes) {
                break;
            }
            write_whole(&to.join(&name), &bytes)?;
            n += 1;
            m = Mark { seq: m.seq + 1, len: bytes.len() as u64 };
        } else {
            m = Mark { seq: m.seq + 1, len };
        }
        set_mark(from, to, m);
    }
    Ok(n)
}

/// The copy by listing both folders (DC-195), which then marks how far `to` is whole.
fn mirror_listed(drive: &impl Drive, from: &Path, to: &Path) -> std::io::Result<u32> {
    LISTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut have: std::collections::HashMap<String, u64> = drive.list(to)?.into_iter().collect();
    let mut files = drive.list(from)?;
    files.sort_unstable();
    let mut n = 0;
    for (name, len) in &files {
        // Same size = the same file (change files never change once whole); a different size is a copy cut short.
        if have.get(name) == Some(len) {
            continue;
        }
        let bytes = drive.read(&from.join(name))?;
        if whole(&bytes) {
            write_whole(&to.join(name), &bytes)?;
            have.insert(name.clone(), bytes.len() as u64);
            n += 1;
        }
    }
    // The mark: the files of `from`, oldest first, up to the first that `to` lacks or holds at another size. None
    // while `from` holds nothing: an empty folder lists in one trip.
    let mut mark = None;
    for (name, len) in &files {
        let Some(seq) = name.strip_suffix(".jsonl").and_then(|s| s.parse::<i64>().ok()) else { continue };
        if have.get(name) != Some(len) || mark.is_some_and(|m: Mark| m.seq + 1 != seq) {
            break;
        }
        mark = Some(Mark { seq, len: *len });
    }
    if let Some(m) = mark {
        set_mark(from, to, m);
    }
    Ok(n)
}

/// Pass another computer's folder on: its whole change files, and its `computer.json` when newer than the copy
/// there. So a computer reached only through another one (a Devbox opened from a Devbox) still reaches everyone.
fn relay(from: &Path, to: &Path) -> std::io::Result<u32> {
    let n = mirror(from, to)?;
    if let Some(c) = read_computer(from)
        && read_computer(to).is_none_or(|t| c.utc_ms > t.utc_ms)
    {
        write_whole(&to.join(SELF_FILE), &std::fs::read(from.join(SELF_FILE))?)?;
    }
    Ok(n)
}

/// Apply a peer's files in order from the next one this store needs, until one is missing, held or fails.
/// Past `until`, it stops (after one file when `one`, so every pass moves on); the next pass goes on.
fn apply_from(store: &mut Store, dir: &Path, peer: &mut Peer, now_ms: i64, until: std::time::Instant, one: bool) {
    let mut first = one;
    loop {
        if !first && std::time::Instant::now() >= until {
            return;
        }
        first = false;
        let want = match store.sync_applied_upto(&peer.id) {
            Ok(n) => n + 1,
            Err(e) => {
                (peer.state, peer.detail) = ("error".into(), Some(e.code.to_owned()));
                return;
            }
        };
        let path = dir.join(seg_name(want));
        let Ok(text) = std::fs::read_to_string(&path) else { return };
        let seg = match Segment::from_jsonl(&text) {
            Ok(s) if s.device == peer.id && s.seq == want => s,
            Ok(_) | Err(_) => {
                (peer.state, peer.detail) = ("error".into(), Some(aiq_contracts::codes::SYNC_READ.into()));
                return;
            }
        };
        match store.sync_apply(&seg, now_ms) {
            Ok(Applied::Done { .. } | Applied::Already) => {}
            Ok(Applied::Held { .. }) => {
                peer.state = "update".into();
                return;
            }
            Ok(Applied::Gap { .. }) => {
                peer.state = "waiting".into();
                return;
            }
            Err(e) => {
                (peer.state, peer.detail) = ("error".into(), Some(e.code.to_owned()));
                return;
            }
        }
    }
}

/// One pass: decide, cut this computer's new files, copy them to every other computer it can reach, apply what is
/// new from the others. Returns the status Home shows (also written to `sync-status.json`). Never panics on a
/// missing folder or a bad file: each failure is a code in `errors` or a peer's state, and the next pass tries again.
/// The marks kept between starts, so the first pass after an update or a restart lists nothing either (a listing of
/// the laptop's folders took about half an hour on 2026-12-28). This computer's own file, never synced.
const MARKS_FILE: &str = "sync-marks.json";

#[derive(Serialize, Deserialize)]
struct SavedMark {
    from: PathBuf,
    to: PathBuf,
    seq: i64,
    len: u64,
}

/// Homes whose `MARKS_FILE` this core has read.
static MARKS_READ: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Read `MARKS_FILE` once per start; a mark already held here wins. A missing or unreadable file only means the next
/// copy lists its folders.
fn load_marks(paths: &Paths) {
    let mut read = MARKS_READ.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if read.contains(&paths.data) {
        return;
    }
    read.push(paths.data.clone());
    let saved: Vec<SavedMark> = std::fs::read(paths.data.join(MARKS_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    for m in saved {
        if mark_of(&m.from, &m.to).is_none() {
            set_mark(&m.from, &m.to, Mark { seq: m.seq, len: m.len });
        }
    }
}

/// Keep the marks of copies to or from this computer's own sync folder, when they changed.
fn save_marks(paths: &Paths) {
    let local = paths.data.join("sync");
    let mut saved: Vec<SavedMark> = marks()
        .iter()
        .filter(|(f, t, _)| f.starts_with(&local) || t.starts_with(&local))
        .map(|(f, t, m)| SavedMark { from: f.clone(), to: t.clone(), seq: m.seq, len: m.len })
        .collect();
    saved.sort_by(|a, b| (&a.from, &a.to).cmp(&(&b.from, &b.to)));
    if let Ok(b) = serde_json::to_vec(&saved) {
        let _ = write_if_changed(&paths.data.join(MARKS_FILE), &b, |old| old == b.as_slice());
    }
}

/// A computer that holds a copy cut short (`Status::broken`), could not apply a copied file ("error") or is missing
/// one ("waiting") says so in its status: the copies into its folder for that computer list again, so what is cut
/// short or missing is copied again.
fn forget_marks_reported(home: &Path, sync: &Path) {
    let Some(st) = read_status_at(home) else { return };
    let bad = st.peers.iter().filter(|p| p.state == "error" || p.state == "waiting").map(|p| &p.id);
    for id in bad.chain(&st.broken) {
        forget_marks_into(&sync.join(id));
    }
}

/// Per AIQ home: when this core last looked for broken copies (wall clock), and the copies it found broken then, which
/// it reads again on every pass until they are whole. None since it started = check every copy.
type Checked = (PathBuf, i64, Vec<PathBuf>);
static COPIES_CHECKED: std::sync::Mutex<Vec<Checked>> = std::sync::Mutex::new(Vec::new());

/// The computers whose files this computer holds a copy of that is not whole: a copy changed since the last check (a
/// write in place that stopped, a disk or another program cutting it), or one found broken before. A pass that lists
/// nothing never sees one behind its mark, so it is found here, on this computer's own disk, and reported in the
/// status until it is whole again (DC-224). The first pass after a start reads every copy (on 2026-12-28 the laptop
/// held about 47 MB); later passes read only the changed and the broken ones.
fn broken_copies(paths: &Paths, me: &str) -> Vec<String> {
    let local = paths.data.join("sync");
    let started =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let mut checked = COPIES_CHECKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (since, before) = match checked.iter_mut().find(|(h, ..)| *h == paths.data) {
        Some(e) => (Some(std::mem::replace(&mut e.1, started) - SCRUB_SLACK_MS), std::mem::take(&mut e.2)),
        None => {
            checked.push((paths.data.clone(), started, Vec::new()));
            (None, Vec::new())
        }
    };
    let changed = |f: &std::fs::DirEntry| {
        let Some(since) = since else { return true };
        let t = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
        t.is_none_or(|t| t.as_millis() as i64 >= since)
    };
    let mut broken: Vec<PathBuf> = Vec::new();
    if let Ok(dirs) = std::fs::read_dir(&local) {
        for dir in dirs.filter_map(Result::ok).filter(|e| e.file_name() != me && e.path().is_dir()) {
            let Ok(files) = std::fs::read_dir(dir.path()) else { continue };
            broken.extend(
                files
                    .filter_map(Result::ok)
                    .filter(|f| f.file_name().to_string_lossy().ends_with(".jsonl") && changed(f))
                    .map(|f| f.path()),
            );
        }
    }
    broken.extend(before);
    broken.sort();
    broken.dedup();
    broken.retain(|f| std::fs::read(f).is_ok_and(|b| !whole(&b)));
    let mut ids: Vec<String> = broken
        .iter()
        .filter_map(|f| f.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()))
        .collect();
    ids.dedup();
    if let Some(e) = checked.iter_mut().find(|(h, ..)| *h == paths.data) {
        e.2 = broken;
    }
    ids
}

pub fn pass(store: &mut Store, paths: &Paths, remote: &[PathBuf], now_ms: i64) -> Status {
    pass_within(store, paths, remote, now_ms, APPLY_BUDGET)
}

/// `pass`, applying files for about `budget` (at least one file per computer); `catching_up` says more wait.
pub fn pass_within(
    store: &mut Store,
    paths: &Paths,
    remote: &[PathBuf],
    now_ms: i64,
    budget: std::time::Duration,
) -> Status {
    let until = std::time::Instant::now() + budget;
    let mut st = Status { name: computer_name(), utc_ms: now_ms, ..Default::default() };
    let Ok(me) = store.device_id() else {
        st.errors.push(aiq_contracts::codes::STORE_OPEN.into());
        return st;
    };
    st.id.clone_from(&me);
    let local = paths.data.join("sync");
    let mine = local.join(&me);
    let mut setting = store.setting(SETTING_SYNC).ok().flatten().unwrap_or_default();
    let left = read_left(paths);
    // "Delete everything" ran on a computer that synced (DC-130): the new store starts with sync off rather than
    // joining by itself and loading everything back, and what another computer copied here meanwhile goes.
    if let Some(left) = &left {
        if setting.is_empty() && store.set_setting(SETTING_SYNC, "off", now_ms).is_ok() {
            setting = "off".into();
            if let Err(e) = remove_dir(&local) {
                tracing::warn!(error.code = aiq_contracts::codes::SYNC_WRITE, error = %e, "sync could not remove the old sync folder");
                st.errors.push(aiq_contracts::codes::SYNC_WRITE.into());
            }
        }
        // This computer's old identity, passed back here by another computer: its files are this computer's deleted
        // history, so they never stay.
        for id in &left.ids {
            let _ = remove_dir(&local.join(id));
        }
    }
    let left: Vec<String> = left.map(|l| l.ids).unwrap_or_default();
    // A computer the person connected from chose "Keep in sync" and left its folder here: join it.
    if setting.is_empty()
        && !peer_dirs(&local, &me, &left).is_empty()
        && store.set_setting(SETTING_SYNC, "on", now_ms).is_ok()
    {
        setting = "on".into();
    }
    let on = setting == "on";
    st.setting = if setting.is_empty() { "unset".into() } else { setting.clone() };
    let remote_sync: Vec<PathBuf> = remote.iter().map(|h| h.join("sync")).collect();
    if let Some(h) = remote.first() {
        // The other computer's own name, from the status file its AIQ writes on every pass (even before anyone
        // chooses), so the offer says "AIQ on LAPTOP-9", not the Windows user folder's name.
        let name = read_status_at(h)
            .map(|s| s.name)
            .filter(|n| !n.trim().is_empty())
            .or_else(|| peer_dirs(&remote_sync[0], &me, &left).first().map(|(_, c)| c.name.clone()))
            .or_else(|| h.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        st.via = Some(name.clone());
        if setting.is_empty() {
            st.offer = Some(Offer { name });
        }
    }
    let schema = store.user_version().unwrap_or_default();
    let me_as = |on: bool| Computer {
        id: me.clone(),
        name: computer_name(),
        version: env!("CARGO_PKG_VERSION").into(),
        schema,
        on,
        utc_ms: now_ms,
        analysis: crate::analysis_health::read(paths),
    };
    if !on {
        // Never sent anything: keep no queue until sync turns on (it is rebuilt then).
        if let Err(e) = store.sync_drop_queue_if_never_sent() {
            st.errors.push(e.code.to_owned());
        }
        // Say "paused" where this computer was syncing, so the others show it rather than waiting quietly.
        if mine.exists() {
            let _ = write_self(&mine.join(SELF_FILE), &me_as(false));
            for r in &remote_sync {
                if r.join(&me).exists() {
                    let _ = write_self(&r.join(&me).join(SELF_FILE), &me_as(false));
                }
            }
        }
        st.peers = known_peers(store, &local, &remote_sync, &me, &left);
        write_status(paths, &st);
        scrub(store, paths);
        return st;
    }
    load_marks(paths);
    st.broken = broken_copies(paths, &me);
    for id in &st.broken {
        forget_marks_into(&local.join(id));
    }
    forget_marks_reported(&paths.data, &local);
    for (r, h) in remote_sync.iter().zip(remote) {
        forget_marks_reported(h, r);
    }
    // The first time on: queue everything recorded here (the queue is kept empty until then).
    if let Err(e) = store.sync_queue_all_if_never_sent() {
        st.errors.push(e.code.to_owned());
    }
    if let Err(code) = cut_files(store, &mine, now_ms, |_| Ok(())) {
        st.errors.push(code.to_owned());
    }
    if write_self(&mine.join(SELF_FILE), &me_as(true)).is_err() {
        st.errors.push(aiq_contracts::codes::SYNC_WRITE.into());
    }
    // A computer whose AIQ says sync is off (turned off there, or "Delete everything" ran there) gets nothing written
    // into its folder: what it deleted, or chose not to hold, is not put back on its disk.
    let off: Vec<bool> = remote.iter().map(|h| read_status_at(h).is_some_and(|s| s.setting == "off")).collect();
    for (r, _) in remote_sync.iter().zip(&off).filter(|(_, off)| !**off) {
        // This computer's entry goes first, so the other computer sees it even while a file won't copy.
        let to = r.join(&me);
        let copied = write_self(&to.join(SELF_FILE), &me_as(true)).and_then(|()| mirror(&mine, &to));
        if let Err(e) = copied {
            tracing::warn!(error.code = aiq_contracts::codes::SYNC_WRITE, error = %e, "sync could not copy to another computer");
            st.errors.push(aiq_contracts::codes::SYNC_WRITE.into());
        }
    }
    // Pass on every other computer's folder both ways: theirs to the computer reached here, and what that one holds
    // to this computer's folder, where a computer reaching this one finds it. Files are passed on, never rows.
    for ((r, h), off) in remote_sync.iter().zip(remote).zip(&off) {
        let owner = read_status_at(h).map(|s| s.id);
        let out = peer_dirs(&local, &me, &left).into_iter().filter(|(_, c)| !*off && owner.as_ref() != Some(&c.id));
        let back = peer_dirs(r, &me, &left).into_iter().map(|(p, c)| (p, local.join(&c.id)));
        for (from, to) in out.map(|(p, c)| (p, r.join(&c.id))).chain(back) {
            if let Err(e) = relay(&from, &to) {
                tracing::warn!(error.code = aiq_contracts::codes::SYNC_WRITE, error = %e, "sync could not pass on another computer's files");
                st.errors.push(aiq_contracts::codes::SYNC_WRITE.into());
            }
        }
    }
    // Apply the others' new files, from every sync folder this computer can see: the computer reached here first
    // (its own folder is the original; this computer's copy was passed on), then any other folder holding the same
    // computer's files, which may be further along.
    let mut peers: Vec<Peer> = Vec::new();
    // Computers on an older store format than this one: they cannot apply this computer's newer files yet.
    let mut older: Vec<String> = Vec::new();
    for dir in remote_sync.iter().chain(std::iter::once(&local)) {
        for (pdir, c) in peer_dirs(dir, &me, &left) {
            if let Some(p) = peers.iter_mut().find(|p| p.id == c.id) {
                if p.state == "ok" {
                    apply_from(store, &pdir, p, now_ms, until, false);
                }
                continue;
            }
            let mut p = Peer {
                id: c.id.clone(),
                name: c.name.clone(),
                version: c.version.clone(),
                state: "ok".into(),
                analysis: c.analysis.clone(),
                ..Default::default()
            };
            if c.on {
                apply_from(store, &pdir, &mut p, now_ms, until, true);
                if c.schema < schema {
                    older.push(c.id.clone());
                }
            } else {
                p.state = "paused".into();
            }
            peers.push(p);
        }
    }
    // 2026-11-15: after 0.1.67 (store format 13) a Devbox still on 0.1.61 showed "ok" here though it could not take
    // this computer's files until it updated. Its own files still arrive, so it is "behind", not an error.
    for p in &mut peers {
        if p.state == "ok" && older.contains(&p.id) {
            p.state = "behind".into();
        }
    }
    // Computers synced before but out of reach now (the Remote Desktop session ended) stay listed.
    for p in known_peers(store, &local, &remote_sync, &me, &left) {
        if !peers.iter().any(|q| q.id == p.id) {
            peers.push(p);
        }
    }
    let applied = store.sync_peers().unwrap_or_default();
    for p in &mut peers {
        if let Some((_, _, rows, at)) = applied.iter().find(|(id, ..)| *id == p.id) {
            (p.rows, p.last_ms) = (*rows, Some(*at));
        }
    }
    // Files still to apply, from the names alone (no file is read): the newest file this computer's own sync folder
    // holds for each computer, minus the newest applied here. Another computer's folder is not listed (DC-224): every
    // whole file there was passed on to this folder above.
    for p in &mut peers {
        let done = store.sync_applied_upto(&p.id).unwrap_or_default();
        let newest = newest_seq(&local.join(&p.id));
        (p.files_done, p.files_left) = (done, (newest - done).max(0));
    }
    save_marks(paths);
    st.peers = peers;
    st.pending = store.sync_pending().unwrap_or_default();
    write_status(paths, &st);
    // A file applied or passed on here may hold a prompt deleted since it was written.
    let s = scrub(store, paths);
    if s.failed > 0 {
        st.errors.push(aiq_contracts::codes::SYNC_WRITE.into());
    }
    st
}

/// The highest change-file number in one computer's folder; 0 when it has none or cannot be read.
fn newest_seq(dir: &Path) -> i64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".jsonl").and_then(|s| s.parse::<i64>().ok()))
        .max()
        .unwrap_or(0)
}

/// Computers this store has applied files from, named from the last status (they may be out of reach now).
fn known_peers(store: &Store, local: &Path, remote: &[PathBuf], me: &str, left: &[String]) -> Vec<Peer> {
    let seen: Vec<(PathBuf, Computer)> = std::iter::once(local.to_path_buf())
        .chain(remote.iter().cloned())
        .flat_map(|d| peer_dirs(&d, me, left))
        .collect();
    let last = read_status_at(local.parent().unwrap_or(local));
    store
        .sync_peers()
        .unwrap_or_default()
        .into_iter()
        .map(|(id, _, rows, at)| {
            let c = seen.iter().find(|(_, c)| c.id == id).map(|(_, c)| c.clone());
            let old = last.as_ref().and_then(|s| s.peers.iter().find(|p| p.id == id).cloned());
            Peer {
                name: c
                    .as_ref()
                    .map(|c| c.name.clone())
                    .or_else(|| old.as_ref().map(|o| o.name.clone()))
                    .unwrap_or_default(),
                version: c.as_ref().map(|c| c.version.clone()).or_else(|| old.map(|o| o.version)).unwrap_or_default(),
                state: if c.as_ref().is_some_and(|c| !c.on) { "paused".into() } else { "away".into() },
                detail: None,
                last_ms: Some(at),
                rows,
                files_done: 0,
                files_left: 0,
                analysis: c.and_then(|c| c.analysis),
                id,
            }
        })
        .collect()
}

fn read_status_at(data: &Path) -> Option<Status> {
    serde_json::from_slice(&std::fs::read(data.join("sync-status.json")).ok()?).ok()
}

fn write_status(paths: &Paths, st: &Status) {
    if let Ok(b) = serde_json::to_vec_pretty(st) {
        let _ = write_if_changed(&status_file(paths), &b, |old| {
            serde_json::from_slice::<Status>(old).is_ok_and(|o| Status { utc_ms: st.utc_ms, ..o } == *st)
        });
    }
}

/// Held while the sync thread has the store open; `true` once the core is deleting everything.
static GATE: std::sync::Mutex<bool> = std::sync::Mutex::new(false);

/// `forget --all`: wait for a pass in progress to finish, then keep the sync thread from opening the store again,
/// so the store can be deleted (Windows refuses to delete an open file) and is not created again afterwards.
pub fn stop() {
    *GATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = true;
}

/// The core's sync thread: a pass every minute, logged with counts and codes only. It opens the store only for a
/// check or a pass and closes it between them, so nothing holds the store while the core deletes everything.
pub fn run(paths: Paths) {
    let mut last_setting: Option<String> = None;
    let mut last_pass: Option<std::time::Instant> = None;
    // The last pass stopped with another computer's files still to apply (first sync): go on without waiting.
    let mut again = false;
    let mut done_before: i64 = 0;
    // Once per start: the standing deletes reach what an earlier AIQ, or a copy that arrived after its delete, left
    // in the store (DC-130). Each later delete clears everything as it happens.
    if !*GATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        && paths.db().exists()
        && let Ok(mut store) = Store::open(&paths.db())
        && let Err(e) = store.forget_sweep()
    {
        tracing::warn!(error.code = e.code, "sync could not apply the standing deletes");
    }
    loop {
        {
            let stopped = GATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if *stopped {
                return;
            }
            let mut store = match Store::open(&paths.db()) {
                Ok(s) => s,
                Err(e) => {
                    tracing::warn!(error.code = e.code, "sync could not open the store");
                    drop(stopped);
                    std::thread::sleep(EVERY);
                    continue;
                }
            };
            // A choice the person just made ("Keep in sync", the switch) runs a pass within seconds, not a minute.
            let setting = store.setting(SETTING_SYNC).ok().flatten();
            if again || !(last_pass.is_some_and(|t| t.elapsed() < EVERY) && setting == last_setting) {
                last_pass = Some(std::time::Instant::now());
                let t = std::time::Instant::now();
                let remote = reachable_homes(&paths);
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as i64);
                let st = pass(&mut store, &paths, &remote, now);
                // Only while the last pass moved on: a file that will not apply never spins the loop.
                let done: i64 = st.peers.iter().map(|p| p.files_done).sum();
                again = st.catching_up() && done > done_before;
                done_before = done;
                if st.setting == "on" || st.offer.is_some() {
                    tracing::info!(
                        sync.setting = %st.setting,
                        sync.remote = remote.len(),
                        sync.peers = st.peers.len(),
                        sync.pending = st.pending,
                        sync.files_left = st.peers.iter().map(|p| p.files_left).sum::<i64>(),
                        sync.errors = %st.errors.join(","),
                        sync.in_place = %take_in_place(),
                        sync.listed = LISTED.swap(0, std::sync::atomic::Ordering::Relaxed),
                        sync.ms = t.elapsed().as_millis() as u64,
                        "sync.pass"
                    );
                }
                last_setting = store.setting(SETTING_SYNC).ok().flatten();
            }
        }
        if !again {
            std::thread::sleep(NOTICE);
        }
    }
}

/// Written by "Delete everything" on a computer that synced: the identities it left (their stores are gone). Holds
/// sync ids only, never history.
pub const LEFT_FILE: &str = "sync-left.json";
/// When the change files were last checked against the standing deletes (`scrub`).
const SCRUB_FILE: &str = "sync-scrub.json";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Left {
    pub ids: Vec<String>,
}

fn read_left(paths: &Paths) -> Option<Left> {
    serde_json::from_slice(&std::fs::read(paths.data.join(LEFT_FILE)).ok()?).ok()
}

fn remove_dir(p: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(p) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn remove_file(p: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(p) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Part of "Delete everything" (DC-130), after the store is gone: remove the sync folder, whose change files hold
/// every synced prompt as plain JSON, this computer's and its other computers'. A computer that synced also leaves:
/// its old identity is noted in `LEFT_FILE`, so its files passed back here are never loaded again, and its status
/// says sync is off, so the other computers stop writing here (they keep their own copy, as the privacy page says).
/// The next store starts with sync off; the person turns it on again in Settings.
pub fn leave(paths: &Paths) -> std::io::Result<()> {
    let sync = paths.data.join("sync");
    let synced = sync.exists() || paths.data.join(LEFT_FILE).exists();
    let old = read_status(paths);
    remove_dir(&sync)?;
    remove_file(&paths.data.join(SCRUB_FILE))?;
    // The marks name copies into folders just deleted; a mark held in memory fails its check and lists again anyway.
    remove_file(&paths.data.join(MARKS_FILE))?;
    marks().retain(|(f, t, _)| !f.starts_with(&sync) && !t.starts_with(&sync));
    if !synced {
        return remove_file(&status_file(paths));
    }
    let mut left = read_left(paths).unwrap_or_default();
    if let Some(id) = old.as_ref().map(|s| s.id.clone()).filter(|id| !id.is_empty())
        && !left.ids.contains(&id)
    {
        left.ids.push(id);
    }
    write_whole(&paths.data.join(LEFT_FILE), &serde_json::to_vec_pretty(&left).unwrap_or_default())?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let st = Status { name: computer_name(), setting: "off".into(), utc_ms: now, ..Default::default() };
    write_whole(&status_file(paths), &serde_json::to_vec_pretty(&st).unwrap_or_default())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct ScrubState {
    /// `Forgotten::generation` at the last check: a change means every file is checked again.
    generation: String,
    /// When the last check started (wall clock, ms): files changed since are checked.
    utc_ms: i64,
}

/// What one `scrub` did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Scrubbed {
    pub files: u32,
    pub lines: u32,
    /// Files that could not be read or written back; tried again on the next check.
    pub failed: u32,
}

/// Files a writer may still be finishing are checked again for this long after a check.
const SCRUB_SLACK_MS: i64 = 10 * 60 * 1000;

/// Blank what the standing deletes clear in every change file under this computer's sync folder (DC-130): this
/// computer's own files and the copies of other computers' files it holds. Each line keeps its length in bytes
/// (`Forgotten::redact_line`), so sync never copies an uncleared file over a cleared one. Checks every file when a
/// delete is new, else only files written since the last check; costs nothing when the person never deleted a prompt.
/// Only this computer's own folder is touched; each computer clears its own when the delete reaches it.
pub fn scrub(store: &Store, paths: &Paths) -> Scrubbed {
    let mut done = Scrubbed::default();
    let local = paths.data.join("sync");
    let state_path = paths.data.join(SCRUB_FILE);
    if !local.exists() {
        return done;
    }
    let mut forgotten = match store.forgotten() {
        Ok(f) if !f.is_empty() => f,
        Ok(_) => return done,
        Err(e) => {
            tracing::warn!(error.code = e.code, "sync could not read the standing deletes");
            done.failed += 1;
            return done;
        }
    };
    let started = std::time::SystemTime::now();
    let started_ms = started.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let generation = forgotten.generation();
    let last: Option<ScrubState> = std::fs::read(&state_path).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let since = last.filter(|l| l.generation == generation).map(|l| l.utc_ms - SCRUB_SLACK_MS);
    let Ok(dirs) = std::fs::read_dir(&local) else { return done };
    for dir in dirs.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.is_dir()) {
        let Ok(files) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = files
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
            .collect();
        files.sort();
        for f in files {
            if let Some(since) = since {
                let changed = std::fs::metadata(&f)
                    .and_then(|m| m.modified())
                    .map(|t| t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64));
                if changed.is_ok_and(|ms| ms < since) {
                    continue;
                }
            }
            let Ok(bytes) = std::fs::read(&f) else {
                done.failed += 1;
                continue;
            };
            // A file still being written is checked again once it is whole (its time moves on).
            if !whole(&bytes) {
                continue;
            }
            let Ok(text) = String::from_utf8(bytes) else { continue };
            let mut out = String::with_capacity(text.len());
            let mut n = 0;
            for (i, line) in text.split_inclusive('\n').enumerate() {
                let body = line.trim_end_matches(['\n', '\r']);
                match (i > 0).then(|| forgotten.redact_line(body)).flatten() {
                    Some(new) => {
                        out.push_str(&new);
                        out.push_str(&line[body.len()..]);
                        n += 1;
                    }
                    None => out.push_str(line),
                }
            }
            if n == 0 {
                continue;
            }
            debug_assert_eq!(out.len(), text.len());
            match write_whole(&f, out.as_bytes()) {
                Ok(()) => {
                    done.files += 1;
                    done.lines += n;
                }
                Err(e) => {
                    tracing::warn!(error.code = aiq_contracts::codes::SYNC_WRITE, error = %e, "sync could not clear a deleted prompt from a change file");
                    done.failed += 1;
                }
            }
        }
    }
    if done.failed == 0 {
        let st = ScrubState { generation, utc_ms: started_ms };
        let _ = write_whole(&state_path, &serde_json::to_vec(&st).unwrap_or_default());
    }
    if done.files > 0 || done.failed > 0 {
        tracing::info!(sync.files = done.files, sync.lines = done.lines, sync.failed = done.failed, "sync.scrub");
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests that write in place share `IN_PLACE`: one at a time.
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// DC-176 on its failure paths: an unmarked change file that cannot be read now may be whole, and another computer
    /// may hold it. It is not removed and its number is not skipped on a guess: nothing is cut until it can be read.
    #[test]
    fn an_unmarked_file_that_cannot_be_read_is_left_and_stops_the_cut() {
        let d = tempfile::tempdir().unwrap();
        let mut store = Store::open(&d.path().join("aiq.db")).unwrap();
        let mine = d.path().join("sync");
        std::fs::create_dir_all(&mine).unwrap();
        let file = mine.join(seg_name(1));
        std::fs::write(&file, "{\"rows\":1}\n{\"a\":1}\n").unwrap();
        let held = |_: &Path| Err(std::io::Error::other("another program holds the file"));
        assert_eq!(settle_unmarked_with(&mut store, &mine, 1, held), Err(aiq_contracts::codes::SYNC_WRITE));
        assert!(file.exists(), "it may be whole: never removed after a read that failed");
        assert_eq!(store.sync_last_export().unwrap(), 0, "and no number is skipped on a guess");
        assert_eq!(settle_unmarked(&mut store, &mine, 2), Ok(()));
        assert_eq!(store.sync_last_export().unwrap(), 1, "read on a later pass: its number is used");
        assert!(file.exists());
        // A folder that is not there holds no unmarked file; one that cannot be listed stops the cut (listing a
        // file fails the same way on every Unix; Windows may call it "not found").
        assert_eq!(settle_unmarked(&mut store, &d.path().join("none"), 3), Ok(()));
        #[cfg(unix)]
        assert_eq!(settle_unmarked(&mut store, &file, 3), Err(aiq_contracts::codes::SYNC_WRITE));
    }

    #[test]
    fn a_rename_the_drive_refuses_still_leaves_the_whole_file_and_no_part() {
        let _one = SERIAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sync").join("a").join("00000001.jsonl");
        let refused = |_: &Path, _: &Path| Err(std::io::Error::other("refused"));
        write_whole_with(&p, b"line 1\nline 2\n", refused).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"line 1\nline 2\n");
        assert!(!p.with_extension("part").exists());
    }

    #[test]
    fn a_file_written_in_place_is_named_on_the_pass_line_and_not_warned_about() {
        let _one = SERIAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // 2026-11-15, laptop on 0.1.67: four "sync rename refused" warnings in 41 minutes, none naming the file, while
        // sync stayed ok. A whole file written in place is the same result: count it by name, once per pass line.
        let d = tempfile::tempdir().unwrap();
        let refused = |_: &Path, _: &Path| Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        take_in_place();
        for name in ["computer.json", "sync-status.json", "computer.json"] {
            write_whole_with(&d.path().join(name), b"{}", refused).unwrap();
        }
        assert_eq!(take_in_place(), "computer.json:2,sync-status.json:1");
        assert_eq!(take_in_place(), "", "each pass line reports only its own");
    }

    #[test]
    fn computer_json_is_rewritten_only_when_what_it_says_changes() {
        // Rewriting it every minute only to move its time stamp gave a reader holding it open a chance to refuse the
        // rename every minute.
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join(SELF_FILE);
        let c = Computer {
            id: "a".into(),
            name: "LAPTOP".into(),
            version: "0.1.67".into(),
            schema: 13,
            on: true,
            utc_ms: 1,
            analysis: None,
        };
        write_self(&p, &c).unwrap();
        write_self(&p, &Computer { utc_ms: 2, ..c.clone() }).unwrap();
        assert_eq!(read_computer(d.path()).unwrap().utc_ms, 1, "same apart from the time: not written");
        write_self(&p, &Computer { on: false, utc_ms: 3, ..c.clone() }).unwrap();
        assert_eq!(
            read_computer(d.path()).unwrap(),
            Computer { on: false, utc_ms: 3, ..c },
            "a change is written, with its time"
        );
    }

    #[test]
    fn a_rename_that_works_on_a_later_try_is_used() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("computer.json");
        let tries = std::cell::Cell::new(0);
        let flaky = |a: &Path, b: &Path| {
            tries.set(tries.get() + 1);
            if tries.get() < 3 { Err(std::io::Error::other("busy")) } else { std::fs::rename(a, b) }
        };
        write_whole_with(&p, b"{}", flaky).unwrap();
        assert_eq!((tries.get(), std::fs::read(&p).unwrap()), (3, b"{}".to_vec()));
    }

    #[test]
    fn a_copy_costs_two_trips_per_new_file_and_one_cut_short_is_copied_again_once_reported() {
        // DC-195 then DC-224: a pass's trips over Remote Desktop's drive link do not grow with the history. Each trip
        // is counted: a file a listing returns, a size asked, a file read.
        #[derive(Default)]
        struct Counted {
            listed: std::cell::Cell<usize>,
            sizes: std::cell::Cell<u32>,
            reads: std::cell::Cell<u32>,
        }
        impl Counted {
            /// Trips since the last call: (files listed, sizes asked, files read).
            fn take(&self) -> (usize, u32, u32) {
                (self.listed.take(), self.sizes.take(), self.reads.take())
            }
        }
        impl Drive for Counted {
            fn list(&self, dir: &Path) -> std::io::Result<Vec<(String, u64)>> {
                let v = Disk.list(dir)?;
                self.listed.set(self.listed.get() + v.len());
                Ok(v)
            }
            fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
                self.reads.set(self.reads.get() + 1);
                Disk.read(path)
            }
            fn size(&self, path: &Path) -> std::io::Result<Option<u64>> {
                self.sizes.set(self.sizes.get() + 1);
                Disk.size(path)
            }
        }
        let d = tempfile::tempdir().unwrap();
        let (from, to) = (d.path().join("from"), d.path().join("to"));
        std::fs::create_dir_all(&from).unwrap();
        let file = |seq: i64| {
            std::fs::write(from.join(seg_name(seq)), format!("{{\"rows\":1,\"seq\":{seq}}}\n{{}}\n")).unwrap()
        };
        (1..=1000).for_each(file);
        let drive = Counted::default();
        assert_eq!(mirror_on(&drive, &from, &to).unwrap(), 1000, "the first copy takes everything");
        // Two new files: the newest copied file checked, then two sizes and a read for each, then one size: none left.
        file(1001);
        file(1002);
        drive.take();
        assert_eq!(mirror_on(&drive, &from, &to).unwrap(), 2);
        assert_eq!(drive.take(), (0, 1 + 2 * 2 + 1, 2));
        // A file still being written waits, and so does every file after it.
        std::fs::write(from.join(seg_name(1003)), "{\"rows\":2}\n{}\n").unwrap();
        file(1004);
        assert_eq!(mirror_on(&drive, &from, &to).unwrap(), 0);
        assert!(!to.join(seg_name(1003)).exists() && !to.join(seg_name(1004)).exists());
        // A copy cut short behind the mark (a write in place that stopped) is not seen by a pass that lists nothing.
        // The computer applying it reports it ("error"), the copies into its folder list again, and it is replaced.
        std::fs::write(to.join(seg_name(7)), "{\"rows\":1").unwrap();
        assert_eq!(mirror_on(&drive, &from, &to).unwrap(), 0);
        forget_marks_into(&to);
        drive.take();
        assert_eq!(mirror_on(&drive, &from, &to).unwrap(), 2, "the copy cut short, and 1004 (whole)");
        assert_eq!(drive.take().0, 1002 + 1004, "both folders listed once");
        assert_eq!(std::fs::read(to.join(seg_name(7))).unwrap(), std::fs::read(from.join(seg_name(7))).unwrap());
        // Once 1003 is whole, the next pass copies it and marks past 1004, which is there already.
        file(1003);
        assert_eq!(mirror_on(&drive, &from, &to).unwrap(), 1);
        assert_eq!(mark_of(&from, &to).map(|m| m.seq), Some(1004));
        drive.take();
        assert_eq!(mirror_on(&drive, &from, &to).unwrap(), 0);
        assert_eq!(drive.take(), (0, 2, 0), "nothing new: two sizes asked");
    }

    #[test]
    fn a_pass_lists_no_file_it_already_copied_however_many_the_folders_hold() {
        // 2026-12-28 (DC-224): three Devboxes' activity reached the laptop 29 to 45 minutes late, though the laptop
        // applied each file within a minute. After DC-195 a pass still listed every folder it copies to or from, and
        // Remote Desktop's drive link answers a listing about one file per trip: about 7,500 files, listed about three
        // times a pass. Here each file a listing returns is counted as the trip it is over that link.
        struct Counted {
            listed: std::cell::Cell<usize>,
            reads: std::cell::Cell<u32>,
        }
        impl Drive for Counted {
            fn list(&self, dir: &Path) -> std::io::Result<Vec<(String, u64)>> {
                let v = Disk.list(dir)?;
                self.listed.set(self.listed.get() + v.len());
                Ok(v)
            }
            fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
                self.reads.set(self.reads.get() + 1);
                Disk.read(path)
            }
        }
        let d = tempfile::tempdir().unwrap();
        let (from, to) = (d.path().join("from"), d.path().join("to"));
        std::fs::create_dir_all(&from).unwrap();
        let file = |seq: i64| {
            std::fs::write(from.join(seg_name(seq)), format!("{{\"rows\":1,\"seq\":{seq}}}\n{{}}\n")).unwrap()
        };
        (1..=1000).for_each(file);
        let drive = Counted { listed: 0.into(), reads: 0.into() };
        assert_eq!(mirror_on(&drive, &from, &to).unwrap(), 1000, "the first copy takes everything");
        file(1001);
        file(1002);
        drive.listed.take();
        drive.reads.take();
        assert_eq!(mirror_on(&drive, &from, &to).unwrap(), 2);
        assert_eq!((drive.listed.take(), drive.reads.take()), (0, 2), "no file listed, only the two new ones read");
        assert_eq!(mirror_on(&drive, &from, &to).unwrap(), 0);
        assert_eq!((drive.listed.take(), drive.reads.take()), (0, 0), "nothing new: nothing listed or read");
    }
}
