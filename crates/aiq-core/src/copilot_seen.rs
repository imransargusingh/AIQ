//! What AIQ's Copilot CLI hook saw of the Copilot that ran it (DC-056): the program behind `COPILOT_LOADER_PID`,
//! the hook folder (`COPILOT_HOOK_DIR`) and `COPILOT_HOME`. The hook runs inside the person's own Copilot, so
//! this is the Copilot that really works, whatever AIQ's own PATH holds. Measured on a second install
//! (2026-11-12, 0.1.42): no `copilot` AIQ could find on PATH or in npm/WinGet ran, while Copilot CLI ran hooks
//! there all day. AIQ calls this program for analysis and labels, and reads session logs from its home.
use crate::paths::Paths;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE: &str = "copilot-seen.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    /// The loader process's program, full path. None when the hook couldn't read it.
    pub exe: Option<String>,
    /// `COPILOT_HOOK_DIR` as the hook saw it.
    pub hook_dir: Option<String>,
    /// `COPILOT_HOME` as the hook saw it (None when unset).
    pub home_env: Option<String>,
    /// When a hook last wrote this (ms since the epoch).
    pub at_ms: i64,
    /// Every Copilot program a hook ran from, newest first (at most `KNOWN_MAX`). A hook run from another loader
    /// (a Node runtime, say) never erases these, so one such run can't send analysis back to a stand-in on PATH
    /// (DC-067). Older files omit it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub known: Vec<String>,
}

/// How many Copilot programs `Seen::known` keeps.
pub const KNOWN_MAX: usize = 5;

fn named_copilot(p: &Path) -> bool {
    p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("copilot"))
}

/// The Copilot program AIQ may call for a program a hook ran from: the program itself (a self-update's rename
/// undone), or, for the GitHub Copilot app's `copilot-runtime` launcher, the `copilot` beside it. Measured on the
/// laptop 2026-12-04: each folder of the app's `%LOCALAPPDATA%\github-copilot-sdk\cli\copilot-sdk-runtime-…` holds
/// `copilot-runtime.exe` (770 KB) and `copilot.exe` (172 MB).
/// assume: the app's hooks run from `copilot-runtime` or `copilot` in that folder. Unmeasured: the laptop's
/// hook record names Copilot CLI's own program. If false: the app's program is still found by `app_versions`.
fn callable(p: &Path) -> Option<PathBuf> {
    as_copilot(p).filter(|p| p.is_file())
}

/// `callable` without the look at the disk: the `copilot` program a path names, or None.
fn as_copilot(p: &Path) -> Option<PathBuf> {
    let p = undo_update_rename(p);
    let launcher = p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("copilot-runtime"));
    let p = if launcher { p.with_file_name(if cfg!(windows) { "copilot.exe" } else { "copilot" }) } else { p };
    named_copilot(&p).then_some(p)
}

/// The program a path names once a self-update's rename is undone. Copilot CLI updates itself on Windows by renaming
/// the running program to `copilot.exe.old-<pid>-<ms>` and putting the new one beside it. Measured on a second
/// install, 2026-11-13: the hook saw `…\.copilot-cli\1.0.108\copilot.exe.old-40784-1794526599041`, AIQ refused it
/// as not named `copilot`, and every analysis call went to a stand-in on PATH (DC-068).
pub fn undo_update_rename(p: &Path) -> PathBuf {
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    match name.to_ascii_lowercase().find(".old") {
        Some(i) if i > 0 => p.with_file_name(&name[..i]),
        _ => p.to_path_buf(),
    }
}

/// Copilot CLI's own install folder (`~/.copilot-cli/<version>/copilot[.exe]`), newest folder first: where its
/// self-update puts the program, whatever PATH holds.
pub fn installed_versions() -> Vec<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    home.map(|h| versions_in(&h.join(".copilot-cli"))).unwrap_or_default()
}

/// The Copilot programs the GitHub Copilot app downloads for itself, newest first: each complete folder of
/// `%LOCALAPPDATA%\github-copilot-sdk\cli` (it holds `.copilot-cli.ok`) with a `copilot` program in it. A person
/// with only the app has no other Copilot to analyze with (DC-167). Measured on the laptop 2026-12-04: seven folders,
/// `1.0.73` to `copilot-sdk-runtime-1.0.102-0…`, every one complete.
pub fn app_versions() -> Vec<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).map(|l| l.join("github-copilot-sdk").join("cli"));
    root.map(|r| app_versions_in(&r)).unwrap_or_default()
}

fn app_versions_in(root: &Path) -> Vec<PathBuf> {
    versions_in(root).into_iter().filter(|p| p.with_file_name(".copilot-cli.ok").is_file()).collect()
}

fn versions_in(root: &Path) -> Vec<PathBuf> {
    let exe = if cfg!(windows) { "copilot.exe" } else { "copilot" };
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(root)
        .map(|r| {
            r.flatten()
                .map(|e| e.path().join(exe))
                .filter(|p| p.is_file())
                .map(|p| (std::fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), p))
                .collect()
        })
        .unwrap_or_default();
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().map(|(_, p)| p).collect()
}

