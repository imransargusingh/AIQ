//! Sync over a folder only the person's computers hold: a laptop's AIQ home seen from a Devbox (as through Remote
//! Desktop's `\\tsclient`), here two temp folders.
use aiq_core::paths::Paths;
use aiq_core::sync::{SETTING_SYNC, cut_files, pass, read_status};
use aiq_store::{NewEvent, Store};
use tempfile::TempDir;

struct Computer {
    _dir: TempDir,
    paths: Paths,
    store: Store,
}

fn computer() -> Computer {
    let dir = TempDir::new().unwrap();
    let paths = Paths::at(dir.path());
    let store = Store::open(&paths.db()).unwrap();
    Computer { _dir: dir, paths, store }
}

fn prompt(c: &mut Computer, id: &str, text: &str, ts: i64) {
    c.store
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

fn events(c: &Computer) -> Vec<String> {
    let mut st = c.store.raw().prepare("SELECT event_id FROM event ORDER BY event_id").unwrap();
    st.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
}

#[test]
fn the_devbox_offers_once_it_sees_the_laptop_and_writes_nothing_before_the_person_chooses() {
    let laptop = computer();
    let mut devbox = computer();
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&laptop.paths.data), 1);
    assert_eq!(st.setting, "unset");
    assert!(st.offer.is_some());
    assert!(!laptop.paths.data.join("sync").exists(), "nothing written on the laptop before the person chooses");
    assert!(!devbox.paths.data.join("sync").exists());
    // Without the laptop in reach there is nothing to offer.
    assert!(pass(&mut devbox.store, &devbox.paths, &[], 2).offer.is_none());
}

#[test]
fn keep_in_sync_on_the_devbox_brings_both_computers_everything_and_the_laptop_joins_by_itself() {
    let mut laptop = computer();
    let mut devbox = computer();
    prompt(&mut laptop, "lap-1", "draft the release notes", 10);
    prompt(&mut devbox, "dev-1", "fix the failing export test", 20);
    let lap_home = laptop.paths.data.clone();

    devbox.store.set_setting(SETTING_SYNC, "on", 30).unwrap();
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 40);
    assert!(st.errors.is_empty(), "{:?}", st.errors);
    assert!(st.offer.is_none());
    let dev_id = devbox.store.device_id().unwrap();
    assert!(lap_home.join("sync").join(&dev_id).join("00000001.jsonl").exists(), "the devbox's file is on the laptop");

    // The laptop, on its own next pass, finds the devbox's folder: it turns on and takes the devbox's rows.
    let st = pass(&mut laptop.store, &laptop.paths, &[], 50);
    assert_eq!(st.setting, "on");
    assert_eq!(laptop.store.setting(SETTING_SYNC).unwrap().as_deref(), Some("on"));
    assert_eq!(events(&laptop), ["dev-1", "lap-1"]);
    assert_eq!(st.peers.len(), 1);
    assert_eq!(st.peers[0].id, dev_id);
    assert_eq!(st.peers[0].state, "ok");

    // The devbox's next pass takes the laptop's rows from the laptop's folder.
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 60);
    assert_eq!(events(&devbox), ["dev-1", "lap-1"]);
    assert_eq!(st.peers.len(), 1);
    assert!(st.peers[0].last_ms.is_some());
    assert_eq!(read_status(&devbox.paths).unwrap(), st, "Home reads the same status");

    // New work keeps flowing, both ways, and nothing is applied twice.
    prompt(&mut laptop, "lap-2", "plan the sprint", 70);
    pass(&mut laptop.store, &laptop.paths, &[], 80);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 90);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 95);
    assert_eq!(events(&devbox), ["dev-1", "lap-1", "lap-2"]);
}

#[test]
fn turning_sync_off_on_one_computer_pauses_it_on_the_other_and_a_computer_out_of_reach_stays_listed() {
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    prompt(&mut laptop, "lap-1", "one", 10);
    devbox.store.set_setting(SETTING_SYNC, "on", 1).unwrap();
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 2);
    pass(&mut laptop.store, &laptop.paths, &[], 3);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 4);

    laptop.store.set_setting(SETTING_SYNC, "off", 5).unwrap();
    let st = pass(&mut laptop.store, &laptop.paths, &[], 6);
    assert_eq!(st.setting, "off");
    prompt(&mut laptop, "lap-2", "two", 7);
    pass(&mut laptop.store, &laptop.paths, &[], 8);
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 9);
    assert_eq!(st.peers[0].state, "paused");
    assert_eq!(events(&devbox), ["lap-1"], "nothing new from a computer that turned sync off");

    // The Remote Desktop session ends: the laptop is out of reach but still listed, with when it last synced.
    let st = pass(&mut devbox.store, &devbox.paths, &[], 10);
    assert_eq!(st.peers.len(), 1);
    assert!(st.peers[0].last_ms.is_some());
}

