//! Two rules for the workflows, checked from their text.
//!
//! DC-111: every GitHub Actions step takes its action by commit, never by a tag or branch that can move. The
//! release job builds what users install, and a moved tag would change that build with no change here (review
//! finding X). Each pin carries the tag it came from as a comment, so an update is a reviewed one-line change.
//!
//! DC-178: a workflow with a path list runs on a pull request only when a listed file changes, so the list has to
//! hold every file its checks read. The Rust tests read files outside `crates/` (scripts, the example team tips
//! file, the workflows, the docs generator), and the release run tests everything that ships. A file that is read
//! but not listed changes with green checks, and the failure shows on main or at release time.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn workflow(name: &str) -> String {
    let p = repo().join(".github/workflows").join(name);
    // A Windows checkout ends lines with CRLF; the readers here look for "\n" (job, pr_block).
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display())).replace("\r\n", "\n")
}

#[test]
fn every_workflow_action_is_pinned_to_a_commit() {
    let dir = repo().join(".github/workflows");
    let mut loose = Vec::new();
    let mut seen = 0;
    for e in std::fs::read_dir(&dir).expect("workflows folder") {
        let p = e.unwrap().path();
        if !p.extension().is_some_and(|x| x == "yml" || x == "yaml") {
            continue;
        }
        let text = std::fs::read_to_string(&p).unwrap();
        for (n, line) in text.lines().enumerate() {
            let t = line.trim_start().trim_start_matches("- ");
            let Some(u) = t.strip_prefix("uses:") else { continue };
            let u = u.split('#').next().unwrap().trim().trim_matches(['"', '\'']);
            seen += 1;
            // Local actions (`./…`) and container images (`docker://…@sha256:`) are not tags on GitHub.
            if u.starts_with("./") {
                continue;
            }
            let pinned = u.rsplit_once('@').is_some_and(|(_, r)| {
                r.len() == 40 && r.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            });
            if !pinned {
                loose.push(format!("{}:{}: {u}", p.file_name().unwrap().to_string_lossy(), n + 1));
            }
        }
    }
    assert!(seen > 0, "no `uses:` lines read from {}", dir.display());
    assert!(loose.is_empty(), "take these actions by commit (keep the tag as a comment):\n{}", loose.join("\n"));
}

// ---- DC-178: a path list as wide as what the workflow's checks read ----

/// The lines under `pull_request:` in a workflow's `on:` block, without comments. None: no such trigger.
fn pr_block(text: &str) -> Option<Vec<&str>> {
    let mut block = None;
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        match line.len() - line.trim_start().len() {
            0 | 1 => {
                if block.is_some() {
                    break;
                }
            }
            2 if block.is_some() => break,
            2 if t == "pull_request:" => block = Some(Vec::new()),
            _ => {
                if let Some(b) = &mut block {
                    b.push(line);
                }
            }
        }
    }
    block
}

/// A workflow's pull-request path list as written. The matcher below knows `*` and `**` only, so any other
/// pattern character stops the test instead of being read wrongly.
fn pr_paths(name: &str) -> Vec<String> {
    let text = workflow(name);
    let block = pr_block(&text).unwrap_or_else(|| panic!("{name}: no pull_request trigger"));
    let mut paths = Vec::new();
    let mut in_paths = false;
    for line in block {
        let t = line.trim();
        if line.len() - line.trim_start().len() == 4 {
            in_paths = t == "paths:";
            assert!(t != "paths-ignore:", "{name}: this test reads `paths`, not `paths-ignore`");
        } else if in_paths {
            let p = t.strip_prefix("- ").unwrap_or_else(|| panic!("{name}: not a list entry: {t}"));
            let p = p.trim_matches(['"', '\'']);
            assert!(!p.contains(['!', '?', '[', '+']), "{name}: the matcher here does not know this pattern: {p}");
            paths.push(p.to_owned());
        }
    }
    assert!(!paths.is_empty(), "{name}: no pull-request path list read");
    paths
}

