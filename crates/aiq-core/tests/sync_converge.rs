//! Any number of the person's computers end with the same rows, whatever happened on the way (review gap R7, DC-181).
//!
//! A history is three to five computers: computer 0 is the hub (the laptop every Devbox reaches over Remote Desktop),
//! the others reach the hub, and in some histories the last one reaches only another Devbox (a chain). Each step is
//! one thing the person or the machine does: a prompt, a delete, a tip handed over, a session imported again, sync
//! turned off or on, a computer joining late, a computer out of reach, a pass, and three faults seen in the field: a
//! copy cut short at the hub, a change file written whole whose mark never landed (the core stopped in between), and
//! a prompt committed by another connection while a file is cut (the DC-176 trigger).
//!
//! Then every computer is put back in reach with sync on, and passes run round after round until a round changes
//! nothing (cap: 3N + 4 rounds; hitting it fails). Checked at the end:
//! 1. Conservation: for each synced table and each computer a row came from, every computer holds the same rows.
//! 2. Attribution: no computer holds a row tagged with its own id, and every tag names one of the computers.
//! 3. Deletes: no deleted prompt's words are in any table or any change file, on any computer.
//! 4. Status: every computer lists every other one as "ok" with nothing left, no pass reports an error, and each
//!    computer has applied every file the others cut.
//! 5. Files: every copy of one computer's numbered file has the same bytes in every folder.
//!
//! Not generated, and why (register row open(P-46)): a store copied with its identity, a computer wiped without
//! "Delete everything", one imported session read on two computers, and "Forget imported history" — each needs the
//! owner to say what the right end state is before a test can hold it.
use aiq_core::paths::Paths;
use aiq_core::sync::{APPLY_BUDGET, SETTING_SYNC, pass_within};
use aiq_domain::clock::Now;
use aiq_store::sync::SYNCED;
use aiq_store::{ImportedEvent, ImportedSession, NewEvent, Store};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tempfile::TempDir;

#[derive(Debug, Clone)]
enum Op {
    Prompt,
    /// Delete one prompt's words on this computer (any computer's prompt this one holds).
    Forget(u8),
    /// A tip handed over, at one of three local offsets.
    Deliver(u8),
    /// One of three sessions imported (again, from a newer source file).
    Import(u8),
    Off,
    On,
    Pass,
    /// A pass that applies at least one file per computer and then stops (a big pile).
    PassShort,
    Unreach,
    Reach,
    /// One copy of another computer's file at the hub, cut short.
    CutShort(u8),
    /// A file written whole whose mark never landed.
    Unmarked,
    /// A prompt committed by another connection while a file is cut.
    Busy,
}

#[derive(Debug, Clone)]
struct History {
    n: usize,
    chain: bool,
    late: Vec<bool>,
    steps: Vec<(usize, Op)>,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        5 => Just(Op::Prompt),
        2 => any::<u8>().prop_map(Op::Forget),
        1 => any::<u8>().prop_map(Op::Deliver),
        2 => any::<u8>().prop_map(Op::Import),
        1 => Just(Op::Off),
        2 => Just(Op::On),
        7 => Just(Op::Pass),
        2 => Just(Op::PassShort),
        1 => Just(Op::Unreach),
        2 => Just(Op::Reach),
        1 => any::<u8>().prop_map(Op::CutShort),
        1 => Just(Op::Unmarked),
        1 => Just(Op::Busy),
    ]
}

fn history() -> impl Strategy<Value = History> {
    (3usize..=5, prop::bool::weighted(0.25), prop::collection::vec(prop::bool::weighted(0.3), 5)).prop_flat_map(
        |(n, chain, late)| {
            prop::collection::vec((0..n, op()), 20..60).prop_map(move |steps| History {
                n,
                chain,
                late: late[..n].to_vec(),
                steps,
            })
        },
    )
}

struct Computer {
    _dir: TempDir,
    paths: Paths,
    store: Store,
    id: String,
    /// The AIQ home this computer reaches (none for the hub).
    reaches: Option<PathBuf>,
    reach: bool,
}

impl Computer {
    fn remote(&self) -> Vec<PathBuf> {
        self.reaches.iter().filter(|_| self.reach).cloned().collect()
    }
    fn on(&self) -> bool {
        self.store.setting(SETTING_SYNC).ok().flatten().as_deref() == Some("on")
    }
}

