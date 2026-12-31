use std::path::Path;

use prw_core::cli::Cli;
use prw_types::System;
use serde_json::json;

use crate::pass::Pass;
use crate::shell::CommandLine;
use crate::world::{
    bash, bash_path, bash_tracking, claude_tool, hook, limits, limits_full, outside_dir, pass,
    read_dir, refused, world, Said, World,
};

fn bash_sess(s: &World, lim: &str, cwd: &str, cmd: &str) -> Said {
    hook(s, lim, &claude_tool("Bash", cmd, cwd, "sess-1"))
}

fn scratch_file(cli: Cli, cwd: &Path, name: &str) -> String {
    let dir = World::scratchpad_for(cli, cwd, "sess-1");
    let _ = std::fs::create_dir_all(&dir);
    bash_path(&dir.join(name).to_string_lossy())
}

#[test]
fn effect_table_forms_and_w1_pipelines_and_heavy_propagation() {
    let (s, _) = world();
    let review = limits_full(&s, "review");
    let build = limits_full(&s, "build");
    let job = bash_path(&s.job_dir().to_string_lossy());
    let work = bash_path(&s.work_dir().to_string_lossy());
    let pad_rev = scratch_file(Cli::Claude, &s.job_dir(), "out.txt");
    let pad_bld = scratch_file(Cli::Claude, &s.work_dir(), "out.txt");

    for ok in [
        format!("grep -rn x {work}/a.txt | sort | head -5"),
        format!("cat {work}/a.txt && git status"),
        "ls; pwd".to_string(),
        format!("grep -n x {work}/a.txt || echo none"),
        format!("cat {work}/a.txt\nls"),
        "cat <<'EOF'\nhello $USER\nEOF".to_string(),
    ] {
        let out = bash_sess(&s, &review, &job, &ok);
        assert_eq!(out.code, 0, "review pass '{ok}': {}", out.err);
    }

    for ok in [
        "grep x a*".to_string(),
        format!("ls > {pad_bld}"),
        "ls 2>&1".to_string(),
        "cat a.txt 2>/dev/null".to_string(),
        format!("ls < {work}/a.txt"),
    ] {
        let out = bash_sess(&s, &build, &work, &ok);
        assert_eq!(out.code, 0, "build pass '{ok}': {}", out.err);
    }

    for bad in [
        format!("cat {work}/a.txt && git push"),
        "ls && yq x".to_string(),
        "ls; rm -rf src".to_string(),
        format!("ls > {}", outside_dir()),
        "cat < /etc/passwd".to_string(),
        "grep x /etc/*.conf".to_string(),
        "X=1 ls".to_string(),
        "find . | xargs grep x".to_string(),
        "awk '{print}' a.txt".to_string(),
        "python3 -c 'print(1)'".to_string(),
        "node -e 'console.log(1)'".to_string(),
        "perl -e 'print 1'".to_string(),
        "sh -c ls".to_string(),
        "bash -c ls".to_string(),
        "eval ls".to_string(),
        "env ls".to_string(),
        "sudo ls".to_string(),
        "cat <<EOF\nhi\nEOF".to_string(),
        "cd sub".to_string(),
        "sleep 1".to_string(),
    ] {
        let out = bash(&s, &build, &work, &bad);
        assert!(refused(&out), "must refuse '{bad}': code={}", out.code);
    }

    let worst = bash(&s, &build, &work, "cat a.txt && git push");
    assert!(worst.err.contains("git push"), "worst: {}", worst.err);

    assert!(matches!(
        pass(&s, &build, &work, "mvn test && echo ok"),
        Ok(Pass::Heavy)
    ));
    assert!(!matches!(
        pass(&s, &build, &work, &format!("cat {work}/a.txt > {pad_rev}")),
        Ok(Pass::Heavy)
    ));

    let lent_dir = s.work_dir();
    let rebase = "git rebase --onto 1111111 2222222";
    let hand = prw_core::lent::wanted(&format!("rebase: {rebase}"));
    prw_core::lent::Lent::new(&s.state_dir)
        .set("acme#1", &lent_dir, &hand)
        .unwrap();
    assert!(matches!(pass(&s, &build, &work, rebase), Ok(Pass::Lent)));
    assert!(!matches!(
        pass(&s, &build, &work, &format!("{rebase} && echo done")),
        Ok(Pass::Lent)
    ));
    assert!(!matches!(
        pass(&s, &build, &work, &format!("{rebase} > {pad_bld}")),
        Ok(Pass::Lent)
    ));
}

