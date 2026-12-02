use crate::world::{bash, limits, refused, world};

#[test]
fn a_build_session_removes_its_own_target_output_and_nothing_else() {
    let (s, folder) = world();
    for kind in ["build", "fix", "conflict", "check"] {
        let session = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &session, &folder, command);
        for command in [
            "rm -rf target/surefire-reports",
            "rm -r target/a target/b",
            "rm -f target/x.log",
            "rm -rf svc/target/classes",
        ] {
            let said = run(command);
            assert_eq!(said.code, 0, "{kind} {command}: {}", said.err);
        }
        for command in [
            "rm -rf ../x",
            "rm -rf src",
            "rm -rf target/../src",
            "rm -rf target",
            "rm -rf /etc/target/x",
            "rm target/x.log",
            "rm -rf",
            "rm -rf target/a src",
            "rm -rfv target/a",
        ] {
            assert!(refused(&run(command)), "{kind} {command}");
        }
    }
    let review = limits("review", &folder, &[]);
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "rm -rf target/surefire-reports"
    )));
}