/// What a history did that the checks stand on, by name.
const ROADS: [&str; 12] = [
    "chain",
    "late join",
    "deleted where another computer held it",
    "deleted on a computer it did not come from",
    "import replaced an older copy elsewhere",
    "tip handed over",
    "sync off then on after sending",
    "out of reach for 3+ steps",
    "copy cut short at the hub",
    "file left unmarked",
    "prompt committed while a file was cut",
    "short pass left files waiting",
];

#[derive(Default)]
struct Walked(BTreeMap<&'static str, u32>);

impl Walked {
    fn hit(&mut self, road: &'static str) {
        debug_assert!(ROADS.contains(&road), "{road}");
        *self.0.entry(road).or_insert(0) += 1;
    }
}

fn new_event(store: &mut Store, id: &str, text: &str, ts: i64) {
    store
        .insert_event(
            &NewEvent {
                event_id: id,
                surface: "copilot-cli",
                session: id,
                kind: "prompt",
                ts_utc_ms: ts,
                prompt_id: None,
                trace_id: None,
                collector_version: "t",
                prompt_chars: Some(text.len() as i64),
                payload_meta: "{}",
                text: Some(text),
                client: None,
            },
            ts,
        )
        .unwrap();
}

/// Every synced row on `c`, by (table, computer it came from): every column but `computer` and the receiver's own
/// numbering, as SQL literals.
fn rows(c: &Computer) -> BTreeMap<(String, String), Vec<String>> {
    let db = c.store.raw();
    let mut out: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for (t, autoinc) in SYNCED {
        let cols: Vec<String> = db
            .prepare(&format!("PRAGMA table_info({t})"))
            .unwrap()
            .query_map([], |r| r.get::<_, String>(1))
            .unwrap()
            .map(Result::unwrap)
            .filter(|c| c != "computer" && Some(c.as_str()) != autoinc)
            .collect();
        let body = cols.iter().map(|c| format!("'{c}=' || quote({c})")).collect::<Vec<_>>().join(" || ' ' || ");
        let mut st = db.prepare(&format!("SELECT coalesce(computer, ''), {body} FROM {t}")).unwrap();
        for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).unwrap() {
            let (from, row) = row.unwrap();
            let from = if from.is_empty() { c.id.clone() } else { from };
            out.entry((t.to_owned(), from)).or_default().push(row);
        }
    }
    for v in out.values_mut() {
        v.sort();
    }
    out
}

/// Every change file under `c`'s sync folder: (owner id, file name) -> bytes.
fn files(c: &Computer) -> BTreeMap<(String, String), Vec<u8>> {
    let mut out = BTreeMap::new();
    let Ok(dirs) = std::fs::read_dir(c.paths.data.join("sync")) else { return out };
    for d in dirs.map(Result::unwrap).filter(|d| d.path().is_dir()) {
        let owner = d.file_name().to_string_lossy().into_owned();
        for f in std::fs::read_dir(d.path()).unwrap().map(Result::unwrap) {
            let name = f.file_name().to_string_lossy().into_owned();
            if name.ends_with(".jsonl") {
                out.insert((owner.clone(), name), std::fs::read(f.path()).unwrap());
            }
        }
    }
    out
}

fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(tmp, path)
}