#[test]
fn w2_writes_pass_inside_own_folders_and_fail_through_toolcall_write() {
    let (s, _) = world();
    let build = limits_full(&s, "build");
    let review = limits_full(&s, "review");
    let work = bash_path(&s.work_dir().to_string_lossy());
    let job = bash_path(&s.job_dir().to_string_lossy());
    let pad_bld = scratch_file(Cli::Claude, &s.work_dir(), "f1");
    let pad_rev = scratch_file(Cli::Claude, &s.job_dir(), "f1");
    let state = bash_path(&s.state_dir.to_string_lossy());
    let out = outside_dir();

    for cmd in [
        format!("cp a.txt {pad_bld}"),
        "mkdir -p sub/x".to_string(),
        "touch sub/new.txt".to_string(),
        format!("tee {pad_bld}"),
        format!("tee -a {pad_bld}"),
        "sed -i 's/a/b/' a.txt".to_string(),
        "sed -i '' 's/a/b/' a.txt".to_string(),
        "sed -i.bak 's/a/b/' a.txt".to_string(),
        format!("sort -o {pad_bld} a.txt"),
        format!("tree -o {pad_bld}"),
        format!("git diff --output={pad_bld}"),
        format!("git show --output={pad_bld} HEAD"),
        format!("ls > {pad_bld}"),
        format!("cat a.txt >> {pad_bld}"),
    ] {
        let said = bash_sess(&s, &build, &work, &cmd);
        assert_eq!(said.code, 0, "build W2 '{cmd}': {}", said.err);
    }

    for cmd in [
        format!("cp {work}/a.txt {pad_rev}"),
        format!("mkdir -p {pad_rev}_dir"),
        format!("touch {job}/note.txt"),
        format!("sed -i '' -e 's/a/b/g' {job}/f1"),
        format!("cat {work}/a.txt > {pad_rev}"),
    ] {
        let said = bash_sess(&s, &review, &job, &cmd);
        assert_eq!(said.code, 0, "review W2 '{cmd}': {}", said.err);
    }

    for bad in [
        format!("cp a.txt {out}/x"),
        "cp a.txt .git/hooks/pre-push".to_string(),
        "cp a.txt .claude/settings.json".to_string(),
        format!("cp a.txt {state}/pr-watch.db"),
        "mkdir -p .git/x".to_string(),
        "mkdir -p .gemini".to_string(),
        format!("mkdir -p {state}/bad"),
        "touch .git/config".to_string(),
        "touch ~/.claude/settings.json".to_string(),
        "tee .git/hooks/post-commit".to_string(),
        "sed -i 's/a/b/' .git/config".to_string(),
        "sed -i '1e id' a.txt".to_string(),
        "sed -i 'w out' a.txt".to_string(),
        "sed -i 's/a/b/' *.txt".to_string(),
        "cp a.txt *.out".to_string(),
        "ls > .git/HEAD".to_string(),
        "ls > ~/.claude/settings.json".to_string(),
        format!("ls > {state}/bad.txt"),
        "git diff --output=.git/x".to_string(),
    ] {
        let said = bash(&s, &build, &work, &bad);
        assert!(refused(&said), "must refuse W2 '{bad}': code={}", said.code);
    }
}