#[test]
fn files_from_a_newer_aiq_wait_for_the_update_and_a_cut_short_file_is_retried() {
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    devbox.store.set_setting(SETTING_SYNC, "on", 1).unwrap();
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 2);
    prompt(&mut laptop, "lap-1", "one", 3);
    pass(&mut laptop.store, &laptop.paths, &[], 4);
    let lap_id = laptop.store.device_id().unwrap();
    let file = lap_home.join("sync").join(&lap_id).join("00000001.jsonl");
    let good = std::fs::read_to_string(&file).unwrap();

    let now = format!("\"schema\":{}", aiq_store::MIGRATIONS.len());
    assert!(good.contains(&now), "the file names this store's format");
    std::fs::write(&file, good.replacen(&now, "\"schema\":99", 1)).unwrap();
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 5);
    assert_eq!(st.peers[0].state, "update");
    assert!(events(&devbox).is_empty());

    std::fs::write(&file, good.lines().next().unwrap()).unwrap();
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 6);
    assert_eq!(st.peers[0].state, "error");
    assert!(events(&devbox).is_empty());

    std::fs::write(&file, &good).unwrap();
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 7);
    assert_eq!(st.peers[0].state, "ok");
    assert_eq!(events(&devbox), ["lap-1"]);
}

#[test]
fn once_the_core_deletes_everything_the_sync_thread_never_opens_the_store_again() {
    // DC-060: the sync thread used to keep its store connection open, so on Windows `forget --all` could not delete
    // the store. It now opens the store only for a check or a pass, and after `stop` it never opens it again.
    let dir = TempDir::new().unwrap();
    let paths = Paths::at(dir.path());
    aiq_core::sync::stop();
    aiq_core::sync::run(paths.clone());
    assert!(!paths.db().exists(), "a stopped sync thread must not create the store again");
}

#[test]
fn a_file_that_will_not_copy_to_the_laptop_still_lets_the_laptop_see_the_devbox() {
    // 2026-11-12, Imran's laptop and Devbox: the Devbox copied two files, then its third stayed a `.part` on the
    // laptop pass after pass, and the laptop never saw the Devbox because the Devbox wrote its own entry only after
    // every file had copied. A file that won't copy must not hide the computer.
    let laptop = computer();
    let mut devbox = computer();
    prompt(&mut devbox, "dev-1", "fix the failing export test", 10);
    let lap_home = laptop.paths.data.clone();
    let dev_id = devbox.store.device_id().unwrap();
    // Block the first file's copy: its temp name on the laptop is a folder with something in it.
    let blocked = lap_home.join("sync").join(&dev_id).join("00000001.part");
    std::fs::create_dir_all(blocked.join("x")).unwrap();
    devbox.store.set_setting(SETTING_SYNC, "on", 20).unwrap();
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 30);
    assert!(st.errors.iter().any(|e| e == "AIQ-SYNC-WRITE"), "{:?}", st.errors);
    assert!(
        lap_home.join("sync").join(&dev_id).join("computer.json").exists(),
        "the laptop can see the Devbox even while a file won't copy"
    );
}

#[test]
fn the_offer_names_the_other_computer_not_its_windows_user_folder() {
    // 2026-11-12, Imran: how does the second computer learn the first one's name? Before anyone chooses, the laptop
    // has no folder under sync/, so the offer used the user folder's name ("imrans"). The laptop's AIQ writes its
    // own name in its status file on every pass; the offer reads it there.
    let mut laptop = computer();
    let mut devbox = computer();
    pass(&mut laptop.store, &laptop.paths, &[], 1);
    let lap_name = read_status(&laptop.paths).unwrap().name;
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&laptop.paths.data), 2);
    assert_eq!(st.offer.map(|o| o.name), Some(lap_name.clone()));
    assert_eq!(st.via, Some(lap_name));
}

#[test]
fn a_devbox_that_waits_before_choosing_still_sends_what_it_recorded_while_waiting() {
    // The queue is kept empty while sync is unset (outbox cleanup, 2026-11-12); choosing Keep in sync later must still
    // send every row recorded before.
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    prompt(&mut devbox, "dev-1", "one", 10);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 20);
    prompt(&mut devbox, "dev-2", "two", 30);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 40);
    let queued: i64 = devbox.store.raw().query_row("SELECT count(*) FROM sync_outbox", [], |r| r.get(0)).unwrap();
    assert_eq!(queued, 0, "nothing queued before the person chooses");
    devbox.store.set_setting(SETTING_SYNC, "on", 50).unwrap();
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 60);
    pass(&mut laptop.store, &laptop.paths, &[], 70);
    assert_eq!(events(&laptop), ["dev-1", "dev-2"]);
}

