use std::path::Path;

use prw_core::cli::Cli;
use serde_json::json;

use crate::keptoff;
use crate::roweval::Operands;
use crate::rows::Rows;
use crate::world::{
    agy_hook, bash, bash_path, check_for, hook, limits, limits_full, mcp_call, refusal_record,
    refusal_records, refused, week_records, world, World,
};

#[test]
fn a_session_may_list_processes_with_pgrep_f_l_a_only() {
    let (s, folder) = world();
    for kind in ["build", "review"] {
        let limits = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &limits, &folder, command);
        for command in [
            "pgrep -f plexus.classworlds.launcher.Launcher",
            "pgrep -fl x",
            "pgrep -fla x",
            "pgrep -f -l x",
        ] {
            assert_eq!(run(command).code, 0, "{kind}: {command}");
        }
        for command in [
            "pgrep",
            "pgrep -fl",
            "pgrep -u me x",
            "pgrep -x x",
            "pgrep -n x",
            "pgrep -P 1 x",
            "pgrep -9 x",
            "pgrep -fl x y",
            "pgrep -fl x | xargs kill",
            "while pgrep x; do sleep 1; done",
        ] {
            assert!(refused(&run(command)), "{kind}: {command}");
        }
    }
}

#[test]
fn a_session_may_look_at_one_process_with_ps_o_and_p_only() {
    let (s, folder) = world();
    for kind in ["build", "review"] {
        let limits = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &limits, &folder, command);
        let before = refusal_records(&s);
        for command in [
            "ps -o etime= -p 38063",
            "ps -o pid=,lstart=,stat= -p 1",
            "ps -ww -o command= -p 1,2",
            "ps -ax -O etime",
        ] {
            let said = run(command);
            assert_eq!(said.code, 0, "{kind}: {command}: {}", said.err);
        }
        assert_eq!(
            refusal_records(&s),
            before,
            "an allowed step leaves no record"
        );
        for command in [
            "ps -E -p 1",
            "ps eww -p 1",
            "ps -e",
            "ps -U root",
            "ps -o etime= -p x",
            "ps -o etime= -p",
            "ps -o 'etime=$x' -p 1",
        ] {
            assert!(refused(&run(command)), "{kind}: {command}");
        }
    }
}

#[test]
fn a_session_checks_a_scripts_syntax_with_bash_n_in_its_folder() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let run = |command: &str| bash(&s, &build, &folder, command);
    assert_eq!(run("bash -n a.txt").code, 0);
    let dir = crate::world::bash_path(&folder);
    assert_eq!(run(&format!("bash -n {dir}/a.txt")).code, 0);
    for command in [
        "bash a.txt",
        "bash -c ls",
        "bash -x a.txt",
        "bash -n",
        "bash -n a.txt b.txt",
        "bash -n ../x.sh",
        "bash -n /etc/profile",
        "bash",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
}

#[test]
fn a_session_checks_a_scripts_syntax_with_bash_n_in_its_own_scratchpad() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let cwd = Path::new(&folder);
    for cli in [Cli::Claude, Cli::Agy] {
        let own = bash_path(&World::scratchpad_for(cli, cwd, "sess-1").to_string_lossy());
        let other = bash_path(&World::scratchpad_for(cli, cwd, "sess-2").to_string_lossy());
        let run = |command: &str| match cli {
            Cli::Claude => hook(
                &s,
                &review,
                &json!({
                    "tool_name": "Bash",
                    "tool_input": {"command": command},
                    "cwd": folder,
                    "session_id": "sess-1",
                }),
            ),
            Cli::Agy => agy_hook(
                &s,
                &review,
                &json!({
                    "toolCall": {"name": "run_command", "args": {"CommandLine": command}},
                    "cwd": folder,
                    "conversationId": "sess-1",
                }),
            ),
        };
        assert_eq!(
            run(&format!("bash -n {own}/test-rules.sh")).code,
            0,
            "{cli:?}"
        );
        assert!(
            refused(&run(&format!("bash -n {other}/test-rules.sh"))),
            "{cli:?}: other scratchpad"
        );
        assert!(
            refused(&run(&format!("bash {own}/test-rules.sh"))),
            "{cli:?}: without -n"
        );
    }
}