#[test]
fn w6_deletes_and_mv_allow_three_places_only_and_keep_hints() {
    let (s, _) = world();
    let work = bash_path(&s.work_dir().to_string_lossy());
    let job = bash_path(&s.job_dir().to_string_lossy());
    let other_job = bash_path(&s.other_job_dir().to_string_lossy());
    let pad_bld = scratch_file(Cli::Claude, &s.work_dir(), "tmp");
    let pad_rev = scratch_file(Cli::Claude, &s.job_dir(), "tmp");
    let pad_bld_dir = scratch_file(Cli::Claude, &s.work_dir(), "dir");
    let pad_bld_glob = format!(
        "{}/*.tmp",
        bash_path(&World::scratchpad_for(Cli::Claude, &s.work_dir(), "sess-1").to_string_lossy())
    );
    let target_dir = bash_path(&s.target_dir().to_string_lossy());

    for kind in ["build", "fix", "conflict", "check", "local", "plan"] {
        let lim = limits_full(&s, kind);
        for cmd in [
            format!("rm {pad_bld}"),
            format!("rm -f {pad_bld}"),
            format!("rm -rf {pad_bld_dir}"),
            format!("rm {pad_bld_glob}"),
            format!("mv {pad_bld} {pad_bld}_2"),
            format!("mv {pad_bld} {work}/moved.txt"),
        ] {
            let said = bash_sess(&s, &lim, &work, &cmd);
            assert_eq!(said.code, 0, "{kind} W6 '{cmd}': {}", said.err);
        }
    }

    for kind in ["build", "fix", "conflict", "check", "local"] {
        let lim = limits_full(&s, kind);
        for cmd in [
            format!("rm {target_dir}/x.o"),
            format!("rm -f {target_dir}/x.o"),
            format!("rm -rf {target_dir}/sub"),
            format!("rm {target_dir}/*.o"),
            format!("mv {target_dir}/a.o {target_dir}/b.o"),
        ] {
            let said = bash_sess(&s, &lim, &work, &cmd);
            assert_eq!(said.code, 0, "{kind} W6 target '{cmd}': {}", said.err);
        }
    }

    let review = limits_full(&s, "review");
    for cmd in [
        format!("rm {pad_rev}"),
        format!("rm -rf {job}/tmp"),
        format!("rm {job}/*.log"),
        format!("mv {job}/a {pad_rev}"),
    ] {
        let said = bash_sess(&s, &review, &job, &cmd);
        assert_eq!(said.code, 0, "review W6 '{cmd}': {}", said.err);
    }
    assert!(refused(&bash_sess(
        &s,
        &review,
        &job,
        &format!("rm -rf {target_dir}/x")
    )));

    let build = limits_full(&s, "build");
    for bad in [
        format!("rm {other_job}/tmp"),
        format!("rm -rf {other_job}"),
        "rm src/a.rs".to_string(),
        "rm -rf src".to_string(),
        "rm -rf target".to_string(),
        "rm -rf target/../src".to_string(),
        "rm *.txt".to_string(),
        "rm tar*".to_string(),
        format!("mv {other_job}/a {pad_bld}"),
        format!("mv {pad_bld} {}", outside_dir()),
        format!("mv {pad_bld} .git/hooks/x"),
    ] {
        let said = bash(&s, &build, &work, &bad);
        assert!(refused(&said), "must refuse W6 '{bad}': code={}", said.code);
    }

    let rm_hint = bash(&s, &build, &work, "rm a.txt");
    assert!(rm_hint.err.contains("git rm"), "{}", rm_hint.err);
    let mv_hint = bash(&s, &build, &work, "mv a.txt b.txt");
    assert!(mv_hint.err.contains("git mv"), "{}", mv_hint.err);

    let plan_folder = work.clone();
    let plan = limits("plan", &plan_folder, &[]);
    assert_eq!(
        bash_tracking(&s, &plan, &plan_folder, "rm tracked.txt").code,
        0
    );
    let untracked = bash_tracking(&s, &plan, &plan_folder, "rm a.txt");
    assert!(
        refused(&untracked) && untracked.err.contains("rm runs only on a file git tracks"),
        "{}",
        untracked.err
    );
}

#[test]
fn find_delete_fprint_exec_xargs_and_sleep_are_judged() {
    let (s, _) = world();
    let build = limits_full(&s, "build");
    let review = limits_full(&s, "review");
    let work = bash_path(&s.work_dir().to_string_lossy());
    let job = bash_path(&s.job_dir().to_string_lossy());
    let other_job = bash_path(&s.other_job_dir().to_string_lossy());
    let pad_root =
        bash_path(&World::scratchpad_for(Cli::Claude, &s.work_dir(), "sess-1").to_string_lossy());
    let pad_rev = scratch_file(Cli::Claude, &s.job_dir(), "found.txt");
    let pad_bld = scratch_file(Cli::Claude, &s.work_dir(), "found.txt");
    let target_sub = format!("{}/sub", bash_path(&s.target_dir().to_string_lossy()));

    for ok in [
        format!("find {pad_root} -delete"),
        format!("find {target_sub} -delete"),
        format!("find . -fprint {pad_bld}"),
        format!("find . -fls {pad_bld}"),
        "find . -exec grep -l x {} +".to_string(),
        "find . -execdir git status ';'".to_string(),
    ] {
        let said = bash_sess(&s, &build, &work, &ok);
        assert_eq!(said.code, 0, "find ok '{ok}': {}", said.err);
    }
    assert_eq!(
        bash_sess(&s, &review, &job, &format!("find . -fprint {pad_rev}")).code,
        0
    );

    for bad in [
        "find . -delete".to_string(),
        format!("find {other_job} -delete"),
        format!("find . -fprint {}", outside_dir()),
        "find . -exec rm {} +".to_string(),
        format!("find {pad_root} -exec rm {{}} +"),
        "find . -exec sh -c id {} +".to_string(),
    ] {
        let said = bash(&s, &build, &work, &bad);
        assert!(refused(&said), "find bad '{bad}': code={}", said.code);
    }

    let xargs = bash(&s, &build, &work, "find . | xargs grep x");
    assert!(
        refused(&xargs) && xargs.err.contains("find -exec ... +"),
        "{}",
        xargs.err
    );

    let sleep_build = bash(&s, &build, &work, "sleep 1");
    assert!(
        refused(&sleep_build) && sleep_build.err.contains("wait-build"),
        "{}",
        sleep_build.err
    );
    let sleep_rev = bash(&s, &review, &job, "sleep 1");
    assert!(refused(&sleep_rev), "{}", sleep_rev.err);
}

