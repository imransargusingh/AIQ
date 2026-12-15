//! DC-170: AIQ's install and update scripts never start an AIQ exe themselves. Microsoft Defender's ransomware ASR
//! rule (C1DB55AB, set by IT) refuses a just-copied unsigned exe started by a script host (powershell.exe, cmd.exe)
//! and shows the person "Risky action blocked". DC-041's sweep listed every such start but fixed only some; the
//! rest (`aiq.exe version` and `aiq.exe install --yes` in install.ps1, the version check in upgrade.ps1) reached an
//! alpha user on 2026-12-04. A start goes through Explorer (a shortcut when it needs arguments); a script reads the
//! version from the exe's version details. A start that must stay carries `script-start-ok: <why>` on its line or
//! the line above, so each exception is a reviewed one-line decision.
//!
//! DC-218: reading an exe's version through Windows' version API counts as a start too. `(Get-Item aiq.exe)
//! .VersionInfo` maps the exe as an image, and the same rule logged that as powershell.exe starting aiq.exe and
//! blocked it (event 1121, empty command line, parent `upgrade.ps1 -Check -Apply`): 43 times on Imran's laptop on
//! 2026-12-14 and 15, about one update check in three. The scripts read the version from the file's bytes
//! (`Exe-Version`, one copy in install.ps1 and one in upgrade.ps1, kept the same).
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

/// The line loads an exe as an image without starting it: Windows' version API or .NET's assembly loader.
fn maps_exe_as_image(code: &str) -> bool {
    ["VersionInfo", "GetVersionInfo", "LoadFile(", "LoadFrom(", "Add-Type -Path"].iter().any(|n| code.contains(n))
}

fn findings(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut prev = "";
    for (n, line) in text.lines().enumerate() {
        let code = line.split(" # ").next().unwrap_or(line);
        let comment = line.trim_start().starts_with('#') || line.trim_start().starts_with("rem ");
        let allowed = line.contains("script-start-ok:") || prev.contains("script-start-ok:");
        if !comment && !allowed && (starts_aiq_exe(code) || maps_exe_as_image(code)) {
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
        "A script starts an AIQ exe itself, or maps one as an image. Start it through Explorer, read the version with \
         Exe-Version (the file's bytes, DC-218), or mark a start that must stay with `script-start-ok: <why>` \
         (DC-170):\n{}",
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
        "        $v = \"$((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion)\".Trim()",
        "    try { $v = (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion } catch { }",
        "$v = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe).ProductVersion",
        "[void][Reflection.Assembly]::LoadFile($exe)",
    ] {
        assert_eq!(findings(planted).len(), 1, "missed: {planted}");
    }
    for fine in [
        "Start-Process -FilePath (Join-Path $env:SystemRoot 'explorer.exe') -ArgumentList \"`\"$target`\"\"",
        "# & (Join-Path $bin 'aiq.exe') version",
        "foreach ($exe in 'aiq.exe', 'aiq-home.exe') {",
        "# script-start-ok: tests only\n& (Join-Path $bin 'aiq.exe') version",
        "& (Join-Path $bin 'aiq.exe') version  # script-start-ok: a first install with -NoLaunch",
        "# Never through Windows' version API: (Get-Item).VersionInfo maps the exe as an image",
        "        $fs = [IO.File]::Open($exe, 'Open', 'Read', 'ReadWrite, Delete')",
    ] {
        assert!(findings(fine).is_empty(), "flagged: {fine}");
    }
}

/// The function between `function <name>` and the next line that is only `}`, with `\n` line ends (a Windows
/// checkout has `\r\n`).
fn function_text(text: &str, name: &str) -> String {
    let text = text.replace("\r\n", "\n");
    let start = text.find(&format!("function {name}")).unwrap_or_else(|| panic!("no function {name}"));
    let rest = &text[start..];
    let end = rest.find("\n}\n").unwrap_or_else(|| panic!("function {name} has no end"));
    rest[..end + 2].to_owned()
}

#[test]
fn install_and_update_read_the_version_with_the_same_byte_reader() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let install = std::fs::read_to_string(root.join("packaging/windows/install.ps1")).expect("install.ps1");
    let upgrade = std::fs::read_to_string(root.join("packaging/windows/upgrade.ps1")).expect("upgrade.ps1");
    let (a, b) = (function_text(&install, "Exe-Version"), function_text(&upgrade, "Exe-Version"));
    assert_eq!(a, b, "Exe-Version differs between install.ps1 and upgrade.ps1 (DC-218): change both");
    assert!(a.contains("[IO.File]::Open(") && !a.contains("VersionInfo"), "Exe-Version must read the file's bytes");
    assert!(
        function_text(&upgrade, "Installed-Version").contains("Exe-Version"),
        "Installed-Version must use Exe-Version"
    );
}