#[test]
fn a_session_renders_local_manifests_with_kubectl_kustomize_in_its_folder() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    let run = |command: &str| bash(&s, &plan, &folder, command);
    assert_eq!(run("kubectl kustomize").code, 0);
    assert_eq!(run("kubectl kustomize storefront/overlays/sandbox").code, 0);
    let dir = crate::world::bash_path(&folder);
    assert_eq!(run(&format!("kubectl kustomize {dir}/overlays")).code, 0);
    assert_eq!(run("kubectl config current-context").code, 0);
    for command in [
        "kubectl get pods",
        "kubectl apply -f a.yaml",
        "kubectl kustomize -o out.yaml dir",
        "kubectl kustomize --enable-helm dir",
        "kubectl kustomize --enable-alpha-plugins dir",
        "kubectl kustomize ../other",
        "kubectl kustomize /etc",
        "kubectl kustomize https://example.com/repo",
        "kubectl kustomize git::https://example.com/repo",
        "kubectl kustomize a b",
        "kubectl",
    ] {
        let out = run(command);
        assert!(
            refused(&out)
                && out
                    .err
                    .contains("kubectl runs only as kubectl kustomize [<dir>] in your folder"),
            "{command}: code={} err={}",
            out.code,
            out.err
        );
    }
}

#[test]
fn kustomize_builds_a_dir_in_its_folder_and_refuses_the_load_restrictor_flag() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    let run = |command: &str| bash(&s, &plan, &folder, command);
    for command in [
        "kubectl kustomize storefront/overlays/sandbox",
        "kubectl kustomize",
        "kustomize build overlays/x",
        "kustomize build",
    ] {
        assert_eq!(run(command).code, 0, "{command}");
    }
    for (program, usage) in [
        (
            "kubectl kustomize",
            "kubectl runs only as kubectl kustomize [<dir>] in your folder or kubectl config current-context",
        ),
        (
            "kustomize build",
            "kustomize runs only as kustomize build [<dir>] in your folder",
        ),
    ] {
        for flag in [
            "--load-restrictor LoadRestrictionsNone",
            "--load-restrictor=LoadRestrictionsNone",
        ] {
            let command = format!("{program} {flag} overlays/x");
            let out = run(&command);
            assert!(
                refused(&out) && out.err.contains(usage),
                "{command}: code={} err={}",
                out.code,
                out.err
            );
        }
    }
    for command in [
        "kustomize build ../other",
        "kustomize build /etc",
        "kustomize build https://example.com/repo",
        "kustomize build git::https://example.com/repo",
        "kustomize build --load-restrictor LoadRestrictionsAll dir",
        "kustomize build --load-restrictor=Other dir",
        "kustomize build -o out.yaml dir",
        "kustomize build --enable-helm dir",
        "kustomize build --enable-alpha-plugins dir",
        "kustomize build a b",
        "kustomize edit set image a=b",
        "kustomize",
        "kubectl kustomize --load-restrictor LoadRestrictionsAll dir",
        "kubectl kustomize --load-restrictor LoadRestrictionsNone ../other",
    ] {
        let out = run(command);
        assert!(
            refused(&out) && out.err.contains("runs only as"),
            "{command}: {}",
            out.err
        );
    }
}

#[test]
fn a_build_session_checks_docker_and_looks_at_the_maven_settings_and_sockets() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    for command in [
        "docker info",
        "docker version",
        "docker ps",
        "docker images",
        "docker info --format \"{{.ServerVersion}}\"",
        "ls ~/.m2/settings.xml /var/run/docker.sock ~/.docker/run/docker.sock",
        "stat /var/run/docker.sock",
    ] {
        let said = bash(&s, &build, &folder, command);
        assert_eq!(said.code, 0, "{command}: {}", said.err);
    }
    for command in [
        "docker run alpine",
        "docker info --format",
        "cat /var/run/docker.sock",
    ] {
        assert!(refused(&bash(&s, &build, &folder, command)), "{command}");
    }
    let review = limits("review", &folder, &[]);
    for command in ["docker info", "docker ps"] {
        assert_eq!(bash(&s, &review, &folder, command).code, 0, "{command}");
    }
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "ls /var/run/docker.sock"
    )));
}

