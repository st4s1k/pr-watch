use std::path::Path;

use testkit::Sandbox;

#[test]
fn a_sandbox_command_finds_the_release_skills_wherever_the_test_binary_is() {
    let sandbox = Sandbox::new("");
    let command = sandbox.command(Path::new("prw"));
    let release = command
        .get_envs()
        .find(|(name, _)| *name == "PRW_RELEASE_DIR")
        .and_then(|(_, value)| value)
        .unwrap_or_else(|| panic!("a sandbox command names the release folder"));
    let fix = Path::new(release).join("skills-prw/prw-pr-fix/SKILL.md");
    assert!(fix.is_file(), "{}", fix.display());
}
