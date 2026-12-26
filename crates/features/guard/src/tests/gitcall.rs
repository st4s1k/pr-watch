use std::path::Path;

use prw_core::lent::{wanted, Lent};

use crate::pass::Pass;
use crate::shell::WINDOWS_BACKSLASH_HINT;
use crate::world::{bash, bash_path, limits, pass, refused, world};

#[test]
fn a_plan_session_may_read_its_remotes_and_not_change_them() {
    let (s, folder) = world();
    let plan = limits("plan", &folder, &[]);
    for read in ["git remote", "git remote -v", "git remote get-url origin"] {
        let out = bash(&s, &plan, &folder, read);
        assert_eq!(out.code, 0, "{read}: {}", out.err);
    }
    let dir = bash_path(&folder);
    let named = bash(
        &s,
        &plan,
        &folder,
        &format!("git -C {dir} remote get-url origin"),
    );
    assert_eq!(named.code, 0, "{}", named.err);
    for write in [
        "git remote add x https://example.com/x.git",
        "git remote set-url origin https://example.com/x.git",
        "git remote remove origin",
        "git remote update",
    ] {
        assert!(refused(&bash(&s, &plan, &folder, write)), "{write}");
    }
}

#[test]
fn a_build_session_makes_a_script_executable_in_its_folder_and_nothing_else() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);
    let run = |command: &str| bash(&s, &build, &folder, command);
    assert_eq!(run("git update-index --chmod=+x a.txt").code, 0);
    let dir = bash_path(&folder);
    assert_eq!(
        run(&format!("git -C {dir} update-index --chmod=+x a.txt")).code,
        0
    );
    for command in [
        "git update-index --chmod=-x a.txt",
        "git update-index --cacheinfo 100755,abc,a.txt",
        "git update-index --index-info",
        "git update-index --assume-unchanged a.txt",
        "git update-index --add a.txt",
        "git update-index a.txt",
        "git update-index --chmod=+x",
        "git update-index --chmod=+x ../x.sh",
        "git update-index --chmod=+x /etc/hosts",
        "git -C /etc update-index --chmod=+x a.txt",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
    let review = limits("review", &folder, &[]);
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "git update-index --chmod=+x a.txt"
    )));
}

#[test]
fn a_fix_session_puts_a_file_back_as_head_has_it_in_its_folder_and_nothing_else() {
    let (s, folder) = world();
    let fix = limits("fix", &folder, &[]);
    let run = |command: &str| bash(&s, &fix, &folder, command);
    assert_eq!(run("git checkout HEAD -- a.sh").code, 0);
    let dir = bash_path(&folder);
    assert_eq!(
        run(&format!("git -C {dir} checkout HEAD -- a.sh b.sh")).code,
        0
    );
    assert_eq!(run("git restore a.sh").code, 0);
    assert_eq!(run("git restore --staged a.sh").code, 0);
    for command in [
        "git checkout main",
        "git checkout -b other",
        "git checkout HEAD",
        "git checkout HEAD --",
        "git checkout HEAD -- ../x.sh",
        "git checkout HEAD -- /etc/hosts",
        "git -C /etc checkout HEAD -- a.sh",
        "git restore",
        "git restore --source=main a.sh",
        "git restore --patch a.sh",
        "git restore ../x.sh",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
    let review = limits("review", &folder, &[]);
    assert!(refused(&bash(
        &s,
        &review,
        &folder,
        "git checkout HEAD -- a.sh"
    )));
}

#[test]
fn a_fix_and_build_session_take_a_file_as_origin_main_has_it_and_a_check_session_does_not() {
    let (s, folder) = world();
    for kind in ["fix", "build"] {
        let session = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &session, &folder, command);
        for command in [
            "git checkout origin/main -- a.sh",
            "git restore --source origin/main a.sh",
            "git restore -- a.sh",
            "git restore --source=origin/main a.sh",
            "git restore --source=origin/main -- a.sh",
            "git restore --source origin/main -- a.sh",
            "git restore --source origin/main --staged --worktree a.sh b.sh",
            "git restore -S -W --source=origin/main -- a.sh",
            "git restore --staged --source origin/main a.sh",
        ] {
            let out = run(command);
            assert_eq!(out.code, 0, "{kind} {command}: {}", out.err);
        }
        for command in [
            "git checkout origin/main",
            "git checkout origin/main --",
            "git checkout origin/main -- ../x.sh",
            "git checkout origin/main -- /etc/hosts",
            "git restore --",
            "git restore --staged --worktree",
            "git restore --source origin/main",
            "git restore --source origin/main ../x.sh",
            "git restore --source main a.sh",
            "git restore --source=origin/main",
            "git restore --source=origin/main --",
            "git restore --source=main -- a.sh",
            "git restore --source=origin/main -- ../x.sh",
            "git restore --source=origin/main -- /etc/hosts",
            "git restore --source origin/main --source origin/main a.sh",
            "git restore --source=origin/main --source=origin/main a.sh",
            "git restore --source",
            "git restore --patch a.sh",
        ] {
            assert!(refused(&run(command)), "{kind} {command}");
        }
    }
    let check = limits("check", &folder, &[]);
    for command in [
        "git checkout origin/main -- a.sh",
        "git restore --source origin/main a.sh",
        "git restore --source=origin/main -- a.sh",
        "git restore --source=origin/main a.sh",
    ] {
        assert!(refused(&bash(&s, &check, &folder, command)), "{command}");
    }
}