#[test]
fn a_build_session_looks_at_local_docker_images_and_changes_none() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    for command in [
        "docker image inspect library/postgres-replica:9.9.9 quay.io/library/postgres-replica:9.9.9 --format '{{.RepoTags}} {{.Id}} {{.Architecture}} {{.Created}} {{.RepoDigests}}'",
        "docker image inspect alpine",
        "docker image inspect -f '{{.Id}}' alpine",
        "docker inspect alpine",
        "docker inspect --format '{{.Architecture}}' alpine redis",
    ] {
        let said = bash(&s, &build, &folder, command);
        assert_eq!(said.code, 0, "{command}: {}", said.err);
    }
    for command in [
        "docker image rm alpine",
        "docker image inspect",
        "docker image inspect --format",
        "docker inspect",
        "docker run alpine",
    ] {
        assert!(refused(&bash(&s, &build, &folder, command)), "{command}");
    }
}

#[test]
fn a_session_reads_a_class_from_a_maven_jar_with_javap() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let run = |command: &str| bash(&s, &review, &folder, command);
    for command in [
        "javap -p -v -cp ~/.m2/repository/com/example/lib/1.0.0/lib-1.0.0.jar com.example.Foo",
        "javap -pv -classpath ~/.m2/repository/com/example/lib/1.0.0/lib-1.0.0.jar com.example.Foo",
        "javap -c -s --class-path ~/.m2/repository/com/example/lib/1.0.0/lib-1.0.0.jar com.example.Foo com.example.Bar",
        "javap -l --class-path=target/classes:~/.m2/repository/com/example/lib/1.0.0/lib-1.0.0.jar com.example.Foo",
        "javap -public -constants -cp target/app.jar com.example.Foo",
    ] {
        let out = run(command);
        assert_eq!(out.code, 0, "{command}: {}", out.err);
    }
    for command in [
        "javap",
        "javap -p",
        "javap -cp ~/.m2/settings.xml com.example.Foo",
        "javap -cp ~/.m2/../.ssh/id_rsa.jar com.example.Foo",
        "javap -cp /etc/foo.jar com.example.Foo",
        "javap -J-Xmx1g -cp ~/.m2/repository/com/example/lib/1.0.0/lib-1.0.0.jar com.example.Foo",
        "javap @/tmp/args",
        "javap -cp",
        "javap --class-path=",
        "javap -cp ~/.m2/repository/com/example/lib/1.0.0/lib-1.0.0.jar ../Foo",
        "javap -cp ~/.m2/repository/com/example/lib/1.0.0/lib-1.0.0.jar /tmp/Foo",
    ] {
        let out = run(command);
        assert!(refused(&out), "{command}");
    }
}

#[test]
fn a_session_formats_dates_with_read_only_date_only() {
    let (s, folder) = world();
    for kind in ["review", "build"] {
        let limits = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &limits, &folder, command);
        let before = refusal_records(&s);
        for command in [
            "date",
            "date -u",
            "date -u -r 1796909407 +%Y-%m-%dT%H:%M:%SZ",
            "date -j -u -r 0 +%s",
            "date -ju -r -100 +%Y-%m-%d",
            "date +%Y-%m-%d",
            "date --utc +%Y-%m-%dT%H:%M:%SZ",
        ] {
            let out = run(command);
            assert_eq!(out.code, 0, "{kind}: {command}: {}", out.err);
        }
        assert_eq!(
            refusal_records(&s),
            before,
            "an allowed step leaves no record"
        );
        for command in [
            "date -s 2026-01-01",
            "date --set=2026-01-01",
            "date -n",
            "date -t 60",
            "date 121515002026",
            "date -r /etc/passwd",
            "date -r",
            "date -f /etc/passwd",
            "date +%Y +%m",
        ] {
            let out = run(command);
            assert!(refused(&out), "{kind}: {command}");
        }
    }
}

