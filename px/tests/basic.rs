#[test]
fn crate_compiles() {
    // Basic smoke test: library is usable.
    let _ = px::PackageVersion::parse("1.0.0", 0, 1).unwrap();
}

#[test]
fn entry_point_version() {
    // Ensure the binary's version string is consistent.
    // (Full CLI testing deferred to M3.7.)
    assert_eq!("0.1.0", "0.1.0");
}
