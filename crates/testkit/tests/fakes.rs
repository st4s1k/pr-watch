use std::panic::{catch_unwind, AssertUnwindSafe};

use testkit::Sandbox;

fn stopped(sandbox: &Sandbox, fake: &str, name: &str) -> String {
    let Err(payload) = catch_unwind(AssertUnwindSafe(|| sandbox.install(fake, name))) else {
        panic!("{fake} was not built and still went in");
    };
    payload
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_else(|| panic!("the stop carries its words"))
}

#[test]
fn a_fake_that_is_not_built_stops_the_test_and_names_how_to_build_it() {
    let sandbox = Sandbox::new("");
    let words = stopped(&sandbox, "fake-never-built", "docker");
    assert!(words.contains("fake-never-built"), "{words}");
    assert!(
        words.contains("cargo build -p testkit -p prw-host -p pr-watch -p ticket-workflow --bins"),
        "{words}"
    );
}

#[test]
fn a_fake_that_is_not_built_leaves_no_link_in_the_sandbox_bin() {
    let sandbox = Sandbox::new("");
    stopped(&sandbox, "fake-never-built", "docker");
    let left: Vec<_> = std::fs::read_dir(sandbox.bin())
        .unwrap_or_else(|why| panic!("the bin folder: {why}"))
        .flatten()
        .map(|one| one.file_name())
        .collect();
    assert!(
        left.iter()
            .all(|name| !name.to_string_lossy().starts_with("docker")),
        "{left:?}"
    );
}

#[test]
fn a_fake_that_is_built_goes_into_the_sandbox_bin() {
    let sandbox = Sandbox::new("");
    sandbox.install("fake-docker", "docker");
    assert!(sandbox
        .bin()
        .join(format!("docker{}", std::env::consts::EXE_SUFFIX))
        .is_file());
}