fn run(h: &History) -> Result<Walked, String> {
    let mut w = Walked::default();
    let mut cs: Vec<Computer> = (0..h.n)
        .map(|_| {
            let dir = TempDir::new().unwrap();
            let paths = Paths::at(dir.path());
            let store = Store::open(&paths.db()).unwrap();
            let id = store.device_id().unwrap();
            Computer { _dir: dir, paths, store, id, reaches: None, reach: true }
        })
        .collect();
    let hub = cs[0].paths.data.clone();
    for i in 1..h.n {
        cs[i].reaches = Some(if h.chain && i == h.n - 1 { cs[1].paths.data.clone() } else { hub.clone() });
        // The hub joins by itself when a Devbox's folder appears there; a late Devbox decides at its JoinLate step.
        if !h.late[i] {
            cs[i].store.set_setting(SETTING_SYNC, "on", 1).unwrap();
        }
    }
    if h.chain {
        w.hit("chain");
    }
    let ids: Vec<String> = cs.iter().map(|c| c.id.clone()).collect();
    let mut t: i64 = 1_000;
    let mut n = 0u32;
    let mut texts: BTreeMap<String, (String, usize)> = BTreeMap::new();
    let mut forgotten: BTreeSet<String> = BTreeSet::new();
    let mut away = vec![0u32; h.n];
    let mut sent_then_off = vec![false; h.n];
    let mut imports: BTreeMap<(usize, u8), i64> = BTreeMap::new();
    for (who, op) in &h.steps {
        let who = *who;
        t += 1_000;
        n += 1;
        let c = &mut cs[who];
        match op {
            Op::Prompt => {
                let id = format!("c{who}-p{n}");
                let text = format!("prompt {n} typed on computer {who}");
                new_event(&mut c.store, &id, &text, t);
                texts.insert(id, (text, who));
            }
            Op::Forget(pick) => {
                let held: Vec<String> = c
                    .store
                    .raw()
                    .prepare("SELECT event_id FROM content ORDER BY event_id")
                    .unwrap()
                    .query_map([], |r| r.get(0))
                    .unwrap()
                    .map(Result::unwrap)
                    .collect();
                if let Some(id) = held.get(*pick as usize % held.len().max(1)).cloned() {
                    let (text, from) = texts[&id].clone();
                    let elsewhere = (0..h.n).filter(|&j| j != who).any(|j| {
                        cs[j].store.raw().query_row("SELECT count(*) FROM content WHERE event_id = ?1", [&id], |r| {
                            r.get::<_, i64>(0)
                        }) == Ok(1)
                    });
                    assert!(cs[who].store.forget_content(&id).unwrap());
                    forgotten.insert(text);
                    if elsewhere {
                        w.hit("deleted where another computer held it");
                    }
                    if from != who {
                        w.hit("deleted on a computer it did not come from");
                    }
                }
            }
            Op::Deliver(o) => {
                let offset = [-480, 0, 330][*o as usize % 3];
                let card = format!("c{who}-card{n}");
                c.store.insert_delivery(&card, "copilot-cli", &card, Now { utc_ms: t, offset_min: offset }).unwrap();
                w.hit("tip handed over");
            }
            Op::Import(k) => {
                let k = k % 3;
                let again = imports.insert((who, k), t).is_some();
                let session = ImportedSession {
                    tool: "copilot-cli".into(),
                    source_session_id: format!("c{who}-s{k}"),
                    source_mtime_ms: t,
                    folder: "C:\\work".into(),
                    started_utc_ms: Some(t - 500),
                    human_turns: 1,
                    non_interactive: None,
                    template_key: None,
                    outcome: "imported".into(),
                    why: String::new(),
                    client: None,
                    events: vec![
                        ImportedEvent {
                            kind: "prompt".into(),
                            ts_utc_ms: Some(t - 400),
                            text: Some(format!("imported prompt {n}")),
                            actions: None,
                            mode: None,
                        },
                        ImportedEvent {
                            kind: "stop".into(),
                            ts_utc_ms: Some(t - 300),
                            text: None,
                            actions: None,
                            mode: None,
                        },
                    ],
                };
                if again {
                    let src = format!("c{who}-s{k}");
                    let elsewhere = (0..h.n).filter(|&j| j != who).any(|j| {
                        cs[j].store.raw().query_row(
                            "SELECT count(*) FROM import_session WHERE source_session_id = ?1",
                            [&src],
                            |r| r.get::<_, i64>(0),
                        ) == Ok(1)
                    });
                    if elsewhere {
                        w.hit("import replaced an older copy elsewhere");
                    }
                }
                cs[who].store.put_import_session(&format!("run{n}"), &session).unwrap();
            }
            Op::Off => {
                if c.on() && c.store.sync_last_export().unwrap() > 0 {
                    sent_then_off[who] = true;
                }
                c.store.set_setting(SETTING_SYNC, "off", t).unwrap();
            }
            Op::On => {
                if !c.on() {
                    if sent_then_off[who] {
                        w.hit("sync off then on after sending");
                        sent_then_off[who] = false;
                    }
                    if who > 0 && h.late[who] && c.store.setting(SETTING_SYNC).unwrap().is_none() {
                        w.hit("late join");
                    }
                    c.store.set_setting(SETTING_SYNC, "on", t).unwrap();
                }
            }
            Op::Pass | Op::PassShort => {
                let budget = if matches!(op, Op::Pass) { APPLY_BUDGET } else { Duration::ZERO };
                let remote = c.remote();
                let st = pass_within(&mut c.store, &c.paths, &remote, t, budget);
                if matches!(op, Op::PassShort) && st.peers.iter().any(|p| p.state == "ok" && p.files_left > 0) {
                    w.hit("short pass left files waiting");
                }
            }
            Op::Unreach => {
                if c.reaches.is_some() {
                    c.reach = false;
                }
            }
            Op::Reach => {
                if !c.reach && away[who] >= 3 {
                    w.hit("out of reach for 3+ steps");
                }
                c.reach = true;
            }
            Op::CutShort(pick) => {
                let copies: Vec<(String, String)> =
                    files(&cs[0]).into_keys().filter(|(owner, _)| *owner != ids[0]).collect();
                if let Some((owner, name)) = copies.get(*pick as usize % copies.len().max(1)) {
                    let path = hub.join("sync").join(owner).join(name);
                    let bytes = std::fs::read(&path).unwrap();
                    let first = bytes.iter().position(|b| *b == b'\n').map_or(bytes.len() / 2, |i| i + 1);
                    std::fs::write(&path, &bytes[..first]).unwrap();
                    w.hit("copy cut short at the hub");
                }
            }
            Op::Unmarked => {
                if c.on() {
                    // As the pass does before it cuts: the first time on, everything recorded here is queued.
                    c.store.sync_queue_all_if_never_sent().unwrap();
                    let dir = c.paths.data.join("sync").join(&c.id);
                    let path = |seq: i64| dir.join(format!("{seq:08}.jsonl"));
                    let cut = c.store.sync_export(
                        2000,
                        |seg| {
                            write_whole(&path(seg.seq), seg.to_jsonl(env!("CARGO_PKG_VERSION")).as_bytes())?;
                            Err(std::io::Error::other("stopped before the mark"))
                        },
                        t,
                    );
                    if cut.is_err() {
                        w.hit("file left unmarked");
                    }
                }
            }
            Op::Busy => {
                if c.on() {
                    // As the pass does before it cuts: the first time on, everything recorded here is queued.
                    c.store.sync_queue_all_if_never_sent().unwrap();
                    let db = c.paths.db();
                    let dir = c.paths.data.join("sync").join(&c.id);
                    let path = |seq: i64| dir.join(format!("{seq:08}.jsonl"));
                    let id = format!("c{who}-p{n}");
                    let text = format!("prompt {n} typed on computer {who} during a cut");
                    let cut = c.store.sync_export(
                        2000,
                        |seg| {
                            write_whole(&path(seg.seq), seg.to_jsonl(env!("CARGO_PKG_VERSION")).as_bytes())?;
                            let mut other = Store::open(&db).map_err(|e| std::io::Error::other(e.code))?;
                            new_event(&mut other, &id, &text, t);
                            Ok(())
                        },
                        t,
                    );
                    match cut {
                        Ok(Some(_)) => {
                            texts.insert(id, (text, who));
                            w.hit("prompt committed while a file was cut");
                        }
                        Ok(None) => {}
                        Err(e) => return Err(format!("a cut with a prompt committed meanwhile failed: {}", e.code)),
                    }
                }
            }
        }
        for (j, c) in cs.iter().enumerate() {
            away[j] = if c.reach { 0 } else { away[j] + 1 };
        }
    }

    // Everyone back in reach with sync on; round after round until a round changes nothing.
    for c in &mut cs {
        c.reach = true;
        c.store.set_setting(SETTING_SYNC, "on", t).unwrap();
    }
    let state = |cs: &[Computer]| cs.iter().map(|c| (rows(c), files(c))).collect::<Vec<_>>();
    let cap = 3 * h.n + 4;
    let mut before = state(&cs);
    let mut settled = false;
    for _ in 0..cap {
        for c in cs.iter_mut() {
            t += 1_000;
            let remote = c.remote();
            pass_within(&mut c.store, &c.paths, &remote, t, APPLY_BUDGET);
        }
        let now = state(&cs);
        if now == before {
            settled = true;
            break;
        }
        before = now;
    }
    if !settled {
        return Err(format!("still changing after {cap} rounds"));
    }

    // 4. Status, from one more round that changes nothing.
    for c in cs.iter_mut() {
        t += 1_000;
        let remote = c.remote();
        let st = pass_within(&mut c.store, &c.paths, &remote, t, APPLY_BUDGET);
        if !st.errors.is_empty() {
            return Err(format!("computer {} reports {:?}", c.id, st.errors));
        }
        let ok: BTreeSet<&str> =
            st.peers.iter().filter(|p| p.state == "ok" && p.files_left == 0).map(|p| p.id.as_str()).collect();
        let others: BTreeSet<&str> = ids.iter().map(String::as_str).filter(|id| *id != c.id).collect();
        if ok != others {
            return Err(format!("computer {} lists {:?}", c.id, st.peers));
        }
    }
    for a in &cs {
        for b in cs.iter().filter(|b| b.id != a.id) {
            let (applied, cut) = (a.store.sync_applied_upto(&b.id).unwrap(), b.store.sync_last_export().unwrap());
            if applied != cut {
                return Err(format!("{} applied {applied} of {}'s {cut} files", a.id, b.id));
            }
        }
    }

    let all: Vec<_> = cs.iter().map(rows).collect();
    // 1. Conservation.
    let keys: BTreeSet<&(String, String)> = all.iter().flat_map(BTreeMap::keys).collect();
    for k in keys {
        let first = all[0].get(k);
        for (j, r) in all.iter().enumerate().skip(1) {
            if r.get(k) != first {
                return Err(format!(
                    "{} rows from {}: computer 0 holds {:?}, computer {j} holds {:?}",
                    k.0,
                    k.1,
                    first,
                    r.get(k)
                ));
            }
        }
    }
    // 2. Attribution.
    for (c, r) in cs.iter().zip(&all) {
        for (table, from) in r.keys() {
            if !ids.contains(from) {
                return Err(format!("{table} on {} has a row from an unknown computer {from}", c.id));
            }
        }
        for (t, _) in SYNCED {
            let own: i64 = c
                .store
                .raw()
                .query_row(&format!("SELECT count(*) FROM {t} WHERE computer = ?1"), [&c.id], |r| r.get(0))
                .unwrap();
            if own > 0 {
                return Err(format!("{t} on {} holds {own} rows tagged with its own id", c.id));
            }
        }
    }
    // 3. Deletes.
    for (c, r) in cs.iter().zip(&all) {
        let fs = files(c);
        for text in &forgotten {
            if r.values().flatten().any(|row| row.contains(text.as_str())) {
                return Err(format!("deleted words {text:?} are in a table on {}", c.id));
            }
            if fs.values().any(|b| String::from_utf8_lossy(b).contains(text.as_str())) {
                return Err(format!("deleted words {text:?} are in a change file on {}", c.id));
            }
        }
    }
    // 5. Files.
    let mut copies: BTreeMap<(String, String), &Vec<u8>> = BTreeMap::new();
    let held: Vec<_> = cs.iter().map(files).collect();
    for fs in &held {
        for (k, bytes) in fs {
            if let Some(seen) = copies.insert(k.clone(), bytes)
                && seen != bytes
            {
                return Err(format!("two copies of {}/{} differ", k.0, k.1));
            }
        }
    }
    Ok(w)
}