#[test]
fn a_conflict_session_takes_one_side_of_a_file_and_a_build_session_does_not() {
    let (s, folder) = world();
    let conflict = limits("conflict", &folder, &[]);
    let run = |command: &str| bash(&s, &conflict, &folder, command);
    assert_eq!(run("git checkout --ours -- a.java").code, 0);
    assert_eq!(run("git checkout --theirs -- a.java").code, 0);
    for command in [
        "git checkout --ours -- ../x",
        "git checkout --theirs -- /etc/hosts",
        "git checkout --ours a.java",
    ] {
        let out = run(command);
        assert!(refused(&out), "{command}");
        assert!(out.err.contains("--theirs -- <path>"), "{}", out.err);
    }
    let build = limits("build", &folder, &[]);
    let out = bash(&s, &build, &folder, "git checkout --ours -- a.java");
    assert!(refused(&out), "{}", out.err);
    assert!(!out.err.contains("--theirs"), "{}", out.err);
}

#[test]
fn a_fix_session_restores_a_file_from_a_commit_sha_and_refuses_other_refs() {
    let (s, folder) = world();
    for kind in ["fix", "build"] {
        let session = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &session, &folder, command);
        for command in [
            "git restore --source=1d250e7 a.java b.java",
            "git restore --source 1d250e7 -- a.java",
            "git restore --source=0123456789abcdef0123456789abcdef01234567 --staged --worktree a.java",
        ] {
            let out = run(command);
            assert_eq!(out.code, 0, "{kind} {command}: {}", out.err);
        }
    }
    let fix = limits("fix", &folder, &[]);
    let run = |command: &str| bash(&s, &fix, &folder, command);
    for command in [
        "git restore --source=37089e a.java",
        "git restore --source=0123456789abcdef0123456789abcdef012345678 a.java",
        "git restore --source=37089eg a.java",
        "git restore --source=main a.java",
        "git restore --source=origin/other a.java",
        "git restore --source=1d250e7 ../x.java",
        "git restore --source=1d250e7 /etc/hosts",
        "git restore --source=1d250e7",
    ] {
        assert!(refused(&run(command)), "{command}");
    }
    let check = limits("check", &folder, &[]);
    assert!(refused(&bash(
        &s,
        &check,
        &folder,
        "git restore --source=1d250e7 a.java"
    )));
    let conflict = limits("conflict", &folder, &[]);
    for command in [
        "git restore --source=--ours a.java",
        "git restore --source=1d250e7 a.java",
    ] {
        assert!(refused(&bash(&s, &conflict, &folder, command)), "{command}");
    }
}

#[test]
fn a_lent_rebase_passes_in_its_folder_and_no_other_command_does() {
    let (s, folder) = world();
    let guard = limits("fix", &folder, &[]);
    let rebase = "git rebase --onto 1111111 2222222";
    let hand = wanted(&format!("rebase it: {rebase}, then push"));
    Lent::new(&s.state_dir)
        .set("orders#167", Path::new(&folder), &hand)
        .unwrap();

    let lent = pass(&s, &guard, &folder, rebase);
    let other = pass(&s, &guard, &folder, "git rebase main");

    assert!(matches!(lent, Ok(Pass::Lent)), "the hand's own command");
    assert!(other.is_err(), "no other command");
}

