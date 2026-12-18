use crate::world::{bash, limits, refusal_records, refused, world};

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
fn a_session_renders_local_manifests_with_kubectl_kustomize_in_its_folder() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    let run = |command: &str| bash(&s, &plan, &folder, command);
    assert_eq!(run("kubectl kustomize").code, 0);
    assert_eq!(run("kubectl kustomize storefront/overlays/sandbox").code, 0);
    let dir = crate::world::bash_path(&folder);
    assert_eq!(run(&format!("kubectl kustomize {dir}/overlays")).code, 0);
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
                    .contains("kubectl runs only as kubectl kustomize [--load-restrictor LoadRestrictionsNone] [<dir>] in your folder"),
            "{command}: code={} err={}",
            out.code,
            out.err
        );
    }
}

#[test]
fn kustomize_takes_the_one_load_restrictor_flag_for_a_dir_in_its_folder() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    let run = |command: &str| bash(&s, &plan, &folder, command);
    for command in [
        "kubectl kustomize --load-restrictor LoadRestrictionsNone overlays/x",
        "kubectl kustomize --load-restrictor=LoadRestrictionsNone overlays/x",
        "kustomize build --load-restrictor LoadRestrictionsNone overlays/x",
        "kustomize build --load-restrictor=LoadRestrictionsNone overlays/x",
        "kustomize build overlays/x",
        "kustomize build",
    ] {
        assert_eq!(run(command).code, 0, "{command}");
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
        "docker info --format \"{{.ServerVersion}}\"",
        "ls ~/.m2/settings.xml /var/run/docker.sock ~/.docker/run/docker.sock",
        "stat /var/run/docker.sock",
    ] {
        let said = bash(&s, &build, &folder, command);
        assert_eq!(said.code, 0, "{command}: {}", said.err);
    }
    for command in [
        "docker run alpine",
        "docker ps",
        "docker info --format",
        "cat /var/run/docker.sock",
    ] {
        assert!(refused(&bash(&s, &build, &folder, command)), "{command}");
    }
    let review = limits("review", &folder, &[]);
    for command in ["docker info", "ls /var/run/docker.sock"] {
        assert!(refused(&bash(&s, &review, &folder, command)), "{command}");
    }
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
    std::fs::write(std::path::Path::new(&folder).join("b.txt"), "b\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let base = std::path::Path::new(&folder);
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
