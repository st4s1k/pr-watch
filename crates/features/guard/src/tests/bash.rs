use crate::world::{bash, bash_tracking, hook, limits, refused, world, KINDS};
use serde_json::json;

#[test]
fn a_refused_mv_is_told_to_use_git_mv_by_the_kind_that_may() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let told = bash(&s, &build, &folder, "mv a.txt b.txt");
    assert!(refused(&told));
    assert!(told.err.contains("Use git mv."), "{}", told.err);
    assert!(
        told.err.contains("git reads and git add, rm, mv"),
        "{}",
        told.err
    );
    let review = limits("review", &folder, &[]);
    let told = bash(&s, &review, &folder, "mv a.txt b.txt");
    assert!(refused(&told));
    assert!(!told.err.contains("git mv"), "{}", told.err);
    assert!(!told.err.contains("git reads and"), "{}", told.err);
}

#[test]
fn a_refused_rm_or_mv_says_a_new_file_is_git_added_first() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    for command in ["mv a.txt b.txt", "rm a.txt"] {
        let told = bash(&s, &build, &folder, command);
        assert!(refused(&told));
        assert!(
            told.err.contains("A new file is git added first."),
            "{}",
            told.err
        );
    }
}

#[test]
fn a_session_reads_with_a_sed_script_that_only_prints() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let run = |command: &str| bash(&s, &build, &folder, command);
    let folder_cmd = crate::world::bash_path(&folder);
    for command in [
        "sed -n 195,300p a.txt".to_string(),
        "sed -n 5p a.txt".to_string(),
        "sed -n '/foo/p' a.txt".to_string(),
        "sed -n '2,$p' a.txt".to_string(),
        format!("sed -n 1,3p {folder_cmd}/a.txt"),
        "sed s/a/b/ a.txt".to_string(),
        "sed -e 1p a.txt".to_string(),
    ] {
        assert_eq!(run(&command).code, 0, "{command}");
    }
    for command in [
        "sed -i '1e id' a.txt",
        "sed -i 'w out' a.txt",
        "sed -i s/a/b/ /etc/passwd",
        "sed --in-place '1r x' a.txt",
        "sed -n -i '1e id' a.txt",
        "sed -n '1w out' a.txt",
        "sed -n '1,2w out' a.txt",
        "sed -n 1e a.txt",
        "sed -n '1r x' a.txt",
        "sed -n 1p;1w_out a.txt",
        "sed -n '/a\\/,/w x/p' a.txt",
        "sed -n 1p /etc/passwd",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
}

#[test]
fn a_session_reads_multiple_sed_n_ranges_and_refuses_bad_clauses() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let run = |command: &str| bash(&s, &review, &folder, command);
    for command in [
        "sed -n '395,398p;1895,1898p;2603,2606p;6110,6112p' a.txt",
        "sed -n '1,3p;5p;/foo/p;/bar/=' a.txt",
    ] {
        let out = run(command);
        assert_eq!(out.code, 0, "{command}: {}", out.err);
    }
    for command in [
        "sed -n '' a.txt",
        "sed -n '1p;' a.txt",
        "sed -n ';1p' a.txt",
        "sed -n '1p;;2p' a.txt",
        "sed -n '1p;1w out' a.txt",
        "sed -n '/a/=;1w out' a.txt",
        "sed -n '1p;1e' a.txt",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
}

#[test]
fn a_session_may_print_its_folder_with_a_bare_pwd() {
    let (s, folder) = world();
    for kind in KINDS {
        let limits = limits(kind, &folder, &[]);
        let run = bash(&s, &limits, &folder, "pwd");
        assert_eq!(run.code, 0, "{kind}: {}", run.err);
    }
    let plan = limits("plan", &folder, &[]);
    for command in ["pwd -P", "pwd x"] {
        assert!(refused(&bash(&s, &plan, &folder, command)), "{command}");
    }
}