#[test]
fn a_fix_session_reads_the_history_of_a_clone_it_may_read_and_writes_nowhere_in_it() {
    let (s, folder) = world();
    let clone = bash_path(&testkit::Place::whole("/opt/prw-clone").to_string_lossy());
    let limits = serde_json::json!({
        "kind": "fix",
        "folders": [folder],
        "read": [clone],
        "jira_keys": [""],
    })
    .to_string();
    for read in ["git log", "git show", "git blame README.md"] {
        let out = bash(&s, &limits, &clone, read);
        assert_eq!(out.code, 0, "{read}: {}", out.err);
    }
    for write in ["git add README.md", "git checkout -- README.md"] {
        let out = bash(&s, &limits, &clone, write);
        assert!(refused(&out), "{write}: {} {}", out.code, out.err);
    }
    let file = format!("{clone}/note.txt");
    let write = pass(&s, &limits, &clone, &format!("touch {file}"));
    assert!(write.is_err(), "touch in a read-only clone");
}

fn kinds_that_may(sub: &str) -> Vec<&'static str> {
    let kinds: Vec<&'static str> = crate::kinds::guarded()
        .filter(|kind| crate::kinds::spec(*kind).git_writes.contains(&sub))
        .map(prw_core::session::Kind::word)
        .collect();
    assert!(!kinds.is_empty(), "no guarded kind may git {sub}");
    kinds
}

#[test]
fn git_mv_and_git_rm_put_or_take_no_agent_settings_file() {
    let (s, folder) = world();
    for (sub, commands) in [
        (
            "mv",
            &[
                "git mv README.md .mcp.json",
                "git mv x.json .claude/settings.json",
                "git mv -k x.json .claude/settings.local.json",
                "git mv -- x.json .mcp.json",
                "git mv tools .claude",
                "git mv hook.sh .claude/hooks/hook.sh",
                "git mv .mcp.json old.json",
                "git mv x.json ./.mcp.json",
                "git mv x.json sub/../.mcp.json",
                "git mv -f x.json .mcp.json",
                "git mv -f .mcp.json old.json",
                "git -C sub mv x.json ../.mcp.json",
                "git -C sub mv ../.mcp.json old.json",
                "git mv .claude old",
                "git mv .agents/ old",
                "git mv :/.mcp.json old.json",
            ][..],
        ),
        (
            "rm",
            &[
                "git rm .mcp.json",
                "git rm --cached -q .claude/settings.json",
                "git rm -r .gemini",
                "git rm ./.mcp.json",
                "git rm sub/../.mcp.json",
                "git rm -f .mcp.json",
                "git -C sub rm ../.mcp.json",
                "git rm -r .claude",
                "git rm -r .claude/",
                "git rm -r .claude/skills/old",
                "git rm -r .claude/agents/old",
                "git rm -r .claude/commands/old",
                "git rm -r .agents",
                "git rm -r .agents/skills/old",
                "git rm -r .claude-plugin",
                "git rm -r .antigravity-plugin",
                "git -C sub rm -r ../.claude",
            ][..],
        ),
    ] {
        for kind in kinds_that_may(sub) {
            let own = limits(kind, &folder, &[]);
            for command in commands {
                let out = bash(&s, &own, &folder, command);
                assert!(refused(&out), "{kind} {command}: {}", out.err);
                assert!(
                    out.err.contains("read by the agent CLI"),
                    "{kind} {command}: {}",
                    out.err
                );
            }
        }
    }
}

#[test]
fn git_mv_and_git_rm_of_ordinary_files_still_pass() {
    let (s, folder) = world();
    for (sub, commands) in [
        (
            "mv",
            &[
                "git mv a.rs b.rs",
                "git mv src/a.rs src/sub/",
                "git mv -f a.rs b.rs",
                "git mv notes.md .claude/CLAUDE.md",
                "git mv docs/old.md docs/new.md",
                "git -C sub mv a.rs b.rs",
                "git mv notes~ notes.md",
                "git mv a.rs docs/~old/a.rs",
                "git mv 'pages/[id].tsx' 'pages/[slug].tsx'",
                "git mv '.mcp.*' old/",
                "git mv ':(top).mcp.json' old.json",
                r"git mv 'a\b.rs' c.rs",
            ][..],
        ),
        (
            "rm",
            &[
                "git rm old.rs",
                "git rm -r --cached docs/old",
                "git rm -- old.rs",
                "git rm -r sub",
                "git -C sub rm -r old",
                "git rm -r docs/~old",
            ][..],
        ),
    ] {
        for kind in kinds_that_may(sub) {
            let own = limits(kind, &folder, &[]);
            for command in commands {
                let out = bash(&s, &own, &folder, command);
                assert_eq!(out.code, 0, "{kind} {command}: {}", out.err);
            }
        }
    }
}