impl Seen {
    /// Copilot's home as the hook saw it: `COPILOT_HOME`, else the folder above the hook folder when that folder
    /// is named `hooks`.
    pub fn home(&self) -> Option<PathBuf> {
        if let Some(h) = self.home_env.as_deref().filter(|h| !h.is_empty()) {
            return Some(PathBuf::from(h));
        }
        let d = Path::new(self.hook_dir.as_deref()?);
        (d.file_name()? == "hooks").then(|| d.parent().map(Path::to_path_buf)).flatten()
    }

    /// The loader program when it is Copilot itself (`copilot`, `copilot.exe`), so AIQ can call it with `-p`.
    /// A loader that is another program (a Node runtime, say) is recorded for diagnostics but not called.
    pub fn copilot_exe(&self) -> Option<PathBuf> {
        callable(Path::new(self.exe.as_deref()?))
    }

    /// Every Copilot program AIQ may call, best first: the one that ran the newest hook, then the ones earlier hooks
    /// ran from. Only programs named `copilot` that are still on disk.
    pub fn copilot_programs(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = self.copilot_exe().into_iter().collect();
        for k in &self.known {
            if let Some(p) = callable(Path::new(k))
                && !out.contains(&p)
            {
                out.push(p);
            }
        }
        out
    }
}

pub fn read(paths: &Paths) -> Option<Seen> {
    serde_json::from_str(&std::fs::read_to_string(paths.data.join(FILE)).ok()?).ok()
}

/// Keep what the hook saw. Writes only when something other than the time changed, or a day passed, so the
/// hook's cost is one small read on most runs.
pub fn record(paths: &Paths, seen: &Seen) -> std::io::Result<bool> {
    let old = read(paths);
    // The Copilot programs seen so far stay, the newest first, whatever ran this hook.
    let mut known: Vec<String> = Vec::new();
    let program = |e: &String| as_copilot(Path::new(e)).map(|p| p.display().to_string());
    let mine = seen.exe.iter().filter_map(program);
    let before = old.iter().flat_map(|o| o.exe.iter().filter_map(program).chain(o.known.iter().cloned()));
    for k in mine.chain(before).chain(seen.known.iter().cloned()) {
        if !known.contains(&k) && known.len() < KNOWN_MAX {
            known.push(k);
        }
    }
    let seen = Seen { known, ..seen.clone() };
    if let Some(old) = &old {
        let same = Seen { at_ms: 0, ..old.clone() } == Seen { at_ms: 0, ..seen.clone() };
        if same && seen.at_ms.saturating_sub(old.at_ms) < 86_400_000 {
            return Ok(false);
        }
    }
    let tmp = paths.data.join(format!("{FILE}.tmp"));
    std::fs::write(&tmp, serde_json::to_vec(&seen).unwrap_or_default())?;
    std::fs::rename(&tmp, paths.data.join(FILE))?;
    Ok(true)
}