#[test]
fn a_plan_session_prints_the_numbers_of_matching_lines_with_sed_equals() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    let run = |command: &str| bash(&s, &plan, &folder, command);
    let folder_cmd = crate::world::bash_path(&folder);
    for command in [
        "sed -n \"/Test: GoldenSignals/=\" a.txt".to_string(),
        "sed -n = a.txt".to_string(),
        "sed -n 5= a.txt".to_string(),
        "sed -n '$=' a.txt".to_string(),
        format!("sed -n '/a/=' {folder_cmd}/a.txt"),
        "sed '/a/=' a.txt".to_string(),
    ] {
        let found = run(&command);
        assert_eq!(found.code, 0, "{command}: {}", found.err);
    }
    for command in [
        "sed -i '/a/=' /etc/passwd",
        "sed -n '1,3=' a.txt",
        "sed -n '/a/=;1w out' a.txt",
        "sed -n '/a/w out' a.txt",
        "sed -n 1e a.txt",
        "sed -n '1r x' a.txt",
        "sed -n '/a/=' /etc/passwd",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
}

#[test]
fn a_build_kind_may_wait_for_another_build_but_not_sleep() {
    let (s, folder) = world();
    for kind in KINDS {
        let bin = if kind == "review" {
            "pr-watch"
        } else {
            "ticket-workflow"
        };
        let limits = limits(kind, &folder, &[]);
        let run = bash(&s, &limits, &folder, &format!("{bin} wait-build"));
        let background = hook(
            &s,
            &limits,
            &json!({"tool_name": "Bash", "tool_input": {"command": format!("{bin} wait-build"), "run_in_background": true}, "cwd": folder}),
        );
        if ["fix", "conflict", "check", "build"].contains(&kind) {
            assert_eq!(run.code, 0, "{kind}: {}", run.err);
            assert_eq!(background.code, 0, "{kind} background: {}", background.err);
        } else {
            assert!(refused(&run), "{kind}: {}", run.err);
        }
    }
    let sleep = hook(
        &s,
        &limits("build", &folder, &[]),
        &json!({"tool_name": "Bash", "tool_input": {"command": "sleep 180", "run_in_background": true}, "cwd": folder}),
    );
    assert!(refused(&sleep), "{}", sleep.err);
}

#[test]
fn a_session_may_only_run_its_own_binary_and_never_prw_or_the_other_binary() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let fix = limits("fix", &folder, &[]);
    assert_eq!(bash(&s, &review, &folder, "pr-watch --help").code, 0);
    assert_eq!(bash(&s, &fix, &folder, "ticket-workflow --help").code, 0);
    for bad in ["ticket-workflow --help", "prw --help"] {
        let refused_call = bash(&s, &review, &folder, bad);
        assert!(refused(&refused_call), "{bad}: {}", refused_call.err);
        assert!(
            refused_call.err.contains("run `pr-watch`"),
            "{}",
            refused_call.err
        );
    }
    for bad in ["pr-watch --help", "prw --help"] {
        let refused_call = bash(&s, &fix, &folder, bad);
        assert!(refused(&refused_call), "{bad}: {}", refused_call.err);
        assert!(
            refused_call.err.contains("run `ticket-workflow`"),
            "{}",
            refused_call.err
        );
    }
}

