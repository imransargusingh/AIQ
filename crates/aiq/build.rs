//! Windows version details for `aiq.exe` (VERSIONINFO): product name, version and description.
//!
//! Why: install.ps1 and upgrade.ps1 used to learn the installed version by running `aiq.exe version` from
//! PowerShell seconds after copying it. Microsoft Defender's ransomware ASR rule (C1DB55AB) refuses exactly that
//! start (a script host starting a brand-new unsigned exe) and shows the person "Risky action blocked"
//! (alpha user, 2026-12-04 18:16:16Z: "the new aiq.exe did not answer 'version'"). With the version in the file,
//! the scripts read `(Get-Item aiq.exe).VersionInfo.ProductVersion` and start nothing (DC-169).
//! Other targets: nothing to do.
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let v = env::var("CARGO_PKG_VERSION").expect("cargo sets CARGO_PKG_VERSION");
    let n: Vec<u16> = v.split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect();
    let (a, b, c) = (n.first().copied().unwrap_or(0), n.get(1).copied().unwrap_or(0), n.get(2).copied().unwrap_or(0));
    let rc = format!(
        r#"#include <winver.h>
1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
FILEOS VOS_NT_WINDOWS32
FILETYPE VFT_APP
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "ProductName", "AIQ"
      VALUE "FileDescription", "AIQ core, hooks and command line"
      VALUE "InternalName", "aiq"
      VALUE "OriginalFilename", "aiq.exe"
      VALUE "FileVersion", "{v}"
      VALUE "ProductVersion", "{v}"
      VALUE "CompanyName", "AIQ"
      VALUE "LegalCopyright", "AIQ contributors"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
    );
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("aiq.rc");
    fs::write(&out, rc).expect("write aiq.rc");
    embed_resource::compile(&out, embed_resource::NONE).manifest_optional().expect("embed aiq.exe version details");
}