#[test]
fn a_computer_reached_only_through_another_one_still_reaches_everyone_and_gets_everything() {
    // A chain: the laptop opens Devbox A over Remote Desktop, and Devbox A opens Devbox B. B sees only A's AIQ home,
    // A sees only the laptop's, and the laptop sees nothing.
    let mut laptop = computer();
    let mut a = computer();
    let mut b = computer();
    prompt(&mut laptop, "lap-1", "draft the release notes", 10);
    prompt(&mut a, "a-1", "fix the failing export test", 20);
    prompt(&mut b, "b-1", "review the migration", 30);
    let (lap_home, a_home) = (laptop.paths.data.clone(), a.paths.data.clone());
    a.store.set_setting(SETTING_SYNC, "on", 40).unwrap();
    b.store.set_setting(SETTING_SYNC, "on", 40).unwrap();

    let mut t = 50;
    let mut round = |laptop: &mut Computer, a: &mut Computer, b: &mut Computer| {
        t += 10;
        let sb = pass(&mut b.store, &b.paths, std::slice::from_ref(&a_home), t);
        let sa = pass(&mut a.store, &a.paths, std::slice::from_ref(&lap_home), t + 1);
        let sl = pass(&mut laptop.store, &laptop.paths, &[], t + 2);
        for st in [&sb, &sa, &sl] {
            assert!(st.errors.is_empty(), "{:?}", st.errors);
        }
        (sl, sa, sb)
    };
    // Each hop takes one pass: B -> A -> laptop, and the laptop's files back to A's folder, where B finds them.
    round(&mut laptop, &mut a, &mut b);
    round(&mut laptop, &mut a, &mut b);
    let (sl, sa, sb) = round(&mut laptop, &mut a, &mut b);
    let all = ["a-1", "b-1", "lap-1"];
    assert_eq!(events(&laptop), all, "B's work reached the laptop through A");
    assert_eq!(events(&a), all);
    assert_eq!(events(&b), all, "the laptop's work reached B through A");
    for st in [&sl, &sa, &sb] {
        assert_eq!(st.peers.len(), 2, "every computer lists both others");
        assert!(st.peers.iter().all(|p| p.state == "ok"), "{:?}", st.peers);
    }

    // New work keeps flowing along the chain, and nothing is applied twice.
    prompt(&mut b, "b-2", "plan the sprint", 200);
    round(&mut laptop, &mut a, &mut b);
    round(&mut laptop, &mut a, &mut b);
    assert_eq!(events(&laptop), ["a-1", "b-1", "b-2", "lap-1"]);
}

#[test]
fn a_change_file_cut_short_is_never_passed_on_and_a_copy_cut_short_is_replaced() {
    let mut laptop = computer();
    let mut a = computer();
    let mut b = computer();
    prompt(&mut b, "b-1", "one", 10);
    let (lap_home, a_home) = (laptop.paths.data.clone(), a.paths.data.clone());
    a.store.set_setting(SETTING_SYNC, "on", 1).unwrap();
    b.store.set_setting(SETTING_SYNC, "on", 1).unwrap();
    pass(&mut b.store, &b.paths, std::slice::from_ref(&a_home), 2);
    let b_id = b.store.device_id().unwrap();
    let on_a = a_home.join("sync").join(&b_id).join("00000001.jsonl");
    let good = std::fs::read_to_string(&on_a).unwrap();

    // B's file on A is cut short (a write in place that stopped): A does not pass it on.
    std::fs::write(&on_a, good.lines().next().unwrap()).unwrap();
    pass(&mut a.store, &a.paths, std::slice::from_ref(&lap_home), 3);
    let on_laptop = lap_home.join("sync").join(&b_id).join("00000001.jsonl");
    assert!(!on_laptop.exists(), "half a file is never passed on");

    // Whole again: passed on. A copy on the laptop cut short is replaced by the whole one.
    std::fs::write(&on_a, &good).unwrap();
    pass(&mut a.store, &a.paths, std::slice::from_ref(&lap_home), 4);
    assert_eq!(std::fs::read_to_string(&on_laptop).unwrap(), good);
    std::fs::write(&on_laptop, good.lines().next().unwrap()).unwrap();
    pass(&mut a.store, &a.paths, std::slice::from_ref(&lap_home), 5);
    assert_eq!(std::fs::read_to_string(&on_laptop).unwrap(), good);
    pass(&mut laptop.store, &laptop.paths, &[], 6);
    assert_eq!(events(&laptop), ["b-1"]);
}