/// GitHub's path match as far as these lists use it (workflow syntax, "Filter pattern cheat sheet"): the pattern
/// matches the whole path from the repository's root, `*` is any run of characters without `/`, `**` is any run
/// of characters, and `**/` may stand for nothing.
fn glob(p: &[u8], s: &[u8]) -> bool {
    match p {
        [] => s.is_empty(),
        [b'*', b'*', rest @ ..] => {
            rest.strip_prefix(b"/").is_some_and(|r| glob(r, s)) || (0..=s.len()).any(|i| glob(rest, &s[i..]))
        }
        [b'*', rest @ ..] => (0..=s.len()).take_while(|&i| i == 0 || s[i - 1] != b'/').any(|i| glob(rest, &s[i..])),
        [c, rest @ ..] => s.first() == Some(c) && glob(rest, &s[1..]),
    }
}

fn listed(paths: &[String], file: &str) -> bool {
    paths.iter().any(|p| glob(p.as_bytes(), file.as_bytes()))
}

/// What a change under `read` looks like to a path list: the file itself, or for a folder a file in it and a file
/// in a folder below it (the tests that read a folder read it to any depth).
fn changes_under(read: &str) -> Vec<String> {
    let at = repo().join(read);
    assert!(at.exists(), "{read} is not in the repository");
    if at.is_dir() { vec![format!("{read}/a"), format!("{read}/a/b.c")] } else { vec![read.to_owned()] }
}

fn string_literals(line: &str) -> Vec<String> {
    line.replace("\\\"", "").split('"').skip(1).step_by(2).map(str::to_owned).collect()
}

fn source_files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten() {
        let p = e.path();
        if p.is_dir() {
            if e.file_name() != "target" {
                source_files(&p, ext, out);
            }
        } else if p.extension().is_some_and(|x| x == ext) {
            out.push(p);
        }
    }
}

/// The repository files outside `crates/` that Rust code under `crates/` reads at build or test time, found from
/// the paths it writes: a literal that climbs out of its crate (`../../evals/x.json` beside `CARGO_MANIFEST_DIR`
/// or in `include_str!`), and, in a file that takes the repository's root (`"../.."` beside `CARGO_MANIFEST_DIR`),
/// every literal with a `/` that names a file or folder there. Not seen: a path put together from one-word
/// pieces (`root.join("docs").join("x")`), and a walk of the whole repository; the caller lists those by hand.
fn files_the_rust_tests_read() -> BTreeSet<String> {
    let root = repo();
    let mut files = Vec::new();
    source_files(&root.join("crates"), "rs", &mut files);
    assert!(files.len() > 50, "the walk found the crates ({} files)", files.len());
    let mut reads = BTreeSet::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let mut takes_root = false;
        let mut literals = Vec::new();
        for line in text.lines() {
            for lit in string_literals(line) {
                let parts: Vec<&str> = lit.split('/').collect();
                match parts.iter().filter(|p| **p == "..").count() {
                    0 if parts.len() > 1 && !matches!(parts[0], "" | ".") => literals.push(lit),
                    0 | 1 => {}
                    _ => {
                        // What follows the last climb, up to a name the code fills in (`{name}`).
                        let from = parts.iter().rposition(|p| *p == "..").map_or(0, |i| i + 1);
                        let named: Vec<&str> =
                            parts[from..].iter().copied().take_while(|p| !p.is_empty() && !p.contains('{')).collect();
                        if named.is_empty() {
                            takes_root |= line.contains("CARGO_MANIFEST_DIR");
                        } else if root.join(named.join("/")).exists() {
                            reads.insert(named.join("/"));
                        }
                    }
                }
            }
        }
        if takes_root {
            reads.extend(literals.into_iter().filter(|l| root.join(l).exists()));
        }
    }
    reads.retain(|r| !r.starts_with("crates/"));
    reads
}

#[test]
fn the_rust_workflow_runs_for_every_file_its_tests_read() {
    let paths = pr_paths("rust.yml");
    let reads = files_the_rust_tests_read();
    // One known read of each shape, so a new way to write a path cannot empty this check without a failure.
    for known in [
        "evals/judge/golden.json",            // include_str!
        "docs/investigations",                // a folder joined to CARGO_MANIFEST_DIR
        "contracts",                          // a format! with a name after it
        "docs/team-tips/move-ids.txt",        // a path joined to the repository's root
        "packaging/windows/install.ps1",      // a path in a list, joined to the root later
        "docs/tools/gen_rungs_and_habits.py", // this file's own read
    ] {
        assert!(reads.contains(known), "the search for what the tests read lost {known}: {reads:?}");
    }
    let mut missing = Vec::new();
    for read in &reads {
        missing.extend(changes_under(read).into_iter().filter(|c| !listed(&paths, c)).map(|c| format!("{read} ({c})")));
    }
    // What the search cannot see. `team_tips_files_stay_out_of_the_repo` walks every folder for a team tips file:
    // a file named team-tips.toml, or any .toml with the schema's name. The build reads the lock file, and the
    // format check reads rustfmt.toml.
    for change in ["team-tips.toml", "any/new/folder/team-tips.toml", "Cargo.lock", "rustfmt.toml", "crates/a/b.rs"] {
        if !listed(&paths, change) {
            missing.push(change.to_owned());
        }
    }
    assert!(
        missing.is_empty(),
        "rust.yml does not run on a pull request that changes these, and a Rust test reads them. Add them to its \
         pull_request paths:\n{}",
        missing.join("\n")
    );
}

