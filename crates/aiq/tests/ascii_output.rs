//! Control for defect class OUT-A: the CLI printed "52–79%" and Windows PowerShell 5.1 showed "52ΓÇô79%"
//! (measured on the laptop, 2026-11-02). The terminal's code page is not ours to choose, so everything the
//! `aiq` binary prints itself is ASCII. Scans non-test, non-comment source lines of the files that build
//! CLI text. Tip lines rendered by Claude Code or Copilot are not in scope (those hosts render UTF-8).
//!
//! The scan skips each test-only item and goes on after it. It used to stop at the first one, so in a file with
//! code after its first test module that code was never read: `aiq typed-check` printed U+2026 from cli.rs, 400
//! lines below the first of three test modules (review 2026-12-04, DC-177).
use std::path::Path;

/// Lines of `src` that hold non-ASCII outside comments and test-only items, as (line number, line).
fn non_ascii_code_lines(src: &str) -> Vec<(usize, &str)> {
    let mut bad = Vec::new();
    let mut lines = src.lines().enumerate();
    while let Some((i, line)) = lines.next() {
        let code = line.trim_start();
        if code.starts_with("#[cfg(test)]") {
            // The item this attribute is on: from its first line to the first line at the attribute's own indent
            // that ends it (`}` after a block, `;` after a declaration). rustfmt indents everything inside deeper.
            let indent = line.len() - code.len();
            let ends_item = |l: &str| {
                let t = l.trim_start();
                l.len() - t.len() == indent && !t.starts_with("#[") && (t.ends_with('}') || t.ends_with(';'))
            };
            for (_, next) in lines.by_ref() {
                if ends_item(next) {
                    break;
                }
            }
            continue;
        }
        if !code.starts_with("//") && !line.is_ascii() {
            bad.push((i + 1, line.trim()));
        }
    }
    bad
}

#[test]
fn cli_output_source_is_ascii() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<_> = std::fs::read_dir(root.join("src"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    files.push(root.join("../aiq-domain/src/check.rs"));
    let mut bad = Vec::new();
    for f in &files {
        let src = std::fs::read_to_string(f).unwrap();
        bad.extend(non_ascii_code_lines(&src).into_iter().map(|(n, l)| format!("{}:{n}: {l}", f.display())));
    }
    assert!(bad.is_empty(), "non-ASCII in CLI output code (shows as mojibake in PowerShell 5.1):\n{}", bad.join("\n"));
}

/// The scan reads the code after a test module, a test-only function and a test-only constant, and nothing in them.
#[test]
fn the_scan_goes_on_after_each_test_only_item() {
    let src = [
        "fn a() {}",                            // 1
        "#[cfg(test)]",                         // 2
        "mod tests {",                          // 3
        "    const X: &str = \"52–79%\";",      // 4: test code may hold anything
        "    fn t() {",                         // 5
        "    }",                                // 6
        "}",                                    // 7
        "fn b() { println!(\"one…\"); }",       // 8: read
        "#[cfg(test)]",                         // 9
        "#[allow(dead_code)]",                  // 10
        "pub const Y: &str = \"é\";",           // 11
        "fn c() { println!(\"two…\"); }",       // 12: read
        "    #[cfg(test)]",                     // 13
        "    pub fn only_in_tests(",            // 14
        "        s: &str,",                     // 15
        "    ) -> String {",                    // 16
        "        format!(\"{s}…\")",            // 17
        "    }",                                // 18
        "    fn d() { println!(\"three…\"); }", // 19: read
        "// a comment may say 52–79%",          // 20
    ]
    .join("\n");
    let found: Vec<usize> = non_ascii_code_lines(&src).into_iter().map(|(n, _)| n).collect();
    assert_eq!(found, [8, 12, 19]);
}