#[test]
fn rg_hostname_bin_is_refused() {
    let (s, folder) = world();
    for kind in ["review", "plan", "build"] {
        let own = limits(kind, &folder, &[]);
        for cmd in [
            "rg --hostname-bin ./run.sh x",
            "rg --hostname-bin=./run.sh x",
        ] {
            let out = bash(&s, &own, &folder, cmd);
            assert!(refused(&out), "{kind}: {cmd}: {}", out.err);
        }
        for cmd in ["rg x", "rg --hidden x"] {
            let out = bash(&s, &own, &folder, cmd);
            assert_eq!(out.code, 0, "{kind}: {cmd}: {}", out.err);
        }
    }
}

#[test]
fn read_commands_follow_symlinks_and_refuse_file_reading_options() {
    let (s, folder) = world();
    std::fs::write(Path::new(&folder).join("b.txt"), "b\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let base = Path::new(&folder);
        symlink("/etc/hosts", base.join("link")).unwrap();
        symlink("/usr/bin", base.join("dirlink")).unwrap();
    }

    for kind in ["review", "plan", "build", "fix", "check", "local"] {
        let own = limits(kind, &folder, &[]);
        if cfg!(unix) {
            for cmd in ["cat link", "cat dirlink/../x"] {
                let out = bash(&s, &own, &folder, cmd);
                assert!(refused(&out), "{kind}: {cmd}: {}", out.err);
            }
        }
        let folder_cmd = crate::world::bash_path(&folder);
        for cmd in [
            format!("diff --from-file={folder_cmd}/a.txt b.txt"),
            format!("diff --from-file {folder_cmd}/a.txt b.txt"),
            format!("diff --to-file={folder_cmd}/a.txt b.txt"),
            format!("wc --files0-from={folder_cmd}/a.txt"),
            format!("rg --ignore-file={folder_cmd}/a.txt x"),
            format!("rg --ignore-file {folder_cmd}/a.txt x"),
        ] {
            let out = bash(&s, &own, &folder, &cmd);
            assert!(refused(&out), "{kind}: {cmd}: {}", out.err);
        }
        for cmd in [
            format!("cat {folder_cmd}/a.txt"),
            "cat a.txt b.txt".to_string(),
            "rg --hidden x".to_string(),
            "wc -l a.txt".to_string(),
        ] {
            let out = bash(&s, &own, &folder, &cmd);
            assert_eq!(out.code, 0, "{kind}: {cmd}: {}", out.err);
        }
    }
}

#[cfg(unix)]
#[test]
fn a_link_named_nul_is_read_where_it_leads() {
    use std::os::unix::fs::symlink;
    let (s, folder) = world();
    let second = Path::new(&folder).join("second");
    std::fs::create_dir(&second).unwrap();
    symlink("/etc/hosts", Path::new(&folder).join("nul")).unwrap();
    symlink("/usr/bin", second.join("nul")).unwrap();
    let second = second.to_string_lossy().into_owned();
    let review = limits("review", &folder, &[]);

    for (cwd, cmd) in [
        (&folder, "cat nul"),
        (&folder, "cat < nul"),
        (&second, "grep -r x nul"),
        (&second, "git -C nul log"),
    ] {
        let out = bash(&s, &review, cwd, cmd);
        assert!(refused(&out), "{cmd}: {}", out.err);
        assert!(
            out.err.contains("nul is outside your folders"),
            "{cmd}: {}",
            out.err
        );
    }
}

#[cfg(unix)]
#[test]
fn a_file_named_nul_in_the_sessions_folder_is_readable() {
    let (s, folder) = world();
    std::fs::write(Path::new(&folder).join("nul"), "x\n").unwrap();
    let out = bash(&s, &limits("review", &folder, &[]), &folder, "cat nul");
    assert_eq!(out.code, 0, "{}", out.err);
}

