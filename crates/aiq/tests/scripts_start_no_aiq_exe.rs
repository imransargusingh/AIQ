//! DC-169: AIQ's install and update scripts never start an AIQ exe themselves. Microsoft Defender's ransomware ASR
//! rule (C1DB55AB, set by IT) refuses a just-copied unsigned exe started by a script host (powershell.exe, cmd.exe)
//! and shows the person "Risky action blocked". DC-041's sweep listed every such start but fixed only some; the
//! rest (`aiq.exe version` and `aiq.exe install --yes` in install.ps1, the version check in upgrade.ps1) reached an
//! alpha user on 2026-12-04. A start goes through Explorer (a shortcut when it needs arguments); a script reads the
//! version from the exe's version details. A start that must stay carries `script-start-ok: <why>` on its line or
//! the line above, so each exception is a reviewed one-line decision.
use std::path::Path;

const SCRIPTS: &[&str] = &[
    "packaging/windows/install.ps1",
    "packaging/windows/upgrade.ps1",
    "packaging/windows/install.cmd",
    "site/install.ps1",
];

/// The line starts a program named by an AIQ exe, or by a variable or helper that holds one.
fn starts_aiq_exe(code: &str) -> bool {
    let names_aiq = ["aiq.exe", "aiq-home.exe", "aiq-statusline.exe", "$exe"].iter().any(|n| code.contains(n));
    let starts = code.trim_start().starts_with("& ")
        || code.contains("(& ")
        || code.contains("= & ")
        || code.contains("Start-Process")
        || code.contains("Way-Direct ");
    let through_explorer = code.contains("explorer.exe");
    names_aiq && starts && !through_explorer
}

fn findings(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut prev = "";
    for (n, line) in text.lines().enumerate() {
        let code = line.split(" # ").next().unwrap_or(line);
        let comment = line.trim_start().starts_with('#') || line.trim_start().starts_with("rem ");
        let allowed = line.contains("script-start-ok:") || prev.contains("script-start-ok:");
        if !comment && !allowed && starts_aiq_exe(code) {
            out.push((n + 1, line.trim().to_owned()));
        }
        prev = line;
    }
    out
}

#[test]
fn install_and_update_scripts_start_no_aiq_exe_themselves() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut bad = Vec::new();
    for s in SCRIPTS {
        let text = std::fs::read_to_string(root.join(s)).unwrap_or_else(|e| panic!("{s}: {e}"));
        bad.extend(findings(&text).into_iter().map(|(n, l)| format!("{s}:{n}: {l}")));
    }
    assert!(
        bad.is_empty(),
        "A script starts an AIQ exe itself. Start it through Explorer, read the version from the exe's version \
         details, or mark a start that must stay with `script-start-ok: <why>` (DC-169):\n{}",
        bad.join("\n")
    );
}

#[test]
fn the_check_catches_each_start_shape_and_lets_explorer_and_marked_starts_through() {
    for planted in [
        "$ver = try { ((& (Join-Path $bin 'aiq.exe') version) -replace '^aiq\\s+', '').Trim() } catch { 'unknown' }",
        "& (Join-Path $bin 'aiq.exe') install --yes",
        "    Start-Process -WindowStyle Hidden -FilePath (Join-Path $bin 'aiq.exe') -ArgumentList 'import'",
        "    Start-Process -FilePath (Join-Path $bin 'aiq-home.exe')",
        "    $ways += Way-Direct $exe @('core') ''",
        "$v = ((& (Join-Path $bin 'aiq.exe') version) -replace '^aiq\\s+', '' | Select-Object -First 1)",
    ] {
        assert_eq!(findings(planted).len(), 1, "missed: {planted}");
    }
    for fine in [
        "Start-Process -FilePath (Join-Path $env:SystemRoot 'explorer.exe') -ArgumentList \"`\"$target`\"\"",
        "# & (Join-Path $bin 'aiq.exe') version",
        "foreach ($exe in 'aiq.exe', 'aiq-home.exe') {",
        "# script-start-ok: tests only\n& (Join-Path $bin 'aiq.exe') version",
        "& (Join-Path $bin 'aiq.exe') version  # script-start-ok: a first install with -NoLaunch",
    ] {
        assert!(findings(fine).is_empty(), "flagged: {fine}");
    }
}
