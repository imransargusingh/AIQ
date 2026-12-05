//! D3: aiq-domain depends only on aiq-contracts and std (no I/O crates).
#[test]
fn domain_dependencies_only_contracts() {
    let manifest = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    let deps: Vec<&str> = manifest
        .split("[dependencies]")
        .nth(1)
        .unwrap()
        .split("\n[")
        .next()
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split(['=', '.']).next().unwrap().trim())
        .collect();
    assert_eq!(deps, vec!["aiq-contracts"], "aiq-domain must stay pure");
    // The list above is read from one table. Every table that can add a dependency is named here, so one under a
    // build or target table is not passed over in silence (DC-177).
    let tables: Vec<&str> =
        manifest.lines().map(str::trim).filter(|l| l.starts_with('[') && l.contains("dependencies")).collect();
    assert_eq!(tables, ["[dependencies]", "[dev-dependencies]"], "a new dependency table needs a rule here");
}