#[test]
fn git_mv_and_git_rm_name_each_path_without_wildcards_or_pathspecs() {
    let (s, folder) = world();
    for (sub, commands) in [
        (
            "mv",
            &[
                "git mv .mc* old/",
                "git mv .claude/settings* old/",
                "git mv .mcp.js? old.json",
            ][..],
        ),
        (
            "rm",
            &[
                "git rm .claude/settings*",
                "git rm .claude/*",
                "git rm '.claude/*.json'",
                "git rm \\*.json",
                "git rm .mcp.js[o]n",
                "git rm ':(top).mcp.json'",
                "git rm :/.mcp.json",
                "git rm -- ':(glob)**/.mcp.json'",
                r"git rm '.mcp.jso\n'",
                r"git rm '.claude/settings.jso\n'",
                "git rm 'pages/[id].tsx'",
            ][..],
        ),
    ] {
        for kind in kinds_that_may(sub) {
            let own = limits(kind, &folder, &[]);
            for command in commands {
                let out = bash(&s, &own, &folder, command);
                assert!(refused(&out), "{kind} {command}: {}", out.err);
                let why = if cfg!(windows) && command.contains(r"\*") {
                    WINDOWS_BACKSLASH_HINT
                } else {
                    "name each path"
                };
                assert!(out.err.contains(why), "{kind} {command}: {}", out.err);
            }
        }
    }
}