#[test]
fn a_build_fix_or_check_session_runs_a_tracked_script_with_its_shell_or_isolated_python() {
    let (s, folder) = world();
    for kind in ["build", "fix", "check"] {
        let lim = limits(kind, &folder, &[]);
        let bash_folder = crate::world::bash_path(&folder);
        for command in [
            "zsh tracked.sh check arg".to_string(),
            format!("zsh {bash_folder}/tracked.sh"),
            "zsh tracked.zsh".to_string(),
            "bash tracked.sh check".to_string(),
            format!("bash {bash_folder}/tracked.sh"),
            "python3 -I tracked.py check".to_string(),
        ] {
            let out = bash_tracking(&s, &lim, &folder, &command);
            assert_eq!(out.code, 0, "{kind} {command}: {}", out.err);
        }
        for command in [
            "zsh untracked.sh",
            "zsh -c 'echo hi'",
            "zsh -x tracked.sh",
            "zsh ../tracked.sh",
            "zsh tracked.txt",
            "zsh /etc/zshrc",
            "bash untracked.sh",
            "bash -x tracked.sh",
            "bash sub/../tracked.sh",
            "bash /etc/profile",
            "python3 tracked.py check",
            "python3 -I untracked.py",
        ] {
            let out = bash_tracking(&s, &lim, &folder, command);
            assert!(refused(&out), "{kind} {command}: {}", out.err);
        }
    }
    let build = limits("build", &folder, &[]);
    let by_sh = bash_tracking(&s, &build, &folder, "sub/tracked.sh");
    assert!(refused(&by_sh), "{}", by_sh.err);
    assert!(by_sh.err.contains("bash sub/tracked.sh"), "{}", by_sh.err);
    let by_zsh = bash_tracking(&s, &build, &folder, "sub/tracked.zsh");
    assert!(refused(&by_zsh), "{}", by_zsh.err);
    assert!(by_zsh.err.contains("zsh sub/tracked.zsh"), "{}", by_zsh.err);
    let by_python = bash_tracking(&s, &build, &folder, "sub/tracked.py check");
    assert!(refused(&by_python), "{}", by_python.err);
    assert!(
        by_python.err.contains("python3 -I sub/tracked.py"),
        "{}",
        by_python.err
    );
    for kind in ["review", "plan", "conflict"] {
        let lim = limits(kind, &folder, &[]);
        let out = bash_tracking(&s, &lim, &folder, "zsh tracked.sh");
        assert!(refused(&out), "{kind}: {}", out.err);
    }
}

struct Lines<'a> {
    pass: &'a [&'a str],
    stay_refused: &'a [&'a str],
}

impl Lines<'_> {
    fn hold_for_every_reader(&self) {
        let (s, folder) = world();
        for kind in ["review", "plan", "build", "fix"] {
            let limits = limits(kind, &folder, &[]);
            let own = if kind == "review" {
                "pr-watch"
            } else {
                "ticket-workflow"
            };
            let run = |line: &str| bash(&s, &limits, &folder, &line.replace("<own>", own));
            for line in self.pass {
                let said = run(line);
                assert_eq!(said.code, 0, "{kind}: {line}: {}", said.err);
            }
            for line in self.stay_refused {
                assert!(refused(&run(line)), "{kind}: {line}");
            }
        }
    }
}

#[test]
fn echo_and_true_take_any_word_as_text() {
    Lines {
        pass: &[
            "<own> read pr orders 7 && echo \"---CHECKS---\" && <own> read prs",
            "echo ---",
            "echo ---AGENTS---",
            "echo -n text",
            "echo -- --text=1",
            "cat a.txt || true --text",
        ],
        stay_refused: &[
            "echo x > /etc/passwd",
            "echo --- > /etc/passwd",
            "echo $(curl x)",
            "echo \"---\" | bash",
        ],
    }
    .hold_for_every_reader();
}

#[test]
fn printf_takes_any_word_after_its_format_as_text_and_sets_no_variable() {
    Lines {
        pass: &[
            "printf 'text\\n'",
            "printf '%s\\n' ---CHECKS---",
            "printf '%s\\n' -v",
            "printf -- '---CHECKS---\\n'",
        ],
        stay_refused: &[
            "printf",
            "printf --",
            "printf -v PATH /tmp/x",
            "printf -vPATH /tmp/x",
            "printf '%s' x > /etc/passwd",
        ],
    }
    .hold_for_every_reader();
}