#[test]
fn a_pass_with_nothing_new_rewrites_neither_computer_json_nor_the_status_file() {
    // 2026-11-15, laptop on 0.1.67: "sync rename refused; writing in place" four times in 41 minutes. Every pass
    // rewrote both files only to move a time stamp, and a rename over a file another program holds open (Remote
    // Desktop's drive link reading it for the Devbox) is refused on Windows. A file not written cannot be refused.
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    prompt(&mut devbox, "dev-1", "fix the failing export test", 10);
    devbox.store.set_setting(SETTING_SYNC, "on", 20).unwrap();
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 30);
    pass(&mut laptop.store, &laptop.paths, &[], 40);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 50);
    let lap_id = laptop.store.device_id().unwrap();
    let dev_id = devbox.store.device_id().unwrap();
    let files = [
        lap_home.join("sync").join(&lap_id).join("computer.json"),
        lap_home.join("sync").join(&dev_id).join("computer.json"),
        lap_home.join("sync-status.json"),
        devbox.paths.data.join("sync-status.json"),
    ];
    let before: Vec<Vec<u8>> = files.iter().map(|f| std::fs::read(f).unwrap()).collect();
    pass(&mut laptop.store, &laptop.paths, &[], 60);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 70);
    let after: Vec<Vec<u8>> = files.iter().map(|f| std::fs::read(f).unwrap()).collect();
    assert_eq!(before, after, "nothing changed, so nothing was written");
    assert!(files.iter().all(|f| !f.with_extension("part").exists()));

    // Something that does change is still written.
    devbox.store.set_setting(SETTING_SYNC, "off", 80).unwrap();
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 90);
    assert_ne!(std::fs::read(&files[1]).unwrap(), before[1], "the Devbox says it paused");
    assert_eq!(pass(&mut laptop.store, &laptop.paths, &[], 100).peers[0].state, "paused");
}

#[test]
fn a_computer_on_an_older_store_format_shows_behind_until_it_updates() {
    // 2026-11-15: after 0.1.67 (store format 13) the second Devbox, still on 0.1.61 (format 12), showed "ok" on the
    // laptop with no detail, though it cannot take the laptop's newer files until AIQ updates there.
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    prompt(&mut devbox, "dev-1", "fix the failing export test", 10);
    devbox.store.set_setting(SETTING_SYNC, "on", 20).unwrap();
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 30);
    let dev_id = devbox.store.device_id().unwrap();
    let entry = lap_home.join("sync").join(&dev_id).join("computer.json");
    let now: serde_json::Value = serde_json::from_slice(&std::fs::read(&entry).unwrap()).unwrap();
    let mut old = now.clone();
    old["schema"] = serde_json::json!(now["schema"].as_i64().unwrap() - 1);
    old["version"] = serde_json::json!("0.1.61");
    std::fs::write(&entry, serde_json::to_vec(&old).unwrap()).unwrap();

    let st = pass(&mut laptop.store, &laptop.paths, &[], 40);
    assert_eq!(st.peers[0].state, "behind");
    assert_eq!(st.peers[0].version, "0.1.61");
    assert_eq!(events(&laptop), ["dev-1"], "its own files still arrive");
    assert!(st.errors.is_empty(), "{:?}", st.errors);

    // AIQ updates there: its next pass rewrites its entry with the current format.
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 50);
    assert_eq!(pass(&mut laptop.store, &laptop.paths, &[], 60).peers[0].state, "ok");
}

/// Every change file under a computer's sync folder, as one string.
fn sync_files(home: &std::path::Path) -> String {
    let mut all = String::new();
    let Ok(dirs) = std::fs::read_dir(home.join("sync")) else { return all };
    for d in dirs.map(Result::unwrap) {
        for f in std::fs::read_dir(d.path()).into_iter().flatten().map(Result::unwrap) {
            if f.path().extension().is_some_and(|x| x == "jsonl") {
                all.push_str(&std::fs::read_to_string(f.path()).unwrap());
            }
        }
    }
    all
}

fn content_rows(c: &Computer) -> i64 {
    c.store.raw().query_row("SELECT count(*) FROM content", [], |r| r.get(0)).unwrap()
}