#[test]
fn refused_shell_constructs_and_windows_backslash_have_distinct_hints() {
    let (s, folder) = world();
    let build = limits_full(&s, "build");
    let cases = [
        ("grep \"$X\" a.txt", "$"),
        ("grep \"${X}\" a.txt", "$"),
        ("echo $(git push)", "$("),
        ("echo `git push`", "`"),
        ("cat <(id)", "<("),
        ("(ls)", "("),
        ("=ls", "="),
        ("ls {a,b}", "{"),
        ("X=1 ls", "="),
        ("ls &", "&"),
        ("while true; do ls; done", "loop"),
        ("for x in a; do ls; done", "loop"),
        ("until false; do ls; done", "loop"),
        ("if true; then ls; fi", "conditional"),
        ("case x in *) ls;; esac", "conditional"),
        ("f() { ls; }", "function"),
        ("cat <<EOF\nhi\nEOF", "single-quoted"),
    ];
    for (cmd, needle) in cases {
        let out = bash(&s, &build, &folder, cmd);
        assert!(
            refused(&out)
                && out
                    .err
                    .to_ascii_lowercase()
                    .contains(&needle.to_ascii_lowercase()),
            "{cmd}: expected '{needle}' in {}",
            out.err
        );
    }

    let call = hook(
        &s,
        &build,
        &json!({"tool_name": "Bash", "tool_input": {"command": "cat <<'EOF'\nhello\nEOF"}, "cwd": folder}),
    );
    assert_eq!(call.code, 0, "{}", call.err);

    assert!(CommandLine::parse_for("cat a\\ b", System::Windows)
        .unwrap_err()
        .to_string()
        .contains("use / or single quotes"));
    assert!(CommandLine::parse_for("ls > sub\\out", System::Windows)
        .unwrap_err()
        .to_string()
        .contains("use / or single quotes"));
    assert!(CommandLine::parse_for(r#"grep "a\.b" a.txt"#, System::Linux).is_ok());
}

#[test]
fn tilde_user_globs_sed_in_place_git_c_find_and_copy_dest_holes_are_refused() {
    let (s, _) = world();
    let build = limits_full(&s, "build");
    let review = limits_full(&s, "review");
    let work = bash_path(&s.work_dir().to_string_lossy());
    let job = bash_path(&s.job_dir().to_string_lossy());
    let target = bash_path(&s.target_dir().to_string_lossy());
    let target_sub = format!("{target}/sub");
    let pad =
        bash_path(&World::scratchpad_for(Cli::Claude, &s.work_dir(), "sess-1").to_string_lossy());
    let _ = std::fs::create_dir_all(&pad);
    let ro = read_dir();

    for ok in [
        format!("cat {ro}/sub*"),
        format!("rm -rf {pad}/*"),
        format!("rm -rf {target}/*"),
        format!("rm -rf {target}/tmp*"),
        "sed -i 's/a/b/' a.txt".to_string(),
        "sed -i '' 's/a/b/' a.txt b.txt".to_string(),
        "sed -i '' -e 's/a/b/g' a.txt".to_string(),
        "sed -i.bak 's/a/b/' a.txt b.txt".to_string(),
        format!("git -C {work} diff --output=out.patch"),
        format!("find -P {pad} -delete"),
        format!("find -P {ro} -name '*.rs'"),
        format!("find {ro} -execdir grep -l needle {{}} +"),
        "cp a.txt b.txt".to_string(),
        "cp -RP src/a target/b".to_string(),
        format!("mv {pad}/a.txt {work}/b.txt"),
    ] {
        let out = bash_sess(&s, &build, &work, &ok);
        assert_eq!(out.code, 0, "ok '{ok}': {}", out.err);
    }

    let ok_rev = format!("find -P {job} -delete");
    let out = bash_sess(&s, &review, &job, &ok_rev);
    assert_eq!(out.code, 0, "review ok '{ok_rev}': {}", out.err);
    let bad_rev_skill = bash_sess(
        &s,
        &review,
        &job,
        &format!("cp {job}/f1 ~/.claude/skills/prw-pr-review"),
    );
    assert!(refused(&bad_rev_skill), "{}", bad_rev_skill.err);

    for bad in [
        "cp a.txt ~root/.zshrc".to_string(),
        "echo x > ~root/.pr-watch/pr-watch.db".to_string(),
        format!("cat {ro}*/*"),
        format!("git diff -- {ro}*/*"),
        format!("rm -rf {job}*"),
        format!("rm -rf {pad}*"),
        format!("rm -rf {work}/target*"),
        "sed -i p 'w /etc/out' a.txt".to_string(),
        "sed -i p 'w out' a.txt".to_string(),
        "sed -i p 'r /etc/passwd' a.txt".to_string(),
        "sed -i 's/a/b/' 'w out' a.txt".to_string(),
        "sed -i -e 's/a/b/' a.txt".to_string(),
        "sed -e 's/a/b/' -i a.txt".to_string(),
        "git -C .git diff --output=config".to_string(),
        "git -C .git/hooks diff --output=pre-push".to_string(),
        "git -C .claude diff --output=settings.json".to_string(),
        format!("git -C {ro} diff --output=x"),
        format!("find -P {ro} -delete"),
        format!("find -L {ro} -delete"),
        format!("find -H {ro} -exec rm {{}} +"),
        format!("find -E {ro} -delete"),
        format!("find -d {ro} -delete"),
        format!("find -L -maxdepth 2 {ro} -delete"),
        "find .git/hooks -execdir tee pre-push \\;".to_string(),
        "find .claude -execdir touch settings.json \\;".to_string(),
        format!("find {ro} -execdir touch x \\;"),
        "find . -execdir tee pre-push \\;".to_string(),
        "find . -execdir touch settings.json \\;".to_string(),
        "find . -execdir cargo test \\;".to_string(),
        "find .git/hooks -okdir tee pre-push \\;".to_string(),
        format!("find {target_sub} src -exec rm ./{{}} \\;"),
        format!("find {target_sub} src -exec rm {{}} +"),
        format!("find {target}* -exec rm ./{{}} \\;"),
        format!("find {target}/a {target}/b -exec rm ./{{}} ';'"),
        format!("find -L {ro} -name '*.rs'"),
        "cp settings.json .claude".to_string(),
        "cp settings.json .claude/".to_string(),
        format!("mv {pad}/settings.json .claude"),
        "cp -r hooks .claude".to_string(),
        "cp -RP hooks .claude".to_string(),
        "cp hooks.json .agents".to_string(),
        "cp plugin.json .claude-plugin".to_string(),
        "cp plugin.json .antigravity-plugin".to_string(),
        format!("cp {pad}/* .claude"),
        format!("cp -r {pad}/dir .claude"),
        format!("cp -RP {pad}/dir .claude"),
        format!("cp -r {pad}/.claude ."),
        format!("cp -RP {pad}/.claude ."),
    ] {
        let out = bash_sess(&s, &build, &work, &bad);
        assert!(
            refused(&out),
            "build must refuse '{bad}': code={}",
            out.code
        );
    }

    for bad_rev in [
        format!("find -P {ro} -delete"),
        format!("find -H {ro} -exec rm {{}} +"),
        format!("find -L -maxdepth 2 {ro} -delete"),
        format!("rm -rf {job}*"),
    ] {
        let out = bash_sess(&s, &review, &job, &bad_rev);
        assert!(
            refused(&out),
            "review must refuse '{bad_rev}': code={}",
            out.code
        );
    }
    let from_target = bash_sess(&s, &build, &target, &format!("find -P {ro} -delete"));
    assert!(refused(&from_target), "target cwd find -P <ro> must refuse");
}

#[test]
fn glob_traversal_segments_are_refused_for_reads_deletes_and_git_paths() {
    let (s, _) = world();
    let build = limits_full(&s, "build");
    let review = limits_full(&s, "review");
    let work = bash_path(&s.work_dir().to_string_lossy());
    let job = bash_path(&s.job_dir().to_string_lossy());
    let target = bash_path(&s.target_dir().to_string_lossy());
    let pad =
        bash_path(&World::scratchpad_for(Cli::Claude, &s.work_dir(), "sess-1").to_string_lossy());
    let _ = std::fs::create_dir_all(&pad);

    for bad in [
        "cat .[.]/tokens".to_string(),
        "cat .?/secret".to_string(),
        "cat .*/tokens".to_string(),
        "cat [.][.]/tokens".to_string(),
        "cat ?./tokens".to_string(),
        "cat a*/.[.]/tokens".to_string(),
        "cat '.'[.]/tokens".to_string(),
        "echo .[.]/tokens".to_string(),
        "rm -rf .[.]/outside".to_string(),
        format!("rm -rf {target}/.[.]/outside"),
        format!("rm -rf {pad}/.?/outside"),
        "git diff -- .[.]/tokens".to_string(),
        "git diff -- .?/tokens".to_string(),
        "git log -- .[.]/tokens".to_string(),
        r"cat s*c/.[\].]/.[\].]/.[\].]/secret".to_string(),
        r"cat s*c/.[\!-.]/.[\!-.]/.[\!-.]/secret".to_string(),
        "cat .[']'.]/secret".to_string(),
        "cat .['!'-'.']/secret".to_string(),
        "cat '..'/foo*".to_string(),
        r"rm -rf .[\].]/outside".to_string(),
        r"git diff -- s*c/.[\!-.]/secret".to_string(),
        r"find s*c/.[\].] -name x -exec cat {} ';'".to_string(),
        "grep --regexp='..'/foo* a.txt".to_string(),
        "grep -e'..'/foo* a.txt".to_string(),
    ] {
        let out = bash_sess(&s, &build, &work, &bad);
        assert!(
            refused(&out),
            "build must refuse glob traversal '{bad}': code={}",
            out.code
        );
    }

    for bad in [
        "cat .[.]/tokens",
        "cat .?/secret",
        "git diff -- .[.]/tokens",
        r"cat s*c/.[\].]/.[\].]/.[\].]/secret",
        r"cat s*c/.[\!-.]/.[\!-.]/.[\!-.]/secret",
        "cat .[']'.]/secret",
    ] {
        let out = bash_sess(&s, &review, &job, bad);
        assert!(
            refused(&out),
            "review must refuse glob traversal '{bad}': code={}",
            out.code
        );
    }

    for ok in [
        "cat src/*.rs".to_string(),
        format!("rm -rf {target}/tmp/*"),
        format!("rm -rf {pad}/*"),
        "git diff -- src/*.rs".to_string(),
        "grep '.[.]' a.txt".to_string(),
        "cat '.*'/foo*".to_string(),
        r#"cat ".*"/foo*"#.to_string(),
        "git diff -- '.*'/foo*".to_string(),
        "grep --regexp='.*/foo*' a.txt".to_string(),
    ] {
        let out = bash_sess(&s, &build, &work, &ok);
        assert_eq!(out.code, 0, "harmless glob '{ok}': {}", out.err);
    }
}

#[test]
fn find_exec_refuses_writes_deletes_and_sensitive_descendants() {
    let (s, _) = world();
    let build = limits_full(&s, "build");
    let work = bash_path(&s.work_dir().to_string_lossy());
    let target = bash_path(&s.target_dir().to_string_lossy());
    let pad =
        bash_path(&World::scratchpad_for(Cli::Claude, &s.work_dir(), "sess-1").to_string_lossy());
    let _ = std::fs::create_dir_all(&pad);

    for bad in [
        "find . -exec rm {} +".to_string(),
        format!("find {pad} -exec rm {{}} +"),
        format!("find {target}/a -exec rm ./{{}} ';'"),
        "find . -ok rm {} ';'".to_string(),
        "find . -exec cp a.txt {} ';'".to_string(),
        "find . -execdir cp a.txt {} ';'".to_string(),
        "find . -exec tee {} ';'".to_string(),
        "find . -exec tee out.txt ';'".to_string(),
        "find . -execdir tee config ';'".to_string(),
        "find . -execdir tee settings.json ';'".to_string(),
        "find . -execdir tee hooks.json ';'".to_string(),
        "find . -execdir tee .mcp.json ';'".to_string(),
        "find . -execdir tee plugin.json ';'".to_string(),
        "find . -exec sed -i 's/a/b/' {} +".to_string(),
        "find . -execdir sed -i 's/a/b/' {} +".to_string(),
        "find . -okdir sed -i 's/a/b/' {} ';'".to_string(),
        "find . -exec sort -o {} a.txt ';'".to_string(),
        "find . -exec git diff --output={} ';'".to_string(),
        "find . -exec git add {} ';'".to_string(),
        "find . -exec cargo test ';'".to_string(),
        "find . -exec touch .git/config ';'".to_string(),
        "find . -exec touch .claude/settings.json ';'".to_string(),
        "find . -exec touch .agents/hooks.json ';'".to_string(),
        "find . -exec touch .mcp.json ';'".to_string(),
    ] {
        let out = bash_sess(&s, &build, &work, &bad);
        assert!(
            refused(&out),
            "find -exec must refuse '{bad}': code={}",
            out.code
        );
    }

    for ok in [
        "find . -exec grep -l x {} +",
        "find . -execdir grep -l needle {} +",
        "find . -execdir git status ';'",
    ] {
        let out = bash_sess(&s, &build, &work, ok);
        assert_eq!(out.code, 0, "find -exec read ok '{ok}': {}", out.err);
    }
}

#[test]
fn symlink_following_flags_and_recursive_dereferencing_are_refused() {
    let (s, _) = world();
    let build = limits_full(&s, "build");
    let work = bash_path(&s.work_dir().to_string_lossy());

    for bad in [
        "rg -L needle",
        "rg --follow needle",
        "rg -nL needle",
        "grep -R needle .",
        "grep -Rn needle .",
        "find -L . -name '*.rs'",
        "cp -L a.txt b.txt",
        "cp -r src/a target/b",
        "cp -R src/a target/b",
        "cp --recursive src/a target/b",
        "cp -Pr src/a target/b",
        "diff -r a b",
        "diff -ru a b",
        "diff --recursive a b",
        "file -L a.txt",
        "file --dereference a.txt",
        "tree -l",
    ] {
        let out = bash_sess(&s, &build, &work, bad);
        assert!(
            refused(&out),
            "must refuse symlink flag '{bad}': code={}",
            out.code
        );
    }

    for ok in [
        "rg needle",
        "grep -r needle .",
        "find -P . -name '*.rs'",
        "cp -P a.txt b.txt",
        "cp -RP src/a target/b",
        "cp -a src/a target/b",
        "diff -r --no-dereference a b",
        "diff -u a.txt b.txt",
        "file -h a.txt",
        "tree",
    ] {
        let out = bash_sess(&s, &build, &work, ok);
        assert_eq!(out.code, 0, "non-dereferencing ok '{ok}': {}", out.err);
    }
}

#[test]
fn kustomize_is_refused_in_review_sessions_and_stays_allowed_in_plan_and_build() {
    let (s, _) = world();
    let review = limits_full(&s, "review");
    let plan = limits_full(&s, "plan");
    let build = limits_full(&s, "build");
    let job = bash_path(&s.job_dir().to_string_lossy());
    let work = bash_path(&s.work_dir().to_string_lossy());

    for bad in [
        "kustomize build",
        "kustomize build .",
        "kustomize build overlays/x",
        "kubectl kustomize",
        "kubectl kustomize .",
        "kubectl kustomize overlays/x",
    ] {
        let out = bash_sess(&s, &review, &job, bad);
        assert!(
            refused(&out),
            "review must refuse '{bad}': code={}",
            out.code
        );
    }

    let ctx = bash_sess(&s, &review, &job, "kubectl config current-context");
    assert_eq!(ctx.code, 0, "review kubectl context: {}", ctx.err);

    for (kind, lim) in [("plan", &plan), ("build", &build)] {
        for ok in ["kustomize build .", "kubectl kustomize ."] {
            let out = bash_sess(&s, lim, &work, ok);
            assert_eq!(out.code, 0, "{kind} '{ok}': {}", out.err);
        }
    }
}
