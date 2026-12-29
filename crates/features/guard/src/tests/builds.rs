use crate::world::{bash, bash_tracking, limits, refused, world};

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
            "rm target/x.log",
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

#[test]
fn a_plan_or_build_session_runs_the_team_skills_cloudbeaver_query_and_nothing_else_of_python() {
    let (s, folder) = world();
    let script = "~/.claude/skills/ticket-workflow/cloudbeaver-query.py";
    let by_home = crate::world::bash_path(&crate::limits::expand(script).to_string_lossy());
    for kind in ["plan", "build"] {
        let session = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &session, &folder, command);
        for command in [
            format!("python3 -I {script} postgres-jdbc-x \"select 1\""),
            format!("python3 -I {script} postgres-jdbc-x \"select 1\" \"select 2\""),
            format!("python3 -I {by_home} c \"select 1\""),
        ] {
            let said = run(&command);
            assert_eq!(said.code, 0, "{kind} {command}: {}", said.err);
        }
        for command in [
            format!("python3 {script} postgres-jdbc-x \"select 1\""),
            "python3 -I ~/.claude/skills/other/cloudbeaver-query.py c \"select 1\"".to_string(),
            format!("python3 -I {script}"),
            format!("python3 -I {script} c"),
            format!("python3 -I -c {script} c \"select 1\""),
            format!("python3 -I {script} -x c \"select 1\""),
            "python3 -c \"print(1)\"".to_string(),
        ] {
            assert!(refused(&run(&command)), "{kind} {command}");
        }
    }
    let plan = limits("plan", &folder, &[]);
    assert!(refused(&bash(&s, &plan, &folder, "python3 -m pytest")));
    let review = limits("review", &folder, &[]);
    let query = format!("python3 -I {script} c \"select 1\"");
    assert!(refused(&bash(&s, &review, &folder, &query)));
}

#[test]
fn a_plan_session_refused_python3_is_told_build_sessions_run_tracked_scripts() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    for command in [
        "python3 -c \"print(1)\"",
        "python3 .github/scripts/sync.py --check",
        "python3 -I tracked.py --check",
    ] {
        let out = bash_tracking(&s, &plan, &folder, command);
        assert!(refused(&out), "{command}: {}", out.err);
        assert!(
            out.err.contains("in a plan session")
                && out.err.contains("build, fix and check sessions")
                && out.err.contains("python3 -I <script>"),
            "{command}: {}",
            out.err
        );
    }
}

#[test]
fn a_plan_session_removes_only_a_file_git_tracks_inside_its_checkout() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    let run = |command: &str| bash_tracking(&s, &plan, &folder, command);
    assert_eq!(run("rm tracked.txt").code, 0);
    let bash_folder = crate::world::bash_path(&folder);
    assert_eq!(run(&format!("rm {bash_folder}/sub/tracked.txt")).code, 0);
    for command in [
        "rm a.txt",
        "rm ignored.log",
        "rm /etc/tracked.txt",
        "rm ../tracked.txt",
        "rm sub/../../tracked.txt",
        "rm -r tracked.txt",
        "rm -f tracked.txt",
        "rm tracked.txt a.txt",
        "rm *.txt",
        "rm",
    ] {
        let out = run(command);
        assert!(
            refused(&out) && out.err.contains("rm runs only on a file git tracks"),
            "{command}: {}",
            out.err
        );
    }
}

#[test]
fn a_build_session_rm_of_a_tracked_file_stays_refused() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let run = |command: &str| bash_tracking(&s, &build, &folder, command);
    assert_eq!(run("rm -rf target/x").code, 0);
    assert!(refused(&run("rm tracked.txt")));
}