#[test]
fn delete_everything_on_a_synced_computer_removes_the_sync_folder_and_history_does_not_come_back() {
    // Review finding D: the store went, the sync folder stayed with every prompt as plain JSON, and the next store
    // found it, joined sync by itself and loaded everything back.
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    prompt(&mut laptop, "lap-1", "draft the merger memo", 10);
    prompt(&mut devbox, "dev-1", "fix the failing export test", 20);
    devbox.store.set_setting(SETTING_SYNC, "on", 30).unwrap();
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 40);
    pass(&mut laptop.store, &laptop.paths, &[], 50);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 60);
    assert_eq!(events(&laptop), ["dev-1", "lap-1"]);
    assert!(sync_files(&lap_home).contains("merger memo"));

    // "Delete everything" on the laptop (the core is stopped first; here the store is closed).
    let Computer { _dir, paths, store } = laptop;
    drop(store);
    aiq_core::server::forget_files(&paths).unwrap();
    assert!(!paths.db().exists());
    assert!(!lap_home.join("sync").exists(), "the sync folder goes with the store");
    assert!(!lap_home.join("sync-marks.json").exists(), "and the marks of its copies (DC-224)");
    assert_eq!(read_status(&paths).unwrap().setting, "off", "the other computers can see this one left");

    // The Devbox keeps syncing: it writes nothing into a computer whose AIQ says sync is off.
    prompt(&mut devbox, "dev-2", "and the docs", 70);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 80);
    assert!(sync_files(&lap_home).is_empty(), "nothing is put back on the laptop's disk");

    // The core starts again with a new store: sync is off, nothing loads back.
    let mut laptop = Computer { _dir, store: Store::open(&paths.db()).unwrap(), paths };
    let st = pass(&mut laptop.store, &laptop.paths, &[], 90);
    assert_eq!(st.setting, "off");
    assert!(events(&laptop).is_empty(), "no history comes back by itself");

    // An older Devbox that still wrote (or a file written before the first pass) is removed at that first pass, and
    // this computer's old identity, passed back by another computer later, is never loaded or kept.
    let old_id = devbox.store.sync_peers().unwrap()[0].0.clone();
    let back = lap_home.join("sync").join(&old_id);
    std::fs::create_dir_all(&back).unwrap();
    for f in std::fs::read_dir(devbox.paths.data.join("sync").join(&old_id)).unwrap().map(Result::unwrap) {
        std::fs::copy(f.path(), back.join(f.file_name())).unwrap();
    }
    laptop.store.set_setting(SETTING_SYNC, "on", 100).unwrap();
    pass(&mut laptop.store, &laptop.paths, &[], 110);
    assert!(!back.exists(), "this computer's deleted history is not kept on its disk");
    assert!(!events(&laptop).contains(&"lap-1".to_owned()), "nor loaded again");
}

#[test]
fn delete_everything_on_a_computer_that_never_synced_leaves_no_sync_files() {
    let mut c = computer();
    prompt(&mut c, "e1", "one", 1);
    pass(&mut c.store, &c.paths, &[], 2);
    let Computer { _dir, paths, store } = c;
    drop(store);
    aiq_core::server::forget_files(&paths).unwrap();
    assert!(!paths.data.join(aiq_core::sync::LEFT_FILE).exists());
    assert!(read_status(&paths).is_none());
    // The next store decides as before: another computer's folder appearing still joins it.
    let mut c = Computer { _dir, store: Store::open(&paths.db()).unwrap(), paths };
    assert_eq!(pass(&mut c.store, &c.paths, &[], 3).setting, "unset");
}

#[test]
fn deleting_a_prompt_clears_it_from_the_change_files_on_both_computers() {
    // Review finding D: "Delete this prompt" left the text in the change files on every synced computer.
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    prompt(&mut laptop, "lap-1", "draft the merger memo", 10);
    prompt(&mut laptop, "lap-2", "keep this one", 11);
    devbox.store.set_setting(SETTING_SYNC, "on", 30).unwrap();
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 40);
    pass(&mut laptop.store, &laptop.paths, &[], 50);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 60);
    assert!(sync_files(&lap_home).contains("merger memo"));
    assert!(sync_files(&devbox.paths.data).contains("merger memo"), "the devbox holds a copy of the laptop's file");
    let sizes = |home: &std::path::Path| {
        let mut v: Vec<u64> = Vec::new();
        for d in std::fs::read_dir(home.join("sync")).unwrap().map(Result::unwrap) {
            for f in std::fs::read_dir(d.path()).unwrap().map(Result::unwrap) {
                v.push(f.metadata().unwrap().len());
            }
        }
        v.sort();
        v
    };
    let before = sizes(&lap_home);

    // Delete it on the laptop, as AIQ home does with the core down.
    drop(laptop.store);
    aiq_core::control::forget_item(&laptop.paths, "lap-1", std::time::Duration::from_millis(50)).unwrap();
    laptop.store = Store::open(&laptop.paths.db()).unwrap();
    assert!(!sync_files(&lap_home).contains("merger memo"), "cleared from the laptop's own files at once");
    assert!(sync_files(&lap_home).contains("keep this one"));
    assert_eq!(sizes(&lap_home), before, "every file keeps its size");

    // The delete reaches the devbox on the next passes, and its copies are cleared there too.
    pass(&mut laptop.store, &laptop.paths, &[], 70);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 80);
    assert_eq!(content_rows(&devbox), 1);
    assert!(!sync_files(&devbox.paths.data).contains("merger memo"));
    // A later pass copies nothing back over the cleared files.
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 90);
    pass(&mut laptop.store, &laptop.paths, &[], 100);
    assert!(!sync_files(&lap_home).contains("merger memo"));
    assert!(!sync_files(&devbox.paths.data).contains("merger memo"));
}