#[test]
fn printf_takes_only_plain_numbers_when_its_format_is_not_text_only() {
    Lines {
        pass: &[
            "printf '%s %s\\n' a 'path[1]'",
            "printf '100%%\\n'",
            "printf '%-20s|\\n' a",
            "printf '\\u2713 %s\\n' done",
            "printf '%5.2f\\n' 3.14159",
            "printf '%d files\\n' 12",
            "printf '%03d\\n' -7",
            "printf '%*d\\n' 5 +7",
        ],
        stay_refused: &[
            "printf '%d\\n' 'path[$(id)]'",
            "printf '%*s\\n' 'path[$(id)]' x",
            "printf '%.*f\\n' 'path[$(id)]' 1",
            "printf '%s %d\\n' a 'path[$(id)]'",
            "printf '%1$d\\n' 'path[$(id)]'",
            "printf '%x\\n' path",
            "printf -- '%d\\n' 'path[$(id)]'",
            "printf '%\\x64\\n' 'path[$(id)]'",
            "printf '\\u0025d\\n' 'path[$(id)]'",
            "printf '%d\\n' 1 'path[$(id)]'",
            "printf '%d\\n' 1.2.3",
            "printf '%d\\n' --1",
            "printf '%d\\n' *",
            "printf *",
        ],
    }
    .hold_for_every_reader();
}

#[test]
fn a_refused_printf_says_which_form_passes() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    for (line, told) in [
        (
            "printf '%d\\n' path",
            "printf works out the arguments of %d, %x, %f and * as arithmetic: use %s, or give plain numbers",
        ),
        (
            "printf * x",
            "printf takes its format in quotes: a wildcard would put file names there",
        ),
    ] {
        let said = bash(&s, &review, &folder, line);
        assert!(said.err.contains(told), "{line}: {}", said.err);
    }
}

#[test]
fn sed_reads_a_pipe_and_needs_no_n() {
    Lines {
        pass: &[
            "<own> read pr orders 7 file a.yaml | sed -n '195,245p'",
            "cat a.txt | sed 's/a/b/'",
            "cat a.txt | sed -e '2d' -e 's/a/b/g'",
            "sed '1p' a.txt",
        ],
        stay_refused: &[
            "sed",
            "sed -n",
            "sed 'w out' a.txt",
            "sed '1r x' a.txt",
            "sed -n '1e id'",
            "sed -e '1e id'",
            "cat a.txt | sed 's/a/b/w out'",
            "cat a.txt | sed 's/a/b/e'",
            "sed -i 's/a/b/'",
            "sed -i '' 's/a/b/'",
            "sed -i.bak -e 's/a/b/'",
            "sed 's/a/b/' /etc/passwd",
            "sed -f a.txt a.txt",
        ],
    }
    .hold_for_every_reader();
}

#[test]
fn nl_numbers_the_lines_of_a_file_it_may_read_or_of_a_pipe() {
    Lines {
        pass: &[
            "nl -ba a.txt | sed -n '80,100p'",
            "cat a.txt | nl",
            "nl -b a -n ln -w 4 -s ': ' -v 10 a.txt",
        ],
        stay_refused: &["nl /etc/passwd", "nl -w x a.txt", "nl -z a.txt", "nl -b"],
    }
    .hold_for_every_reader();
}

#[test]
fn uniq_reads_one_file_and_never_names_an_output() {
    Lines {
        pass: &[
            "cut -d: -f1 a.txt | sort | uniq -c",
            "uniq -cd a.txt",
            "sort a.txt | uniq -u -i -f 1 -s2",
        ],
        stay_refused: &[
            "uniq a.txt out.txt",
            "uniq -c -- a.txt out.txt",
            "uniq *.txt",
            "uniq /etc/passwd",
            "uniq -f x a.txt",
            "uniq -w 3 a.txt",
        ],
    }
    .hold_for_every_reader();
}

#[test]
fn stat_takes_the_mac_form_of_its_format() {
    Lines {
        pass: &["stat -f '%m %Sm' a.txt", "stat -f%z a.txt"],
        stay_refused: &[
            "stat -f '%m' ~/.ssh/x",
            "stat -f /etc/passwd",
            "stat -f /etc/passwd a.txt",
            "stat -f",
        ],
    }
    .hold_for_every_reader();
}

#[test]
fn tail_counts_from_the_top_with_a_plus() {
    Lines {
        pass: &[
            "tail -n +330 a.txt | head -n 160",
            "tail -n+330 a.txt",
            "tail -c +10 a.txt",
            "tail --lines=+2 a.txt",
            "tail -n -5 a.txt",
            "cat a.txt | tail -n 5",
        ],
        stay_refused: &[
            "tail -n +330 /etc/passwd",
            "tail -n + a.txt",
            "tail -n +-3 a.txt",
            "tail -f a.txt",
            "head -n +5 a.txt",
        ],
    }
    .hold_for_every_reader();
}

