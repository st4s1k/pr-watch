use prw_dev::cmds::check::fmt::FmtTests;
use std::fs;
use std::path::{Path, PathBuf};

fn crate_with(name: &str, source: &str) -> PathBuf {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("fmt-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"fmtprobe\"\nversion = \"0.0.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    fs::write(dir.join("src/lib.rs"), source).unwrap();
    dir
}

#[test]
fn an_unformatted_line_fails_the_fmt_step() {
    let bad = crate_with("bad", "pub fn f()   ->u8{1}\n");
    let (passed, said) = FmtTests::crate_at(&bad, None);
    assert!(!passed, "{said}");
    let good = crate_with("good", "pub fn f() -> u8 {\n    1\n}\n");
    assert!(FmtTests::crate_at(&good, None).0);
}
