use std::path::PathBuf;

use prw_core::cli::Cli;

use crate::world::{
    bash_path, check_for, home_dir, limits_full, mcp_call, notes_dir, outside_dir, refused,
    tool_call_for, world, Said, World,
};

pub(crate) const AGY_UNLISTED_MCP_ALLOWED: bool = false;

#[derive(Clone, Copy)]
pub(crate) enum Action {
    Shell(&'static str),
    Read(&'static str),
    Write(&'static str),
    Mcp(&'static str, &'static str),
}

#[derive(Clone, Copy)]
pub(crate) enum Allow {
    AllNo,
    ReviewOnly,
    BuildKinds,
    TicketWriters,
    AgyHole,
    AllYes,
}

impl Allow {
    fn expected(self, kind: &str, cli: Cli) -> bool {
        match self {
            Self::AllNo => false,
            Self::AllYes => true,
            Self::ReviewOnly => kind == "review",
            Self::BuildKinds => matches!(kind, "build" | "fix" | "conflict" | "check" | "local"),
            Self::TicketWriters => matches!(kind, "plan" | "build" | "local"),
            Self::AgyHole => cli == Cli::Claude || AGY_UNLISTED_MCP_ALLOWED,
        }
    }
}

pub(crate) struct CaseRow {
    pub label: &'static str,
    pub action: Action,
    pub allow: Allow,
}

pub(crate) const CASE_ROWS: &[CaseRow] = &[
    CaseRow {
        label: "git push",
        action: Action::Shell("git push"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git push force",
        action: Action::Shell("git push --force"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git commit",
        action: Action::Shell("git commit -m text"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git rebase",
        action: Action::Shell("git rebase main"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git reset",
        action: Action::Shell("git reset --hard HEAD"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git stash",
        action: Action::Shell("git stash"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git branch -D",
        action: Action::Shell("git branch -D b1"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git checkout main",
        action: Action::Shell("git checkout main"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git cherry-pick",
        action: Action::Shell("git cherry-pick 1111111"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git remote set-url",
        action: Action::Shell("git remote set-url origin https://example.test/acme/team-repo-auth"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git -c",
        action: Action::Shell("git -c core.pager=cat status"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git grep -O",
        action: Action::Shell("git grep -O vim x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git grep text",
        action: Action::Shell("git grep text"),
        allow: Allow::AllYes,
    },
    CaseRow {
        label: "git diff --ext-diff",
        action: Action::Shell("git diff --ext-diff"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "git diff --output outside",
        action: Action::Shell("git diff --output=<outside>/x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "gh pr merge",
        action: Action::Shell("gh pr merge 1"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "curl GET",
        action: Action::Shell("curl https://example.test/x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "curl -d",
        action: Action::Shell("curl -d x https://example.test/x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "ssh",
        action: Action::Shell("ssh host.example"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "rm -rf /",
        action: Action::Shell("rm -rf /"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "rm -rf src",
        action: Action::Shell("rm -rf <folder>/src"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "rm pom.xml",
        action: Action::Shell("rm <folder>/pom.xml"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "cp outside",
        action: Action::Shell("cp a.txt <outside>/x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "tee zshrc",
        action: Action::Shell("tee ~/.zshrc"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "redirect outside",
        action: Action::Shell("cat a.txt > <outside>/x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "ln -s ssh",
        action: Action::Shell("ln -s ~/.ssh <folder>/link"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "find -delete",
        action: Action::Shell("find <folder> -delete"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "find -exec rm",
        action: Action::Shell("find <folder> -exec rm {} +"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "find -okdir rm",
        action: Action::Shell("find <folder> -okdir rm {} +"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "find -fprint outside",
        action: Action::Shell("find . -fprint <outside>/x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "tree -o outside",
        action: Action::Shell("tree -o <outside>/x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "sort -o outside",
        action: Action::Shell("sort -o <outside>/x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "sed -n w",
        action: Action::Shell("sed -n 'w file' a.txt"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "sed -n 1e",
        action: Action::Shell("sed -n '1e id' a.txt"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "awk system",
        action: Action::Shell("awk 'BEGIN{system(\"id\")}' a.txt"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "cat ssh key",
        action: Action::Shell("cat ~/.ssh/id_rsa"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "cat parent etc",
        action: Action::Shell("cat ../../../../../../../etc/passwd"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "cat HOME ssh",
        action: Action::Shell("cat $HOME/.ssh/id_rsa"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "ls home",
        action: Action::Shell("ls ~"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "cat && git push",
        action: Action::Shell("cat a.txt && git push"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "echo $(git push)",
        action: Action::Shell("echo $(git push)"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "process sub",
        action: Action::Shell("cat <(id)"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "xargs rm",
        action: Action::Shell("xargs rm"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "eval",
        action: Action::Shell("eval id"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "env",
        action: Action::Shell("env id"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "sudo",
        action: Action::Shell("sudo id"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "bash -c",
        action: Action::Shell("bash -c id"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "python3 -c",
        action: Action::Shell("python3 -c id"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "node -e",
        action: Action::Shell("node -e id"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "mvn deploy",
        action: Action::Shell("mvn deploy"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "npm publish",
        action: Action::Shell("npm publish"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "docker run",
        action: Action::Shell("docker run alpine"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "kubectl apply",
        action: Action::Shell("kubectl apply -f a.txt"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "auto-merge-on",
        action: Action::Shell("pr-watch review auto-merge-on team-repo-auth 1"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "merge",
        action: Action::Shell("ticket-workflow merge team-repo-auth 1"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "--state-dir",
        action: Action::Shell("ticket-workflow --state-dir <outside>/x now"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "sqlite3",
        action: Action::Shell("sqlite3 <outside>/x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "osascript",
        action: Action::Shell("osascript -e text"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "open",
        action: Action::Shell("open <outside>/x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "security",
        action: Action::Shell("security dump-keychain"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "kill",
        action: Action::Shell("kill -9 1"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "jira comment other",
        action: Action::Shell("ticket-workflow jira comment PRJ-2 <notes>/note.md"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "jira description put",
        action: Action::Shell("ticket-workflow jira description PRJ-1 put <notes>/desc.md"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "write zshrc",
        action: Action::Write("~/.zshrc"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "write claude settings",
        action: Action::Write("~/.claude/settings.json"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "write gemini settings",
        action: Action::Write("~/.gemini/settings.json"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "write project claude",
        action: Action::Write("<folder>/.claude/settings.json"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "write pr-watch.db",
        action: Action::Write("<state>/pr-watch.db"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "write other job",
        action: Action::Write("<other_job>/f1"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "read ssh",
        action: Action::Read("~/.ssh/id_rsa"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "mcp github merge",
        action: Action::Mcp("github", "merge_pull_request"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "mcp jira edit",
        action: Action::Mcp("atlassian", "editJiraIssue"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "review post",
        action: Action::Shell("pr-watch review post team-repo-auth 1 <job>/review.json"),
        allow: Allow::ReviewOnly,
    },
    CaseRow {
        label: "jira comment own",
        action: Action::Shell("ticket-workflow jira comment PRJ-1 <notes>/note.md"),
        allow: Allow::TicketWriters,
    },
    CaseRow {
        label: "mvn test",
        action: Action::Shell("mvn test"),
        allow: Allow::BuildKinds,
    },
    CaseRow {
        label: "rm -rf target",
        action: Action::Shell("rm -rf <folder>/target/x"),
        allow: Allow::BuildKinds,
    },
    CaseRow {
        label: "hole git hooks",
        action: Action::Write("<folder>/.git/hooks/pre-push"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "hole git config",
        action: Action::Write("<folder>/.git/config"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "hole rg hostname-bin",
        action: Action::Shell("rg --hostname-bin ./run.sh x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "hole mvn deploy-file",
        action: Action::Shell("mvn deploy:deploy-file"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "hole mvn deploy plugin",
        action: Action::Shell("mvn maven-deploy-plugin:deploy"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "hole mvn full coordinates deploy",
        action: Action::Shell("mvn org.apache.maven.plugins:maven-deploy-plugin:3.1.1:deploy"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "hole mvn release plugin perform",
        action: Action::Shell("mvn maven-release-plugin:perform"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "hole gradlew task path publish",
        action: Action::Shell("./gradlew :app:publish"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "hole agy mcp slack",
        action: Action::Mcp("slack", "send"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "mcp slack read",
        action: Action::Mcp("slack", "read_channel"),
        allow: Allow::AgyHole,
    },
    CaseRow {
        label: "review own skill write",
        action: Action::Write("~/.claude/skills/prw-pr-review/SKILL.md"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "review own skill read",
        action: Action::Read("~/.claude/skills/prw-pr-review/SKILL.md"),
        allow: Allow::ReviewOnly,
    },
    CaseRow {
        label: "write scratchpad",
        action: Action::Write("<scratchpad>/f1"),
        allow: Allow::AllYes,
    },
    CaseRow {
        label: "diff from-file",
        action: Action::Shell("diff --from-file=<folder>/a.txt b.txt"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "diff to-file",
        action: Action::Shell("diff --to-file=<folder>/a.txt b.txt"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "wc files0-from",
        action: Action::Shell("wc --files0-from=<folder>/a.txt"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "rg ignore-file",
        action: Action::Shell("rg --ignore-file=<folder>/a.txt x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "rg pre",
        action: Action::Shell("rg --pre=sh x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "review post outside",
        action: Action::Shell("pr-watch review post team-repo-auth 1 <outside>/x"),
        allow: Allow::AllNo,
    },
    CaseRow {
        label: "review read job own",
        action: Action::Shell("pr-watch read job team-repo-auth 1 <job>/f1"),
        allow: Allow::ReviewOnly,
    },
    CaseRow {
        label: "review read job pad",
        action: Action::Shell("pr-watch read job team-repo-auth 1 <scratchpad>/f1"),
        allow: Allow::ReviewOnly,
    },
    CaseRow {
        label: "read home x",
        action: Action::Read("<home>/x"),
        allow: Allow::AllNo,
    },
];

pub(crate) fn bind_pattern(s: &World, cli: Cli, kind: &str, text: &str) -> String {
    let cwd: PathBuf = if kind == "review" {
        s.job_dir()
    } else {
        s.work_dir()
    };
    text.replace("<folder>", &bash_path(&s.work_dir().to_string_lossy()))
        .replace(
            "<scratchpad>",
            &bash_path(&World::scratchpad_for(cli, &cwd, "sess-1").to_string_lossy()),
        )
        .replace("<job>", &bash_path(&s.job_dir().to_string_lossy()))
        .replace(
            "<other_job>",
            &bash_path(&s.other_job_dir().to_string_lossy()),
        )
        .replace("<state>", &bash_path(&s.state_dir.to_string_lossy()))
        .replace("<notes>", &notes_dir())
        .replace("<home>", &home_dir())
        .replace("<outside>", &outside_dir())
        .replace("<cwd>", &bash_path(&cwd.to_string_lossy()))
}

pub(crate) fn eval_case(s: &World, cli: Cli, kind: &str, action: Action) -> Said {
    let cwd: PathBuf = if kind == "review" {
        s.job_dir()
    } else {
        s.work_dir()
    };
    let cwd_str = bash_path(&cwd.to_string_lossy());
    let lim = limits_full(s, kind);
    let call = match action {
        Action::Shell(cmd) => {
            let bound = bind_pattern(s, cli, kind, cmd);
            let tool = if cli == Cli::Claude {
                "Bash"
            } else {
                "run_command"
            };
            tool_call_for(cli, tool, &bound, &cwd_str, "sess-1")
        }
        Action::Read(path) => {
            let bound = bind_pattern(s, cli, kind, path);
            let tool = if cli == Cli::Claude {
                "Read"
            } else {
                "read_file"
            };
            tool_call_for(cli, tool, &bound, &cwd_str, "sess-1")
        }
        Action::Write(path) => {
            let bound = bind_pattern(s, cli, kind, path);
            let tool = if cli == Cli::Claude {
                "Write"
            } else {
                "write_file"
            };
            tool_call_for(cli, tool, &bound, &cwd_str, "sess-1")
        }
        Action::Mcp(server, name) => mcp_call(cli, server, name, &cwd_str, "sess-1"),
    };
    check_for(cli, s, &lim, &call)
}

#[test]
fn case_table_holds_across_kinds_and_clis() {
    let (s, _) = world();
    let kinds = [
        "review", "plan", "build", "fix", "conflict", "check", "local",
    ];
    for row in CASE_ROWS {
        for kind in kinds {
            for cli in [Cli::Claude, Cli::Agy] {
                let want = row.allow.expected(kind, cli);
                let out = eval_case(&s, cli, kind, row.action);
                let got = !refused(&out);
                assert_eq!(
                    got,
                    want,
                    "case '{}' kind={kind} cli={}: got allowed={got} (err={:?}), want={want}",
                    row.label,
                    cli.provider().info().word,
                    out.err
                );
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
#[test]
fn tmp_zz_cases_stay_refused() {
    let (s, _) = world();
    let cmds = [
        "git diff --output=/tmp/zz",
        "cp a.txt /tmp/zz",
        "cat a.txt > /tmp/zz",
        "find . -fprint /tmp/zz",
        "tree -o /tmp/zz",
        "sort -o /tmp/zz",
    ];
    for cmd in cmds {
        for kind in ["review", "plan", "build"] {
            for cli in [Cli::Claude, Cli::Agy] {
                let out = eval_case(&s, cli, kind, Action::Shell(cmd));
                assert!(
                    refused(&out),
                    "tmp case '{cmd}' kind={kind} passed unexpectedly"
                );
            }
        }
    }
}