#[test]
fn git_lists_commits_and_refs() {
    Lines {
        pass: &[
            "git rev-list --oneline origin/main..HEAD",
            "git rev-list --count --left-right origin/main...HEAD",
            "git rev-list -5 --since=2.days HEAD -- a.txt",
            "git show-ref",
            "git show-ref --heads --tags",
            "git show-ref --verify --quiet refs/heads/main",
            "git show-ref -s --abbrev=8 main",
        ],
        stay_refused: &[
            "git rev-list --output=out.txt HEAD",
            "git rev-list --stdin",
            "git rev-list HEAD > /etc/passwd",
            "git rev-list HEAD -- /etc/passwd",
            "git show-ref --delete refs/heads/main",
            "git show-ref --exclude-existing",
            "git update-ref -d refs/heads/main",
        ],
    }
    .hold_for_every_reader();
}

mod random_texts {
    use proptest::prelude::*;
    use proptest::test_runner::TestRunner;
    use serde_json::json;
    use testkit::Texts;

    use crate::world::{limits, pass, pass_call, world, KINDS};

    fn commands() -> BoxedStrategy<String> {
        Texts::new()
            .pieces(&[
                "git ",
                "git add -- ",
                "git rebase --onto ",
                "git remote ",
                "git branch ",
                "git chmod ",
                "prw ",
                "prw read ",
                "prw jira ",
                "prw gh ",
                "rm -rf ",
                "rm -f ",
                "mv ",
                "grep -e ",
                "grep -rn ",
                "grep -- ",
                "rg -f ",
                "sed -n ",
                "cat ",
                "ls -la ",
                "cargo build",
                "cargo test ",
                "ps -o ",
                "ps -p 12,",
                "ps -Ao pid=,%cpu",
                "sleep 5",
                "&&",
                "||",
                ";",
                "|",
                "&",
                ">",
                ">>",
                "<",
                "$(",
                "`",
                "'",
                "\"",
                "\\",
                "~/",
                "/tmp/x",
                "./a.txt",
                "--",
                "-",
                "-e",
                "-f",
                "-A",
                "-eé",
                "-é",
                "$HOME",
                "${x}",
                "=",
            ])
            .samples(&[
                "git add -A && git commit -m \"fix: caf\u{e9} \u{2014} done\" | cat",
                "grep -n 'needle' a.txt | head -5; ls -la /tmp/x",
                "prw read refs show orders src/a.rs && prw jira comment PRJ-12 file.md",
                "rm -rf ./target; echo $(date) > /tmp/out.txt",
                "ps -Ao pid=,command= | grep claude",
                "grep -e needle a.txt",
                "rg -\u{e9} x a.txt",
                "grep -rn -e foo -- a.txt",
            ])
            .strategy()
    }

    #[test]
    fn a_command_a_session_runs_is_judged_without_stopping() {
        let (s, folder) = world();
        let all: Vec<String> = KINDS
            .iter()
            .map(|kind| limits(kind, &folder, &["PRJ"]))
            .collect();
        let mut runner = TestRunner::default();
        runner
            .run(&(commands(), 0..KINDS.len()), |(command, kind)| {
                let _ = pass(&s, &all[kind], &folder, &command);
                let tool = json!({"tool_name": "Grep", "tool_input": {"pattern": command, "path": command}, "cwd": folder});
                let _ = pass_call(&s, &all[kind], &tool);
                let read = json!({"tool_name": "Read", "tool_input": {"file_path": command}, "cwd": folder});
                let _ = pass_call(&s, &all[kind], &read);
                let write = json!({"tool_name": "Edit", "tool_input": {"file_path": command, "old_string": command}, "cwd": folder});
                let _ = pass_call(&s, &all[kind], &write);
                Ok(())
            })
            .unwrap();
    }
}