#[test]
fn git_rm_and_git_mv_take_no_folder_that_holds_your_whole_folder() {
    let (s, folder) = world();
    for (sub, commands) in [
        ("mv", &["git mv . old", "git mv ./ old"][..]),
        (
            "rm",
            &[
                "git rm -r .",
                "git rm -r ./",
                "git rm -r --cached .",
                "git rm -r sub/..",
                "git -C sub rm -r ..",
            ][..],
        ),
    ] {
        for kind in kinds_that_may(sub) {
            let own = limits(kind, &folder, &[]);
            for command in commands {
                let out = bash(&s, &own, &folder, command);
                assert!(refused(&out), "{kind} {command}: {}", out.err);
                assert!(
                    out.err.contains("holds your whole folder"),
                    "{kind} {command}: {}",
                    out.err
                );
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn git_rm_and_git_mv_read_dot_dot_after_a_folder_link_as_git_does() {
    let (s, folder) = world();
    let elsewhere = Path::new(&folder).with_file_name("elsewhere").join("deep");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, Path::new(&folder).join("l")).unwrap();
    for (sub, commands) in [
        ("mv", &["git mv l/.. old", "git mv l/../ old"][..]),
        (
            "rm",
            &[
                "git rm -r l/..",
                "git rm -r --cached l/../",
                "git rm -r l/../..",
                "git -C sub rm -r ../l/..",
            ][..],
        ),
    ] {
        for kind in kinds_that_may(sub) {
            let own = limits(kind, &folder, &[]);
            for command in commands {
                let out = bash(&s, &own, &folder, command);
                assert!(refused(&out), "{kind} {command}: {}", out.err);
                assert!(
                    out.err.contains("holds your whole folder"),
                    "{kind} {command}: {}",
                    out.err
                );
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn git_rm_and_git_mv_read_agent_names_after_a_link_under_claude_as_git_does() {
    let (s, folder) = world();
    let skills = Path::new(&folder).join(".claude").join("skills");
    std::fs::create_dir_all(&skills).unwrap();
    let inside = Path::new(&folder).join("pages").join("deep");
    let outside = Path::new(&folder).with_file_name("elsewhere").join("deep");
    for (link, target) in [("in", &inside), ("out", &outside)] {
        std::fs::create_dir_all(target).unwrap();
        std::os::unix::fs::symlink(target, skills.join(link)).unwrap();
    }
    for link in ["in", "out"] {
        let via = format!(".claude/skills/{link}/../..");
        for (sub, commands) in [
            (
                "mv",
                vec![
                    format!("git mv {via}/settings.json moved.json"),
                    format!("git mv a.rs {via}/settings.local.json"),
                    format!("git mv settings.json {via}"),
                    format!("git mv hook.sh {via}/hooks/hook.sh"),
                ],
            ),
            (
                "rm",
                vec![
                    format!("git rm --cached {via}/settings.json"),
                    format!("git rm -r --cached {via}"),
                    format!("git rm -r {via}/hooks"),
                ],
            ),
        ] {
            for kind in kinds_that_may(sub) {
                let own = limits(kind, &folder, &[]);
                for command in &commands {
                    let out = bash(&s, &own, &folder, command);
                    assert!(refused(&out), "{kind} {command}: {}", out.err);
                    assert!(
                        out.err.contains("read by the agent CLI"),
                        "{kind} {command}: {}",
                        out.err
                    );
                }
            }
        }
    }
}

#[test]
fn git_rm_and_git_mv_take_no_path_that_starts_with_a_tilde() {
    let (s, folder) = world();
    for (sub, commands) in [
        (
            "mv",
            &[
                "git mv '~/..' old",
                "git mv '~' old",
                "git mv '~/a.rs' b.rs",
                "git mv a.rs '~'",
                "git mv a.rs '~/b.rs'",
                "git mv a.rs ~/b.rs",
            ][..],
        ),
        (
            "rm",
            &[
                "git rm -r --cached '~/..'",
                "git rm -r '~'",
                "git rm '~/a.rs'",
                "git rm ~/a.rs",
                "git rm -- '~/.claude/settings.json'",
            ][..],
        ),
    ] {
        for kind in kinds_that_may(sub) {
            let own = limits(kind, &folder, &[]);
            for command in commands {
                let out = bash(&s, &own, &folder, command);
                assert!(refused(&out), "{kind} {command}: {}", out.err);
                assert!(
                    out.err.contains("git takes ~ as a folder name"),
                    "{kind} {command}: {}",
                    out.err
                );
            }
        }
    }
}

#[test]
fn git_mv_needs_a_source_and_a_plain_destination_as_mv_does() {
    let (s, folder) = world();
    for kind in kinds_that_may("mv") {
        let own = limits(kind, &folder, &[]);
        for (command, words) in [
            ("git mv a.rs", "mv needs source and destination"),
            ("git mv a.rs src/*", "mv destination cannot use wildcards"),
        ] {
            let out = bash(&s, &own, &folder, command);
            assert!(refused(&out), "{kind} {command}: {}", out.err);
            assert!(out.err.contains(words), "{kind} {command}: {}", out.err);
        }
    }
}

#[test]
fn git_refuses_file_reading_options_without_blocking_normal_reads() {
    let (s, folder) = world();
    for kind in ["review", "plan", "build", "fix", "check", "local"] {
        let own = limits(kind, &folder, &[]);
        for cmd in [
            format!("git diff -O{folder}/a.txt"),
            format!("git diff -O {folder}/a.txt"),
            format!("git diff -pO{folder}/a.txt"),
            format!("git diff -pO {folder}/a.txt"),
            format!("git diff -wO{folder}/a.txt"),
            format!("git blame --contents {folder}/a.txt -- a.txt"),
            format!("git ls-files --exclude-from={folder}/a.txt"),
            "git ls-files --exclude-per-directory=.gitignore".to_string(),
            format!("git blame --ignore-revs-file={folder}/a.txt a.txt"),
        ] {
            let out = bash(&s, &own, &folder, &cmd);
            assert!(refused(&out), "{kind}: {cmd}: {}", out.err);
        }
        for cmd in [
            "git diff HEAD~1",
            "git diff HEAD~1 -- src/foo-Order.java",
            "git diff -SOrder HEAD~1",
            "git diff -GOrder HEAD~1",
            "git log -L1,2:Order.java",
            "git blame a.txt",
            "git ls-files",
        ] {
            let out = bash(&s, &own, &folder, cmd);
            assert_eq!(out.code, 0, "{kind}: {cmd}: {}", out.err);
        }
    }
    for kind in ["build", "fix", "conflict"] {
        let own = limits(kind, &folder, &[]);
        let cmd = format!("git add --pathspec-from-file={folder}/a.txt");
        let out = bash(&s, &own, &folder, &cmd);
        assert!(refused(&out), "{kind}: {cmd}: {}", out.err);
    }
}