/// docs.yml checks that docs/rungs-and-habits.md still says what the code says. The generator names each source
/// file it reads as a literal.
#[test]
fn the_docs_workflow_runs_for_every_file_its_generator_reads() {
    let paths = pr_paths("docs.yml");
    let tool = "docs/tools/gen_rungs_and_habits.py";
    let text = std::fs::read_to_string(repo().join(tool)).unwrap();
    let reads: BTreeSet<String> = text
        .lines()
        .flat_map(string_literals)
        .filter(|l| l.contains('/') && !l.contains(' ') && repo().join(l).is_file())
        .collect();
    assert!(reads.len() >= 5 && reads.contains("crates/aiq-domain/src/rung.rs"), "the generator's reads: {reads:?}");
    let missing: Vec<&str> = reads.iter().map(String::as_str).chain([tool]).filter(|r| !listed(&paths, r)).collect();
    assert!(missing.is_empty(), "docs.yml does not run when these change, and its generator reads them: {missing:?}");
}

/// The release run installs, updates and starts what a pull request built (test-gap review R8-5: its list named
/// single files, so a change to the Copilot wrapper, to AIQ home's updater or to the version reached those tests
/// only in the release run). The list holds every part that ships or decides how it installs: any file in a
/// crate, in AIQ home, in the VS Code extension and in the packaging folder, the one-command installer, the
/// workspace manifest and lock file, and the workflow itself.
#[test]
fn the_release_workflow_runs_for_everything_that_ships() {
    let paths = pr_paths("release.yml");
    let missing: Vec<&str> = [
        "crates/any-crate/build.rs",
        "crates/any-crate/src/deep/file.rs",
        "apps/home/any-file.json",
        "apps/home/src-tauri/src/file.rs",
        "extensions/vscode/src/file.ts",
        "packaging/windows/file.ps1",
        "packaging/windows/tests/file.ps1",
        "site/install.ps1",
        "Cargo.toml",
        "Cargo.lock",
        ".github/workflows/release.yml",
    ]
    .into_iter()
    .filter(|c| !listed(&paths, c))
    .collect();
    assert!(missing.is_empty(), "release.yml does not run on a pull request that changes these: {missing:?}");
}

/// A check that reads the whole repository has no path list at all: the private-names check, and the register
/// check, whose entries point at tests and files in every folder.
#[test]
fn whole_repository_checks_take_no_path_list() {
    for name in ["private-names.yml", "register.yml"] {
        let text = workflow(name);
        let block = pr_block(&text).unwrap_or_else(|| panic!("{name}: no pull_request trigger"));
        let filters: Vec<&&str> = block.iter().filter(|l| l.trim().starts_with("paths")).collect();
        assert!(filters.is_empty(), "{name} must run on every pull request: {filters:?}");
    }
}