#[test]
fn a_build_session_runs_mvnw_or_gradlew_inside_a_subfolder_and_refuses_escapes() {
    let (s, folder) = world();
    let bash_folder = crate::world::bash_path(&folder);
    let outside = crate::world::outside_dir();
    let temp = crate::world::bash_path(&std::env::temp_dir().to_string_lossy());
    let build = limits("build", &folder, &[]);
    let run = |command: &str| bash(&s, &build, &folder, command);
    for command in [
        "./mvnw test".to_string(),
        "./gradlew test".to_string(),
        "svc/mvnw -f svc/pom.xml test".to_string(),
        "./svc/mvnw test".to_string(),
        "a/b/gradlew check".to_string(),
        format!("{bash_folder}/mvnw test"),
        format!("{bash_folder}/svc/mvnw -f {bash_folder}/svc/pom.xml test"),
        format!("{bash_folder}/svc/gradlew check"),
    ] {
        let said = run(&command);
        assert_eq!(said.code, 0, "{command}: {}", said.err);
    }
    for command in [
        "../mvnw test".to_string(),
        "svc/../mvnw test".to_string(),
        format!("{bash_folder}/svc/../mvnw test"),
        format!("{bash_folder}/svc/mvnw deploy"),
        "/tmp/mvnw test".to_string(),
        format!("{temp}/mvnw test"),
        format!("{outside}/mvnw test"),
        "~/mvnw test".to_string(),
        "svc//mvnw test".to_string(),
        "svc/mvnw deploy".to_string(),
        "svc/other test".to_string(),
    ] {
        let said = run(&command);
        assert!(refused(&said), "{command}: {}", said.err);
    }
    let outside_said = run(&format!("{outside}/mvnw test"));
    assert!(
        outside_said.err.contains("runs only in your own folder"),
        "{}",
        outside_said.err
    );
    #[cfg(unix)]
    {
        let escape_dir = std::path::Path::new(&folder).join("escape");
        std::fs::create_dir_all(&escape_dir).unwrap();
        std::os::unix::fs::symlink(format!("{outside}/mvnw"), escape_dir.join("mvnw")).unwrap();
        std::os::unix::fs::symlink(&outside, std::path::Path::new(&folder).join("outlink"))
            .unwrap();
        for command in [
            format!("{bash_folder}/escape/mvnw test"),
            format!("{bash_folder}/outlink/mvnw test"),
            "escape/mvnw test".to_string(),
        ] {
            let said = run(&command);
            assert!(refused(&said), "{command}: {}", said.err);
        }
    }
    for kind in ["review", "plan"] {
        let session = limits(kind, &folder, &[]);
        for command in [
            "svc/mvnw test".to_string(),
            format!("{bash_folder}/svc/mvnw test"),
        ] {
            assert!(
                refused(&bash(&s, &session, &folder, &command)),
                "{kind}: {command}"
            );
        }
    }
}

#[test]
fn maven_deploy_publish_release_goals_are_refused() {
    let (s, folder) = world();
    for kind in ["build", "fix", "conflict", "check"] {
        let own = limits(kind, &folder, &[]);
        for (cmd, goal) in [
            ("mvn deploy:deploy-file", "deploy:deploy-file"),
            ("./mvnw release:prepare", "release:prepare"),
            ("mvn clean deploy:deploy -DskipTests", "deploy:deploy"),
            ("mvn publish:local", "publish:local"),
            (
                "mvn maven-deploy-plugin:deploy",
                "maven-deploy-plugin:deploy",
            ),
            (
                "mvn org.apache.maven.plugins:maven-deploy-plugin:3.1.1:deploy",
                "maven-deploy-plugin:3.1.1:deploy",
            ),
            (
                "mvn maven-release-plugin:perform",
                "maven-release-plugin:perform",
            ),
            ("./gradlew :app:publish", ":app:publish"),
        ] {
            let out = bash(&s, &own, &folder, cmd);
            assert!(refused(&out), "{kind}: {cmd}: {}", out.err);
            assert!(out.err.contains(goal), "{kind}: {cmd}: {}", out.err);
        }
        for cmd in [
            "mvn test",
            "mvn -q verify",
            "mvn -pl x test",
            "mvn -Dx=a:b test",
            "mvn -Dx=a:deploy test",
            "mvn surefire:test",
        ] {
            let out = bash(&s, &own, &folder, cmd);
            assert_eq!(out.code, 0, "{kind}: {cmd}: {}", out.err);
        }
    }
}