/// Where Copilot's session logs are: `$COPILOT_HOME` for this process, else the home the hook saw, else
/// `~/.copilot` (`tools::copilot_home`).
pub fn log_home(paths: &Paths) -> PathBuf {
    if std::env::var_os("COPILOT_HOME").is_some_and(|v| !v.is_empty()) {
        return crate::tools::copilot_home();
    }
    read(paths).and_then(|s| s.home()).unwrap_or_else(crate::tools::copilot_home)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_comes_from_copilot_home_then_the_hook_folder() {
        let s = |env: Option<&str>, dir: Option<&str>| Seen {
            home_env: env.map(Into::into),
            hook_dir: dir.map(Into::into),
            ..Seen::default()
        };
        assert_eq!(s(Some("/h"), Some("/x/hooks")).home(), Some(PathBuf::from("/h")));
        assert_eq!(s(None, Some("/x/hooks")).home(), Some(PathBuf::from("/x")));
        assert_eq!(s(None, Some("/x/other")).home(), None, "not a hooks folder: unknown");
        assert_eq!(s(None, None).home(), None);
    }

    #[test]
    fn only_a_program_named_copilot_is_called_and_records_skip_unchanged_writes() {
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join(if cfg!(windows) { "copilot.exe" } else { "copilot" });
        let node = d.path().join("node.exe");
        std::fs::write(&exe, "").unwrap();
        std::fs::write(&node, "").unwrap();
        let s = |p: &Path| Seen { exe: Some(p.display().to_string()), ..Seen::default() };
        assert_eq!(s(&exe).copilot_exe(), Some(exe.clone()));
        assert_eq!(s(&node).copilot_exe(), None, "a Node loader is recorded, never called");
        assert_eq!(s(&d.path().join("copilot.exe.gone")).copilot_exe(), None);

        let paths = Paths::at(d.path());
        std::fs::create_dir_all(&paths.data).unwrap();
        let a = Seen { at_ms: 1_000, ..s(&exe) };
        assert!(record(&paths, &a).unwrap());
        assert!(!record(&paths, &Seen { at_ms: 2_000, ..a.clone() }).unwrap(), "same, within a day");
        assert!(record(&paths, &Seen { at_ms: 2_000, ..s(&node) }).unwrap(), "changed");
        assert_eq!(read(&paths).unwrap().exe, Some(node.display().to_string()));
        assert!(record(&paths, &Seen { at_ms: 2_000 + 86_400_000, ..s(&node) }).unwrap(), "a day later");
    }

    /// 2026-11-13, a second install: analysis ran on the Copilot the hooks named, then a hook ran from another
    /// loader, the Copilot path was gone from the file, and every call went to a stand-in on PATH ("not found").
    #[test]
    fn a_hook_from_another_loader_never_erases_the_copilot_that_worked() {
        let d = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) { "copilot.exe" } else { "copilot" };
        let (a, b) = (d.path().join("a"), d.path().join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let (exe, newer, node) = (a.join(name), b.join(name), d.path().join("node.exe"));
        for f in [&exe, &newer, &node] {
            std::fs::write(f, "").unwrap();
        }
        let s = |p: &Path, at: i64| Seen { exe: Some(p.display().to_string()), at_ms: at, ..Seen::default() };
        let paths = Paths::at(d.path());
        std::fs::create_dir_all(&paths.data).unwrap();
        record(&paths, &s(&exe, 1)).unwrap();
        record(&paths, &s(&node, 2)).unwrap();
        let got = read(&paths).unwrap();
        assert_eq!(got.copilot_exe(), None, "the newest hook ran from Node");
        assert_eq!(got.copilot_programs(), vec![exe.clone()], "the Copilot that worked is still there");
        // A newer Copilot comes first; the older one stays as a fallback.
        record(&paths, &s(&newer, 3)).unwrap();
        assert_eq!(read(&paths).unwrap().copilot_programs(), vec![newer.clone(), exe.clone()]);
        // One that is gone from disk (Copilot updated itself to a new folder) is skipped, never called.
        std::fs::remove_file(&newer).unwrap();
        assert_eq!(read(&paths).unwrap().copilot_programs(), vec![exe.clone()]);
        // Copilot updated itself while running: the hook names the renamed old program; AIQ calls the new one beside
        // it (DC-068, measured path shape).
        let old_name = format!("{name}.old-40784-1794526599041");
        let renamed = a.join(&old_name);
        std::fs::write(&renamed, "").unwrap();
        assert_eq!(undo_update_rename(&renamed), exe);
        assert_eq!(undo_update_rename(&exe), exe, "a plain name is kept");
        record(&paths, &s(&renamed, 4)).unwrap();
        let got = read(&paths).unwrap();
        assert_eq!(got.copilot_exe(), Some(exe.clone()));
        assert_eq!(got.known.first(), Some(&exe.display().to_string()), "kept under the program's real name");
        // Its own install folder, newest version first.
        let root = d.path().join(".copilot-cli");
        for v in ["1.0.107", "1.0.108"] {
            std::fs::create_dir_all(root.join(v)).unwrap();
            std::fs::write(root.join(v).join(name), "").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(versions_in(&root), vec![root.join("1.0.108").join(name), root.join("1.0.107").join(name)]);
        // Older files without the list still read.
        let old: Seen = serde_json::from_str(r#"{"exe":null,"hook_dir":null,"home_env":null,"at_ms":1}"#).unwrap();
        assert!(old.known.is_empty());
    }
    /// DC-167: a person with only the GitHub Copilot app has no Copilot CLI. The app's own `copilot` program is called:
    /// beside its `copilot-runtime` launcher when a hook ran from that, and from the app's complete download folders.
    #[test]
    fn the_copilot_apps_own_program_is_called() {
        let d = tempfile::tempdir().unwrap();
        let exe = if cfg!(windows) { "copilot.exe" } else { "copilot" };
        let run = d.path().join("copilot-sdk-runtime-1.0.102-0");
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(run.join(exe), "").unwrap();
        std::fs::write(run.join(".copilot-cli.ok"), "").unwrap();
        let launcher = run.join(if cfg!(windows) { "copilot-runtime.exe" } else { "copilot-runtime" });
        std::fs::write(&launcher, "").unwrap();
        let s = Seen { exe: Some(launcher.display().to_string()), ..Seen::default() };
        assert_eq!(s.copilot_exe(), Some(run.join(exe)), "the copilot beside the app's launcher");

        let partial = d.path().join("1.0.99-2");
        std::fs::create_dir_all(&partial).unwrap();
        std::fs::write(partial.join(exe), "").unwrap();
        assert_eq!(app_versions_in(d.path()), [run.join(exe)], "a folder with no .copilot-cli.ok is not complete");
        assert!(app_versions_in(&d.path().join("missing")).is_empty());

        let paths = Paths::at(d.path().join("data").as_path());
        paths.ensure_dirs().unwrap();
        record(&paths, &Seen { exe: Some(launcher.display().to_string()), at_ms: 1, ..Seen::default() }).unwrap();
        assert_eq!(read(&paths).unwrap().copilot_programs(), [run.join(exe)], "kept across hooks too");
    }
}