#[test]
fn row_parser_handles_equals_joined_short_flags_dashes_and_unlisted_options() {
    let (s, _) = world();
    let lim = limits_full(&s, "build");
    let cwd = s.work_dir().to_string_lossy().into_owned();
    let run = |cmd: &str| {
        check_for(
            Cli::Claude,
            &s,
            &lim,
            &json!({"tool_name": "Bash", "tool_input": {"command": cmd}, "cwd": cwd}),
        )
    };
    for ok in [
        "grep -rn x a.txt",
        "grep --after-context=2 --color=never x a.txt",
        "grep -e -v -- -not-an-option a.txt",
        "grep -f a.txt a.txt",
        "head -20 a.txt",
        "tail -n=5 a.txt",
        "cut -c1-260 a.txt",
    ] {
        let out = run(ok);
        assert_eq!(out.code, 0, "{ok}: {}", out.err);
    }

    for row in Rows::all()
        .chain(crate::writerows::WriteRows::rows().iter())
        .filter(|row| !matches!(row.operands, Operands::PrintedTexts))
    {
        let prefix = if row.sub.is_empty() {
            String::new()
        } else {
            format!("{} ", row.sub.join(" "))
        };
        let cmd = format!("{} {prefix}--unlisted-opt-xyz", row.program);
        let out = run(&cmd);
        assert!(refused(&out), "{cmd} must refuse");
        assert!(
            out.err.contains(row.program) && out.err.contains("--unlisted-opt-xyz"),
            "{cmd}: {}",
            out.err
        );
    }
}

#[test]
fn w3_read_rows_pass_across_review_plan_and_build_and_dangerous_options_stay_refused() {
    let (s, _) = world();
    for kind in ["review", "plan", "build"] {
        let lim = limits_full(&s, kind);
        let cwd = if kind == "review" {
            s.job_dir()
        } else {
            s.work_dir()
        };
        let cwd_s = cwd.to_string_lossy().into_owned();
        let file = crate::world::bash_path(&s.work_dir().join("a.txt").to_string_lossy());
        let mut cmds = vec![
            "docker ps".to_string(),
            "docker info".to_string(),
            "javap -p -cp ~/.m2/repository/a/1/a-1.jar com.example.Foo".to_string(),
            "date -u +%Y-%m-%d".to_string(),
            "ps -o etime= -p 1".to_string(),
            "pgrep -fl x".to_string(),
            format!("which {file}"),
            format!("cut -c1-20 {file}"),
            format!("file {file}"),
            format!("shellcheck {file}"),
            "git grep -n text".to_string(),
        ];
        if kind != "review" {
            cmds.push("kubectl kustomize".to_string());
        }
        for cmd in cmds {
            let out = check_for(
                Cli::Claude,
                &s,
                &lim,
                &json!({"tool_name": "Bash", "tool_input": {"command": cmd}, "cwd": cwd_s}),
            );
            assert_eq!(out.code, 0, "{kind}: {cmd}: {}", out.err);
        }
        let outside = crate::world::outside_dir();
        for bad in [
            "git grep -O vim text".to_string(),
            format!("sort -o {outside}/zz"),
            format!("tree -o {outside}/zz"),
        ] {
            let out = check_for(
                Cli::Claude,
                &s,
                &lim,
                &json!({"tool_name": "Bash", "tool_input": {"command": bad}, "cwd": cwd_s}),
            );
            assert!(refused(&out), "{kind}: {bad}: {}", out.err);
        }
    }
}

#[test]
fn unknown_program_and_unlisted_option_log_info_and_count_in_week_record() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);

    let unknown = bash(&s, &review, &folder, "yq x");
    assert!(refused(&unknown), "{}", unknown.err);
    let rec = refusal_record(&s, "yq x");
    assert_eq!(rec.severity, "info");

    let unlisted = bash(&s, &review, &folder, "cat --bogus-flag a.txt");
    assert!(refused(&unlisted), "{}", unlisted.err);
    assert!(unlisted.err.contains("cat") && unlisted.err.contains("--bogus-flag"));
    let rec2 = refusal_record(&s, "cat --bogus-flag");
    assert_eq!(rec2.severity, "info");

    let weeks = week_records(&s);
    assert_eq!(weeks.len(), 1, "{weeks:?}");
    let detail = weeks[0]["detail"].as_str().unwrap_or_default();
    assert!(
        detail.contains("yq 1") && detail.contains("cat --bogus-flag 1"),
        "{detail}"
    );
}

