//! The manager has no version of its own: it shows Drongo's.

#[test]
fn the_manager_shows_the_version_in_drongos_cargo_toml() {
    // A release build names its own version (nightly.<commit>).
    if std::env::var_os("DRONGO_BUILD_VERSION").is_some() {
        return;
    }
    let toml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../Cargo.toml")).unwrap();
    let text = format!("\n{toml}");
    let package = text.split("\n[").find(|t| t.starts_with("package]")).unwrap();
    let line = package.lines().find(|l| l.trim_start().starts_with("version")).unwrap();
    let version = line.split('"').nth(1).unwrap();
    assert_eq!(env!("DRONGO_VERSION"), version);
}