/// The matcher against GitHub's own examples (workflow syntax, "Patterns to match file paths").
#[test]
fn the_path_matcher_reads_githubs_examples() {
    let m = |p: &str, s: &str| glob(p.as_bytes(), s.as_bytes());
    for (pattern, yes, no) in [
        ("*.js", vec!["app.js", "index.js"], vec!["js/index.js"]),
        ("**.js", vec!["index.js", "js/index.js", "src/js/app.js"], vec!["index.jsx"]),
        ("docs/*", vec!["docs/README.md", "docs/file.txt"], vec!["docs/mona/octocat.txt"]),
        ("docs/**", vec!["docs/README.md", "docs/mona/octocat.txt"], vec!["doc/README.md", "a/docs/x.md"]),
        (
            "docs/**/*.md",
            vec!["docs/README.md", "docs/mona/hello-world.md", "docs/a/markdown/file.md"],
            vec!["docs/a.txt"],
        ),
        ("**/docs/**", vec!["docs/hello.md", "dir/docs/my-file.txt", "space/docs/plan/space.doc"], vec!["docs.md"]),
        ("**/README.md", vec!["README.md", "js/README.md"], vec!["js/README.txt"]),
        ("**/*src/**", vec!["a/src/app.js", "my-src/code/js/app.js"], vec!["a/srcs/app.js"]),
        (
            "**/migrate-*.sql",
            vec!["migrate-10909.sql", "db/migrate-v1.0.sql", "db/sept/migrate-v1.sql"],
            vec!["db/migrate.sql"],
        ),
        ("site/install.ps1", vec!["site/install.ps1"], vec!["site/install.ps1.bak", "x/site/install.ps1"]),
    ] {
        for s in yes {
            assert!(m(pattern, s), "{pattern} matches {s}");
        }
        for s in no {
            assert!(!m(pattern, s), "{pattern} does not match {s}");
        }
    }
}

/// The reader of a workflow's `pull_request` block, on the shapes these workflows use.
#[test]
fn the_pull_request_block_is_read_to_its_end() {
    let text = "on:\n  push:\n    paths:\n      - \"a/**\"\n  pull_request:\n    # why\n    types: [opened]\n    paths:\n      \
                # one\n      - \"b/**\"\n      - 'c.txt'\n  workflow_dispatch:\n\njobs:\n  x:\n    paths:\n      - \"d/**\"\n";
    assert_eq!(pr_block(text).unwrap(), ["    types: [opened]", "    paths:", "      - \"b/**\"", "      - 'c.txt'"]);
    assert_eq!(pr_block("on:\n  push:\n  pull_request:\n  workflow_dispatch:\n").unwrap(), Vec::<&str>::new());
    assert!(pr_block("on:\n  push:\n    branches: [main]\n").is_none());
}

/// The text of one job of a workflow: from its `  name:` line to the next job's (two-space indent) or the end.
fn job<'a>(text: &'a str, name: &str) -> &'a str {
    let head = format!("\n  {name}:\n");
    let start = text.find(&head).unwrap_or_else(|| panic!("no job {name}")) + 1;
    let rest = &text[start + head.len() - 1..];
    let end = rest
        .match_indices('\n')
        .map(|(i, _)| i + 1)
        .find(|&i| rest[i..].starts_with("  ") && !rest[i..].starts_with("   ") && !rest[i..].starts_with("  #"))
        .unwrap_or(rest.len());
    &text[start..start + head.len() - 1 + end]
}

/// DC-182 (review R8-1, R8-5): a release is drafted only after the default first install was tested (no -NoLaunch, on
/// its own runner), and only from a commit on main whose rust and home runs passed.
#[test]
fn a_draft_waits_for_the_default_first_install_and_for_main_green() {
    let text = workflow("release.yml");
    let draft = job(&text, "draft-release");
    let needs = draft.lines().find(|l| l.trim_start().starts_with("needs:")).expect("draft-release needs");
    for j in ["windows", "upgrade-from-published", "first-install"] {
        assert!(needs.contains(j), "draft-release must wait for {j}: {needs}");
    }
    assert!(draft.contains("compare/main...$GITHUB_SHA"), "draft-release must check the commit is on main");
    assert!(draft.contains("for wf in rust home"), "draft-release must wait for the rust and home runs");
    let first = job(&text, "first-install");
    assert!(
        first.contains("first-install.ps1"),
        "the first-install job runs packaging/windows/tests/first-install.ps1"
    );
    let script = std::fs::read_to_string(repo().join("packaging/windows/tests/first-install.ps1")).unwrap();
    let runs: Vec<&str> =
        script.lines().filter(|l| l.contains("install.cmd") && !l.trim_start().starts_with('#')).collect();
    assert!(!runs.is_empty(), "first-install.ps1 runs install.cmd");
    assert!(
        runs.iter().all(|l| !l.contains("-NoLaunch")),
        "the default first install never passes -NoLaunch: {runs:?}"
    );
    for step in ["first_connect", "first_import", "first_open"] {
        assert!(script.contains(step), "first-install.ps1 waits for home.log's {step} step");
    }
}