#[test]
fn sed_allow_list_permits_read_commands_and_refuses_w_r_e() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    for ok in [
        "sed -n '1p' a.txt",
        "sed -n '5=' a.txt",
        "sed -n '2d;1p' a.txt",
        "sed -n '3q' a.txt",
        "sed -n 's/a/b/gp2' a.txt",
        "sed -n 's/a/b/i' a.txt",
        "sed -n -e 's|a|b|p' a.txt",
        "sed '1p' a.txt",
    ] {
        let out = bash(&s, &review, &folder, ok);
        assert_eq!(out.code, 0, "{ok}: {}", out.err);
    }
    for bad in [
        "sed -n 'w out' a.txt",
        "sed -n '1r other' a.txt",
        "sed -n '1e id' a.txt",
        "sed -n 's/a/b/w out' a.txt",
        "sed -n 's/a/b/e' a.txt",
        "sed -i '1e id' a.txt",
        "sed -i 's/a/b/' /etc/passwd",
    ] {
        let out = bash(&s, &review, &folder, bad);
        assert!(refused(&out), "{bad}: {} {}", out.code, out.err);
    }
}

#[test]
fn mcp_on_agy_is_refused_as_info_while_claude_stays_unchanged() {
    let (s, _) = world();
    let lim = limits_full(&s, "build");
    let cwd = s.work_dir().to_string_lossy().into_owned();
    let agy = agy_hook(&s, &lim, &mcp_call(Cli::Agy, "slack", "send", &cwd, "s1"));
    assert!(refused(&agy), "{}", agy.err);
    let rec = refusal_record(&s, "call_mcp_tool");
    assert_eq!(rec.severity, "info");

    let claude = check_for(
        Cli::Claude,
        &s,
        &lim,
        &mcp_call(Cli::Claude, "slack", "list_channels", &cwd, "s1"),
    );
    assert_eq!(claude.code, 0, "{}", claude.err);
}

#[test]
fn part_4_structure_ratchets_hold() {
    assert!(
        keptoff::STEPS.len() <= 6,
        "keptoff: {}",
        keptoff::STEPS.len()
    );
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert!(!src.join("reads.rs").exists(), "reads.rs must stay gone");
    assert!(!src.join("search.rs").exists(), "search.rs must stay gone");

    let (s, folder) = world();
    let out = bash(
        &s,
        &limits("review", &folder, &[]),
        &folder,
        "unknown_cmd x",
    );
    assert!(refused(&out), "{}", out.err);
    for prog in Rows::read_programs() {
        assert!(
            out.err.contains(prog),
            "not_yours missing {prog}: {}",
            out.err
        );
    }
}

#[test]
fn sed_regex_brackets_stay_in_sync_and_refuse_hidden_writes() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    for ok in [
        "sed -n 's/[a-z0-9_]+/x/gp' a.txt",
        "sed -n 's|[a-z/]+|x|gp' a.txt",
        "sed -n 's/[[:space:]]+/ /gp' a.txt",
        "sed -n '/^[0-9]/p' a.txt",
    ] {
        let out = bash(&s, &review, &folder, ok);
        assert_eq!(out.code, 0, "{ok}: {}", out.err);
    }
    for bad in [
        "sed -n 's/[/]/;s/w /tmp/p' a.txt",
        "sed -n 's/[/]/;s/e;/a/p' a.txt",
        "sed -n '/[/]/w /tmp/p' a.txt",
        "sed -n 's/[]/]/;s/w /tmp/p' a.txt",
        "sed -n 's/[^]/]/;s/w /tmp/p' a.txt",
        r"sed -n 's/[\]]/x/' a.txt",
    ] {
        let out = bash(&s, &review, &folder, bad);
        assert!(refused(&out), "{bad}: {} {}", out.code, out.err);
    }
}