#[test]
fn a_computer_that_just_joined_shows_the_history_still_to_arrive_and_catches_up_pass_by_pass() {
    // 2026-12-02, a new Devbox: Home looked empty while the laptop's 938 and another Devbox's 1,424 files were still to
    // apply, and nothing said so. Each pass now applies for a while, then says how many files are done and left.
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    laptop.store.set_setting(SETTING_SYNC, "on", 1).unwrap();
    for i in 0..3 {
        prompt(&mut laptop, &format!("lap-{i}"), "one more", 10 + i);
        pass(&mut laptop.store, &laptop.paths, &[], 20 + i);
    }
    devbox.store.set_setting(SETTING_SYNC, "on", 30).unwrap();
    let zero = std::time::Duration::ZERO;
    let st = aiq_core::sync::pass_within(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 40, zero);
    assert_eq!((st.peers[0].files_done, st.peers[0].files_left), (1, 2), "one file per pass at least");
    assert!(st.catching_up());
    assert_eq!(read_status(&devbox.paths).unwrap().peers[0].files_left, 2, "Home reads the progress");
    let st = aiq_core::sync::pass_within(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 41, zero);
    assert_eq!((st.peers[0].files_done, st.peers[0].files_left), (2, 1));
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 42);
    assert_eq!((st.peers[0].files_done, st.peers[0].files_left), (3, 0));
    assert!(!st.catching_up());
    assert_eq!(events(&devbox), ["lap-0", "lap-1", "lap-2"]);
}

#[test]
fn a_file_that_will_not_apply_is_not_counted_as_catching_up() {
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    laptop.store.set_setting(SETTING_SYNC, "on", 1).unwrap();
    prompt(&mut laptop, "lap-1", "one", 2);
    pass(&mut laptop.store, &laptop.paths, &[], 3);
    let lap_id = laptop.store.device_id().unwrap();
    let file = lap_home.join("sync").join(&lap_id).join("00000001.jsonl");
    std::fs::write(&file, std::fs::read_to_string(&file).unwrap().lines().next().unwrap()).unwrap();
    devbox.store.set_setting(SETTING_SYNC, "on", 4).unwrap();
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 5);
    assert_eq!(st.peers[0].state, "error");
    // Counted from this computer's own folder (DC-224: the laptop's is not listed), where a file cut short never comes.
    assert_eq!(st.peers[0].files_left, 0);
    assert!(!st.catching_up(), "an error is retried each minute, not straight away");
}

#[test]
fn why_analysis_fails_on_the_devbox_reaches_the_laptop() {
    // DC-161: J4TX3's analysis failed every call for three weeks and only its own judge.log said why.
    use aiq_core::analysis_health::{Call, note, note_copilot};
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    note_copilot(&devbox.paths, Some("1.0.119-0".into()), true, 5);
    let failed = Call {
        tool: "copilot-cli",
        ok: false,
        outcome: "error",
        why: "bad_option",
        shape: Some("exit=1 out=0 err=43"),
        model: Some("gpt-6.1-sol"),
        utc_ms: 6,
    };
    note(&devbox.paths, &failed);
    note(&devbox.paths, &Call { utc_ms: 7, ..failed });
    devbox.store.set_setting(SETTING_SYNC, "on", 30).unwrap();
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 40);
    let st = pass(&mut laptop.store, &laptop.paths, &[], 50);
    let h = st.peers[0].analysis.as_ref().expect("the devbox's analysis health is on the laptop");
    let t = &h.tools["copilot-cli"];
    assert_eq!(
        (t.why.as_deref(), t.shape.as_deref(), t.failed_in_a_row),
        (Some("bad_option"), Some("exit=1 out=0 err=43"), 2)
    );
    assert_eq!(h.copilot.as_ref().and_then(|c| c.version.as_deref()), Some("1.0.119-0"));
    assert_eq!(
        read_status(&laptop.paths).unwrap().peers[0].analysis.as_ref(),
        Some(h),
        "Home's status file has it too"
    );
    // A computer with nothing to say writes no `analysis` key, so an older AIQ reads its computer.json as before.
    let lap_id = laptop.store.device_id().unwrap();
    let mine = std::fs::read_to_string(lap_home.join("sync").join(lap_id).join("computer.json")).unwrap();
    assert!(!mine.contains("analysis"), "{mine}");
}

