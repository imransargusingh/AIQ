//! DC-111: every GitHub Actions step takes its action by commit, never by a tag or branch that can move. The
//! release job builds what users install, and a moved tag would change that build with no change here (review
//! finding X). Each pin carries the tag it came from as a comment, so an update is a reviewed one-line change.
use std::path::Path;

#[test]
fn every_workflow_action_is_pinned_to_a_commit() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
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
