use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

pub fn keychain(dir: &Path, holds: bool) {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let security = bin.join("security");
    let said = if holds { "echo gem-made-up" } else { "exit 44" };
    fs::write(&security, format!("#!/bin/sh\n{said}\n")).unwrap();
    fs::set_permissions(&security, fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("PATH", format!("{}:/usr/bin:/bin", bin.display()));
}