/// DC-176: the Devbox's core is stopped after it wrote a change file and before its store marked it (an update ends
/// the core with no warning), and the laptop takes that file. The Devbox's next pass used to cut the file again under
/// the same number with the newer rows added, the laptop said "already", and the newer rows never arrived. A change
/// file's number is used once: the next pass leaves the file as it is and sends everything not marked under the
/// next number.
#[test]
fn a_change_file_the_store_never_marked_keeps_its_number_and_no_prompt_is_lost() {
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    devbox.store.set_setting(SETTING_SYNC, "on", 1).unwrap();
    prompt(&mut devbox, "dev-1", "fix the failing export test", 10);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 20);
    pass(&mut laptop.store, &laptop.paths, &[], 30);
    assert_eq!(events(&laptop), ["dev-1"]);

    // File 2 is written whole; the core stops before the store marks it.
    let dev_id = devbox.store.device_id().unwrap();
    let mine = devbox.paths.data.join("sync").join(&dev_id);
    let second = mine.join("00000002.jsonl");
    prompt(&mut devbox, "dev-2", "add a test for the empty file", 40);
    let stopped = devbox.store.sync_export(
        5000,
        |seg| {
            std::fs::write(&second, seg.to_jsonl("t"))?;
            Err(std::io::Error::other("the core stopped here"))
        },
        50,
    );
    assert!(stopped.is_err() && devbox.store.sync_last_export().unwrap() == 1);
    let as_written = std::fs::read_to_string(&second).unwrap();
    // The laptop takes file 2 as it is.
    let on_laptop = lap_home.join("sync").join(&dev_id);
    std::fs::copy(&second, on_laptop.join("00000002.jsonl")).unwrap();
    pass(&mut laptop.store, &laptop.paths, &[], 60);
    assert_eq!(events(&laptop), ["dev-1", "dev-2"]);

    // The Devbox's core starts again, and the person goes on working.
    prompt(&mut devbox, "dev-3", "now run the whole suite", 70);
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 80);
    assert!(st.errors.is_empty(), "{:?}", st.errors);
    let now = std::fs::read_to_string(&second).unwrap();
    assert_eq!(now, as_written, "a file another computer may hold is never written again");
    assert!(mine.join("00000003.jsonl").exists(), "the newer rows go out under the next number");
    assert_eq!(devbox.store.sync_last_export().unwrap(), 3);
    pass(&mut laptop.store, &laptop.paths, &[], 90);
    assert_eq!(events(&laptop), ["dev-1", "dev-2", "dev-3"], "the laptop has every prompt");

    // A leftover that is not whole (a write in place that stopped) was applied nowhere: it goes, and the next file
    // takes its number.
    let fourth = mine.join("00000004.jsonl");
    std::fs::write(&fourth, as_written.lines().next().unwrap()).unwrap();
    let st = pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 100);
    assert!(st.errors.is_empty() && !fourth.exists(), "{:?}", st.errors);
    prompt(&mut devbox, "dev-4", "and tag the release", 110);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 120);
    assert_eq!(devbox.store.sync_last_export().unwrap(), 4);
    pass(&mut laptop.store, &laptop.paths, &[], 130);
    assert_eq!(events(&laptop), ["dev-1", "dev-2", "dev-3", "dev-4"]);
}

/// DC-188, the shrunk random history from `sync_converges_for_any_number_of_computers` (seed kept in
/// `sync_converge.proptest-regressions`): the core stops between a file and its mark, the laptop takes that file, a
/// prompt is typed, and the next cut runs while another connection commits a prompt. A cut that skipped the settling
/// step wrote the first prompt under the used number and the laptop never read it. The pass's cut (`cut_files`)
/// settles first, so no caller can cut over an unmarked file.
#[test]
fn a_cut_after_a_file_left_unmarked_never_reuses_its_number_even_while_a_prompt_is_committed() {
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    devbox.store.set_setting(SETTING_SYNC, "on", 1).unwrap();
    prompt(&mut devbox, "dev-0", "open the settings page", 5);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 6);
    pass(&mut laptop.store, &laptop.paths, &[], 7);
    assert_eq!(events(&laptop), ["dev-0"]);
    let dev_id = devbox.store.device_id().unwrap();
    let mine = devbox.paths.data.join("sync").join(&dev_id);
    prompt(&mut devbox, "dev-1", "rename the settings page", 10);
    let stopped = cut_files(&mut devbox.store, &mine, 20, |_| Err(std::io::Error::other("the core stopped here")));
    assert!(stopped.is_err() && devbox.store.sync_last_export().unwrap() == 1);
    let second = std::fs::read(mine.join("00000002.jsonl")).unwrap();
    let on_laptop = lap_home.join("sync").join(&dev_id);
    std::fs::write(on_laptop.join("00000002.jsonl"), &second).unwrap();
    pass(&mut laptop.store, &laptop.paths, &[], 30);
    assert_eq!(events(&laptop), ["dev-0", "dev-1"]);

    prompt(&mut devbox, "dev-2", "and update its tests", 40);
    let db = devbox.paths.db();
    let mut committed = false;
    let cut = cut_files(&mut devbox.store, &mine, 50, |_| {
        if !committed {
            let mut other = Store::open(&db).map_err(|e| std::io::Error::other(e.code))?;
            other
                .insert_event(
                    &NewEvent {
                        event_id: "dev-3",
                        surface: "copilot-cli",
                        session: "dev-3",
                        kind: "prompt",
                        ts_utc_ms: 50,
                        prompt_id: None,
                        trace_id: None,
                        collector_version: "t",
                        prompt_chars: Some(9),
                        payload_meta: "{}",
                        text: Some("typed now"),
                        client: None,
                    },
                    50,
                )
                .map_err(|e| std::io::Error::other(e.code))?;
            committed = true;
        }
        Ok(())
    });
    assert_eq!(cut, Ok(2), "file 3 with the prompt typed before, file 4 with the one committed during the cut");
    assert!(std::fs::read(mine.join("00000002.jsonl")).unwrap() == second, "file 2 is never written again");
    for f in ["00000003.jsonl", "00000004.jsonl"] {
        std::fs::copy(mine.join(f), on_laptop.join(f)).unwrap();
    }
    pass(&mut laptop.store, &laptop.paths, &[], 60);
    assert_eq!(events(&laptop), ["dev-0", "dev-1", "dev-2", "dev-3"], "the laptop has every prompt");
}