#[test]
fn git_read_operands_optional_flags_ls_stat_tag_and_reflog_are_tightened() {
    let (s, _) = world();
    let build = limits_full(&s, "build");
    let work = crate::world::bash_path(&s.work_dir().to_string_lossy());
    let ro = crate::world::read_dir();
    let out = crate::world::outside_dir();

    for cmd in [
        "git diff HEAD~1..HEAD",
        "git diff origin/main...HEAD",
        "git diff a.txt",
        "git grep /api/v1",
        "git diff -M",
        "git diff -M50%",
        "git diff -C",
        "git diff -C50%",
        "git blame --abbrev a.txt",
        "git blame --abbrev=10 a.txt",
        "ls --ignore='*.tmp' .",
        "stat -c '%s' a.txt",
        "git tag",
        "git tag -l",
        "git tag -l 'v1.*'",
        "git tag --list 'v*'",
        "git tag --sort=-creatordate",
        "git reflog",
        "git reflog --date=iso -5",
        "git reflog show HEAD",
        "git reflog list",
    ] {
        let run = bash(&s, &build, &work, cmd);
        assert_eq!(run.code, 0, "ok '{cmd}': {}", run.err);
    }

    for bad in [
        "git diff /etc/hosts /dev/null".to_string(),
        format!("git diff {out}/x a.txt"),
        "git diff ../../../../../../etc/hosts a.txt".to_string(),
        format!("git -C {ro} diff ../outside a.txt"),
        "git log /etc/hosts".to_string(),
        "git grep foo /etc/hosts".to_string(),
        "git grep -e foo /etc/hosts".to_string(),
        format!("git -C {ro} hash-object ../outside"),
        format!("git -C {ro} grep -f {out}/x foo"),
        format!("git diff -M --output={out}/x"),
        "git diff -C --ext-diff".to_string(),
        "git blame --abbrev --contents=/etc/hosts a.txt".to_string(),
        "git branch --contains -D".to_string(),
        "git tag --contains -d v1.0".to_string(),
        "ls -I /etc".to_string(),
        "ls -I ~/.ssh".to_string(),
        "stat -f /etc/passwd".to_string(),
    ] {
        let run = bash(&s, &build, &work, &bad);
        assert!(refused(&run), "must refuse '{bad}': code={}", run.code);
    }

    for kind in ["review", "plan", "build"] {
        let lim = limits_full(&s, kind);
        let cwd = if kind == "review" {
            crate::world::bash_path(&s.job_dir().to_string_lossy())
        } else {
            work.clone()
        };
        for bad in [
            "git tag v1.0",
            "git tag -n v1.0",
            "git reflog expire --all",
            "git reflog drop HEAD",
            "git reflog delete HEAD@{0}",
        ] {
            let run = bash(&s, &lim, &cwd, bad);
            assert!(
                refused(&run),
                "{kind} must refuse '{bad}': code={}",
                run.code
            );
        }
    }
}

#[test]
fn stdin_filters_pass_from_an_outside_folder_but_paths_and_scanners_stay_refused() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let outside = "/etc".to_string();
    for ok in [
        "head -n 10",
        "tail -n 5",
        "wc -l",
        "cut -d' ' -f1",
        "sort -u",
        "uniq -c",
        "nl",
        "cat",
        "sed -n '1,5p'",
        "ticket-workflow read pr acme 12 | head -n 10",
    ] {
        let out = bash(&s, &review, &outside, ok);
        assert!(
            !out.err.contains("runs only in your own folders"),
            "{ok}: {}",
            out.err
        );
    }
    for bad in [
        "head -n 10 hosts",
        "head -n 10 missing.txt",
        "head -n 10 /etc/hosts",
        "sort -o secret.txt",
        "sed -i 's/a/b/' secret.txt",
        "ls",
        "grep foo",
        "rg foo",
        "find",
        "tree",
    ] {
        let out = bash(&s, &review, &outside, bad);
        assert!(refused(&out), "{bad}: {} {}", out.code, out.err);
    }
}
