//! A store as each released store format left it, written by a released AIQ, opens in today's AIQ with nothing lost
//! (review gap R6-2, DC-184). The fixtures are SQL dumps in crates/aiq-store/tests/fixtures/stores/, one for each store
//! format AIQ has shipped, each made by the last release of that format (`make.py` there drives the released binary).
//!
//! For each: the steps of today's migrations up to that format build the same schema the released AIQ built (an
//! edited shipped step shows here); `Store::open` brings it to today's format; no table loses a row; every prompt's
//! words are still stored; AIQ home shows its tasks and counts the prompts, turn ends and imported history the old
//! store holds; and a second start changes nothing. AIQ home reading an old store before the core has updated it
//! is not checked here: open(P-47).
use aiq_core::pack::BundledPack;
use aiq_core::paths::Paths;
use aiq_domain::PackSource;
use aiq_domain::clock::Now;
use aiq_store::{MIGRATIONS, Store};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn fixtures() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../aiq-store/tests/fixtures/stores");
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "sql"))
        .collect();
    v.sort();
    v
}

fn load(sql: &Path, db: &Path) {
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.execute_batch(&std::fs::read_to_string(sql).unwrap()).unwrap();
}

fn counts(conn: &rusqlite::Connection) -> BTreeMap<String, i64> {
    let names: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    names
        .into_iter()
        .map(|t| (t.clone(), conn.query_row(&format!("SELECT count(*) FROM \"{t}\""), [], |r| r.get(0)).unwrap()))
        .collect()
}

/// The made-up markers each fixture's prompts carry, from wherever the words are stored.
fn markers(conn: &rusqlite::Connection) -> Vec<String> {
    let mut v: Vec<String> = conn
        .prepare("SELECT text FROM content UNION ALL SELECT text FROM import_event WHERE text IS NOT NULL")
        .unwrap()
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .filter_map(|t| t.split("(old-store-").nth(1).map(|m| m.trim_end_matches(')').to_owned()))
        .collect();
    v.sort();
    v
}

/// The schema as SQLite holds it: (type, name, sql) of every table, index, trigger and view.
fn schema(conn: &rusqlite::Connection) -> Vec<(String, String, String)> {
    conn.prepare(
        "SELECT type, name, coalesce(sql, '') FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY type, name",
    )
    .unwrap()
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

/// What AIQ home shows after the update: the task ids and its counts of prompts, turn ends and imported history.
fn shown(paths: &Paths, now: Now) -> (Vec<String>, (u64, u64, u64, u64)) {
    let pack = BundledPack.load().unwrap();
    let s = aiq_home::snapshot(paths, &pack, now);
    assert!(s.status.error.is_none(), "AIQ home could not read the store: {:?}", s.status.error);
    let mut ids: Vec<String> = s.tasks.iter().map(|t| t.task_id.clone()).collect();
    ids.sort();
    (ids, (s.data.prompts, s.data.turn_ends, s.data.imported_events, s.data.imported_sessions))
}

/// The same counts read straight from the old store's rows, before any migration.
fn kept(conn: &rusqlite::Connection) -> (u64, u64, u64, u64) {
    let n = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap() as u64;
    (
        n("SELECT count(*) FROM event WHERE kind = 'prompt'"),
        n("SELECT count(*) FROM event WHERE kind = 'stop'"),
        n("SELECT count(*) FROM import_event"),
        n("SELECT count(*) FROM import_session WHERE outcome = 'imported'"),
    )
}

#[test]
fn every_released_store_format_has_a_fixture_written_by_a_release() {
    let have: Vec<i64> = fixtures()
        .iter()
        .map(|p| {
            let head = std::fs::read_to_string(p).unwrap();
            let first = head.lines().next().unwrap_or_default().to_owned();
            assert!(
                first.starts_with("-- Written by `aiq 0."),
                "{}: not written by a released aiq: {first}",
                p.display()
            );
            head.lines()
                .last()
                .unwrap()
                .trim_start_matches("PRAGMA user_version = ")
                .trim_end_matches(';')
                .parse()
                .unwrap()
        })
        .collect();
    // Format 8 is the first AIQ released (0.1.0); every format since has shipped. Today's may still wait for its first
    // release, and only while the README's table says so in a row of its own (a released aiq must write the fixture).
    let mut have = have;
    have.sort();
    let newest = MIGRATIONS.len() as i64;
    let readme = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../aiq-store/tests/fixtures/stores/README.md"),
    )
    .unwrap();
    let waiting = readme.lines().any(|l| l.starts_with(&format!("| (waits for its first release) | - | {newest} |")));
    let upto = if waiting && !have.contains(&newest) { newest - 1 } else { newest };
    let want: Vec<i64> = (8..=upto).collect();
    assert_eq!(
        have, want,
        "one fixture per released store format: make the missing one with make.py (README.md there)"
    );
}

#[test]
fn old_stores_read_the_same_after_the_update() {
    let list = fixtures();
    assert!(!list.is_empty());
    for sql in list {
        let name = sql.file_name().unwrap().to_string_lossy().into_owned();
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path());
        paths.ensure_dirs().unwrap();
        load(&sql, &paths.db());
        let (version, before, words, newest, facts) = {
            let c = rusqlite::Connection::open(paths.db()).unwrap();
            let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
            let newest: i64 = c.query_row("SELECT max(ts_utc_ms) FROM event", [], |r| r.get(0)).unwrap();
            // The schema today's steps build up to this format is the one the released AIQ built.
            let built = tempfile::tempdir().unwrap();
            let s = Store::open_with(&built.path().join("aiq.db"), &MIGRATIONS[..v as usize]).unwrap();
            assert_eq!(
                schema(s.raw()),
                schema(&c),
                "{name}: today's first {v} steps build another schema than the release did"
            );
            (v, counts(&c), markers(&c), newest, kept(&c))
        };
        assert!(words.len() >= 12, "{name}: the fixture holds too few prompts to prove anything: {words:?}");
        // An hour after its last prompt, so every task is finished and counted.
        let now = Now { utc_ms: newest + 3_600_000, offset_min: 0 };
        let store =
            Store::open(&paths.db()).unwrap_or_else(|e| panic!("{name}: format {version} does not open: {e:?}"));
        assert_eq!(store.user_version().unwrap(), MIGRATIONS.len() as i64, "{name}");
        let after = counts(store.raw());
        for (t, n) in &before {
            // The sync queue drains by design; every other table is a record that only grows.
            if t != "sync_outbox" {
                assert!(
                    after.get(t).copied().unwrap_or(0) >= *n,
                    "{name}: {t} lost rows in the update: {n} -> {:?}",
                    after.get(t)
                );
            }
        }
        assert_eq!(markers(store.raw()), words, "{name}: prompt words lost in the update");
        drop(store);
        let home = shown(&paths, now);
        assert!(!home.0.is_empty(), "{name}: AIQ home shows no task after the update");
        assert_eq!(
            home.1, facts,
            "{name}: AIQ home counts other prompts, turn ends or imported history than the old store holds"
        );
        // A second start finds nothing left to do and changes nothing AIQ home shows.
        let again = Store::open(&paths.db()).unwrap();
        assert_eq!(counts(again.raw()), after, "{name}: a second start changed the store");
        drop(again);
        assert_eq!(shown(&paths, now), home, "{name}: AIQ home shows other tasks after a second start");
    }
}