#[test]
fn a_copy_cut_short_behind_the_newest_file_is_replaced_once_the_laptop_reports_it() {
    // DC-224: a pass no longer lists the folders it copies to, so it sees a damaged copy only through the computer
    // that applies it. Here the laptop's copy of the Devbox's first file is cut short after its second arrived.
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    devbox.store.set_setting(SETTING_SYNC, "on", 1).unwrap();
    prompt(&mut devbox, "dev-1", "one", 2);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 3);
    prompt(&mut devbox, "dev-2", "two", 4);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 5);
    let dev_id = devbox.store.device_id().unwrap();
    let first = lap_home.join("sync").join(&dev_id).join("00000001.jsonl");
    assert!(lap_home.join("sync").join(&dev_id).join("00000002.jsonl").exists());
    assert!(devbox.paths.data.join("sync-marks.json").exists(), "the marks outlive a restart");
    let good = std::fs::read_to_string(&first).unwrap();
    std::fs::write(&first, good.lines().next().unwrap()).unwrap();

    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 6);
    assert_ne!(std::fs::read_to_string(&first).unwrap(), good, "a pass that lists nothing does not see it");
    let st = pass(&mut laptop.store, &laptop.paths, &[], 7);
    assert_eq!(st.peers.iter().find(|p| p.id == dev_id).unwrap().state, "error");
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 8);
    assert_eq!(std::fs::read_to_string(&first).unwrap(), good, "replaced once the laptop said so");
    let st = pass(&mut laptop.store, &laptop.paths, &[], 9);
    assert_eq!(st.peers.iter().find(|p| p.id == dev_id).unwrap().state, "ok");
    assert_eq!(events(&laptop), ["dev-1", "dev-2"]);
}

#[test]
fn a_copy_cut_short_after_it_was_applied_is_reported_until_the_devbox_replaces_it() {
    // DC-224: nothing reads an applied copy again, so the laptop finds it by its own check and says so in its status,
    // pass after pass, until a computer that copies that folder there replaces it.
    let mut laptop = computer();
    let mut devbox = computer();
    let lap_home = laptop.paths.data.clone();
    devbox.store.set_setting(SETTING_SYNC, "on", 1).unwrap();
    prompt(&mut devbox, "dev-1", "one", 2);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 3);
    prompt(&mut devbox, "dev-2", "two", 4);
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 5);
    pass(&mut laptop.store, &laptop.paths, &[], 6);
    assert_eq!(events(&laptop), ["dev-1", "dev-2"]);
    let dev_id = devbox.store.device_id().unwrap();
    let first = lap_home.join("sync").join(&dev_id).join("00000001.jsonl");
    let good = std::fs::read_to_string(&first).unwrap();
    std::fs::write(&first, good.lines().next().unwrap()).unwrap();

    assert_eq!(pass(&mut laptop.store, &laptop.paths, &[], 7).broken, std::slice::from_ref(&dev_id));
    assert_eq!(
        pass(&mut laptop.store, &laptop.paths, &[], 8).broken,
        std::slice::from_ref(&dev_id),
        "still said a pass later"
    );
    assert_eq!(read_status(&laptop.paths).unwrap().broken, std::slice::from_ref(&dev_id));
    pass(&mut devbox.store, &devbox.paths, std::slice::from_ref(&lap_home), 9);
    assert_eq!(std::fs::read_to_string(&first).unwrap(), good);
    assert!(pass(&mut laptop.store, &laptop.paths, &[], 10).broken.is_empty());
}