/// Random histories each run: 32, or `PROPTEST_CASES` for a longer search.
fn cases() -> u32 {
    std::env::var("PROPTEST_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(32)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: cases(), .. ProptestConfig::default() })]
    /// DC-181, the class control. See the file's head for what is checked.
    #[test]
    fn sync_converges_for_any_number_of_computers(h in history()) {
        run(&h).map(|_| ()).map_err(TestCaseError::fail)?;
    }
}

const HISTORIES: usize = 120;

/// The property passes on nothing if its histories stop reaching what it checks: a fixed set of the same random
/// histories must walk every road.
#[test]
fn the_sync_histories_walk_every_road() {
    use proptest::strategy::ValueTree;
    let mut runner = proptest::test_runner::TestRunner::deterministic();
    let mut walked: BTreeMap<&str, u32> = BTreeMap::new();
    for _ in 0..HISTORIES {
        let h = history().new_tree(&mut runner).unwrap().current();
        let w = run(&h).unwrap_or_else(|e| panic!("{e}\n{h:?}"));
        for (road, n) in w.0 {
            *walked.entry(road).or_insert(0) += n;
        }
    }
    for road in ROADS {
        println!("{:>5}  {road}", walked.get(road).copied().unwrap_or(0));
    }
    let missed: Vec<&str> = ROADS.into_iter().filter(|road| !walked.contains_key(road)).collect();
    assert!(missed.is_empty(), "{HISTORIES} histories never reached: {missed:?}");
}
