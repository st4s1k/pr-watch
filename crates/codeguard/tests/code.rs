mod planted {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNT: AtomicUsize = AtomicUsize::new(0);

    pub(crate) struct Planted {
        root: PathBuf,
    }

    impl Planted {
        pub(crate) fn plain() -> Self {
            let root = std::env::temp_dir().join(format!(
                "prw-planted-{}-{}",
                std::process::id(),
                COUNT.fetch_add(1, Ordering::SeqCst)
            ));
            drop(fs::remove_dir_all(&root));
            fs::create_dir_all(&root).expect("the planted folder");
            Planted { root }
        }

        pub(crate) fn new() -> Self {
            let planted = Self::plain();
            planted.git(&["init", "-q", "-b", "main"]);
            planted
        }

        pub(crate) fn root(&self) -> &Path {
            &self.root
        }

        pub(crate) fn write(&self, path: &str, text: &str) {
            let file = self.root.join(path);
            fs::create_dir_all(file.parent().expect("a parent")).expect("a planted folder");
            fs::write(file, text).expect("a planted file");
        }

        pub(crate) fn git(&self, args: &[&str]) -> String {
            let out = Command::new("git")
                .arg("-C")
                .arg(&self.root)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args([
                    "-c",
                    "commit.gpgsign=false",
                    "-c",
                    "core.hooksPath=/dev/null",
                ])
                .args(args)
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_INDEX_FILE")
                .output()
                .expect("git runs");
            assert!(
                out.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }

        pub(crate) fn commit(&self, what: &str) -> String {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", what]);
            self.git(&["rev-parse", "HEAD"])
        }

        pub(crate) fn main_is(&self, sha: &str) {
            self.git(&["update-ref", "refs/remotes/origin/main", sha]);
        }
    }

    impl Drop for Planted {
        fn drop(&mut self) {
            drop(fs::remove_dir_all(&self.root));
        }
    }
}

mod shape_base {
    use super::code_shape::{key_of, off_line};
    use std::collections::BTreeMap;
    use std::fmt::Write as _;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    pub(crate) type Keyed = (String, String, String);

    pub(crate) const BASE_ENV: &str = "PRW_SHAPE_BASE";

    pub(crate) struct Cell {
        pub count: usize,
        pub places: Vec<String>,
    }

    pub(crate) type Table = BTreeMap<String, BTreeMap<&'static str, Cell>>;

    pub(crate) struct Judged {
        pub red: Vec<String>,
        pub note: String,
    }

    impl Judged {
        fn said(note: String) -> Self {
            Judged { red: vec![], note }
        }

        fn red(line: String) -> Self {
            Judged {
                note: line.clone(),
                red: vec![line],
            }
        }
    }

    struct Blob {
        key: String,
        path: String,
        sha: String,
    }

    pub(crate) struct Repo {
        root: PathBuf,
    }

    impl Repo {
        pub(crate) fn here() -> Self {
            Self::at(&super::code_shape::root())
        }

        pub(crate) fn at(root: &Path) -> Self {
            Repo {
                root: root.to_path_buf(),
            }
        }

        pub(crate) fn handed() -> Option<String> {
            std::env::var(BASE_ENV).ok()
        }

        fn command(&self, args: &[&str]) -> Command {
            let mut git = Command::new("git");
            git.arg("-C")
                .arg(&self.root)
                .args(args)
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_INDEX_FILE");
            git
        }

        fn git(&self, args: &[&str]) -> Option<Vec<u8>> {
            let out = self.command(args).output().ok()?;
            out.status.success().then_some(out.stdout)
        }

        fn listed(&self) -> Vec<String> {
            if let Some(listed) = self.git(&["ls-files", "-z"]) {
                return String::from_utf8(listed)
                    .unwrap()
                    .split('\0')
                    .filter(|path| !path.is_empty())
                    .map(String::from)
                    .collect();
            }
            assert!(
                self.git(&["rev-parse", "--git-dir"]).is_none(),
                "git ls-files failed"
            );
            walk_files(&self.root)
        }

        pub(crate) fn tracked(&self) -> Vec<String> {
            self.listed()
                .into_iter()
                .filter(|path| self.root.join(path).is_file())
                .collect()
        }

        fn working(&self, pick: &impl Fn(&str) -> Option<String>) -> Vec<Keyed> {
            self.listed()
                .into_iter()
                .filter_map(|path| {
                    let key = pick(&path)?;
                    let text = std::fs::read_to_string(self.root.join(&path)).ok()?;
                    Some((key, path, text))
                })
                .collect()
        }

        fn merge_base(&self) -> Option<String> {
            let out = self.git(&["merge-base", "HEAD", "origin/main"])?;
            let sha = String::from_utf8(out).ok()?.trim().to_string();
            (!sha.is_empty()).then_some(sha)
        }

        fn readable(&self, sha: &str) -> bool {
            self.git(&["cat-file", "-e", &format!("{sha}^{{commit}}")])
                .is_some()
        }

        fn counted_changes(
            &self,
            base: &str,
            pick: &impl Fn(&str) -> Option<String>,
        ) -> Option<usize> {
            let diff = self.git(&["diff", "--name-only", "--no-renames", "-z", base])?;
            let diff = String::from_utf8(diff).ok()?;
            Some(diff.split('\0').filter(|path| pick(path).is_some()).count())
        }

        fn blobs(&self, base: &str, pick: &impl Fn(&str) -> Option<String>) -> Option<Vec<Blob>> {
            let tree = String::from_utf8(self.git(&["ls-tree", "-r", "-z", base])?).ok()?;
            let mut found = Vec::new();
            for entry in tree.split('\0').filter(|entry| !entry.is_empty()) {
                let (meta, path) = entry.split_once('\t')?;
                if let Some(key) = pick(path) {
                    let sha = meta.split(' ').nth(2)?.to_string();
                    found.push(Blob {
                        key,
                        path: path.to_string(),
                        sha,
                    });
                }
            }
            Some(found)
        }

        fn at_base(
            &self,
            base: &str,
            pick: &impl Fn(&str) -> Option<String>,
        ) -> Option<Vec<Keyed>> {
            let blobs = self.blobs(base, pick)?;
            let mut child = self
                .command(&["cat-file", "--batch"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .ok()?;
            let mut stdin = child.stdin.take()?;
            let mut stdout = BufReader::new(child.stdout.take()?);
            let wanted = blobs.iter().fold(String::new(), |mut out, blob| {
                let _ = writeln!(out, "{}", blob.sha);
                out
            });
            let files = std::thread::scope(|scope| {
                scope.spawn(move || stdin.write_all(wanted.as_bytes()));
                let mut files = Vec::new();
                for blob in blobs {
                    let mut head = String::new();
                    stdout.read_line(&mut head).ok()?;
                    let size: usize = head.split(' ').nth(2)?.trim().parse().ok()?;
                    let mut body = vec![0; size + 1];
                    stdout.read_exact(&mut body).ok()?;
                    body.truncate(size);
                    if let Ok(text) = String::from_utf8(body) {
                        files.push((blob.key, blob.path, text));
                    }
                }
                Some(files)
            });
            child.wait().ok()?;
            files
        }

        pub(crate) fn judge(
            &self,
            handed: Option<&str>,
            count: impl Fn(&[Keyed]) -> Table,
        ) -> Judged {
            self.judge_with(handed, key_of, count)
        }

        pub(crate) fn judge_with(
            &self,
            handed: Option<&str>,
            pick: impl Fn(&str) -> Option<String>,
            count: impl Fn(&[Keyed]) -> Table,
        ) -> Judged {
            let base = match handed {
                Some(sha) if self.readable(sha) => sha.to_string(),
                Some(sha) => {
                    return Judged::red(format!(
                        "the base `{sha}` handed over in {BASE_ENV} is not readable here: nothing was compared"
                    ))
                }
                None => match self.merge_base() {
                    Some(sha) => sha,
                    None => {
                        return Judged::said(
                            "no main to compare with in this copy: the guard did not compare"
                                .into(),
                        )
                    }
                },
            };
            match self.counted_changes(&base, &pick) {
                None => Judged::red(format!("git could not compare the files with {base}")),
                Some(0) => Judged::said(format!("no counted file differs from base {base}")),
                Some(_) => self.compared(&base, &pick, &count),
            }
        }

        fn compared(
            &self,
            base: &str,
            pick: &impl Fn(&str) -> Option<String>,
            count: &impl Fn(&[Keyed]) -> Table,
        ) -> Judged {
            let now = count(&self.working(pick));
            match self.at_base(base, pick).map(|files| count(&files)) {
                None => Judged::red(format!("the files of base {base} could not be read")),
                Some(was) => Judged {
                    red: rises(&now, &was),
                    note: format!("compared with base {base}"),
                },
            }
        }
    }

    fn walk_files(root: &Path) -> Vec<String> {
        let mut found = Vec::new();
        walk_dir(root, root, &mut found);
        found.sort();
        found
    }

    fn walk_dir(root: &Path, dir: &Path, found: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if name == ".git" || name == "target" {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                walk_dir(root, &path, found);
            } else if kind.is_file() || kind.is_symlink() {
                if let Ok(rel) = path.strip_prefix(root) {
                    found.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }

    fn rises(now: &Table, was: &Table) -> Vec<String> {
        let mut lines = Vec::new();
        for (key, row) in now {
            for (what, cell) in row {
                let before = was
                    .get(key)
                    .and_then(|base| base.get(what))
                    .map_or(0, |base| base.count);
                lines.extend(off_line(key, what, cell.count, before, &cell.places));
            }
        }
        lines
    }

    mod planted_repo {
        use super::super::code_shape::{table, Memo};
        use super::super::planted::Planted;
        use super::{Judged, Repo};
        use std::fmt::Write as _;

        fn long_fn(name: &str, lines: usize) -> String {
            let mut out = format!("fn {name}() {{\n");
            for i in 0..lines.saturating_sub(2) {
                let _ = writeln!(out, "    let {name}_{i} = {i};");
            }
            out.push_str("}\n");
            out
        }

        fn file_with(extra: &str) -> String {
            format!("pub struct A;\n{extra}")
        }

        fn based(body: &str) -> (Planted, String) {
            let planted = Planted::new();
            planted.write("crates/x/src/a.rs", body);
            let base = planted.commit("base");
            planted.main_is(&base);
            (planted, base)
        }

        fn judged(planted: &Planted, handed: Option<&str>) -> Judged {
            let memo = Memo::default();
            Repo::at(planted.root()).judge(handed, |files| table(files, &memo))
        }

        #[test]
        fn a_shorter_long_function_is_green_and_no_file_is_edited() {
            let (planted, base) = based(&file_with(&long_fn("long_one", 130)));
            planted.write("crates/x/src/a.rs", &file_with(&long_fn("long_one", 120)));
            planted.commit("shorter");
            let found = judged(&planted, None);
            assert!(found.red.is_empty(), "{:?}", found.red);
            assert!(found.note.contains(&base), "{}", found.note);
            assert_eq!(
                planted.git(&["diff", "--name-only", &base, "HEAD"]),
                "crates/x/src/a.rs"
            );
        }

        #[test]
        fn one_line_more_in_a_long_function_is_red_with_crate_count_and_place() {
            let (planted, _) = based(&file_with(&long_fn("long_one", 130)));
            planted.write("crates/x/src/a.rs", &file_with(&long_fn("long_one", 131)));
            planted.commit("longer");
            let found = judged(&planted, None);
            assert_eq!(found.red.len(), 1, "{:?}", found.red);
            assert!(
                found.red[0].contains("`x` has 31 `long_lines`, base 30"),
                "{}",
                found.red[0]
            );
            assert!(found.red[0].contains("crates/x/src/a.rs:2 long_one"));
        }

        #[test]
        fn an_equal_count_is_green() {
            let (planted, _) = based(&file_with(&long_fn("long_one", 130)));
            planted.write("crates/x/src/a.rs", &file_with(&long_fn("long_two", 130)));
            planted.commit("renamed");
            let found = judged(&planted, None);
            assert!(found.red.is_empty(), "{:?}", found.red);
            assert!(
                found.note.starts_with("compared with base"),
                "{}",
                found.note
            );
        }

        #[test]
        fn a_new_crate_with_a_stray_is_red_against_a_base_of_zero() {
            let (planted, _) = based(&file_with(""));
            planted.write(
                "crates/y/src/b.rs",
                "pub struct Thing;\nfn a(state_dir: &Path) {}\n",
            );
            planted.commit("new crate");
            let found = judged(&planted, None);
            assert!(
                found
                    .red
                    .iter()
                    .any(|line| line.contains("`y` has 1 `context_first`, base 0")),
                "{:?}",
                found.red
            );
        }

        #[test]
        fn no_base_is_green_and_said() {
            let planted = Planted::new();
            planted.write("crates/x/src/a.rs", &file_with(&long_fn("long_one", 130)));
            planted.commit("only");
            let found = judged(&planted, None);
            assert!(found.red.is_empty(), "{:?}", found.red);
            assert!(found.note.contains("did not compare"), "{}", found.note);
        }

        #[test]
        fn a_base_handed_over_but_not_readable_is_red() {
            let (planted, _) = based(&file_with(""));
            for sha in ["1234567890123456789012345678901234567890", ""] {
                let found = judged(&planted, Some(sha));
                assert_eq!(found.red.len(), 1, "{sha:?}");
                assert!(found.red[0].contains("not readable"), "{}", found.red[0]);
            }
        }

        #[test]
        fn an_uncommitted_rise_is_red() {
            let (planted, base) = based(&file_with(&long_fn("long_one", 130)));
            planted.write("crates/x/src/a.rs", &file_with(&long_fn("long_one", 131)));
            let found = judged(&planted, Some(&base));
            assert_eq!(found.red.len(), 1, "{:?}", found.red);
            assert!(found.red[0].contains("`x` has 31 `long_lines`, base 30"));
        }

        #[test]
        fn a_layout_count_that_rises_is_red() {
            let (planted, _) = based(&file_with(""));
            planted.write(
                "crates/x/src/a.rs",
                &file_with("#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n"),
            );
            planted.commit("inline tests");
            let found = judged(&planted, None);
            assert!(
                found
                    .red
                    .iter()
                    .any(|line| line.contains("`x` has 1 `inline_tests`, base 0")),
                "{:?}",
                found.red
            );
        }

        #[test]
        fn two_branches_that_each_shorten_a_long_function_merge_without_a_clash_and_main_is_green()
        {
            let both = |first: usize, second: usize| {
                file_with(&format!(
                    "{}\nfn gap_a() {{}}\nfn gap_b() {{}}\nfn gap_c() {{}}\nfn gap_d() {{}}\n{}",
                    long_fn("first", first),
                    long_fn("second", second)
                ))
            };
            let (planted, base) = based(&both(130, 140));
            planted.git(&["checkout", "-q", "-b", "one"]);
            planted.write("crates/x/src/a.rs", &both(120, 140));
            planted.commit("one");
            planted.git(&["checkout", "-q", "main"]);
            planted.git(&["checkout", "-q", "-b", "two"]);
            planted.write("crates/x/src/a.rs", &both(130, 125));
            planted.commit("two");
            planted.git(&["checkout", "-q", "main"]);
            planted.git(&["merge", "-q", "--no-edit", "one"]);
            planted.git(&["merge", "-q", "--no-edit", "two"]);
            let merged = planted.git(&["rev-parse", "HEAD"]);
            let found = judged(&planted, Some(&base));
            assert!(found.red.is_empty(), "{:?}", found.red);
            assert!(
                found.note.starts_with("compared with base"),
                "{}",
                found.note
            );
            planted.main_is(&merged);
            let itself = judged(&planted, None);
            assert!(itself.red.is_empty(), "{:?}", itself.red);
            assert!(
                itself.note.contains("no counted file differs"),
                "{}",
                itself.note
            );
        }

        fn n_lines(count: usize) -> String {
            let mut out = String::from("pub struct A;\n");
            for _ in 1..count {
                out.push('\n');
            }
            out
        }

        #[test]
        fn big_file_over_800_is_counted_800_is_not() {
            let memo = Memo::default();
            let (key, path) = ("x", "crates/x/src/a.rs");
            let at_limit = vec![(key.to_string(), path.to_string(), n_lines(800))];
            let t800 = table(&at_limit, &memo);
            let count800 = t800
                .get(key)
                .and_then(|row| row.get("big_files"))
                .map_or(0, |cell| cell.count);
            assert_eq!(count800, 0, "{key} at 800 lines");

            let over_limit = vec![(key.to_string(), path.to_string(), n_lines(801))];
            let t801 = table(&over_limit, &memo);
            let cell = t801
                .get(key)
                .and_then(|row| row.get("big_files"))
                .unwrap_or_else(|| panic!("{key} missing big_files at 801 lines"));
            assert_eq!(cell.count, 1, "{key} at 801 lines");
            assert!(
                cell.places
                    .iter()
                    .any(|p| p.contains(path) && p.contains("801")),
                "{:?}",
                cell.places
            );
        }

        #[test]
        fn one_more_big_file_than_base_is_red() {
            let (planted, _) = based(&n_lines(800));
            planted.write("crates/x/src/a.rs", &n_lines(801));
            planted.commit("over 800");
            let found = judged(&planted, None);
            assert!(
                found
                    .red
                    .iter()
                    .any(|line| line.contains("`x` has 1 `big_files`, base 0")),
                "{:?}",
                found.red
            );
        }

        #[test]
        fn one_unwrap_more_than_the_base_is_red_with_crate_count_and_place() {
            let (planted, _) = based(&file_with(""));
            planted.write(
                "crates/x/src/x.rs",
                "pub struct A;\nfn f() { a.unwrap(); }\n",
            );
            planted.commit("unwrap");
            let found = judged(&planted, None);
            assert_eq!(found.red.len(), 1, "{:?}", found.red);
            assert!(
                found.red[0].contains("`x` has 1 `unwraps`, base 0"),
                "{}",
                found.red[0]
            );
            assert!(found.red[0].contains("x.rs:2 unwrap"), "{}", found.red[0]);
        }

        #[test]
        fn one_swallowed_read_more_than_base_is_red_fewer_or_moved_is_green() {
            let (planted, _) = based(&file_with(
                "impl A { fn f(&self, conn: &Db) { let a = Keep::on(conn).notes(\"a\").unwrap_or_default(); } }\n",
            ));
            planted.write(
                "crates/x/src/a.rs",
                &file_with(
                    "impl A {\n    fn f(&self, conn: &Db) {\n        let a = Keep::on(conn).notes(\"a\").unwrap_or_default();\n        let b = Record::all(conn).unwrap_or_default();\n    }\n}\n",
                ),
            );
            planted.commit("plus one");
            let plus = judged(&planted, None);
            assert_eq!(plus.red.len(), 1, "{:?}", plus.red);
            assert!(
                plus.red[0].contains("`x` has 2 `swallowed_reads`, base 1"),
                "{}",
                plus.red[0]
            );
            assert!(
                plus.red[0].contains("crates/x/src/a.rs:4 swallowed read"),
                "{}",
                plus.red[0]
            );

            planted.write(
                "crates/x/src/a.rs",
                &file_with("impl A { fn f(&self, _conn: &Db) {} }\n"),
            );
            planted.commit("minus one");
            let minus = judged(&planted, None);
            assert!(minus.red.is_empty(), "{:?}", minus.red);

            planted.write(
                "crates/x/src/b.rs",
                "pub struct B;\nimpl B { fn g(&self, conn: &Db) { let a = Record::all(conn).unwrap_or_default(); } }\n",
            );
            planted.commit("moved");
            let moved = judged(&planted, None);
            assert!(moved.red.is_empty(), "{:?}", moved.red);
        }

        #[test]
        fn one_silent_drop_more_than_base_is_red_and_tests_are_allowed() {
            let (planted, _) = based(&file_with(
                "impl A { fn f(&self) { let _ = old(); } }\n#[cfg(test)]\nmod tests {\n    fn base_test() {}\n}\n",
            ));
            planted.write(
                "crates/x/src/a.rs",
                &file_with(
                    "impl A {\n    fn f(&self) {\n        let _ = old();\n        let _ = added();\n        work().ok();\n    }\n}\n#[cfg(test)]\nmod tests {\n    fn base_test() {}\n}\n",
                ),
            );
            planted.commit("plus drops");
            let plus = judged(&planted, None);
            assert!(
                plus.red
                    .iter()
                    .any(|line| line.contains("`x` has 3 `silent_drops`, base 1")
                        && line.contains("crates/x/src/a.rs:5 silent drop")
                        && line.contains("crates/x/src/a.rs:6 silent drop")),
                "{:?}",
                plus.red
            );

            planted.write(
                "crates/x/src/a.rs",
                &file_with(
                    "impl A { fn f(&self) { let _ = old(); } }\n#[cfg(test)]\nmod tests {\n    fn base_test() {\n        let _ = in_cfg_test();\n        in_cfg_test().ok();\n    }\n}\n",
                ),
            );
            planted.write(
                "crates/x/tests/integration.rs",
                "fn t() { let _ = a(); b().ok(); }\n",
            );
            planted.write(
                "crates/x/src/tests/helper.rs",
                "fn t() { let _ = a(); b().ok(); }\n",
            );
            planted.write(
                "crates/x/src/tests.rs",
                "fn t() { let _ = a(); b().ok(); }\n",
            );
            planted.write(
                "crates/testkit/src/helper.rs",
                "pub struct Helper;\nimpl Helper { fn t(&self) { let _ = a(); b().ok(); } }\n",
            );
            planted.write(
                "crates/testprograms/src/helper.rs",
                "pub struct Helper;\nimpl Helper { fn t(&self) { let _ = a(); b().ok(); } }\n",
            );
            planted.commit("allowed in tests");
            let tests_only = judged(&planted, None);
            assert!(tests_only.red.is_empty(), "{:?}", tests_only.red);

            planted.write(
                "crates/x/src/a.rs",
                &file_with("impl A { fn f(&self) {} }\n"),
            );
            planted.commit("fewer drops");
            let fewer = judged(&planted, None);
            assert!(fewer.red.is_empty(), "{:?}", fewer.red);

            planted.write(
                "crates/y/src/b.rs",
                "pub struct B;\nimpl B { fn g(&self) { let _x = fallible().ok(); } }\n",
            );
            planted.commit("new crate ok drop");
            let new_crate = judged(&planted, None);
            assert!(
                new_crate
                    .red
                    .iter()
                    .any(|line| line.contains("`y` has 1 `silent_drops`, base 0")
                        && line.contains("crates/y/src/b.rs:2 silent drop")),
                "{:?}",
                new_crate.red
            );
        }

        #[test]
        fn tracked_walks_an_exported_copy_without_git() {
            let planted = Planted::plain();
            planted.write("README.md", "hi\n");
            planted.write("crates/x/src/a.rs", "pub struct A;\n");
            planted.write("target/debug/out.rs", "pub struct B;\n");
            assert_eq!(
                Repo::at(planted.root()).tracked(),
                vec!["README.md", "crates/x/src/a.rs"]
            );
        }
    }
}

mod code_layout {
    use super::code_shape::code;
    use std::collections::BTreeMap;

    const LISTS: [&str; 3] = ["lib.rs", "main.rs", "mod.rs"];

    const TYPE_MACROS: [&str; 5] = ["states!", "events!", "worded!", "outcomes!", "text_id!"];

    fn is_ident(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_'
    }

    fn ident_at(b: &[u8], i: usize) -> &str {
        let end = (i..b.len()).find(|k| !is_ident(b[*k])).unwrap_or(b.len());
        std::str::from_utf8(&b[i..end]).unwrap_or("")
    }

    fn starts_word(b: &[u8], i: usize, word: &str) -> bool {
        b[i..].starts_with(word.as_bytes())
            && (i == 0 || !is_ident(b[i - 1]))
            && b.get(i + word.len()).is_some_and(u8::is_ascii_whitespace)
    }

    fn skip_space(b: &[u8], mut i: usize) -> usize {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        i
    }

    fn impl_target(header: &str) -> &str {
        let mut rest = header
            .trim_start()
            .strip_prefix("impl")
            .unwrap_or("")
            .trim_start();
        if rest.starts_with('<') {
            let mut depth = 0;
            for (at, byte) in rest.bytes().enumerate() {
                match byte {
                    b'<' => depth += 1,
                    b'>' if at > 0 && rest.as_bytes()[at - 1] != b'-' => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    rest = rest[at + 1..].trim_start();
                    break;
                }
            }
        }
        let target = rest
            .find(" for ")
            .map_or(rest, |at| rest[at + 5..].trim_start());
        let target = target.trim_start_matches('&').trim_start();
        let target = target.strip_prefix("dyn ").unwrap_or(target);
        let path = target.split(['<', ' ', '\n', '{']).next().unwrap_or("");
        path.rsplit("::").next().unwrap_or("")
    }

    #[derive(Default, Clone)]
    pub(crate) struct Declared {
        pub types: Vec<String>,
        pub impls: Vec<(String, usize)>,
        pub thin: bool,
        pub inline_tests: bool,
    }

    fn has_inline_tests(text: &str) -> bool {
        let mut after_test_cfg = false;
        for line in text.lines() {
            if line.starts_with("#[cfg(") && line.contains("test") {
                after_test_cfg = true;
            } else if !line.starts_with("#[") {
                let item = line.strip_prefix("pub").map_or(line, |rest| {
                    let rest = rest.trim_start();
                    rest.strip_prefix('(')
                        .and_then(|inner| inner.split_once(')'))
                        .map_or(rest, |(_, after)| after.trim_start())
                });
                if after_test_cfg && item.starts_with("mod ") && line.trim_end().ends_with('{') {
                    return true;
                }
                after_test_cfg = false;
            }
        }
        false
    }

    pub(crate) fn declared(text: &str) -> Declared {
        declared_in(text, &code(text))
    }

    pub(crate) fn declared_in(text: &str, code: &str) -> Declared {
        let b = code.as_bytes();
        let (mut found, mut depth, mut line) = (Declared::default(), 0usize, 1);
        for i in 0..b.len() {
            match b[i] {
                b'\n' => line += 1,
                b'{' => depth += 1,
                b'}' => depth = depth.saturating_sub(1),
                _ if depth == 0 => {
                    for word in ["struct", "enum", "union", "trait"] {
                        if starts_word(b, i, word) {
                            let name = ident_at(b, skip_space(b, i + word.len()));
                            if !name.is_empty() {
                                found.types.push(name.to_string());
                            }
                        }
                    }
                    if starts_word(b, i, "macro_rules!") {
                        let name = ident_at(b, skip_space(b, i + "macro_rules!".len()));
                        if TYPE_MACROS
                            .iter()
                            .any(|word| word.strip_suffix('!') == Some(name))
                        {
                            found.types.push(name.to_string());
                        }
                    }
                    for word in TYPE_MACROS {
                        if b[i..].starts_with(word.as_bytes()) && (i == 0 || !is_ident(b[i - 1])) {
                            let open = skip_space(b, i + word.len());
                            if matches!(b.get(open), Some(b'{' | b'(')) {
                                let name = ident_at(b, skip_space(b, open + 1));
                                if !name.is_empty() {
                                    found.types.push(name.to_string());
                                }
                            }
                        }
                    }
                    if starts_impl(b, i) {
                        let end = (i..b.len()).find(|k| b[*k] == b'{').unwrap_or(b.len());
                        let target = impl_target(&code[i..end]);
                        if !target.is_empty() {
                            found.impls.push((target.to_string(), line));
                        }
                    }
                }
                _ => {}
            }
        }
        found.thin = is_thin(code);
        found.inline_tests = has_inline_tests(text);
        found
    }

    fn is_thin(code: &str) -> bool {
        let b = code.as_bytes();
        let (mut bare, mut i) = (Vec::new(), 0);
        while i < b.len() {
            let bracket = skip_space(b, i + 1 + usize::from(b.get(i + 1) == Some(&b'!')));
            if b[i] == b'#' && b.get(bracket) == Some(&b'[') {
                i = bracket;
                let mut depth = 0;
                while i < b.len() {
                    match b[i] {
                        b'[' => depth += 1,
                        b']' => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                    if depth == 0 {
                        break;
                    }
                }
                continue;
            }
            bare.push(b[i]);
            i += 1;
        }
        String::from_utf8_lossy(&bare).split(';').all(|item| {
            let item = item.trim();
            let item = item.strip_prefix("pub").map_or(item, |rest| {
                let rest = rest.trim_start();
                rest.strip_prefix('(')
                    .and_then(|inner| inner.split_once(')'))
                    .map_or(rest, |(_, after)| after.trim_start())
            });
            item.is_empty() || item.starts_with("use ") || item.starts_with("mod ")
        })
    }

    fn starts_impl(b: &[u8], i: usize) -> bool {
        let word = starts_word(b, i, "impl")
            || (b[i..].starts_with(b"impl<") && (i == 0 || !is_ident(b[i - 1])));
        let before = b[..i].iter().rev().find(|byte| !byte.is_ascii_whitespace());
        word && matches!(before, None | Some(b'}' | b';' | b']'))
    }

    #[derive(Default)]
    pub(crate) struct Layout {
        pub files_without_type: Vec<String>,
        pub fat_libs: Vec<String>,
        pub impls_outside_type_file: Vec<String>,
        pub inline_tests: Vec<String>,
    }

    pub(crate) fn layout_of(files: &[(String, Declared)]) -> Layout {
        let mut homes: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (path, one) in files {
            for name in &one.types {
                homes.entry(name).or_default().push(path);
            }
        }
        let mut layout = Layout::default();
        for (path, one) in files {
            let list = LISTS.iter().any(|name| path.ends_with(&format!("/{name}")))
                || path
                    .rsplit_once("/src/bin/")
                    .is_some_and(|(_, file)| !file.contains('/'));
            if one.types.is_empty() && !list {
                layout.files_without_type.push(path.clone());
            }
            if one.inline_tests {
                layout.inline_tests.push(path.clone());
            }
            if path.ends_with("/src/lib.rs") && !one.thin {
                layout.fat_libs.push(path.clone());
            }
            for (target, line) in &one.impls {
                if homes
                    .get(target.as_str())
                    .is_some_and(|at| !at.contains(&path.as_str()))
                {
                    layout
                        .impls_outside_type_file
                        .push(format!("{path}:{line} {target}"));
                }
            }
        }
        layout
    }

    #[test]
    fn a_planted_layout_is_counted() {
        let own = declared(
        "pub struct Card { a: u8 }\nstates!(Mood { Happy });\nevents!(\n    /// Words.\n    Say { A = \"a\" }\n);\nimpl Card { fn a(&self) {} }\nimpl<T> Show for Card<T> where T: Ord {}\nimpl<'a> Card<'a> {}\nimpl Show for &Card {}\nfn it() -> impl Iterator {}\nfn put(x: impl Into<String>) {}\n\
         mod inner { struct Hidden; impl Hidden {} }\n#[cfg(test)]\nmod t { struct Fake; }\n",
    );
        assert_eq!(own.types, vec!["Card", "Mood", "Say"]);
        assert_eq!(
            own.impls,
            vec![
                ("Card".to_string(), 7),
                ("Card".to_string(), 8),
                ("Card".to_string(), 9),
                ("Card".to_string(), 10)
            ]
        );
        let word = declared("crate::worded! {\n    /// A word.\n    Word { A = \"a\" }\n}\noutcomes!(Outcome { A = \"a\" });\n");
        assert_eq!(word.types, vec!["Word", "Outcome"]);
        let id = declared(
            "crate::textid::text_id!(Badge, BadBadge, \"is not a badge\");\nimpl Badge {}\n",
        );
        assert_eq!(id.types, vec!["Badge"]);
        let family = declared("macro_rules! text_id {\n    ($name:ident) => {\n        pub struct $name(String);\n    };\n}\n\npub(crate) use text_id;\n");
        assert_eq!(family.types, vec!["text_id"]);
        let stray = declared("macro_rules! helper {\n    () => {};\n}\n");
        assert!(
            stray.types.is_empty(),
            "a macro that writes no type is no type"
        );
        let files = vec![
            ("crates/x/src/card.rs".to_string(), own),
            (
                "crates/x/src/look.rs".to_string(),
                declared("impl Card { fn b(&self) {} }\nimpl Show for Vec<u8> {}\n"),
            ),
            ("crates/x/src/word.rs".to_string(), word),
            (
                "crates/x/src/bin/fake.rs".to_string(),
                declared("fn main() {}\n"),
            ),
            ("crates/x/src/lib.rs".to_string(), declared("mod card;\n")),
        ];
        assert!(
            layout_of(&files).fat_libs.is_empty(),
            "a short lib.rs is thin"
        );
        let found = layout_of(&files);
        assert_eq!(
            found.impls_outside_type_file,
            vec!["crates/x/src/look.rs:1 Card"]
        );
        assert_eq!(found.files_without_type, vec!["crates/x/src/look.rs"]);
        let tests: Vec<_> = [
            (
                "kept",
                "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n",
            ),
            (
                "moved",
                "#[cfg(test)]\n#[path = \"tests/moved.rs\"]\nmod tests;\n",
            ),
            ("sealed", "mod sealed {\n    pub struct Key;\n}\n"),
            (
                "public",
                "#[cfg(test)]\npub mod tests {\n    fn t() {}\n}\n",
            ),
            (
                "crate_wide",
                "#[cfg(all(test, unix))]\npub(crate) mod tests {\n}\n",
            ),
        ]
        .into_iter()
        .map(|(name, text)| (format!("crates/x/src/{name}.rs"), declared(text)))
        .collect();
        assert_eq!(
            layout_of(&tests).inline_tests,
            vec![
                "crates/x/src/kept.rs",
                "crates/x/src/public.rs",
                "crates/x/src/crate_wide.rs"
            ]
        );
        let long = vec![(
            "crates/x/src/lib.rs".to_string(),
            declared("#![deny(x)]\npub mod a;\npub use a::{b,\n c};\nfn f() {}\n"),
        )];
        assert_eq!(layout_of(&long).fat_libs, vec!["crates/x/src/lib.rs"]);
        let list = vec![(
            "crates/x/src/lib.rs".to_string(),
            declared(
                "#![deny(x)]\n#[cfg(unix)]\npub(crate) mod a;\npub use a::{b,\n c};\nuse d;\n",
            ),
        )];
        assert!(layout_of(&list).fat_libs.is_empty(), "a mod list is thin");
    }
}

mod code_shape {
    use super::code_growth::{extract_fns, Func};
    use super::code_layout::{declared_in, layout_of, Declared};
    use super::shape_base::{Cell, Keyed, Repo, Table};
    use std::collections::{BTreeMap, HashMap};
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    pub(crate) fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    pub(crate) fn tracked() -> Vec<String> {
        Repo::here().tracked()
    }

    pub(crate) fn key_of(path: &str) -> Option<String> {
        crate_of(path)
    }

    fn crate_of(path: &str) -> Option<String> {
        let parts: Vec<&str> = path.split('/').collect();
        let (["crates", "features", name, rest @ ..] | ["crates", name, rest @ ..]) =
            parts.as_slice()
        else {
            return None;
        };
        let in_src = rest.first() == Some(&"src")
            && std::path::Path::new(path)
                .extension()
                .is_some_and(|e| e == "rs");
        (in_src && !is_test_path(rest)).then(|| name.to_string())
    }

    pub(crate) fn crate_all_rust(path: &str) -> Option<String> {
        let parts: Vec<&str> = path.split('/').collect();
        let (["crates", "features", name, ..] | ["crates", name, ..]) = parts.as_slice() else {
            return None;
        };
        Path::new(path)
            .extension()
            .is_some_and(|e| e == "rs")
            .then(|| (*name).to_string())
    }

    pub(crate) fn is_test_crate(path: &str) -> bool {
        ["crates/testkit/", "crates/testprograms/"]
            .iter()
            .any(|folder| path.starts_with(folder))
    }

    pub(crate) fn is_test_path(parts: &[&str]) -> bool {
        parts
            .iter()
            .any(|part| *part == "tests" || *part == "tests.rs")
    }

    pub(crate) fn sources() -> Vec<(String, String, String)> {
        tracked()
            .into_iter()
            .filter_map(|path| {
                let key = crate_of(&path)?;
                let text = std::fs::read_to_string(root().join(&path)).ok()?;
                Some((key, path, text))
            })
            .collect()
    }

    const PARENT_READS: [(&str, usize); 12] = [
        ("crates/testkit/src/jirasearch.rs", 1),
        ("crates/features/tickets/src/auto.rs", 1),
        ("crates/features/tickets/src/children.rs", 1),
        ("crates/features/tickets/src/claims.rs", 2),
        ("crates/features/tickets/src/columns.rs", 1),
        ("crates/features/tickets/src/comments.rs", 1),
        ("crates/features/tickets/src/family.rs", 1),
        ("crates/features/tickets/src/mysession.rs", 2),
        ("crates/features/tickets/src/order.rs", 1),
        ("crates/features/tickets/src/others.rs", 1),
        ("crates/features/tickets/src/view.rs", 5),
        ("crates/features/tickets/src/work.rs", 2),
    ];

    #[test]
    fn no_new_raw_read_of_jiras_parent_outside_the_one_story_rule() {
        let needle = concat!("[\"parent\"]", "[\"key\"]");
        let found: BTreeMap<String, usize> = sources()
            .into_iter()
            .filter(|(_, path, _)| !path.ends_with("store/src/claimed.rs"))
            .map(|(_, path, text)| (path, text.matches(needle).count()))
            .filter(|(_, count)| *count > 0)
            .collect();
        let allowed: BTreeMap<String, usize> = PARENT_READS
            .iter()
            .map(|(path, count)| (path.to_string(), *count))
            .collect();
        for (path, count) in &found {
            assert!(
                allowed.get(path).is_some_and(|most| count <= most),
                "{path} reads a ticket's raw parent {count} time(s): the story is `claimed::story_in` \
                 (a Task under an epic has none); a read that is not the story is added to PARENT_READS with its reason"
            );
        }
    }

    pub(crate) fn keyed_sources(key: &str) -> Vec<(String, String, String)> {
        tracked()
            .into_iter()
            .filter(|path| key_of(path).is_some_and(|found| found == key))
            .filter_map(|path| {
                let text = std::fs::read_to_string(root().join(&path)).ok()?;
                Some((key.to_string(), path, text))
            })
            .collect()
    }

    fn blank(bytes: &mut [u8], from: usize, to: usize) {
        let end = to.min(bytes.len());
        for byte in &mut bytes[from..end] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    }

    pub(crate) fn is_ident(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_'
    }

    pub(crate) fn literal_end(c: &[u8], i: usize) -> Option<usize> {
        let n = c.len();
        let find = |from: usize, stop: &dyn Fn(usize) -> bool| (from..n).find(|k| stop(*k));
        match c[i] {
            b'/' if c.get(i + 1) == Some(&b'/') => Some(find(i, &|k| c[k] == b'\n').unwrap_or(n)),
            b'/' if c.get(i + 1) == Some(&b'*') => Some(
                find(i + 2, &|k| c[k] == b'*' && c.get(k + 1) == Some(&b'/')).map_or(n, |k| k + 2),
            ),
            b'r' if i == 0 || !is_ident(c[i - 1]) || c[i - 1] == b'b' => {
                let hashes = c[i + 1..].iter().take_while(|byte| **byte == b'#').count();
                if c.get(i + 1 + hashes) != Some(&b'"') {
                    return None;
                }
                let close = |k: usize| {
                    c[k] == b'"' && c[k + 1..].iter().take_while(|b| **b == b'#').count() >= hashes
                };
                Some(find(i + 2 + hashes, &close).map_or(n, |k| k + 1 + hashes))
            }
            b'"' => {
                let mut j = i + 1;
                while j < n && c[j] != b'"' {
                    j += if c[j] == b'\\' { 2 } else { 1 };
                }
                Some((j + 1).min(n))
            }
            b'\'' if c.get(i + 1) == Some(&b'\\') => {
                Some(find(i + 3, &|k| c[k] == b'\'').map_or(n, |k| k + 1))
            }
            b'\'' if c.get(i + 1).is_some_and(|b| *b >= 0x80) => {
                Some(find(i + 2, &|k| c[k] == b'\'').map_or(n, |k| k + 1))
            }
            b'\'' if c.get(i + 2) == Some(&b'\'') => Some(i + 3),
            _ => None,
        }
    }

    fn item_end(c: &[u8], from: usize) -> usize {
        let mut depth = 0;
        for (k, byte) in c.iter().enumerate().skip(from) {
            match byte {
                b';' if depth == 0 => return k + 1,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return k + 1;
                    }
                }
                _ => {}
            }
        }
        c.len()
    }

    pub(crate) fn blank_literals(text: &str) -> String {
        let mut bytes = text.as_bytes().to_vec();
        let source = bytes.clone();
        let mut i = 0;
        while i < source.len() {
            match literal_end(&source, i) {
                Some(end) => {
                    blank(&mut bytes, i, end);
                    i = end.max(i + 1);
                }
                None => i += 1,
            }
        }
        String::from_utf8(bytes).expect("blanking keeps whole characters")
    }

    pub(crate) fn code(text: &str) -> String {
        let mut bytes = blank_literals(text).into_bytes();
        let mut from = 0;
        while let Some(at) = find(&bytes, b"#[cfg(test)]", from) {
            let end = item_end(&bytes, at + 12);
            blank(&mut bytes, at, end);
            from = end;
        }
        String::from_utf8(bytes).expect("blanking keeps whole characters")
    }

    fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
        hay.get(from..)?
            .windows(needle.len())
            .position(|w| w == needle)
            .map(|k| k + from)
    }

    #[derive(Clone, Copy, PartialEq)]
    pub(crate) enum Block {
        Impl,
        Module,
        Other,
    }

    pub(crate) fn block_of(header: &str) -> Block {
        let first = header
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .find(|w| {
                matches!(
                    *w,
                    "fn" | "impl" | "trait" | "mod" | "struct" | "enum" | "union"
                )
            });
        match first {
            Some("impl" | "trait") => Block::Impl,
            Some("mod") => Block::Module,
            _ => Block::Other,
        }
    }

    const BIG_FILE_LINES: usize = 800;

    #[derive(Default)]
    pub(crate) struct Counts {
        pub context_first: Vec<String>,
        pub collection_aliases: Vec<String>,
        pub tuple_args: Vec<String>,
        pub string_errors: Vec<String>,
        pub files_without_type: Vec<String>,
        pub impls_outside_type_file: Vec<String>,
        pub fat_libs: Vec<String>,
        pub inline_tests: Vec<String>,
        pub allow_lines: Vec<String>,
        pub unwraps: Vec<String>,
        pub swallowed_reads: Vec<String>,
        pub silent_drops: Vec<String>,
        pub big_files: Vec<String>,
        pub long_lines: usize,
        pub long_places: Vec<String>,
        pub near_same_lines: usize,
        pub near_same_places: Vec<String>,
    }

    impl Counts {
        pub(crate) fn places(&self, what: &str) -> &[String] {
            match what {
                "context_first" => &self.context_first,
                "collection_aliases" => &self.collection_aliases,
                "files_without_type" => &self.files_without_type,
                "impls_outside_type_file" => &self.impls_outside_type_file,
                "fat_libs" => &self.fat_libs,
                "inline_tests" => &self.inline_tests,
                "string_errors" => &self.string_errors,
                "allow_lines" => &self.allow_lines,
                "unwraps" => &self.unwraps,
                "swallowed_reads" => &self.swallowed_reads,
                "silent_drops" => &self.silent_drops,
                "big_files" => &self.big_files,
                "long_lines" => &self.long_places,
                "near_same_lines" => &self.near_same_places,
                _ => &self.tuple_args,
            }
        }
    }

    pub(crate) fn starts_word(b: &[u8], i: usize, word: &str) -> bool {
        b[i..].starts_with(word.as_bytes())
            && (i == 0 || !is_ident(b[i - 1]))
            && b.get(i + word.len()).is_some_and(u8::is_ascii_whitespace)
    }

    pub(crate) fn skip_space(b: &[u8], mut i: usize) -> usize {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        i
    }

    pub(crate) fn ident_at(b: &[u8], i: usize) -> &str {
        let end = (i..b.len()).find(|k| !is_ident(b[*k])).unwrap_or(b.len());
        std::str::from_utf8(&b[i..end]).unwrap_or("")
    }

    pub(crate) fn parens(b: &[u8], open: usize) -> (&str, usize) {
        let mut depth = 0;
        for k in open..b.len() {
            match b[k] {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return (std::str::from_utf8(&b[open + 1..k]).unwrap_or(""), k + 1);
                    }
                }
                _ => {}
            }
        }
        ("", b.len())
    }

    pub(crate) fn top_level_split(text: &str, sep: u8) -> Vec<&str> {
        let b = text.as_bytes();
        let (mut depth, mut from, mut parts) = (0i32, 0, Vec::new());
        for k in 0..b.len() {
            match b[k] {
                b'(' | b'[' | b'{' | b'<' => depth += 1,
                b')' | b']' | b'}' => depth -= 1,
                b'>' if k > 0 && b[k - 1] != b'-' => depth -= 1,
                c if c == sep
                    && depth == 0
                    && !(sep == b':'
                        && (b.get(k + 1) == Some(&b':') || (k > 0 && b[k - 1] == b':'))) =>
                {
                    parts.push(&text[from..k]);
                    from = k + 1;
                }
                _ => {}
            }
        }
        parts.push(&text[from..]);
        parts
    }

    fn bare(text: &str) -> (bool, &str) {
        let mut rest = text.trim();
        let by_ref = rest.starts_with('&');
        rest = rest.trim_start_matches('&').trim_start();
        if rest.starts_with('\'') {
            rest = rest
                .split_once(char::is_whitespace)
                .map_or("", |(_, r)| r)
                .trim_start();
        }
        (by_ref, rest.strip_prefix("mut ").unwrap_or(rest).trim())
    }

    fn is_context(pattern: &str, ty: &str) -> bool {
        let (by_ref, name) = bare(ty);
        let last = name
            .split('<')
            .next()
            .unwrap_or("")
            .rsplit("::")
            .next()
            .unwrap_or("");
        match last {
            "Ctx" => true,
            "Db" | "Repo" | "Git" | "Jira" | "Card" | "StateDir" => by_ref,
            "Path" | "PathBuf" => bare(pattern).1 == "state_dir",
            _ => false,
        }
    }

    fn is_string_error(ret: &str) -> bool {
        let Some((head, args)) = ret.trim().trim_start_matches("->").split_once('<') else {
            return false;
        };
        let is_result = head.trim().rsplit("::").next() == Some("Result");
        let parts = top_level_split(args, b',');
        is_result
            && parts.len() == 2
            && parts[1]
                .trim()
                .strip_prefix("String")
                .is_some_and(|rest| rest.trim() == ">")
    }

    fn is_tuple(ty: &str) -> bool {
        let (_, rest) = bare(ty);
        rest.starts_with('(') && top_level_split(parens(rest.as_bytes(), 0).0, b',').len() > 1
    }

    fn has_word(text: &str, word: &str) -> bool {
        text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|w| w == word)
    }

    fn signature(code: &str, at: usize) -> Option<(&str, Vec<&str>, &str)> {
        let b = code.as_bytes();
        let start = skip_space(b, at + 2);
        let name = ident_at(b, start);
        if name.is_empty() {
            return None;
        }
        let mut k = skip_space(b, start + name.len());
        if b.get(k) == Some(&b'<') {
            let mut depth = 0;
            while k < b.len() {
                match b[k] {
                    b'<' => depth += 1,
                    b'>' if b[k - 1] != b'-' => depth -= 1,
                    _ => {}
                }
                k += 1;
                if depth == 0 {
                    break;
                }
            }
            k = skip_space(b, k);
        }
        if b.get(k) != Some(&b'(') {
            return None;
        }
        let (inner, after) = parens(b, k);
        let ret_end = code[after..]
            .find(['{', ';'])
            .map_or(code.len(), |e| after + e);
        Some((name, top_level_split(inner, b','), &code[after..ret_end]))
    }

    fn allow_lines(file: &str, code: &str) -> Vec<String> {
        code.lines()
            .enumerate()
            .filter(|(_, line)| {
                line.contains("#[allow(")
                    || line.contains("#![allow(")
                    || line.contains("#[expect(")
                    || line.contains("#![expect(")
            })
            .filter(|(_, line)| {
                !(super::unsafe_ratchet::is_audited(file)
                    && matches!(
                        line.trim(),
                        "#[allow(unsafe_code)]" | "#![allow(unsafe_code)]"
                    ))
            })
            .map(|(at, _)| format!("{file}:{} allow", at + 1))
            .collect()
    }

    fn unwrap_lines(file: &str, code: &str) -> Vec<String> {
        code.lines()
            .enumerate()
            .filter(|(_, line)| line.contains(".unwrap()") || line.contains(".expect("))
            .map(|(at, _)| format!("{file}:{} unwrap", at + 1))
            .collect()
    }

    fn is_let_underscore_at(b: &[u8], i: usize) -> bool {
        if !starts_word(b, i, "let") {
            return false;
        }
        let under = skip_space(b, i + 3);
        if b.get(under) != Some(&b'_') || b.get(under + 1).is_some_and(|&c| is_ident(c)) {
            return false;
        }
        let eq = skip_space(b, under + 1);
        b.get(eq) == Some(&b'=') && !matches!(b.get(eq + 1), Some(b'=' | b'>'))
    }

    fn is_ok_drop_at(b: &[u8], i: usize) -> bool {
        if b[i] != b'.' || (i > 0 && b[i - 1] == b'.') {
            return false;
        }
        let name_start = skip_space(b, i + 1);
        if ident_at(b, name_start) != "ok" {
            return false;
        }
        let open = skip_space(b, name_start + 2);
        if b.get(open) != Some(&b'(') {
            return false;
        }
        let close = skip_space(b, open + 1);
        b.get(close) == Some(&b')')
    }

    fn silent_drop_lines(file: &str, code: &str) -> Vec<String> {
        let b = code.as_bytes();
        let mut found = Vec::new();
        let mut line = 1usize;
        for i in 0..b.len() {
            if b[i] == b'\n' {
                line += 1;
                continue;
            }
            if is_let_underscore_at(b, i) {
                found.push(format!("{file}:{line} silent drop"));
            } else if is_ok_drop_at(b, i) {
                let name_start = skip_space(b, i + 1);
                let ok_line = line + code[i..name_start].bytes().filter(|&c| c == b'\n').count();
                found.push(format!("{file}:{ok_line} silent drop"));
            }
        }
        found
    }

    const DOT_READS: &[&str] = &[
        "note_get",
        "notes",
        "notes_under",
        "serve_get",
        "picture",
        "picture_at",
        "picture_keys",
        "switch",
        "done_state",
        "waiting_done",
        "change_open",
        "item_owners",
        "items_of",
        "items_in",
        "staged",
        "ended_fixes",
        "session_lives",
        "session_asks",
        "keys_with_unsent",
        "done_since",
    ];

    const RECORD_READS: &[&str] = &[
        "get",
        "live",
        "live_rows",
        "all",
        "all_rows",
        "all_but_lost",
        "list",
        "of_pr",
        "worker_of_pr",
        "last_of_pr",
        "of_ticket",
        "of_key",
        "of_conversation",
        "story_of",
        "last_on_ticket",
        "has_ticket_session",
        "solving",
        "of_word",
        "free_id",
    ];

    const SCOPED_READS: &[(&str, &str)] =
        &[("Kept", "read"), ("Kept", "table"), ("KeyState", "list")];

    enum Postfix {
        Swallowed,
        Checked,
        None,
    }

    fn skip_turbofish(b: &[u8], mut i: usize) -> usize {
        if !b[i..].starts_with(b"::<") {
            return i;
        }
        i += 2;
        let mut depth = 0usize;
        while i < b.len() {
            match b[i] {
                b'<' => depth += 1,
                b'>' if i > 0 && b[i - 1] != b'-' => depth = depth.saturating_sub(1),
                _ => {}
            }
            i += 1;
            if depth == 0 {
                break;
            }
        }
        skip_space(b, i)
    }

    fn read_call_at(b: &[u8], i: usize) -> Option<(usize, usize)> {
        if b[i] == b'.' {
            let name_start = skip_space(b, i + 1);
            let name = ident_at(b, name_start);
            let open = skip_turbofish(b, skip_space(b, name_start + name.len()));
            if b.get(open) == Some(&b'(') && DOT_READS.contains(&name) {
                return Some((name_start, open));
            }
        } else if b[i..].starts_with(b"::") && i > 0 && is_ident(b[i - 1]) {
            let mut ty_start = i;
            while ty_start > 0 && is_ident(b[ty_start - 1]) {
                ty_start -= 1;
            }
            let ty = std::str::from_utf8(&b[ty_start..i]).unwrap_or("");
            let name_start = skip_space(b, i + 2);
            let name = ident_at(b, name_start);
            let open = skip_turbofish(b, skip_space(b, name_start + name.len()));
            if b.get(open) == Some(&b'(')
                && ((ty == "MoveRow" && !name.is_empty())
                    || (ty == "Record" && RECORD_READS.contains(&name))
                    || SCOPED_READS.contains(&(ty, name)))
            {
                return Some((ty_start, open));
            }
        }
        None
    }

    fn drops_err_arg(args: &str) -> bool {
        let Some(rest) = args.trim_start().strip_prefix('|') else {
            return false;
        };
        let Some(rest) = rest.trim_start().strip_prefix('_') else {
            return false;
        };
        matches!(rest.trim_start().as_bytes().first(), Some(b'|' | b':'))
    }

    fn postfix_outcome(stmt: &str, open_paren: usize) -> Postfix {
        let b = stmt.as_bytes();
        let (_, mut pos) = parens(b, open_paren);
        loop {
            pos = skip_space(b, pos);
            match b.get(pos) {
                Some(b'?') => return Postfix::Checked,
                Some(b'.') => {
                    let name_start = skip_space(b, pos + 1);
                    let method = ident_at(b, name_start);
                    let next = skip_turbofish(b, skip_space(b, name_start + method.len()));
                    if b.get(next) != Some(&b'(') {
                        pos = next;
                        continue;
                    }
                    let (args, after_call) = parens(b, next);
                    match method {
                        "ok" | "unwrap_or_default" | "unwrap_or" | "is_ok_and" | "map_or" => {
                            return Postfix::Swallowed;
                        }
                        "unwrap_or_else" => {
                            return if drops_err_arg(args) {
                                Postfix::Swallowed
                            } else {
                                Postfix::Checked
                            };
                        }
                        _ => pos = after_call,
                    }
                }
                _ => return Postfix::None,
            }
        }
    }

    fn has_let_ok_prefix(before: &str) -> bool {
        let b = before.as_bytes();
        let mut depth = 0usize;
        let mut eq = None;
        for i in 0..b.len() {
            match b[i] {
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth = depth.saturating_sub(1),
                b'=' if depth == 0
                    && !matches!(b.get(i.wrapping_sub(1)), Some(b'=' | b'!' | b'<' | b'>'))
                    && !matches!(b.get(i + 1), Some(b'=' | b'>')) =>
                {
                    eq = Some(i);
                }
                _ => {}
            }
        }
        let Some(eq) = eq else {
            return false;
        };
        let rhs = &b[eq + 1..];
        let mut rhs_depth = 0usize;
        for i in 0..rhs.len() {
            match rhs[i] {
                b'(' | b'[' => rhs_depth += 1,
                b')' | b']' => rhs_depth = rhs_depth.saturating_sub(1),
                b'&' if rhs_depth == 0 && rhs.get(i + 1) == Some(&b'&') => return false,
                b'|' if rhs_depth == 0 && rhs.get(i + 1) == Some(&b'|') => return false,
                _ => {}
            }
        }
        if rhs_depth != 0 {
            return false;
        }
        let lhs = &before[..eq];
        let part = lhs
            .rsplit("&&")
            .next()
            .unwrap_or(lhs)
            .rsplit("||")
            .next()
            .unwrap_or(lhs);
        let pb = part.as_bytes();
        for i in 0..pb.len() {
            if starts_word(pb, i, "let") {
                let rest = &part[skip_space(pb, i + 3)..];
                if rest.starts_with("Ok(") || rest.starts_with("Result::Ok(") {
                    return true;
                }
            }
        }
        false
    }

    fn scan_statement(file: &str, stmt: &str, stmt_line: usize, found: &mut Vec<String>) {
        let b = stmt.as_bytes();
        for i in 0..b.len() {
            let Some((read_pos, open_paren)) = read_call_at(b, i) else {
                continue;
            };
            let swallowed = match postfix_outcome(stmt, open_paren) {
                Postfix::Swallowed => true,
                Postfix::Checked => false,
                Postfix::None => has_let_ok_prefix(&stmt[..read_pos]),
            };
            if swallowed {
                let read_line =
                    stmt_line + stmt[..read_pos].bytes().filter(|c| *c == b'\n').count();
                found.push(format!("{file}:{read_line} swallowed read"));
            }
        }
    }

    fn swallowed_read_lines(file: &str, code: &str) -> Vec<String> {
        let b = code.as_bytes();
        let (mut found, mut paren_depth, mut stmt_start, mut stmt_line, mut line) =
            (Vec::new(), 0usize, 0usize, 1usize, 1usize);
        for i in 0..b.len() {
            match b[i] {
                b'\n' => line += 1,
                b'(' | b'[' => paren_depth += 1,
                b')' | b']' => paren_depth = paren_depth.saturating_sub(1),
                b';' | b'{' | b'}' if paren_depth == 0 => {
                    scan_statement(file, &code[stmt_start..i], stmt_line, &mut found);
                    stmt_start = i + 1;
                    stmt_line = line;
                }
                _ => {}
            }
        }
        if stmt_start < b.len() {
            scan_statement(file, &code[stmt_start..], stmt_line, &mut found);
        }
        found
    }

    pub(crate) fn shape(file: &str, code: &str) -> Counts {
        let b = code.as_bytes();
        let (mut found, mut stack, mut head, mut line) = (Counts::default(), Vec::new(), 0, 1);
        for i in 0..b.len() {
            match b[i] {
                b'\n' => line += 1,
                b'{' => {
                    stack.push(block_of(&code[head..i]));
                    head = i + 1;
                }
                b'}' => {
                    stack.pop();
                    head = i + 1;
                }
                b';' => head = i + 1,
                _ if starts_word(b, i, "fn") => {
                    let Some((name, params, ret)) = signature(code, i) else {
                        continue;
                    };
                    let place = format!("{file}:{line} {name}");
                    let split: Vec<(&str, &str)> = params
                        .iter()
                        .filter(|p| !p.trim().is_empty())
                        .filter_map(|p| {
                            let parts = top_level_split(p, b':');
                            (parts.len() > 1).then(|| (parts[0], p[parts[0].len() + 1..].trim()))
                        })
                        .collect();
                    if is_string_error(ret) {
                        found.string_errors.push(place.clone());
                    }
                    if split.iter().any(|(_, ty)| is_tuple(ty)) {
                        found.tuple_args.push(place.clone());
                    }
                    let loose = stack.iter().all(|block| *block == Block::Module);
                    let own_word = !matches!(name, "main" | "register") && !has_word(ret, "Reply");
                    if let (true, true, Some((pattern, ty))) = (loose, own_word, split.first()) {
                        if is_context(pattern, ty) {
                            found.context_first.push(place);
                        }
                    }
                }
                _ if starts_word(b, i, "type") && !stack.contains(&Block::Impl) => {
                    let name_at = skip_space(b, i + 4);
                    let name = ident_at(b, name_at);
                    let eq = skip_space(b, name_at + name.len());
                    if b.get(eq) != Some(&b'=') {
                        continue;
                    }
                    let start = skip_space(b, eq + 1);
                    let end = (start..b.len())
                        .find(|k| !is_ident(b[*k]) && b[*k] != b':')
                        .unwrap_or(b.len());
                    let last = code[start..end].rsplit("::").next().unwrap_or("");
                    if b.get(end) == Some(&b'<') && matches!(last, "Vec" | "HashMap" | "BTreeMap") {
                        found
                            .collection_aliases
                            .push(format!("{file}:{line} {name}"));
                    }
                }
                _ => {}
            }
        }
        found
    }

    pub(crate) const NOBODY: &str = "Write the type, not the function: a method on the type that owns the state folder, \
connection, Ctx, repo or card (DECISIONS \"The code is types with methods\"). An error is the crate's `Error` enum \
made with thiserror, never a `String`. A change may not raise a count above the main it was made on, and \
no file holds a number to raise (DECISIONS \"The architecture check is never raised\").";

    pub(crate) const SWALLOWED_READ_RULE: &str = "A failed read is not an empty one: pass the error up with ?, or keep what is there and log one line. Code that only shows may take the default through one named function.";

    pub(crate) const SILENT_DROPS_RULE: &str = "Handle every Result explicitly: propagate with ?, or match and log the error instead of dropping it with `let _ =` or `.ok()` (DECISIONS \"New code is written clean the first time\").";

    pub(crate) fn off_line(
        name: &str,
        what: &str,
        now: usize,
        was: usize,
        places: &[String],
    ) -> Option<String> {
        (now > was).then(|| {
            let first: Vec<&str> = places.iter().take(3).map(String::as_str).collect();
            format!(
                "`{name}` has {now} `{what}`, base {was}: {}",
                first.join(", ")
            )
        })
    }

    type Numbers = BTreeMap<String, BTreeMap<&'static str, usize>>;

    struct Seen {
        allow: Vec<String>,
        unwraps: Vec<String>,
        swallowed_reads: Vec<String>,
        silent_drops: Vec<String>,
        big_file: Option<String>,
        shape: Counts,
        declared: Option<Declared>,
        fns: Vec<Func>,
    }

    impl Seen {
        fn of((key, path, text): &Keyed) -> Seen {
            let blanked = code(text);
            let mut seen = Seen {
                allow: Vec::new(),
                unwraps: Vec::new(),
                swallowed_reads: Vec::new(),
                silent_drops: Vec::new(),
                big_file: None,
                shape: Counts::default(),
                declared: None,
                fns: extract_fns(key, path, &blanked),
            };
            if key != "ticketboard" {
                let lines = text.lines().count();
                if lines > BIG_FILE_LINES {
                    seen.big_file = Some(format!("{path} ({lines})"));
                }
                seen.allow = allow_lines(path, &blanked);
                seen.unwraps = unwrap_lines(path, &blanked);
                seen.declared = Some(declared_in(text, &blanked));
                if key != "board-window" {
                    seen.swallowed_reads = swallowed_read_lines(path, &blanked);
                    if !is_test_crate(path) {
                        seen.silent_drops = silent_drop_lines(path, &blanked);
                    }
                    seen.shape = shape(path, &blanked);
                }
            }
            seen
        }
    }

    struct Known {
        text: String,
        seen: Arc<Seen>,
    }

    #[derive(Default)]
    pub(crate) struct Memo {
        known: Mutex<HashMap<String, Vec<Known>>>,
    }

    impl Memo {
        fn of(&self, file: &Keyed) -> Arc<Seen> {
            let (_, path, text) = file;
            let known = self.known.lock().unwrap().get(path).and_then(|texts| {
                texts
                    .iter()
                    .find(|one| &one.text == text)
                    .map(|one| Arc::clone(&one.seen))
            });
            known.unwrap_or_else(|| {
                let made = Arc::new(Seen::of(file));
                self.known
                    .lock()
                    .unwrap()
                    .entry(path.clone())
                    .or_default()
                    .push(Known {
                        text: text.clone(),
                        seen: Arc::clone(&made),
                    });
                made
            })
        }

        fn all(&self, files: &[Keyed]) -> Vec<Arc<Seen>> {
            let threads = std::thread::available_parallelism().map_or(1, usize::from);
            let each = files.len().div_ceil(threads).max(1);
            std::thread::scope(|scope| {
                let started: Vec<_> = files
                    .chunks(each)
                    .map(|chunk| {
                        scope.spawn(|| chunk.iter().map(|file| self.of(file)).collect::<Vec<_>>())
                    })
                    .collect();
                started
                    .into_iter()
                    .flat_map(|done| done.join().expect("a file was read"))
                    .collect()
            })
        }
    }

    pub(crate) fn table(files: &[Keyed], memo: &Memo) -> Table {
        let (numbers, found) = count(files, memo);
        numbers
            .into_iter()
            .map(|(key, row)| {
                let cells = row
                    .into_iter()
                    .map(|(what, count)| {
                        let places = found[&key].places(what).to_vec();
                        (what, Cell { count, places })
                    })
                    .collect();
                (key, cells)
            })
            .collect()
    }

    fn count(files: &[Keyed], memo: &Memo) -> (Numbers, BTreeMap<String, Counts>) {
        let mut found: BTreeMap<String, Counts> = BTreeMap::new();
        let mut fns = Vec::new();
        let mut declared: BTreeMap<String, Vec<(String, Declared)>> = BTreeMap::new();
        for ((key, path, _), seen) in files.iter().zip(memo.all(files)) {
            let all = found.entry(key.clone()).or_default();
            if let Some(parsed) = &seen.declared {
                declared
                    .entry(key.clone())
                    .or_default()
                    .push((path.clone(), parsed.clone()));
            }
            all.allow_lines.extend(seen.allow.iter().cloned());
            all.unwraps.extend(seen.unwraps.iter().cloned());
            all.swallowed_reads
                .extend(seen.swallowed_reads.iter().cloned());
            all.silent_drops.extend(seen.silent_drops.iter().cloned());
            if let Some(big) = &seen.big_file {
                all.big_files.push(big.clone());
            }
            all.context_first
                .extend(seen.shape.context_first.iter().cloned());
            all.collection_aliases
                .extend(seen.shape.collection_aliases.iter().cloned());
            all.tuple_args.extend(seen.shape.tuple_args.iter().cloned());
            all.string_errors
                .extend(seen.shape.string_errors.iter().cloned());
            fns.extend(seen.fns.iter().cloned());
        }
        let (growth, _) = super::code_growth::analyze_fns(fns);
        for (key, g) in growth {
            let all = found.entry(key).or_default();
            all.long_lines = g.long_lines;
            all.long_places = g.long_places;
            all.near_same_lines = g.near_same_lines;
            all.near_same_places = g.near_same_places;
        }
        for (key, parsed) in &declared {
            let layout = layout_of(parsed);
            let all = found.entry(key.clone()).or_default();
            all.files_without_type = layout.files_without_type;
            all.impls_outside_type_file = layout.impls_outside_type_file;
            all.fat_libs = layout.fat_libs;
            all.inline_tests = layout.inline_tests;
        }
        let numbers = found
            .iter()
            .map(|(key, c)| {
                let row = if key == "ticketboard" {
                    BTreeMap::from([("long_lines", c.long_lines)])
                } else if key == "board-window" {
                    BTreeMap::from([
                        ("allow_lines", c.allow_lines.len()),
                        ("unwraps", c.unwraps.len()),
                        ("big_files", c.big_files.len()),
                        ("fat_libs", c.fat_libs.len()),
                        ("files_without_type", c.files_without_type.len()),
                        ("impls_outside_type_file", c.impls_outside_type_file.len()),
                        ("inline_tests", c.inline_tests.len()),
                        ("long_lines", c.long_lines),
                        ("near_same_lines", c.near_same_lines),
                    ])
                } else {
                    BTreeMap::from([
                        ("context_first", c.context_first.len()),
                        ("collection_aliases", c.collection_aliases.len()),
                        ("tuple_args", c.tuple_args.len()),
                        ("string_errors", c.string_errors.len()),
                        ("files_without_type", c.files_without_type.len()),
                        ("impls_outside_type_file", c.impls_outside_type_file.len()),
                        ("fat_libs", c.fat_libs.len()),
                        ("inline_tests", c.inline_tests.len()),
                        ("allow_lines", c.allow_lines.len()),
                        ("unwraps", c.unwraps.len()),
                        ("swallowed_reads", c.swallowed_reads.len()),
                        ("silent_drops", c.silent_drops.len()),
                        ("big_files", c.big_files.len()),
                        ("long_lines", c.long_lines),
                        ("near_same_lines", c.near_same_lines),
                    ])
                };
                (key.clone(), row)
            })
            .filter(|(_, row)| row.values().any(|n| *n > 0))
            .collect();
        (numbers, found)
    }

    #[test]
    fn a_planted_shape_is_counted() {
        let text = r#"
fn a(state_dir: &Path) {}
impl Thing { fn a2(state_dir: &Path) {} }
fn main(ctx: &Ctx) {}
fn w(ctx: &Ctx) -> Reply { let s = "{"; let c = '{'; }
#[cfg(test)]
mod t { fn b(conn: &Connection) {} }
type Rows = Vec<Row>;
fn c(x: (u8, u8)) {}
fn d(dir: &StateDir) {}
fn e() -> Result<(), String> {}
fn f(
    x: u8,
) -> Result<Vec<u8>, String> {}
fn g() -> Result<(), Vec<String>> {}
fn h() -> io::Result<String> {}
fn i(from: &mut (impl AsyncRead + Unpin)) {}
"#;
        let found = shape("x.rs", &code(text));
        assert_eq!(found.context_first, vec!["x.rs:2 a", "x.rs:10 d"]);
        assert_eq!(found.collection_aliases, vec!["x.rs:8 Rows"]);
        assert_eq!(found.tuple_args, vec!["x.rs:9 c"]);
        assert_eq!(found.string_errors, vec!["x.rs:11 e", "x.rs:12 f"]);
    }

    #[test]
    fn a_planted_allow_is_counted() {
        let text = r##"
#[allow(dead_code)]
#![allow(unused)]
#![allow(unsafe_code)]
let s = "#[allow(x)]";
// #[allow(x)]
"##;
        assert_eq!(
            allow_lines("x.rs", &code(text)),
            vec!["x.rs:2 allow", "x.rs:3 allow", "x.rs:4 allow"]
        );
        assert_eq!(
            allow_lines(
                "dev/board-window/src/x.rs",
                &code("#![allow(unsafe_code)]\nfn a() {}\n")
            ),
            vec!["dev/board-window/src/x.rs:1 allow"]
        );
        let audited = "crates/window/src/dock.rs";
        assert_eq!(
            allow_lines(audited, &code("#![allow(unsafe_code)]\nfn a() {}\n")),
            Vec::<String>::new()
        );
        let combined = "\n#![allow(unsafe_code)] #[allow(dead_code)]\n#[allow(unsafe_code, dead_code)]\n#[expect(dead_code)]\n";
        assert_eq!(
            allow_lines(audited, &code(combined)),
            vec![
                "crates/window/src/dock.rs:2 allow",
                "crates/window/src/dock.rs:3 allow",
                "crates/window/src/dock.rs:4 allow",
            ]
        );
    }

    #[test]
    fn a_planted_devboard_file_has_its_allow_lines_counted() {
        let planted = (
            "board-window".to_string(),
            "dev/board-window/src/x.rs".to_string(),
            "#[allow(dead_code)]\nfn a() {}\n".to_string(),
        );
        assert_eq!(
            count(&[planted], &Memo::default()).0["board-window"]["allow_lines"],
            1
        );
    }

    #[test]
    fn a_planted_unwrap_is_counted() {
        let text = r#"
a.unwrap();
b.expect("m");
let s = ".unwrap()";
// c.unwrap()
d.unwrap_or(1);
e.expect_err("m");
#[cfg(test)]
fn t() { z.unwrap(); }
"#;
        assert_eq!(
            unwrap_lines("x.rs", &code(text)),
            vec!["x.rs:2 unwrap", "x.rs:3 unwrap"]
        );
    }

    #[test]
    fn a_planted_devboard_file_has_its_unwraps_counted() {
        let planted = (
            "board-window".to_string(),
            "dev/board-window/src/x.rs".to_string(),
            "fn a() { x.unwrap(); }\n".to_string(),
        );
        assert_eq!(
            count(&[planted], &Memo::default()).0["board-window"]["unwraps"],
            1
        );
    }

    #[test]
    fn a_planted_swallowed_read_is_counted_and_checked_reads_are_not() {
        let text = r#"
fn f(conn: &Db, ctx: &Ctx) {
    let a = Keep::on(conn).note_get("k", "v").ok();
    let b = Keep::on(conn).notes("k").unwrap_or_default();
    let c = Keep::on(conn).switch("k", "s").unwrap_or(None);
    let d = Record::all(conn).unwrap_or_else(|_| Vec::new());
    let e = Record::get(conn, &id).is_ok_and(|r| r.is_some());
    let g = door::Kept::read(conn, "t", "k").map_or(false, |v| v.is_some());
    let Ok(Some(h)) = door::MoveRow::last(conn, "t", "k") else { return; };
    if let Ok(Some(i)) = Record::of_pr(conn, "1") {}
    let j = Keep::on(conn)
        .notes_under("k", "p")
        .unwrap_or_default();
    let k = ctx.picture("1").ok();
    let ok1 = Keep::on(conn).note_get("k", "v")?.unwrap_or_default();
    let ok2 = Keep::on(conn).note_get("k", "v")?.map_or(false, |_| true);
    let ok3 = match Keep::on(conn).note_get("k", "v") {
        Ok(v) => v,
        Err(why) => {
            log(why);
            None
        }
    };
    let ok4 = Record::all(conn).unwrap_or_else(|why| {
        log(why);
        Vec::new()
    });
    let lit = "Keep::on(conn).notes(\"a\").unwrap_or_default()";
    // Keep::on(conn).notes("a").unwrap_or_default();
}
#[cfg(test)]
fn t(conn: &Db) {
    let _ = Keep::on(conn).notes("a").unwrap_or_default();
}
"#;
        assert_eq!(
            swallowed_read_lines("x.rs", &code(text)),
            vec![
                "x.rs:3 swallowed read",
                "x.rs:4 swallowed read",
                "x.rs:5 swallowed read",
                "x.rs:6 swallowed read",
                "x.rs:7 swallowed read",
                "x.rs:8 swallowed read",
                "x.rs:9 swallowed read",
                "x.rs:10 swallowed read",
                "x.rs:12 swallowed read",
                "x.rs:14 swallowed read",
            ]
        );
        for (key, path) in [
            ("board-window", "dev/board-window/src/x.rs"),
            ("ticketboard", "dev/ticketboard/crates/ticketboard/src/x.rs"),
        ] {
            let planted = (
                key.to_string(),
                path.to_string(),
                "fn a(conn: &Db) { let _ = Keep::on(conn).notes(\"a\").unwrap_or_default(); }\n"
                    .to_string(),
            );
            let row = count(&[planted], &Memo::default()).0;
            assert!(
                row.get(key)
                    .and_then(|cells| cells.get("swallowed_reads"))
                    .is_none(),
                "{key} should not count swallowed_reads"
            );
        }
    }

    #[test]
    fn a_planted_silent_drop_is_counted_and_safe_forms_are_not() {
        let text = r#"
fn f() {
    let _ = a();
    let _ =
        b();
    c().ok();
    let d = e().ok();
    let f = g().ok()?;
    let h = i()
        .ok();
    let _named = j();
    let (_, right) = pair();
    let ok1 = opt.ok_or("err");
    let ok2 = opt.ok_or_else(|| "err");
    let ok3 = res.is_ok();
    let lit = "let _ = x(); y().ok();";
    // let _ = x(); y().ok();
}
#[cfg(test)]
mod t {
    fn u() {
        let _ = in_mod();
        in_mod().ok();
    }
}
#[cfg(test)]
fn v() {
    let _ = in_fn();
    in_fn().ok();
}
"#;
        assert_eq!(
            silent_drop_lines("x.rs", &code(text)),
            vec![
                "x.rs:3 silent drop",
                "x.rs:4 silent drop",
                "x.rs:6 silent drop",
                "x.rs:7 silent drop",
                "x.rs:8 silent drop",
                "x.rs:10 silent drop",
            ]
        );
        for (key, path) in [
            ("testkit", "crates/testkit/src/x.rs"),
            ("testprograms", "crates/testprograms/src/x.rs"),
            ("board-window", "dev/board-window/src/x.rs"),
            ("ticketboard", "dev/ticketboard/crates/ticketboard/src/x.rs"),
        ] {
            let planted = (
                key.to_string(),
                path.to_string(),
                "fn a() { let _ = x(); y().ok(); }\n".to_string(),
            );
            let row = count(&[planted], &Memo::default()).0;
            let hits = row
                .get(key)
                .and_then(|cells| cells.get("silent_drops"))
                .copied()
                .unwrap_or(0);
            assert_eq!(hits, 0, "{key} should not count silent_drops");
        }
    }

    #[test]
    fn no_crate_has_more_strays_than_the_main_it_was_made_on() {
        let memo = Memo::default();
        let judged = Repo::here().judge(Repo::handed().as_deref(), |files| table(files, &memo));
        eprintln!("shape guard: {}", judged.note);
        assert!(
            judged.red.is_empty(),
            "{}\n{NOBODY}\n{SWALLOWED_READ_RULE}\n{SILENT_DROPS_RULE}\n{}\n{}",
            judged.red.join("\n"),
            super::code_growth::RULE_TEXT,
            judged.note
        );
    }
}

mod code_comments {
    use super::code_shape::{literal_end, root, tracked};

    fn places(file: &str, text: &str) -> Vec<String> {
        let c = text.as_bytes();
        let (mut found, mut line, mut i) = (Vec::new(), 1, 0);
        while i < c.len() {
            let literal = literal_end(c, i);
            if literal.is_some() && c[i] == b'/' {
                found.push(format!("{file}:{line}"));
            }
            let end = literal.unwrap_or(i + 1);
            for &byte in &c[i..end] {
                if byte == b'\n' {
                    line += 1;
                }
            }
            i = end;
        }
        found
    }

    const COMMENTED: &str = r"// one
/// two
fn a() {} // three
//! four
/* five
six */
fn b() {} // seven
";

    const CLEAN: &str = r#"#![allow(dead_code)]
const A: &str = "http://x";
const B: &str = r"//";
const C: char = '/';
#[test]
"#;

    #[test]
    fn a_planted_comment_is_counted() {
        assert_eq!(
            places("x.rs", COMMENTED),
            ["x.rs:1", "x.rs:2", "x.rs:3", "x.rs:4", "x.rs:5", "x.rs:7"]
        );
    }

    #[test]
    fn a_planted_string_char_or_attribute_is_no_comment() {
        assert_eq!(places("x.rs", CLEAN), Vec::<String>::new());
    }

    #[test]
    fn no_file_holds_a_comment() {
        let found: Vec<String> = tracked()
            .iter()
            .filter(|path| path.starts_with("crates/"))
            .filter(|path| {
                std::path::Path::new(path)
                    .extension()
                    .is_some_and(|e| e == "rs")
            })
            .flat_map(|path| {
                let text = std::fs::read_to_string(root().join(path))
                    .unwrap_or_else(|error| panic!("{path}: {error}"));
                places(path, &text)
            })
            .collect();
        assert!(
            found.is_empty(),
            "{} comment(s):\n{}\nDelete each one (DECISIONS \"The code carries no comments\").",
            found.len(),
            found.join("\n")
        );
    }
}

mod code_tuple_aliases {
    use super::code_shape::{
        block_of, code, ident_at, is_ident, parens, skip_space, sources, starts_word,
        top_level_split, Block,
    };

    fn same_type_tuples(file: &str, text: &str) -> Vec<String> {
        let code = code(text);
        let b = code.as_bytes();
        let (mut found, mut stack, mut head) = (Vec::new(), Vec::new(), 0);
        for i in 0..b.len() {
            match b[i] {
                b'{' => {
                    stack.push(block_of(&code[head..i]));
                    head = i + 1;
                }
                b'}' => {
                    stack.pop();
                    head = i + 1;
                }
                b';' => head = i + 1,
                _ if starts_word(b, i, "type") && !stack.contains(&Block::Impl) => {
                    let name_at = skip_space(b, i + 4);
                    let name = ident_at(b, name_at);
                    let eq = skip_space(b, generics_end(b, name_at + name.len()));
                    if b.get(eq) != Some(&b'=') {
                        continue;
                    }
                    let end = alias_end(b, eq);
                    if tuples_in(&b[eq..end]).any(|inside| has_equal_parts(&inside)) {
                        found.push(format!("{file} {name}"));
                    }
                }
                _ => {}
            }
        }
        found
    }

    fn generics_end(b: &[u8], at: usize) -> usize {
        if b.get(at) != Some(&b'<') {
            return at;
        }
        let mut depth = 0;
        for (k, byte) in b.iter().enumerate().skip(at) {
            match byte {
                b'<' => depth += 1,
                b'>' => {
                    depth -= 1;
                    if depth == 0 {
                        return k + 1;
                    }
                }
                _ => {}
            }
        }
        b.len()
    }

    fn alias_end(b: &[u8], from: usize) -> usize {
        let mut depth = 0;
        for (k, byte) in b.iter().enumerate().skip(from) {
            match byte {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth -= 1,
                b';' if depth == 0 => return k,
                _ => {}
            }
        }
        b.len()
    }

    fn tuples_in(b: &[u8]) -> impl Iterator<Item = String> + '_ {
        (0..b.len())
            .filter(|k| b[*k] == b'(' && (*k == 0 || !is_ident(b[*k - 1])))
            .map(|k| parens(b, k).0.to_string())
    }

    fn has_equal_parts(inside: &str) -> bool {
        let parts: Vec<&str> = top_level_split(inside, b',')
            .into_iter()
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        parts
            .iter()
            .enumerate()
            .any(|(at, part)| parts[..at].contains(part))
    }

    const PLANTED: &str = "type A = (String, String);
type B = Result<u8, (u8, String)>;
type C = BTreeMap<String, (String, String)>;
type D = Box<dyn Fn(&str, &str)>;
type E = Box<dyn FnMut() -> (bool, bool)>;
type F = (
    u32,
    u32,
);
impl X { type Target = (u8, u8); }
";

    const LEFT: [&str; 2] = [
        "crates/core/src/table.rs Move",
        "crates/features/settings/src/table.rs Choices",
    ];

    #[test]
    fn a_planted_same_type_tuple_alias_is_found() {
        assert_eq!(
            same_type_tuples("x.rs", PLANTED),
            ["x.rs A", "x.rs C", "x.rs E", "x.rs F"]
        );
    }

    #[test]
    fn no_new_alias_is_a_tuple_of_one_type() {
        let mut found: Vec<String> = sources()
            .into_iter()
            .flat_map(|(_, path, text)| same_type_tuples(&path, &text))
            .collect();
        found.sort();
        let mut left: Vec<String> = LEFT.iter().map(ToString::to_string).collect();
        left.sort();
        assert_eq!(
            found, left,
            "Make it a struct with named fields; a fixed one leaves LEFT"
        );
    }
}

mod crates_layout {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const OLD_PARTS: &[&str] = &[
        "prw", "features", "core", "host", "testkit", "Cargo", "target", ".config",
    ];

    const HISTORY: &[&str] = &["CHANGELOG.md", "changelog/"];

    const LEFTOVERS: &[&str] = &[];

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn tracked() -> Vec<String> {
        super::code_shape::tracked()
    }

    fn old_paths(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        for (at, _) in text.match_indices("rust/") {
            let before = text[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || "_./-".contains(c)) {
                continue;
            }
            let after = &text[at + 5..];
            if let Some(part) = OLD_PARTS.iter().find(|part| after.starts_with(**part)) {
                found.push(format!("rust/{part}"));
            }
        }
        found
    }

    #[test]
    fn no_file_outside_crates_names_the_old_rust_folder() {
        let mut named = Vec::new();
        for path in tracked() {
            if path.starts_with("crates/")
                || HISTORY
                    .iter()
                    .any(|kept| path == *kept || (kept.ends_with('/') && path.starts_with(kept)))
            {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(root().join(&path)) else {
                continue;
            };
            for old in old_paths(&text) {
                named.push(format!("{path}: {old}"));
            }
        }
        named.retain(|name| !LEFTOVERS.contains(&name.as_str()));
        assert!(
            named.is_empty(),
            "{} names of the old rust/ folder (it is crates/ now), first: {:?}",
            named.len(),
            &named[..named.len().min(10)]
        );
    }

    #[test]
    fn the_old_rust_folder_has_no_tracked_file() {
        let old: Vec<String> = tracked()
            .into_iter()
            .filter(|path| path.starts_with("rust/"))
            .collect();
        assert!(
            old.is_empty(),
            "rust/ is back: {:?}",
            &old[..old.len().min(10)]
        );
    }

    #[test]
    fn cargo_metadata_at_the_root_lists_the_five_parts() {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let out = Command::new(cargo)
            .current_dir(root())
            .args([
                "metadata",
                "--no-deps",
                "--format-version",
                "1",
                "--offline",
            ])
            .output()
            .expect("cargo runs");
        assert!(
            out.status.success(),
            "cargo metadata failed at the root: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let meta: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let top = dunce::canonicalize(root()).unwrap();
        assert_eq!(
            dunce::canonicalize(Path::new(meta["workspace_root"].as_str().unwrap())).unwrap(),
            top,
            "the workspace is at the root"
        );
        let folders: Vec<String> = meta["packages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|package| {
                let manifest = PathBuf::from(package["manifest_path"].as_str().unwrap());
                let folder = dunce::canonicalize(manifest.parent().unwrap()).unwrap();
                folder
                    .strip_prefix(&top)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        for part in [
            "crates/core",
            "crates/host",
            "crates/cli",
            "crates/pr-watch",
            "crates/ticket-workflow",
            "crates/testkit",
            "crates/testprograms",
            "crates/processes",
        ] {
            assert!(
                folders.iter().any(|folder| folder == part),
                "{part} is missing: {folders:?}"
            );
        }
        assert!(
            folders
                .iter()
                .any(|folder| folder.starts_with("crates/features/")),
            "no crate under crates/features/: {folders:?}"
        );
        let stray: Vec<&String> = folders
            .iter()
            .filter(|folder| !folder.starts_with("crates/"))
            .collect();
        assert!(stray.is_empty(), "crates outside crates/: {stray:?}");
    }

    #[test]
    fn a_planted_old_path_is_found() {
        assert_eq!(
        old_paths("see rust/features/pr, `rust/prw/tests`, rust-fix/rust/target and dev/queue/rust/ and crates/prw"),
        ["rust/features", "rust/prw"]
    );
    }
}

mod nextest_setup {
    use super::code_shape::root;

    const FILES: [&str; 1] = [".config/nextest.toml"];

    struct Command {
        packages: Vec<String>,
        program: Option<String>,
    }

    impl Command {
        fn all_in(text: &str) -> Vec<Command> {
            text.lines()
                .filter_map(|line| line.strip_prefix("command = \"cargo ")?.strip_suffix('"'))
                .map(|words| {
                    let words: Vec<&str> = words.split_whitespace().collect();
                    let after = |flag: &str| -> Vec<String> {
                        words
                            .windows(2)
                            .filter(|pair| pair[0] == flag)
                            .map(|pair| pair[1].to_string())
                            .collect()
                    };
                    Command {
                        packages: after("-p"),
                        program: after("--bin").pop(),
                    }
                })
                .collect()
        }
    }

    fn filters_that_start(text: &str, script: &str) -> Vec<String> {
        text.split("\n[")
            .filter(|table| {
                table.lines().any(|line| {
                    line.starts_with("setup = ") && line.contains(&format!("'{script}'"))
                })
            })
            .filter_map(|table| {
                table
                    .lines()
                    .find_map(|line| line.strip_prefix("filter = "))
                    .map(String::from)
            })
            .collect()
    }

    fn read(file: &str) -> String {
        std::fs::read_to_string(root().join(file)).unwrap_or_else(|why| panic!("{file}: {why}"))
    }

    #[test]
    fn every_set_up_command_builds_a_helper_program_from_the_test_programs_crate() {
        for file in FILES {
            let commands = Command::all_in(&read(file));
            assert!(!commands.is_empty(), "{file} has no set-up command");
            for command in commands {
                assert!(
                    !command.packages.iter().any(|package| package == "testkit"),
                    "{file} builds testkit, which links the app's store"
                );
                if let Some(program) = command.program {
                    assert_eq!(command.packages, ["testprograms"], "{file}: {program}");
                }
            }
        }
        let fakes = Command::all_in(&read(FILES[0]))
            .into_iter()
            .filter(|command| command.program.is_none() && command.packages == ["testprograms"])
            .count();
        assert_eq!(fakes, 1, "one command builds the fakes, and nothing else");
    }

    #[test]
    fn unit_tests_of_prw_app_wait_for_no_program_of_the_app() {
        let filters = filters_that_start(&read(FILES[0]), "programs");
        assert!(!filters.is_empty(), "no filter starts `programs`");
        for part in filters.iter().flat_map(|filter| filter.split(" | ")) {
            assert!(part.contains("package("), "`{part}` names no package");
            assert!(
                !part.contains("package(prw-app)") || part.contains("kind(test)"),
                "`{part}` builds the app's programs for the unit tests of prw-app"
            );
        }
    }
}

mod one_program {
    use super::code_shape::{blank_literals, root};
    use super::owners::metadata_of;
    use super::planted::Planted;
    use regex::Regex;
    use std::path::{Path, PathBuf};

    fn crate_dirs(dir: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(std::result::Result::ok) {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if path.join("Cargo.toml").is_file() {
                found.push(path);
            } else {
                crate_dirs(&path, found);
            }
        }
    }

    fn top_level_rs(tests: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(tests)
            .unwrap()
            .filter_map(std::result::Result::ok)
            .filter(|e| e.path().is_file())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter_map(|n| n.strip_suffix(".rs").map(String::from))
            .collect();
        names.sort();
        names
    }

    fn test_entries(toml: &str) -> Vec<(String, String)> {
        let mut entries = Vec::new();
        let mut in_test = false;
        let mut name = String::new();
        let mut path = String::new();
        for raw in toml.lines() {
            let line = raw.trim();
            if line == "[[test]]" {
                if in_test {
                    let resolved = if path.is_empty() {
                        format!("tests/{name}.rs")
                    } else {
                        path.clone()
                    };
                    entries.push((name.clone(), resolved));
                }
                in_test = true;
                name.clear();
                path.clear();
                continue;
            }
            if line.starts_with('[') {
                if in_test {
                    let resolved = if path.is_empty() {
                        format!("tests/{name}.rs")
                    } else {
                        path.clone()
                    };
                    entries.push((name.clone(), resolved));
                    in_test = false;
                }
                continue;
            }
            if !in_test {
                continue;
            }
            if let Some((key, val)) = line.split_once('=') {
                let value = val.trim().trim_matches('"').to_string();
                match key.trim() {
                    "name" => name = value,
                    "path" => path = value,
                    _ => {}
                }
            }
        }
        if in_test {
            let resolved = if path.is_empty() {
                format!("tests/{name}.rs")
            } else {
                path
            };
            entries.push((name, resolved));
        }
        entries
    }

    #[test]
    fn every_app_crate_builds_its_integration_tests_as_one_program() {
        let repo = root();
        let crates_root = repo.join("crates");
        let mut dirs = Vec::new();
        crate_dirs(&crates_root, &mut dirs);
        dirs.sort();

        let mut problems = Vec::new();
        for crate_dir in dirs {
            let tests_dir = crate_dir.join("tests");
            if !tests_dir.is_dir() {
                continue;
            }
            let rel = crate_dir
                .strip_prefix(&repo)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let stems = top_level_rs(&tests_dir);
            if rel == "crates/ticket-workflow" || rel == "crates/core" {
                if !stems.is_empty() {
                    problems.push(format!("{rel}/tests has top-level files: {stems:?}"));
                }
                continue;
            }
            let toml = std::fs::read_to_string(crate_dir.join("Cargo.toml")).unwrap();
            if !toml.lines().any(|line| line.trim() == "autotests = false") {
                problems.push(format!("{rel}/Cargo.toml is missing `autotests = false`"));
            }
            let entries = test_entries(&toml);
            if entries.is_empty() {
                problems.push(format!("{rel}/Cargo.toml has no `[[test]]` entry"));
            }
            let mut entry_stems = Vec::new();
            let mut declared_mods = String::new();
            for (_, entry_path) in &entries {
                let valid = entry_path == "tests/all.rs"
                    || (entry_path.starts_with("tests/all_")
                        && Path::new(entry_path).extension().is_some_and(|e| e == "rs"));
                if !valid {
                    problems.push(format!(
                        "{rel}/Cargo.toml `[[test]]` path `{entry_path}` is not `tests/all.rs` or `tests/all_*.rs`"
                    ));
                    continue;
                }
                let full = crate_dir.join(entry_path);
                if let Some(stem) = full.file_stem().and_then(|s| s.to_str()) {
                    entry_stems.push(stem.to_string());
                }
                match std::fs::read_to_string(&full) {
                    Ok(text) => {
                        declared_mods.push_str(&text);
                        declared_mods.push('\n');
                    }
                    Err(err) => {
                        problems.push(format!("{rel}/{entry_path} could not be read: {err}"));
                    }
                }
            }
            for stem in stems {
                if entry_stems.contains(&stem) {
                    continue;
                }
                if !declared_mods.contains(&format!("mod {stem};")) {
                    problems.push(format!(
                        "{rel}/tests/{stem}.rs is missing `mod {stem};` in its `all` entry"
                    ));
                }
            }
        }

        let guard_all =
            std::fs::read_to_string(repo.join("crates/codeguard/tests/all.rs")).unwrap_or_default();
        if !guard_all.contains("mod rules;") {
            problems.push("crates/codeguard/tests/all.rs is missing `mod rules;`".to_string());
        }
        let ui_rules = std::fs::read_to_string(repo.join("crates/codeguard/tests/rules.rs"))
            .unwrap_or_default();
        if !ui_rules.contains("#[test]") {
            problems.push("crates/codeguard/tests/rules.rs has no `#[test]`".to_string());
        }

        assert!(
            problems.is_empty(),
            "integration tests must build as one program per crate:\n{}",
            problems.join("\n")
        );
    }

    fn module_files(file: &Path, text: &str, is_target_root: bool) -> Vec<PathBuf> {
        let declared =
            Regex::new(r"((?:#\[[^\]]*\]\s*)*)(?:pub(?:\([^)]*\))?\s+)?\bmod\s+(\w+)\s*;").unwrap();
        let moved = Regex::new(r#"#\[path = "([^"]+)"\]"#).unwrap();
        let folder = file.parent().unwrap();
        let children = if is_target_root || file.ends_with("mod.rs") {
            folder.to_path_buf()
        } else {
            file.with_extension("")
        };
        declared
            .captures_iter(&blank_literals(text))
            .map(|found| {
                let attributes = &text[found.get(1).unwrap().range()];
                if let Some(path) = moved.captures(attributes) {
                    return folder.join(&path[1]);
                }
                let beside = children.join(format!("{}.rs", &found[2]));
                if beside.is_file() {
                    beside
                } else {
                    children.join(&found[2]).join("mod.rs")
                }
            })
            .collect()
    }

    fn holds_a_test(target_root: &Path) -> bool {
        let test = Regex::new(r"#\[(?:\w+::)*test\b").unwrap();
        let mut waiting = vec![target_root.to_path_buf()];
        while let Some(file) = waiting.pop() {
            let text = std::fs::read_to_string(&file).unwrap_or_else(|err| {
                panic!(
                    "{}, a module of {}, could not be read: {err}",
                    file.display(),
                    target_root.display()
                )
            });
            if test.is_match(&blank_literals(&text)) {
                return true;
            }
            waiting.extend(module_files(&file, &text, file == target_root));
        }
        false
    }

    struct Target {
        krate: String,
        what: String,
        section: &'static str,
        holds_a_test: bool,
        builds_a_test_program: bool,
    }

    impl Target {
        fn all_of(workspace: &Path) -> Vec<Self> {
            let meta = metadata_of(workspace);
            let mut targets = Vec::new();
            for package in meta["packages"].as_array().unwrap() {
                let krate = package["name"].as_str().unwrap();
                for target in package["targets"].as_array().unwrap() {
                    let name = target["name"].as_str().unwrap();
                    let (what, section) = match target["kind"][0].as_str().unwrap() {
                        "lib" => ("the library".to_string(), "[lib]"),
                        "bin" => (format!("the program {name}"), "[[bin]]"),
                        "test" | "bench" | "example" | "custom-build" => continue,
                        other => panic!("{krate}: the guard does not know the target kind {other}"),
                    };
                    targets.push(Self {
                        krate: krate.to_string(),
                        what,
                        section,
                        holds_a_test: holds_a_test(Path::new(target["src_path"].as_str().unwrap())),
                        builds_a_test_program: target["test"].as_bool().unwrap(),
                    });
                }
            }
            targets
        }

        fn problem(&self) -> Option<String> {
            if self.holds_a_test == self.builds_a_test_program {
                return None;
            }
            let Self {
                krate,
                what,
                section,
                ..
            } = self;
            Some(if self.holds_a_test {
                format!(
                    "{krate}: {what} holds a test that never runs: \
                     take `test = false` out of its `{section}` in Cargo.toml"
                )
            } else {
                format!(
                    "{krate}: {what} holds no test, so its test program is empty: \
                     add `test = false` to its `{section}` in Cargo.toml"
                )
            })
        }
    }

    fn test_program_problems(workspace: &Path) -> Vec<String> {
        Target::all_of(workspace)
            .iter()
            .filter_map(Target::problem)
            .collect()
    }

    #[test]
    fn a_planted_target_is_named_when_its_tests_and_its_test_line_disagree() {
        let planted = Planted::new();
        planted.write(
            "Cargo.toml",
            "[package]\nname = \"planted\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\
             [lib]\ntest = false\n\
             [[bin]]\nname = \"idle\"\npath = \"src/bin/idle.rs\"\n\
             [[bin]]\nname = \"quiet\"\npath = \"src/bin/quiet.rs\"\ntest = false\n\
             [[bin]]\nname = \"tested\"\npath = \"src/bin/tested.rs\"\n",
        );
        planted.write("src/lib.rs", "pub mod outer;\n");
        planted.write("src/outer.rs", "mod inner;\n");
        planted.write(
            "src/outer/inner/mod.rs",
            "#[cfg(test)]\n#[path = \"tests/moved.rs\"]\nmod tests;\n",
        );
        planted.write(
            "src/outer/inner/tests/moved.rs",
            "#[tokio::test(start_paused = true)]\nasync fn t() {}\n",
        );
        planted.write(
            "src/bin/idle.rs",
            "fn main() { println!(\"#[test] mod gone;\"); }\n",
        );
        planted.write("src/bin/quiet.rs", "fn main() {}\n");
        planted.write("src/bin/tested.rs", "fn main() {}\n#[test]\nfn t() {}\n");

        let mut problems = test_program_problems(planted.root());
        problems.sort();

        assert_eq!(
            problems,
            [
                "planted: the library holds a test that never runs: \
                 take `test = false` out of its `[lib]` in Cargo.toml",
                "planted: the program idle holds no test, so its test program is empty: \
                 add `test = false` to its `[[bin]]` in Cargo.toml",
            ]
        );
    }

    #[test]
    fn a_library_or_program_builds_a_test_program_only_when_it_holds_a_test() {
        let repo = root();
        let mut workspaces = Vec::new();
        crate_dirs(&repo.join("dev"), &mut workspaces);
        workspaces.sort();
        workspaces.insert(0, repo);

        let problems: Vec<String> = workspaces
            .iter()
            .flat_map(|workspace| test_program_problems(workspace))
            .collect();

        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    #[test]
    fn no_other_top_level_test_file_beside_the_testsuite_folder() {
        let tests = root().join("crates/ticket-workflow/tests");
        let strays: Vec<String> = std::fs::read_dir(&tests)
            .unwrap()
            .filter_map(std::result::Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| Path::new(n).extension().is_some_and(|e| e == "rs"))
            .collect();
        assert!(
            strays.is_empty(),
            "{strays:?} in crates/ticket-workflow/tests would be its own test program (macOS checks each one, minutes apiece): \
         move each into its family's file in crates/ticket-workflow/tests/testsuite/ as a `mod` block"
        );
    }

    #[test]
    fn the_testsuite_is_one_file_per_family() {
        let suite = root().join("crates/ticket-workflow/tests/testsuite");
        let (mut files, mut folders) = (0, vec![]);
        for entry in std::fs::read_dir(&suite)
            .unwrap()
            .filter_map(std::result::Result::ok)
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_dir() {
                folders.push(name);
            } else if Path::new(&name).extension().is_some_and(|e| e == "rs") {
                files += 1;
            }
        }
        folders.sort();
        assert!(
            files <= 31 && folders == ["common", "shapes"],
            "{files} test files (at most 31) and folders {folders:?} (only common and shapes): \
             a new test goes in its family's file as a `mod` block"
        );
    }
}

mod owners {
    use super::code_shape::{code, NOBODY};
    use super::shape_base::{Cell, Keyed, Repo, Table};
    use serde_json::{json, Value};
    use std::collections::{BTreeMap, BTreeSet, HashMap};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    pub(super) fn metadata() -> Value {
        metadata_of(&root())
    }

    pub(super) fn metadata_of(workspace: &Path) -> Value {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let out = Command::new(cargo)
            .current_dir(workspace)
            .args([
                "metadata",
                "--no-deps",
                "--format-version",
                "1",
                "--offline",
            ])
            .output()
            .expect("cargo runs");
        assert!(
            out.status.success(),
            "cargo metadata failed in {}: {}",
            workspace.display(),
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    }

    fn edges() -> Vec<String> {
        let meta = metadata();
        let packages = meta["packages"].as_array().unwrap();
        let names: BTreeSet<&str> = packages.iter().filter_map(|p| p["name"].as_str()).collect();
        let mut found = BTreeSet::new();
        for package in packages {
            for dep in package["dependencies"].as_array().unwrap() {
                let target = dep["name"].as_str().unwrap();
                if dep["kind"].is_null() && names.contains(target) {
                    found.insert(format!("{} -> {target}", package["name"].as_str().unwrap()));
                }
            }
        }
        found.into_iter().collect()
    }

    fn depth(edges: &[String]) -> usize {
        fn walk<'a>(
            node: &'a str,
            deps: &HashMap<&'a str, Vec<&'a str>>,
            seen: &mut HashMap<&'a str, Option<usize>>,
        ) -> Option<usize> {
            if node == "prw-core" {
                return Some(0);
            }
            if let Some(known) = seen.get(node) {
                return *known;
            }
            seen.insert(node, None);
            let best = deps
                .get(node)
                .and_then(|next| next.iter().filter_map(|n| walk(n, deps, seen)).max());
            let here = best.map(|d| d + 1);
            seen.insert(node, here);
            here
        }
        let mut deps: HashMap<&str, Vec<&str>> = HashMap::new();
        for edge in edges {
            let (from, to) = edge.split_once(" -> ").unwrap();
            deps.entry(from).or_default().push(to);
        }
        let mut seen = HashMap::new();
        let nodes: Vec<&str> = deps.keys().copied().collect();
        nodes
            .iter()
            .filter_map(|node| walk(node, &deps, &mut seen))
            .max()
            .unwrap_or(0)
    }

    const TEXTS: [&str; 3] = ["match_as_str", "contains_as_str", "wildcard_own_enum"];

    fn enum_names<'a>(sources: impl IntoIterator<Item = &'a Keyed>) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for (_, _, text) in sources {
            let blanked = code(text);
            let mut words = blanked.split(|c: char| !(c.is_alphanumeric() || c == '_'));
            while let Some(word) = words.next() {
                if word == "enum" {
                    names.extend(words.next().map(String::from));
                }
            }
        }
        names
    }

    fn text_places(
        file: &str,
        blanked: &str,
        enums: &BTreeSet<String>,
    ) -> BTreeMap<&'static str, Vec<String>> {
        let mut found: BTreeMap<&'static str, Vec<String>> =
            TEXTS.iter().map(|t| (*t, Vec::new())).collect();
        let mut arms: Vec<(usize, String)> = Vec::new();
        for (n, line) in blanked.lines().enumerate() {
            let trimmed = line.trim();
            let place = format!("{file}:{}", n + 1);
            if trimmed.is_empty() {
                continue;
            }
            let indent = line.len() - line.trim_start().len();
            if trimmed.starts_with("match ")
                && trimmed.contains(".as_str()")
                && trimmed.ends_with(".as_str() {")
            {
                found.get_mut("match_as_str").unwrap().push(place.clone());
            }
            if trimmed.starts_with("match ") || trimmed.contains(" match ") {
                arms.retain(|(at, _)| *at <= indent);
            }
            for (at, _) in line.match_indices(".contains(&") {
                let rest = &line[at + 11..];
                let path = rest
                    .split(|c: char| !(c.is_alphanumeric() || "_.:".contains(c)))
                    .next()
                    .unwrap_or("");
                if path.ends_with(".as_str") && rest[path.len()..].starts_with("())") {
                    found
                        .get_mut("contains_as_str")
                        .unwrap()
                        .push(place.clone());
                }
            }
            if trimmed.starts_with("_ =>") {
                let own =
                    arms.iter()
                        .rev()
                        .find(|(at, _)| *at == indent)
                        .is_some_and(|(_, head)| {
                            head.starts_with("Self::")
                                || head
                                    .split("::")
                                    .next()
                                    .filter(|_| head.contains("::"))
                                    .is_some_and(|x| enums.contains(x))
                        });
                if own {
                    found.get_mut("wildcard_own_enum").unwrap().push(place);
                }
            } else if !trimmed.starts_with(['|', '}', ')', ']']) {
                arms.retain(|(at, _)| *at != indent);
                arms.push((indent, trimmed.to_string()));
            }
        }
        found
    }

    fn text_table(files: &[Keyed]) -> Table {
        let crates = || {
            files
                .iter()
                .filter(|(key, _, _)| key != "board-window" && key != "ticketboard")
        };
        let enums = enum_names(crates());
        let mut table = Table::new();
        for (key, path, text) in crates() {
            for (what, places) in text_places(path, &code(text), &enums) {
                if places.is_empty() {
                    continue;
                }
                let cell = table
                    .entry(key.clone())
                    .or_default()
                    .entry(what)
                    .or_insert(Cell {
                        count: 0,
                        places: vec![],
                    });
                cell.count += places.len();
                cell.places.extend(places);
            }
        }
        table
    }

    fn baseline() -> Value {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/owners.json");
        serde_json::from_str(&std::fs::read_to_string(file).unwrap_or_else(|_| "{}".into()))
            .unwrap()
    }

    fn fail(lines: &[String], now: &Value) {
        assert!(
            lines.is_empty(),
            "{}\n{NOBODY}\nThe baseline now:\n{}",
            lines.join("\n"),
            serde_json::to_string_pretty(now).unwrap()
        );
    }

    #[test]
    fn a_planted_text_count_is_found() {
        let text = "
fn f(s: String, w: Word) {
    match s.as_str() {
        _ => {}
    }
    let a = LIST.contains(&w.as_str());
    match w {
        Which::A => 1,
        _ => 2,
    };
    match o {
        Some(_) => 1,
        _ => 2,
    };
}
enum Which { A }
";
        let enums = enum_names(&[("c".into(), "c.rs".into(), text.into())]);
        let places = text_places("c.rs", &code(text), &enums);
        assert_eq!(places["match_as_str"], vec!["c.rs:3"]);
        assert_eq!(places["contains_as_str"], vec!["c.rs:6"]);
        assert_eq!(places["wildcard_own_enum"], vec!["c.rs:9"]);
    }

    #[test]
    fn the_depth_of_a_planted_graph() {
        let edges: Vec<String> = ["a -> b", "b -> prw-core", "a -> prw-core"]
            .map(String::from)
            .to_vec();
        assert_eq!(depth(&edges), 2);
    }

    fn package_names() -> Vec<String> {
        let meta = metadata();
        let mut names: Vec<String> = meta["packages"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p["name"].as_str().map(String::from))
            .collect();
        names.sort();
        names
    }

    fn parts_map(was: &Value) -> BTreeMap<String, String> {
        was["parts"]
            .as_object()
            .into_iter()
            .flat_map(|obj| obj.iter())
            .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
            .collect()
    }

    fn border_violations(
        packages: &[String],
        edges: &[String],
        parts: &BTreeMap<String, String>,
    ) -> Vec<String> {
        const VALID: [&str; 4] = ["reviews", "delivery", "shared", "app"];
        let mut lines = Vec::new();
        for pkg in packages {
            if parts
                .get(pkg)
                .is_none_or(|part| !VALID.contains(&part.as_str()))
            {
                lines.push(format!("crate `{pkg}` has no part in owners.json"));
            }
        }
        for pkg in parts.keys() {
            if !packages.iter().any(|p| p == pkg) {
                lines.push(format!("remove `{pkg}` from `parts` in owners.json"));
            }
        }
        for edge in edges {
            let Some((from, to)) = edge.split_once(" -> ") else {
                continue;
            };
            if matches!(
                (
                    parts.get(from).map(String::as_str),
                    parts.get(to).map(String::as_str),
                ),
                (Some("reviews"), Some("delivery")) | (Some("delivery"), Some("reviews"))
            ) {
                lines.push(format!("cross-border crate edge `{edge}`"));
            }
        }
        lines
    }

    #[test]
    fn no_edge_crosses_between_reviews_and_delivery() {
        let packages = package_names();
        let now = edges();
        let was = baseline();
        let parts = parts_map(&was);
        let lines = border_violations(&packages, &now, &parts);
        assert!(lines.is_empty(), "{}", lines.join("\n"));
    }

    #[test]
    fn a_planted_cross_border_edge_fails() {
        let packages = vec![
            "prw".to_string(),
            "prw-core".to_string(),
            "prw-push".to_string(),
            "prw-reviews".to_string(),
        ];
        let parts = BTreeMap::from([
            ("prw".to_string(), "app".to_string()),
            ("prw-core".to_string(), "shared".to_string()),
            ("prw-push".to_string(), "delivery".to_string()),
            ("prw-reviews".to_string(), "reviews".to_string()),
        ]);
        let allowed = vec![
            "prw-reviews -> prw-core".to_string(),
            "prw-push -> prw-core".to_string(),
            "prw -> prw-reviews".to_string(),
            "prw -> prw-push".to_string(),
        ];
        assert_eq!(
            border_violations(&packages, &allowed, &parts),
            Vec::<String>::new()
        );

        let rev_to_del = vec!["prw-reviews -> prw-push".to_string()];
        let err = border_violations(&packages, &rev_to_del, &parts);
        assert!(
            err.iter().any(|l| l.contains("prw-reviews -> prw-push")),
            "{err:?}"
        );

        let del_to_rev = vec!["prw-push -> prw-reviews".to_string()];
        let err = border_violations(&packages, &del_to_rev, &parts);
        assert!(
            err.iter().any(|l| l.contains("prw-push -> prw-reviews")),
            "{err:?}"
        );

        let extra_pkg = vec![
            "prw".to_string(),
            "prw-core".to_string(),
            "prw-mystery".to_string(),
            "prw-push".to_string(),
            "prw-reviews".to_string(),
        ];
        let err = border_violations(&extra_pkg, &allowed, &parts);
        assert!(err.iter().any(|l| l.contains("prw-mystery")), "{err:?}");
    }

    #[test]
    fn the_crate_graph_holds_its_baseline() {
        let now = edges();
        let deepest = depth(&now);
        let was = baseline();
        let was_edges: Vec<String> = was["edges"].as_array().map_or(vec![], |a| {
            a.iter().map(|e| e.as_str().unwrap().into()).collect()
        });
        let was_depth = usize::try_from(was["depth"].as_u64().unwrap_or(0)).unwrap();
        let mut lines = Vec::new();
        if deepest > was_depth {
            lines.push(format!(
                "the crate graph is {deepest} deep, baseline {was_depth}"
            ));
        } else if deepest < was_depth {
            lines.push(format!(
                "lower `depth` to {deepest} in the baseline file in this change"
            ));
        }
        lines.extend(
            now.iter()
                .filter(|e| !was_edges.contains(e))
                .map(|e| format!("new crate edge `{e}`")),
        );
        lines.extend(
            was_edges
                .iter()
                .filter(|e| !now.contains(e))
                .map(|e| format!("remove the edge `{e}` from the baseline file in this change")),
        );
        fail(
            &lines,
            &json!({ "depth": deepest, "edges": now, "parts": was["parts"] }),
        );
    }

    #[test]
    fn no_crate_has_more_text_matches_than_the_main_it_was_made_on() {
        let judged = Repo::here().judge(Repo::handed().as_deref(), text_table);
        eprintln!("text guard: {}", judged.note);
        assert!(
            judged.red.is_empty(),
            "{}\n{NOBODY}\n{}",
            judged.red.join("\n"),
            judged.note
        );
    }
}

mod layers {
    use super::owners::metadata;
    use serde_json::Value;

    const IO_CRATES: [&str; 8] = [
        "reqwest",
        "tokio",
        "portable-pty",
        "keyring",
        "which",
        "crossterm",
        "vt100",
        "flate2",
    ];

    fn dependencies_of(meta: &Value, name: &str) -> Option<Vec<String>> {
        let package = meta["packages"]
            .as_array()?
            .iter()
            .find(|package| package["name"] == name)?;
        Some(
            package["dependencies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|dep| dep["name"].as_str().map(String::from))
                .collect(),
        )
    }

    #[test]
    fn the_guard_tests_build_without_the_app() {
        let meta = metadata();
        let guards = meta["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|package| package["name"] == env!("CARGO_PKG_NAME"))
            .expect("the guard tests' crate is in the workspace");
        let local: Vec<&str> = guards["dependencies"]
            .as_array()
            .expect("cargo metadata lists the dependencies")
            .iter()
            .filter(|dep| dep["path"].is_string())
            .filter_map(|dep| dep["name"].as_str())
            .collect();
        assert!(
            local.is_empty(),
            "codeguard names {local:?}: a crate of this repo makes every check of the code rules build the app"
        );
    }

    #[test]
    fn the_types_crate_names_no_workspace_crate_and_no_io_crate() {
        let deps =
            dependencies_of(&metadata(), "prw-types").expect("prw-types is in the workspace");
        let wrong: Vec<&String> = deps
            .iter()
            .filter(|dep| dep.starts_with("prw-") || IO_CRATES.contains(&dep.as_str()))
            .collect();
        assert!(wrong.is_empty(), "prw-types names {wrong:?}");
    }

    #[test]
    fn the_action_crate_names_only_the_types_crate() {
        let meta = metadata();
        let deps = dependencies_of(&meta, "prw-action").expect("prw-action is in the workspace");
        let wrong: Vec<&String> = deps
            .iter()
            .filter(|dep| dep.starts_with("prw-") && dep.as_str() != "prw-types")
            .collect();
        assert!(wrong.is_empty(), "prw-action names {wrong:?}");
        let core = dependencies_of(&meta, "prw-core").expect("prw-core is in the workspace");
        assert!(
            !core.iter().any(|dep| dep == "prw-action"),
            "prw-core names prw-action"
        );
    }

    #[test]
    fn the_store_crate_names_only_the_types_and_the_core() {
        let meta = metadata();
        let deps = dependencies_of(&meta, "prw-store").expect("prw-store is in the workspace");
        let wrong: Vec<&String> = deps
            .iter()
            .filter(|dep| {
                dep.starts_with("prw-") && !["prw-types", "prw-core"].contains(&dep.as_str())
            })
            .collect();
        assert!(wrong.is_empty(), "prw-store names {wrong:?}");
        let core = dependencies_of(&meta, "prw-core").expect("prw-core is in the workspace");
        assert!(
            !core.iter().any(|dep| dep == "prw-store"),
            "prw-core names prw-store"
        );
    }

    #[test]
    fn only_prw_and_the_host_program_name_the_adapters_crate() {
        let meta = metadata();
        assert!(
            dependencies_of(&meta, "prw-adapters").is_some(),
            "prw-adapters is in the workspace"
        );
        let naming: Vec<&str> = meta["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|package| {
                package["dependencies"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|dep| dep["name"] == "prw-adapters")
            })
            .filter_map(|package| package["name"].as_str())
            .filter(|name| !["prw-cli", "prw-app", "ticket-workflow", "prw-host"].contains(name))
            .collect();
        assert!(naming.is_empty(), "{naming:?} name prw-adapters");
    }

    #[test]
    fn no_workspace_crate_depends_on_axum() {
        let meta = metadata();
        let naming: Vec<&str> = meta["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|package| {
                package["dependencies"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|dep| dep["name"] == "axum")
            })
            .filter_map(|package| package["name"].as_str())
            .collect();
        assert!(naming.is_empty(), "{naming:?} depend on axum");
    }

    #[test]
    fn the_model_provider_is_built_only_in_the_adapters_crate() {
        let root = super::python_gone::root();
        let adapter = std::fs::read_to_string(root.join("crates/adapters/src/provider.rs"))
            .unwrap_or_default();
        assert!(
            adapter.contains("impl Provider for HostProvider"),
            "crates/adapters/src/provider.rs builds no HostProvider"
        );
        let in_core: Vec<String> = super::code_shape::sources()
            .into_iter()
            .filter(|(_, path, text)| {
                path.starts_with("crates/core/src/") && text.contains("impl Provider for")
            })
            .map(|(_, path, _)| path)
            .collect();
        assert!(in_core.is_empty(), "{in_core:?} build the model provider");
    }

    #[test]
    fn the_core_names_no_terminal_crate() {
        let deps = dependencies_of(&metadata(), "prw-core").expect("prw-core is in the workspace");
        let wrong: Vec<&String> = deps
            .iter()
            .filter(|dep| {
                ["portable-pty", "crossterm", "reqwest", "tokio", "vt100"].contains(&dep.as_str())
            })
            .collect();
        assert!(wrong.is_empty(), "prw-core names {wrong:?}");
    }

    #[test]
    fn no_feature_crate_names_a_terminal_or_http_crate() {
        let meta = metadata();
        let top = dunce::canonicalize(super::python_gone::root()).unwrap();
        let banned = ["vt100", "portable-pty", "crossterm", "reqwest"];
        let mut features = 0usize;
        let mut wrong = Vec::new();
        for package in meta["packages"].as_array().into_iter().flatten() {
            let Some(manifest) = package["manifest_path"].as_str() else {
                continue;
            };
            let folder = dunce::canonicalize(std::path::Path::new(manifest).parent().unwrap())
                .unwrap()
                .strip_prefix(&top)
                .map(|rel| rel.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            if !folder.starts_with("crates/features/") {
                continue;
            }
            features += 1;
            let name = package["name"].as_str().unwrap_or(&folder);
            for dep in package["dependencies"].as_array().into_iter().flatten() {
                if let Some(dep_name) = dep["name"].as_str() {
                    if banned.contains(&dep_name) {
                        wrong.push(format!("{name} -> {dep_name}"));
                    }
                }
            }
        }
        assert!(features > 0, "no crate under crates/features/");
        assert!(
            wrong.is_empty(),
            "feature crates name banned crates: {wrong:?}"
        );
    }

    #[test]
    fn ticket_workflow_dev_dependencies_name_neither_window_nor_mocks() {
        let meta = metadata();
        let pkg = meta["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|package| package["name"] == "ticket-workflow")
            .expect("ticket-workflow is in the workspace");
        let bad: Vec<String> = pkg["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|dep| dep["kind"] == "dev")
            .filter_map(|dep| {
                let name = dep["name"].as_str()?;
                let has_mocks = dep["features"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|f| f == "mocks");
                if name == "prw-window" || has_mocks {
                    Some(format!("{name} ({:?})", dep["features"]))
                } else {
                    None
                }
            })
            .collect();
        assert!(
            bad.is_empty(),
            "ticket-workflow dev-dependencies must not name prw-window or feature mocks: {bad:?}"
        );
    }

    #[test]
    fn a_transaction_begins_only_in_the_store_file() {
        let begins: Vec<String> = super::code_shape::sources()
            .into_iter()
            .filter(|(_, path, text)| {
                path.starts_with("crates/")
                    && path.contains("/src/")
                    && path != "crates/store/src/store.rs"
                    && [
                        "new_unchecked",
                        "transaction_with_behavior",
                        "unchecked_transaction",
                    ]
                    .iter()
                    .any(|word| text.contains(word))
            })
            .map(|(_, path, _)| path)
            .collect();
        assert!(begins.is_empty(), "{begins:?} begin a transaction");
    }

    #[test]
    fn a_ticket_rule_names_no_mock_and_no_port() {
        let sources = super::code_shape::sources();
        let mut prefixes = std::collections::BTreeSet::new();
        for (_, path, _) in &sources {
            if let Some((name, _)) = path
                .strip_prefix("crates/features/")
                .and_then(|rest| rest.split_once("/src/rules/"))
            {
                prefixes.insert(format!("crates/features/{name}/src/rules/"));
            }
        }
        for required in ["tickets", "pr", "push", "merge", "fix", "rebase", "reviews"] {
            assert!(
                prefixes
                    .iter()
                    .any(|p| p.contains(&format!("/{required}/"))),
                "missing rules/ folder for {required}: {prefixes:?}"
            );
        }
        let prefixes: Vec<&str> = prefixes.iter().map(String::as_str).collect();
        for prefix in prefixes {
            let rules: Vec<(String, String)> = sources
                .iter()
                .filter(|(_, path, _)| path.starts_with(prefix))
                .map(|(_, path, text)| (path.clone(), text.clone()))
                .collect();
            assert!(!rules.is_empty(), "rules live in {prefix}");
            let ported: Vec<&str> = rules
                .iter()
                .filter(|(_, text)| {
                    ["Mock", "Db", "StateDir", "dyn "]
                        .iter()
                        .any(|word| text.contains(word))
                })
                .map(|(path, _)| path.as_str())
                .collect();
            assert!(
                ported.is_empty(),
                "{ported:?} reach a port: a rule takes plain values"
            );
        }
    }

    fn count_mocks(path: &str, text: &str) -> Vec<String> {
        let mut places = Vec::new();
        for (line_idx, line) in super::code_shape::blank_literals(text).lines().enumerate() {
            let bytes = line.as_bytes();
            let mut pos = 0;
            while let Some(rel) = line[pos..].find("::new") {
                let at = pos + rel;
                let after_ok = !bytes
                    .get(at + 5)
                    .is_some_and(|b| super::code_shape::is_ident(*b));
                let mut start = at;
                while start > 0 && super::code_shape::is_ident(bytes[start - 1]) {
                    start -= 1;
                }
                if after_ok && line[start..at].starts_with("Mock") {
                    places.push(format!("{path}:{}", line_idx + 1));
                }
                pos = at + 5;
            }
        }
        places
    }

    fn mocks_table(files: &[super::shape_base::Keyed]) -> super::shape_base::Table {
        let mut table = super::shape_base::Table::new();
        for (key, path, text) in files {
            let places = count_mocks(path, text);
            if places.is_empty() {
                continue;
            }
            let cell = table
                .entry(key.clone())
                .or_default()
                .entry("mocks")
                .or_insert(super::shape_base::Cell {
                    count: 0,
                    places: Vec::new(),
                });
            cell.count += places.len();
            cell.places.extend(places);
        }
        table
    }

    #[test]
    fn a_planted_mock_is_counted() {
        let text = r#"
let a = MockGit::new();
let b = "MockGit::new()";
let c = NotMockGit::new();
// MockGit::new()
let d = foo::MockBoard::new();
"#;
        assert_eq!(count_mocks("x.rs", text), vec!["x.rs:2", "x.rs:6"]);
        let planted = super::planted::Planted::new();
        planted.write("crates/x/src/a.rs", "pub struct A;\n");
        let base = planted.commit("base");
        planted.main_is(&base);
        planted.write(
            "crates/x/src/tests/a.rs",
            "fn t() { let _ = MockGit::new(); }\n",
        );
        planted.commit("add mock");
        let judged = super::shape_base::Repo::at(planted.root()).judge_with(
            None,
            super::code_shape::crate_all_rust,
            mocks_table,
        );
        assert!(
            judged
                .red
                .iter()
                .any(|line| line.contains("`x` has 1 `mocks`, base 0")),
            "{:?}",
            judged.red
        );
    }

    #[test]
    fn mocks_per_crate_only_fall() {
        let judged = super::shape_base::Repo::here().judge_with(
            super::shape_base::Repo::handed().as_deref(),
            super::code_shape::crate_all_rust,
            mocks_table,
        );
        eprintln!("mock guard: {}", judged.note);
        assert!(
            judged.red.is_empty(),
            "{}\n{}\n{}",
            judged.red.join("\n"),
            super::code_shape::NOBODY,
            judged.note
        );
    }

    fn word_parts(name: &str) -> Vec<String> {
        let mut parts = Vec::new();
        let mut part = String::new();
        let mut after_lower = false;
        for ch in name.chars() {
            if ch == '_' || (ch.is_ascii_uppercase() && after_lower) {
                parts.push(std::mem::take(&mut part));
            }
            after_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
            if ch != '_' {
                part.push(ch.to_ascii_lowercase());
            }
        }
        parts.push(part);
        parts.retain(|part| !part.is_empty());
        parts
    }

    fn names_a_host(name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        lower.contains("github")
            || lower.contains("graphql")
            || word_parts(name).iter().any(|part| part == "gh")
    }

    fn identifiers(text: &str) -> Vec<String> {
        use super::code_shape::{code, ident_at, is_ident};
        let blanked = code(text);
        let b = blanked.as_bytes();
        (0..b.len())
            .filter(|&i| {
                is_ident(b[i]) && !b[i].is_ascii_digit() && (i == 0 || !is_ident(b[i - 1]))
            })
            .map(|i| ident_at(b, i).to_string())
            .collect()
    }

    #[test]
    fn the_git_host_port_names_no_host() {
        for planted in ["NoGh", "from_gh", "GithubError", "GRAPHQL", "gh"] {
            assert!(names_a_host(planted), "{planted} names a host");
        }
        for plain in ["GitHost", "high", "thiserror", "GitLogin", "Ghost"] {
            assert!(!names_a_host(plain), "{plain} names no host");
        }
        let core = super::python_gone::root().join("crates/core/src");
        assert!(
            core.join("githost.rs").is_file(),
            "crates/core/src/githost.rs holds the git host port"
        );
        let mut files = vec![
            core.join("githost.rs"),
            core.join("releasefeed.rs"),
            core.join("hosterror.rs"),
        ];
        files.extend(
            std::fs::read_dir(core.join("githost"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.is_file()),
        );
        let named: Vec<String> = files
            .iter()
            .flat_map(|path| {
                let text = std::fs::read_to_string(path).unwrap_or_default();
                identifiers(&text)
                    .into_iter()
                    .filter(|name| names_a_host(name))
                    .map(move |name| format!("{}: {name}", path.display()))
            })
            .collect();
        assert!(named.is_empty(), "{named:?} name a host");
    }

    #[test]
    fn no_file_names_an_old_port() {
        let old = [
            concat!("Pr", "Reads"),
            concat!("Pr", "Writes"),
            concat!("dyn ", "Branches"),
            concat!("dyn ", "Account"),
            concat!("Mock", "Branches"),
            concat!("Mock", "Account"),
            concat!("prw_core::", "branches"),
            concat!("prw_core::", "account"),
        ];
        let named: Vec<String> = super::code_shape::sources()
            .into_iter()
            .filter(|(_, path, _)| path.starts_with("crates/"))
            .flat_map(|(_, path, text)| {
                old.iter()
                    .filter(|word| text.contains(*word))
                    .map(|word| format!("{path}: {word}"))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(
            named.is_empty(),
            "{named:?} name an old port: name `GitHost`"
        );
    }

    #[test]
    fn the_test_programs_crate_names_no_crate_of_the_app() {
        let deps =
            dependencies_of(&metadata(), "testprograms").expect("testprograms is in the workspace");
        let wrong: Vec<&String> = deps
            .iter()
            .filter(|dep| {
                (dep.starts_with("prw-") && dep.as_str() != "prw-processes")
                    || dep.as_str() == "testkit"
            })
            .collect();
        assert!(
            wrong.is_empty(),
            "testprograms names {wrong:?}: each first test run would build them for a small program"
        );
    }

    #[test]
    fn the_processes_crate_names_only_the_systems_own_crates() {
        let deps = dependencies_of(&metadata(), "prw-processes")
            .expect("prw-processes is in the workspace");
        let wrong: Vec<&String> = deps
            .iter()
            .filter(|dep| {
                !["libc", "proc_pidinfo", "rustix", "windows-sys"].contains(&dep.as_str())
            })
            .collect();
        assert!(
            wrong.is_empty(),
            "prw-processes names {wrong:?}: testprograms would build them in each first test run"
        );
    }

    #[test]
    fn the_answers_crate_names_only_the_types_crate() {
        let meta = metadata();
        let deps = dependencies_of(&meta, "prw-answers").expect("prw-answers is in the workspace");
        let wrong: Vec<&String> = deps
            .iter()
            .filter(|dep| dep.starts_with("prw-") && dep.as_str() != "prw-types")
            .collect();
        assert!(wrong.is_empty(), "prw-answers names {wrong:?}");
    }
}

mod typed_calls {
    const ALLOWED_API: [&str; 2] = [
        "crates/features/reads/src/addresses.rs",
        "crates/cli/src/read.rs",
    ];
    const ALLOWED_WINDOW_JSON: [&str; 3] = [
        "crates/window/src/banner.rs",
        "crates/window/src/layout.rs",
        "crates/window/src/providerrules.rs",
    ];
    const MAX_API_STRINGS: usize = 0;
    const MAX_WINDOW_JSON_PARSES: usize = 0;

    fn count_api_strings(text: &str) -> usize {
        let mut count = 0;
        let mut rest = text;
        while let Some(at) = rest.find("\"/api/") {
            count += 1;
            rest = &rest[at + 6..];
        }
        count
    }

    fn count_window_json_parses(text: &str) -> usize {
        text.matches("serde_json::from_str").count()
            + text.matches("serde_json::from_value").count()
    }

    #[test]
    fn a_planted_api_route_and_window_parse_are_counted() {
        assert_eq!(
            count_api_strings(r#"let p = "/api/foo"; let q = "/api/bar";"#),
            2
        );
        assert_eq!(
            count_window_json_parses("serde_json::from_str::<T>(b); serde_json::from_value(v);"),
            2
        );
    }

    #[test]
    fn api_route_strings_only_fall() {
        let count: usize = super::code_shape::sources()
            .into_iter()
            .filter(|(_, path, _)| {
                path.starts_with("crates/") && !ALLOWED_API.contains(&path.as_str())
            })
            .map(|(_, _, text)| count_api_strings(&text))
            .sum();
        assert_eq!(
            count, MAX_API_STRINGS,
            "found {count} \"/api/ strings outside reads/cli (max {MAX_API_STRINGS})"
        );
    }

    #[test]
    fn window_answer_json_parses_only_fall() {
        let count: usize = super::code_shape::sources()
            .into_iter()
            .filter(|(_, path, _)| {
                path.starts_with("crates/window/src/")
                    && !ALLOWED_WINDOW_JSON.contains(&path.as_str())
            })
            .map(|(_, _, text)| count_window_json_parses(&text))
            .sum();
        assert_eq!(
            count, MAX_WINDOW_JSON_PARSES,
            "found {count} window answer JSON parses (max {MAX_WINDOW_JSON_PARSES})"
        );
    }
}

mod session_door {
    const DOOR: [&str; 2] = [
        "crates/features/sessions/src/sender.rs",
        "crates/adapters/src/session/sessionhost.rs",
    ];

    fn types_into_a_session(code: &str) -> bool {
        let tight: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        tight.contains("sessions.send(")
            || tight.match_indices("Client::new(").any(|(at, _)| {
                tight[at..]
                    .chars()
                    .take(60)
                    .collect::<String>()
                    .contains(").send(")
            })
    }

    #[test]
    fn a_message_to_a_session_is_typed_only_through_the_sender() {
        let direct: Vec<String> = super::code_shape::sources()
            .into_iter()
            .filter(|(_, path, text)| {
                path.contains("/src/")
                    && !DOOR.contains(&path.as_str())
                    && types_into_a_session(&super::code_shape::code(text))
            })
            .map(|(_, path, _)| path)
            .collect();
        assert!(
            direct.is_empty(),
            "{direct:?} type into a session past the Sender, which holds a message while the session asks you something"
        );
    }

    #[test]
    fn a_planted_direct_send_is_found() {
        assert!(types_into_a_session(
            "self.run.sessions\n    .send(host, &text)"
        ));
        assert!(types_into_a_session(
            "Client::new(state_dir).send(host, text)"
        ));
        assert!(!types_into_a_session("sessions.press(host, b\"\\x1b\")"));
    }
}

mod spans_stay_on_the_mac {
    #[test]
    fn nothing_that_exports_spans_is_in_the_lock() {
        let lock = std::fs::read_to_string(super::python_gone::root().join("Cargo.lock"))
            .expect("Cargo.lock is in the workspace");
        let names: Vec<&str> = lock
            .lines()
            .filter_map(|line| line.strip_prefix("name = \""))
            .filter_map(|name| name.strip_suffix('"'))
            .filter(|name| {
                name.starts_with("opentelemetry")
                    || *name == "tracing-opentelemetry"
                    || *name == "tracing-appender"
            })
            .collect();
        assert!(names.is_empty(), "{names:?} can send spans off the Mac");
    }
}

mod python_gone {
    use std::path::{Path, PathBuf};

    const KEPT_PYTHON: &[&str] = &[];

    const KEPT_BIN: &[&str] = &["bin/release.sh"];

    pub(super) fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn tracked() -> Vec<String> {
        super::code_shape::tracked()
    }

    pub(super) fn the_app() -> Vec<String> {
        tracked()
            .into_iter()
            .filter(|path| !path.starts_with("dev/") && !path.starts_with("plugins/"))
            .collect()
    }

    fn first(list: &[String]) -> &[String] {
        &list[..list.len().min(10)]
    }

    #[test]
    fn no_python_file_of_the_old_app_is_left() {
        let left: Vec<String> = the_app()
            .into_iter()
            .filter(|path| {
                std::path::Path::new(path)
                    .extension()
                    .is_some_and(|e| e == "py")
                    && !KEPT_PYTHON.contains(&path.as_str())
            })
            .collect();
        assert!(
            left.is_empty(),
            "{} Python files are back (the old app is gone; its rules live in Rust): {:?}",
            left.len(),
            first(&left)
        );
    }

    #[test]
    fn there_is_one_skills_folder_skills_prw() {
        let old: Vec<String> = tracked()
            .into_iter()
            .filter(|path| path.starts_with("skills/"))
            .collect();
        assert!(old.is_empty(), "skills/ is back: {:?}", first(&old));
        assert!(
            root().join("skills-prw/prw-pr-review/SKILL.md").is_file(),
            "skills-prw/ holds the shipped skills"
        );
    }

    #[test]
    fn bin_keeps_only_the_build_and_the_release_cut() {
        let strays: Vec<String> = the_app()
            .into_iter()
            .filter(|path| path.starts_with("bin/") && !KEPT_BIN.contains(&path.as_str()))
            .collect();
        assert!(
            strays.is_empty(),
            "{} files in bin/ beyond what it keeps: {:?}",
            strays.len(),
            first(&strays)
        );
    }

    fn names_a_deleted_file(text: &str) -> Vec<String> {
        text.split(|c: char| !(c.is_alphanumeric() || "/._-".contains(c)))
            .map(|word| word.trim_matches('.'))
            .filter(|word| {
                (std::path::Path::new(word)
                    .extension()
                    .is_some_and(|e| e == "py")
                    && !word.starts_with("dev/"))
                    || [
                        "tests/run.sh",
                        "install.sh",
                        "uninstall.sh",
                        "bin/build-app.sh",
                    ]
                    .contains(word)
            })
            .map(String::from)
            .collect()
    }

    #[test]
    fn no_build_check_or_document_names_a_deleted_file() {
        let mut named = Vec::new();
        for path in the_app() {
            let in_scope = path == "README.md"
                || path.starts_with("docs/")
                || path.starts_with(".github/")
                || path == "bin/release.sh";
            if !in_scope
                || !std::path::Path::new(&path)
                    .extension()
                    .is_some_and(|e| e == "md" || e == "sh" || e == "yml")
            {
                continue;
            }
            let text = std::fs::read_to_string(root().join(&path)).unwrap_or_default();
            for word in names_a_deleted_file(&text) {
                named.push(format!("{path}: {word}"));
            }
        }
        assert!(
            named.is_empty(),
            "{} names of deleted files, first: {:?}",
            named.len(),
            first(&named)
        );
    }

    #[test]
    fn a_planted_name_is_found() {
        assert_eq!(
            names_a_deleted_file(
                "Run `tests/run.sh` or bin/prwatch.py, not dev/pictures/shoot.py."
            ),
            ["tests/run.sh", "bin/prwatch.py"]
        );
    }
}

mod swift_gone {
    use super::python_gone::{root, the_app};

    #[test]
    fn no_swift_file_of_the_app_is_left() {
        let left: Vec<String> = the_app()
            .into_iter()
            .filter(|path| {
                std::path::Path::new(path)
                    .extension()
                    .is_some_and(|e| e == "swift")
                    || path.starts_with("app/")
            })
            .collect();
        assert!(
            left.is_empty(),
            "the Swift app is back (the egui window is the app): {:?}",
            &left[..left.len().min(10)]
        );
    }

    #[test]
    fn no_script_builds_swift() {
        let script = "bin/release.sh";
        let text = std::fs::read_to_string(root().join(script)).unwrap();
        assert!(!text.contains("swiftc"), "{script} still names swiftc");
    }

    #[test]
    fn the_bundle_starts_prw_as_the_window() {
        let runner = std::fs::read_to_string(root().join("crates/bundle/src/runner.rs")).unwrap();
        assert!(
            runner.contains(r#"work.path().join("pr-watch-app")"#)
                && runner.contains(r#"app.join("Contents/MacOS").join(request.executable())"#),
            "the app's program is not pr-watch-app"
        );
    }
}

mod page_gone {
    use std::path::{Path, PathBuf};

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn tracked() -> Vec<String> {
        super::code_shape::tracked()
    }

    #[test]
    fn no_file_of_the_web_page_or_its_templates_is_left() {
        let left: Vec<String> = tracked()
            .into_iter()
            .filter(|path| {
                path.starts_with("dashboard/") || path.starts_with("crates/features/pages/")
            })
            .collect();
        assert!(
            left.is_empty(),
            "the web page is back (the egui window is the page): {:?}",
            &left[..left.len().min(10)]
        );
    }

    #[test]
    fn no_rust_source_looks_for_the_pages_folder() {
        let page_dir = ["PRW_PAGE", "_DIR"].concat();
        let mut found = Vec::new();
        for path in tracked().into_iter().filter(|path| {
            std::path::Path::new(path)
                .extension()
                .is_some_and(|e| e == "rs")
        }) {
            if path == "crates/codeguard/tests/code.rs" {
                continue;
            }
            let text = std::fs::read_to_string(root().join(&path)).unwrap_or_default();
            if text.contains(&page_dir) {
                found.push(path);
            }
        }
        assert!(
            found.is_empty(),
            "these look for the page's folder: {found:?}"
        );
    }
}

mod no_adapter_finds {
    use std::path::{Path, PathBuf};

    const FINDS: [&str; 5] = [
        "GithubApi::new",
        "Github::find",
        "GitCli::find",
        "RestBoard::new",
        "RestBoard::with",
    ];

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn tracked() -> Vec<String> {
        super::code_shape::tracked()
    }

    fn hits(text: &str) -> Vec<&'static str> {
        FINDS
            .iter()
            .copied()
            .filter(|needle| text.contains(needle))
            .collect()
    }

    #[test]
    fn a_planted_adapter_find_is_found() {
        assert_eq!(hits("let gh = GithubApi::new();"), ["GithubApi::new"]);
        assert_eq!(hits("let gh = Github::find()?;"), ["Github::find"]);
        assert_eq!(hits("let git = GitCli::find()?;"), ["GitCli::find"]);
        assert_eq!(hits("let board = RestBoard::new(dir);"), ["RestBoard::new"]);
        assert_eq!(
            hits("let board = RestBoard::with(site, email, token);"),
            ["RestBoard::with"]
        );
        assert_eq!(hits("let gh = parts.reads();"), Vec::<&str>::new());
    }

    #[test]
    fn no_adapter_find_outside_prw_and_core() {
        let mut found = Vec::new();
        for path in tracked() {
            if !Path::new(&path)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("rs"))
            {
                continue;
            }
            let in_features = path.starts_with("crates/features/") && !path.contains("/tests/");
            let in_cli = path.starts_with("crates/cli/src/")
                && path != "crates/cli/src/adapters.rs"
                && !path.contains("/tests/");
            let in_bin = (path.starts_with("crates/ticket-workflow/src/")
                || path.starts_with("crates/pr-watch/src/"))
                && !path.contains("/tests/");
            if !in_features && !in_cli && !in_bin {
                continue;
            }
            let text = std::fs::read_to_string(root().join(&path)).unwrap_or_default();
            for needle in hits(&text) {
                found.push(format!("{path}: {needle}"));
            }
        }
        assert!(
            found.is_empty(),
            "adapter finds belong only in core and crates/cli/src/adapters.rs: {found:?}"
        );
    }
}

mod local_paths {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::code_shape::{is_test_crate, root, tracked};

    const METHODS: [&str; 7] = [
        "split",
        "rsplit",
        "split_once",
        "rsplit_once",
        "starts_with",
        "strip_prefix",
        "trim_end_matches",
    ];

    const RECEIVERS: [&str; 6] = ["path", "folder", "file", "place", "dir", "program"];

    const ALLOWED: [(&str, &str); 9] = [
        ("crates/action/src/a2ui/surface.rs", "path"),
        ("crates/adapters/src/github/api.rs", "path"),
        ("crates/core/src/jira/confluence.rs", "path"),
        ("crates/features/cards/src/mineitems.rs", "path"),
        ("crates/features/guard/src/builds.rs", "program"),
        ("crates/features/reads/src/arg.rs", "path"),
        ("crates/features/sessions/src/doing.rs", "program"),
        ("crates/features/sessions/src/learnedguard.rs", "file://"),
        ("crates/window/src/chattext.rs", "file://"),
    ];

    fn hits(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        let bytes = text.as_bytes();
        for (dot, _) in text.match_indices('.') {
            let mut end = dot;
            while end > 0 && bytes[end - 1].is_ascii_whitespace() {
                end -= 1;
            }
            let mut start = end;
            while start > 0
                && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_')
            {
                start -= 1;
            }
            if start == end {
                continue;
            }
            let ident = &text[start..end];
            let Some(kind) = RECEIVERS
                .iter()
                .copied()
                .find(|r| ident == *r || ident.ends_with(&format!("_{r}")))
            else {
                continue;
            };
            let after_dot = text[dot + 1..].trim_start();
            let method_end = after_dot
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(after_dot.len());
            let method = &after_dot[..method_end];
            if !METHODS.contains(&method) {
                continue;
            }
            let after_method = after_dot[method_end..].trim_start();
            let Some(args) = after_method.strip_prefix('(') else {
                continue;
            };
            let arg = args.trim_start();
            let slash_only_list = arg.starts_with("['/'")
                && arg
                    .find(']')
                    .is_some_and(|close| !arg[..close].contains('\\'));
            if arg.starts_with("'/'") || arg.starts_with("\"/\"") || slash_only_list {
                found.push(kind.to_string());
            }
        }
        if text.contains("\"file://") {
            found.push("file://".to_string());
        }
        found
    }

    #[test]
    fn a_planted_local_path_cut_is_found() {
        assert_eq!(hits("let n = path.rsplit('/').next();"), ["path"]);
        assert_eq!(hits("let n = my_path\n    .split('/');"), ["path"]);
        assert_eq!(hits("let s = folder.trim_end_matches('/');"), ["folder"]);
        assert_eq!(hits("let ok = file.starts_with('/');"), ["file"]);
        assert_eq!(hits("let u = format!(\"file://{x}\");"), ["file://"]);
        assert_eq!(
            hits("let n = repo.rsplit('/').next();"),
            Vec::<String>::new()
        );
        assert_eq!(
            hits("let ok = path.split(['/', '\\\\']).any(|p| p == \"..\");"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn no_hand_cut_local_path_outside_hostpath() {
        let allowed: BTreeSet<(&str, &str)> = ALLOWED.iter().copied().collect();
        let mut seen = BTreeSet::new();
        let mut found = Vec::new();
        for path in tracked() {
            if !Path::new(&path)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("rs"))
            {
                continue;
            }
            if !path.starts_with("crates/")
                || path.contains("/tests/")
                || is_test_crate(&path)
                || path == "crates/types/src/hostpath.rs"
            {
                continue;
            }
            let text = std::fs::read_to_string(root().join(&path)).unwrap_or_default();
            for hit in hits(&text) {
                let key = (path.as_str(), hit.as_str());
                if allowed.contains(&key) {
                    seen.insert((path.clone(), hit));
                } else {
                    found.push(format!("{path}: {hit}"));
                }
            }
        }
        let stale: Vec<(&str, &str)> = allowed
            .into_iter()
            .filter(|(p, k)| !seen.contains(&(p.to_string(), k.to_string())))
            .collect();
        assert!(
            found.is_empty(),
            "local path cuts belong in HostPath (crates/types/src/hostpath.rs): {found:?}"
        );
        assert!(stale.is_empty(), "stale ALLOWED entries: {stale:?}");
    }
}

mod step_words {
    use super::code_shape::root;

    const SOURCES: [&str; 3] = [
        "crates/features/tickets/src/plan.rs",
        "crates/features/tickets/src/steps.rs",
        "crates/window/src/ticketsteps.rs",
    ];

    fn ticket_keys(text: &str) -> Vec<&str> {
        text.split(|one: char| !one.is_ascii_alphanumeric() && one != '-')
            .filter(|word| {
                word.split_once('-').is_some_and(|(project, number)| {
                    project.starts_with(|first: char| first.is_ascii_uppercase())
                        && project.chars().all(|one| one.is_ascii_uppercase())
                        && !number.is_empty()
                        && number.chars().all(|one| one.is_ascii_digit())
                })
            })
            .collect()
    }

    fn sources() -> Vec<(&'static str, String)> {
        SOURCES
            .iter()
            .map(|path| {
                let text = std::fs::read_to_string(root().join(path)).expect("the source reads");
                (*path, text)
            })
            .collect()
    }

    #[test]
    fn a_planted_ticket_key_is_found() {
        assert_eq!(
            ticket_keys("let said = \"walk ABC-12 first\"; - Agent: x-1 A- B-c"),
            ["ABC-12"]
        );
    }

    #[test]
    fn the_step_code_names_no_project() {
        for (path, text) in sources() {
            assert_eq!(ticket_keys(&text), Vec::<&str>::new(), "{path}");
        }
    }

    #[test]
    fn the_step_code_runs_no_model_itself() {
        for (path, text) in sources() {
            assert!(!text.contains("\"claude"), "{path} runs a model itself");
        }
    }
}

mod provider_layer {
    use std::collections::BTreeMap;

    use super::code_shape::{code, sources};

    const FORBIDDEN: [&str; 11] = [
        "--dangerously-skip-permissions",
        "--append-system-prompt-file",
        "--plugin-dir",
        "--conversation",
        "transcript_full.jsonl",
        "agy-models.json",
        "--disallowedTools",
        "--mcp-config",
        ".gemini/antigravity-cli/brain",
        ".gemini/antigravity-cli/log",
        "agy -i ",
    ];

    const BRANCH_CEILING: [(&str, usize); 8] = [
        ("crates/core/src/config.rs", 1),
        ("crates/features/activity/src/turn.rs", 2),
        ("crates/features/health/src/local.rs", 2),
        ("crates/features/tickets/src/dialog.rs", 2),
        ("crates/features/usage/src/share.rs", 2),
        ("crates/features/usage/src/units.rs", 3),
        ("crates/features/usage/src/week.rs", 3),
        ("crates/window/src/providerrules.rs", 6),
    ];

    fn has_bare_variant(line: &str) -> bool {
        ["Cli::Claude", "Cli::Agy"].iter().any(|needle| {
            let mut from = 0;
            while let Some(pos) = line[from..].find(needle) {
                let end = from + pos + needle.len();
                let next = line.as_bytes().get(end).copied();
                if !next.is_some_and(|b| b == b'.' || b == b'_' || b.is_ascii_alphanumeric()) {
                    return true;
                }
                from = end;
            }
            false
        })
    }

    fn is_provider_code(path: &str) -> bool {
        path.starts_with("crates/core/src/cli/") || path == "crates/adapters/src/provider.rs"
    }

    fn branch_count(text: &str) -> usize {
        code(text)
            .lines()
            .filter(|line| {
                let cmp = has_bare_variant(line) && (line.contains("==") || line.contains("!="));
                let arm = line
                    .split_once("=>")
                    .is_some_and(|(lhs, _)| has_bare_variant(lhs));
                cmp || arm
            })
            .count()
    }

    #[test]
    fn no_code_outside_cli_names_a_providers_flag_or_file() {
        let mut hits = Vec::new();
        for (_crate_name, path, text) in sources() {
            if is_provider_code(&path) {
                continue;
            }
            for needle in FORBIDDEN {
                if text.contains(needle) {
                    hits.push(format!("{path}: {needle}"));
                }
            }
        }
        assert!(
            hits.is_empty(),
            "code outside crates/core/src/cli/ and crates/adapters/src/provider.rs names a provider flag or file: {hits:?}"
        );
    }

    #[test]
    fn no_code_outside_cli_branches_on_a_provider() {
        let ceilings: BTreeMap<&str, usize> = BRANCH_CEILING.into_iter().collect();
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for (_crate_name, path, text) in sources() {
            if is_provider_code(&path) {
                continue;
            }
            let n = branch_count(&text);
            if n > 0 {
                counts.insert(path, n);
            }
        }
        let mut errors = Vec::new();
        for (path, n) in &counts {
            let max = ceilings.get(path.as_str()).copied().unwrap_or(0);
            if *n > max {
                errors.push(format!("{path}: {n} provider branches (ceiling {max})"));
            }
        }
        for (path, max) in &ceilings {
            let n = counts.get(*path).copied().unwrap_or(0);
            if n < *max {
                errors.push(format!("lower {path} ceiling from {max} to {n}"));
            }
        }
        assert!(
            errors.is_empty(),
            "provider branches outside crates/core/src/cli/ and crates/adapters/src/provider.rs:\n{}",
            errors.join("\n")
        );
    }

    #[test]
    fn no_crate_names_claudelink_or_claudenet() {
        let mut hits = Vec::new();
        for (_crate_name, path, text) in sources() {
            for needle in ["ClaudeLink", "ClaudeCli", "ClaudeNet"] {
                if text.contains(needle) {
                    hits.push(format!("{path}: {needle}"));
                }
            }
        }
        assert!(
            hits.is_empty(),
            "legacy provider types remain: {}",
            hits.join(", ")
        );
    }
}

mod pr_number_type {
    use super::code_shape::{code, sources};

    const BARE_PARAM_TYPES: [&str; 4] = ["u32", "u64", "String", "&str"];
    const BARE_FIELD_TYPES: [&str; 3] = ["u32", "u64", "String"];

    fn is_ident(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_'
    }

    fn bare_type(rest: &str, allowed: &[&str]) -> Option<&'static str> {
        let trimmed = rest.trim_start();
        let inner = trimmed
            .strip_prefix("Option<")
            .and_then(|after| {
                let (inside, tail) = after.split_once('>')?;
                let ok = tail
                    .as_bytes()
                    .first()
                    .is_none_or(|b| !is_ident(*b) && *b != b':');
                ok.then_some(inside.trim())
            })
            .unwrap_or(trimmed);
        for kind in allowed {
            if let Some(after) = inner.strip_prefix(kind) {
                let boundary = after
                    .as_bytes()
                    .first()
                    .is_none_or(|b| !is_ident(*b) && *b != b':');
                if boundary {
                    return Some(match *kind {
                        "u32" => "u32",
                        "u64" => "u64",
                        "String" => "String",
                        "&str" => "&str",
                        _ => "",
                    });
                }
            }
        }
        None
    }

    fn split_params(params: &str) -> Vec<&str> {
        let mut parts = Vec::new();
        let (mut start, mut depth) = (0, 0usize);
        for (i, ch) in params.char_indices() {
            match ch {
                '(' | '<' | '[' | '{' => depth += 1,
                ')' | '>' | ']' | '}' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    parts.push(params[start..i].trim());
                    start = i + 1;
                }
                _ => {}
            }
        }
        let tail = params[start..].trim();
        if !tail.is_empty() {
            parts.push(tail);
        }
        parts
    }

    fn param_name_and_type(param: &str) -> Option<(&str, &str)> {
        let (name, kind) = param.split_once(':')?;
        let name = name
            .trim()
            .strip_prefix("mut ")
            .unwrap_or(name.trim())
            .trim_start_matches('_');
        Some((name, kind.trim()))
    }

    fn fn_pair_hits(text: &str) -> Vec<String> {
        let stripped = code(text);
        let bytes = stripped.as_bytes();
        let mut hits = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            let starts = stripped[i..].starts_with("fn ") && (i == 0 || !is_ident(bytes[i - 1]));
            if !starts {
                i += 1;
                continue;
            }
            let Some(open) = stripped[i..].find('(').map(|at| i + at) else {
                break;
            };
            let header = &stripped[i..open];
            if header.contains('{') || header.contains(';') {
                i += 3;
                continue;
            }
            let mut depth = 0usize;
            let mut close = None;
            for (offset, ch) in stripped[open..].char_indices() {
                match ch {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            close = Some(open + offset);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(close) = close else {
                break;
            };
            let params = split_params(&stripped[open + 1..close]);
            let has_repo = params
                .iter()
                .filter_map(|p| param_name_and_type(p))
                .any(|(name, _)| name == "repo");
            if has_repo {
                for (name, kind) in params.iter().filter_map(|p| param_name_and_type(p)) {
                    if matches!(name, "number" | "pr") {
                        if let Some(bare) = bare_type(kind, &BARE_PARAM_TYPES) {
                            let line = stripped[..i].bytes().filter(|b| *b == b'\n').count() + 1;
                            hits.push(format!("line {line}: {name}: {bare}"));
                        }
                    }
                }
            }
            i = close + 1;
        }
        hits
    }

    fn field_hits(text: &str) -> Vec<String> {
        let stripped = code(text);
        let mut hits = Vec::new();
        let mut brace_depth = 0usize;
        let mut in_type_body = Vec::<usize>::new();
        let mut pending_type = false;
        for (idx, line) in stripped.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with("pub struct ")
                || trimmed.starts_with("struct ")
                || trimmed.starts_with("pub(crate) struct ")
                || trimmed.starts_with("pub enum ")
                || trimmed.starts_with("enum ")
                || trimmed.starts_with("pub(crate) enum ")
            {
                pending_type = true;
            }
            if !in_type_body.is_empty() {
                let field = trimmed
                    .strip_prefix("pub ")
                    .or_else(|| trimmed.strip_prefix("pub(crate) "))
                    .unwrap_or(trimmed);
                if let Some(after) = field.strip_prefix("number:") {
                    if let Some(bare) = bare_type(after, &BARE_FIELD_TYPES) {
                        hits.push(format!("line {}: field number: {bare}", idx + 1));
                    }
                }
            }
            for ch in line.chars() {
                match ch {
                    '{' => {
                        brace_depth += 1;
                        if pending_type {
                            in_type_body.push(brace_depth);
                            pending_type = false;
                        }
                    }
                    '}' => {
                        if in_type_body.last() == Some(&brace_depth) {
                            in_type_body.pop();
                        }
                        brace_depth = brace_depth.saturating_sub(1);
                    }
                    ';' if pending_type => pending_type = false,
                    _ => {}
                }
            }
        }
        hits
    }

    fn hits(text: &str) -> Vec<String> {
        let mut found = fn_pair_hits(text);
        found.extend(field_hits(text));
        found
    }

    #[test]
    fn a_planted_bare_pr_number_is_found() {
        let sample = r"
pub struct Card {
    pub number: u32,
}
pub struct Row {
    pub number: Option<u64>,
}
pub fn open(repo: &str, number: &str) {}
pub fn review(repo: &Repo, number: u64) {}
pub fn ok(pr: &PrKey) {}
pub fn point(number: u32) {}
";
        let found = hits(sample);
        assert_eq!(found.len(), 4, "{found:?}");
    }

    #[test]
    fn no_code_outside_prkey_uses_a_bare_pr_number() {
        let mut found = Vec::new();
        for (_crate_name, path, text) in sources() {
            if path == "crates/types/src/prkey.rs" {
                continue;
            }
            for hit in hits(&text) {
                found.push(format!("{path} {hit}"));
            }
        }
        assert!(
            found.is_empty(),
            "bare PR number types or (repo, number) pairs remain: {found:?}"
        );
    }
}

mod jira_board_layer {
    use super::code_shape::sources;

    const FORBIDDEN: [&str; 10] = [
        "Jira::",
        "jira::saved",
        "jira::save(",
        "JiraRest",
        "prw_jira::Tracker",
        "JiraTracker",
        "RestBoard::",
        "/rest/api/",
        "/rest/agile/",
        "/si/jira.issueviews",
    ];

    fn hits(path: &str, text: &str) -> Vec<String> {
        let mut found = Vec::new();
        for (line_no, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            for needle in FORBIDDEN {
                if needle == "RestBoard::" && path == "crates/cli/src/adapters.rs" {
                    continue;
                }
                if line.contains(needle) {
                    found.push(format!("{path}:{}: {needle}", line_no + 1));
                }
            }
        }
        found
    }

    #[test]
    fn a_planted_jira_leak_is_found() {
        let sample = "\
let _ = Jira::signed_in(dir);
let _ = jira::saved();
let _ = jira::save(email, token);
fn f(x: &dyn JiraRest, y: &dyn prw_jira::Tracker, z: JiraTracker) {}
let _ = RestBoard::new(dir);
const A: &str = \"/rest/api/3/myself\";
const B: &str = \"/rest/agile/1.0/board\";
const C: &str = \"/si/jira.issueviews:issue-xml\";
";
        let found = hits("sample.rs", sample);
        assert_eq!(found.len(), FORBIDDEN.len(), "{found:?}");
        let allowed_rest = hits("crates/cli/src/adapters.rs", "let _ = RestBoard::new(dir);");
        assert!(allowed_rest.is_empty(), "{allowed_rest:?}");
        let blocked_jira = hits("crates/cli/src/adapters.rs", "let _ = Jira::open(dir);");
        assert!(!blocked_jira.is_empty(), "{blocked_jira:?}");
    }

    #[test]
    fn no_code_outside_core_jira_bypasses_ticket_board() {
        let mut found = Vec::new();
        for (_crate_name, path, text) in sources() {
            if ["crates/core/src/jira", "crates/adapters/src/jira"]
                .iter()
                .any(|folder| {
                    path == format!("{folder}.rs") || path.starts_with(&format!("{folder}/"))
                })
            {
                continue;
            }
            found.extend(hits(&path, &text));
        }
        assert!(
            found.is_empty(),
            "code outside core/src/jira and adapters/src/jira bypasses TicketBoard: {found:?}"
        );
    }
}

mod release_devboard_isolation {
    use super::code_shape::root;
    use std::process::Command;

    #[test]
    fn release_feature_set_links_no_devboard_code() {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        for pkg in ["ticket-workflow", "prw-app"] {
            let out = Command::new(&cargo)
                .current_dir(root())
                .args(["tree", "--locked", "-p", pkg, "--prefix", "none"])
                .output()
                .expect("cargo tree runs");
            assert!(
                out.status.success(),
                "cargo tree failed for {pkg}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            let tree = String::from_utf8_lossy(&out.stdout);
            assert!(
                !tree.lines().any(|line| line.starts_with("prw-dev ")),
                "default {pkg} links prw-dev:\n{tree}"
            );
        }
    }

    #[test]
    fn programs_build_shares_features_with_the_process_test_build() {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let allowed: &[(&str, &str)] = &[];
        let run_tree = |args: &[&str]| -> std::collections::BTreeSet<String> {
            let out = Command::new(&cargo)
                .current_dir(root())
                .args(args)
                .output()
                .expect("cargo tree runs");
            assert!(
                out.status.success(),
                "cargo tree failed ({args:?}): {}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(|line| line.strip_suffix(" (*)").unwrap_or(line).trim().to_string())
                .filter(|line| !line.is_empty())
                .collect()
        };
        for target in [None, Some("x86_64-unknown-linux-gnu")] {
            let mut test_args = vec![
                "tree",
                "--locked",
                "-p",
                "ticket-workflow",
                "-p",
                "pr-watch",
                "-p",
                "prw-host",
                "-f",
                "{p} [{f}]",
                "--prefix",
                "none",
            ];
            let mut prog_args = vec![
                "tree",
                "--locked",
                "-p",
                "prw-host",
                "-p",
                "pr-watch",
                "-p",
                "ticket-workflow",
                "--edges",
                "normal,build",
                "-f",
                "{p} [{f}]",
                "--prefix",
                "none",
            ];
            if let Some(t) = target {
                test_args.extend(["--target", t]);
                prog_args.extend(["--target", t]);
            }
            let tests = run_tree(&test_args);
            let progs = run_tree(&prog_args);
            let diff: Vec<String> = progs
                .difference(&tests)
                .filter(|line| {
                    let pkg = line.split_whitespace().next().unwrap_or("");
                    !allowed.iter().any(|(name, _)| *name == pkg)
                })
                .cloned()
                .collect();
            assert!(
                diff.is_empty(),
                "programs build differs from process test build (target={target:?}):\n{}",
                diff.join("\n")
            );
        }
    }
}

mod adapter_id_types {
    use super::code_shape::{code, sources};

    const BARE_PARAM_TYPES: [&str; 7] = [
        "&str",
        "String",
        "Option<String>",
        "Option<&str>",
        "&[String]",
        "&[&str]",
        "impl Into<String>",
    ];
    const BARE_FIELD_TYPES: [&str; 3] = ["String", "Option<String>", "Vec<String>"];

    struct PortRule {
        file: &'static str,
        fns: &'static [&'static str],
        params: &'static [&'static str],
        ret_fns: &'static [&'static str],
        fields: &'static [(&'static str, &'static str)],
    }

    const RULES: [PortRule; 25] = [
        PortRule {
            file: "crates/core/src/ticketboard.rs",
            fns: &[
                "read_ticket",
                "read_tickets",
                "subtasks_of",
                "recent_created",
                "export_xml",
                "comments",
                "recent_comments",
                "comment_by_id",
                "changelog",
                "transitions",
                "add_comment",
                "edit_comment",
                "edit_comment_quietly",
                "move_ticket",
                "create_ticket",
                "edit_ticket",
                "assign_ticket",
                "link_tickets",
                "log_work",
            ],
            params: &[
                "key",
                "keys",
                "parent_keys",
                "parent",
                "parent_key",
                "inward_key",
                "outward_key",
            ],
            ret_fns: &["create_ticket"],
            fields: &[("BatchItem", "key")],
        },
        PortRule {
            file: "crates/core/src/githost.rs",
            fns: &[],
            params: &["key", "repo"],
            ret_fns: &["merged_under", "merged_into"],
            fields: &[],
        },
        PortRule {
            file: "crates/store/src/checkouts.rs",
            fns: &[
                "clone_fetch",
                "clone_fetch_pr",
                "clone_read",
                "clone_read_pr",
                "pushed",
                "ensure",
                "keep",
                "throw_away",
                "remove",
                "for_ticket",
                "remove_ticket",
                "leftovers",
            ],
            params: &["key", "repo", "head"],
            ret_fns: &["all"],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/githost.rs",
            fns: &["unreadable", "quick_repo"],
            params: &["repo"],
            ret_fns: &[],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/githost.rs",
            fns: &[],
            params: &["repo"],
            ret_fns: &[],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/githost.rs",
            fns: &[],
            params: &["repo"],
            ret_fns: &[],
            fields: &[],
        },
        PortRule {
            file: "crates/types/src/settings.rs",
            fns: &["at"],
            params: &["repo"],
            ret_fns: &[],
            fields: &[("Repo", "repo"), ("Repo", "name")],
        },
        PortRule {
            file: "crates/types/src/statedir.rs",
            fns: &["ticket_worktree"],
            params: &["repo", "key"],
            ret_fns: &[],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/githost.rs",
            fns: &["compare", "failed_runs"],
            params: &["from", "to", "head"],
            ret_fns: &[],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/githost.rs",
            fns: &["approve", "review", "merge"],
            params: &["head"],
            ret_fns: &[],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/githost/facts.rs",
            fns: &[],
            params: &[],
            ret_fns: &[],
            fields: &[("Facts", "head")],
        },
        PortRule {
            file: "crates/core/src/git.rs",
            fns: &["has_commit", "push_leased", "reset_keep", "move_branch"],
            params: &["sha", "read", "new", "old"],
            ret_fns: &["head", "resolve", "merge_base", "remote_head", "short_sha"],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/cli/cliprovider.rs",
            fns: &[
                "new_session_id",
                "guard_session_id",
                "conversation_log",
                "send_message",
                "tool_output_roots",
                "scratchpad_roots",
                "is_own_tool_output",
                "is_own_scratchpad",
                "brain_log_in",
            ],
            params: &["id", "conversation_id", "session"],
            ret_fns: &["new_session_id", "guard_session_id"],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/sessions.rs",
            fns: &[
                "start",
                "send",
                "press",
                "screen",
                "screen_since",
                "info",
                "end",
            ],
            params: &["id"],
            ret_fns: &[],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/cli/cliprovider.rs",
            fns: &["show_session"],
            params: &["session_id"],
            ret_fns: &[],
            fields: &[],
        },
        PortRule {
            file: "crates/types/src/statedir.rs",
            fns: &[
                "session_agents",
                "session_screen",
                "session_keys",
                "session_reads",
            ],
            params: &["id"],
            ret_fns: &[],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/ticketboard.rs",
            fns: &["assign_ticket"],
            params: &["account_id"],
            ret_fns: &[],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/jira/ticket.rs",
            fns: &["mentions"],
            params: &["account"],
            ret_fns: &[],
            fields: &[("Person", "account_id")],
        },
        PortRule {
            file: "crates/core/src/githost.rs",
            fns: &[],
            params: &[],
            ret_fns: &["login", "quick_login"],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/githost.rs",
            fns: &[],
            params: &[],
            ret_fns: &["commits", "thread_starter", "comment_author"],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/githost.rs",
            fns: &["request_reviewers", "remove_reviewers"],
            params: &["logins"],
            ret_fns: &[],
            fields: &[],
        },
        PortRule {
            file: "crates/core/src/githost/facts.rs",
            fns: &[],
            params: &[],
            ret_fns: &[],
            fields: &[("Facts", "author")],
        },
        PortRule {
            file: "crates/core/src/githost/mergedreview.rs",
            fns: &[],
            params: &[],
            ret_fns: &[],
            fields: &[("MergedReview", "author"), ("MergedReview", "reviewers")],
        },
        PortRule {
            file: "crates/core/src/githost/thread.rs",
            fns: &[],
            params: &[],
            ret_fns: &[],
            fields: &[("Thread", "resolved_by")],
        },
        PortRule {
            file: "crates/types/src/settings.rs",
            fns: &[],
            params: &[],
            ret_fns: &[],
            fields: &[("Repo", "me")],
        },
    ];

    fn is_ident(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_'
    }

    fn normalize_ws(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn is_bare_param(kind: &str) -> bool {
        let norm = normalize_ws(kind);
        BARE_PARAM_TYPES.contains(&norm.as_str())
    }

    fn has_bare_string_return(ret: &str) -> bool {
        let norm = normalize_ws(ret);
        norm.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|word| word == "String" || word == "str")
    }

    fn split_params(params: &str) -> Vec<&str> {
        let mut parts = Vec::new();
        let (mut start, mut depth) = (0, 0usize);
        for (i, ch) in params.char_indices() {
            match ch {
                '(' | '<' | '[' | '{' => depth += 1,
                ')' | '>' | ']' | '}' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    parts.push(params[start..i].trim());
                    start = i + 1;
                }
                _ => {}
            }
        }
        let tail = params[start..].trim();
        if !tail.is_empty() {
            parts.push(tail);
        }
        parts
    }

    fn param_name_and_type(param: &str) -> Option<(&str, &str)> {
        let (name, kind) = param.split_once(':')?;
        let name = name
            .trim()
            .strip_prefix("mut ")
            .unwrap_or(name.trim())
            .trim_start_matches('_');
        Some((name, kind.trim()))
    }

    fn fn_hits(text: &str, rule: &PortRule) -> Vec<String> {
        let stripped = code(text);
        let bytes = stripped.as_bytes();
        let mut hits = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            let starts = stripped[i..].starts_with("fn ") && (i == 0 || !is_ident(bytes[i - 1]));
            if !starts {
                i += 1;
                continue;
            }
            let Some(open) = stripped[i..].find('(').map(|at| i + at) else {
                break;
            };
            let header = &stripped[i..open];
            if header.contains('{') || header.contains(';') {
                i += 3;
                continue;
            }
            let fn_name = header
                .strip_prefix("fn ")
                .unwrap_or("")
                .split('<')
                .next()
                .unwrap_or("")
                .trim();
            let mut depth = 0usize;
            let mut close = None;
            for (offset, ch) in stripped[open..].char_indices() {
                match ch {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            close = Some(open + offset);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(close) = close else {
                break;
            };
            let line = stripped[..i].bytes().filter(|b| *b == b'\n').count() + 1;
            let matches_fn = rule.fns.is_empty() || rule.fns.contains(&fn_name);
            if matches_fn {
                for param in split_params(&stripped[open + 1..close]) {
                    if let Some((name, kind)) = param_name_and_type(param) {
                        if rule.params.contains(&name) && is_bare_param(kind) {
                            hits.push(format!(
                                "line {line} {fn_name} param {name}: {}",
                                normalize_ws(kind)
                            ));
                        }
                    }
                }
            }
            if rule.ret_fns.contains(&fn_name) {
                let tail = &stripped[close + 1..];
                let end = tail.find(['{', ';']).unwrap_or(tail.len());
                let sig_tail = &tail[..end];
                if let Some((_, ret)) = sig_tail.split_once("->") {
                    if has_bare_string_return(ret) {
                        hits.push(format!(
                            "line {line} {fn_name} return: {}",
                            normalize_ws(ret)
                        ));
                    }
                }
            }
            i = close + 1;
        }
        hits
    }

    fn field_hits(text: &str, rule: &PortRule) -> Vec<String> {
        if rule.fields.is_empty() {
            return Vec::new();
        }
        let stripped = code(text);
        let mut hits = Vec::new();
        let mut brace_depth = 0usize;
        let mut in_type_body: Vec<(usize, String)> = Vec::new();
        let mut pending_type: Option<String> = None;
        for (idx, line) in stripped.lines().enumerate() {
            let trimmed = line.trim();
            for prefix in [
                "pub struct ",
                "struct ",
                "pub(crate) struct ",
                "pub enum ",
                "enum ",
                "pub(crate) enum ",
            ] {
                if let Some(rest) = trimmed.strip_prefix(prefix) {
                    let name = rest
                        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                        .next()
                        .unwrap_or("");
                    if !name.is_empty() {
                        pending_type = Some(name.to_string());
                    }
                    break;
                }
            }
            if let Some((_, current_type)) = in_type_body.last() {
                let field = trimmed
                    .strip_prefix("pub ")
                    .or_else(|| trimmed.strip_prefix("pub(crate) "))
                    .unwrap_or(trimmed);
                if let Some((field_name, field_type)) = field.split_once(':') {
                    let field_name = field_name.trim();
                    let field_type = normalize_ws(field_type.trim_end_matches(','));
                    if rule.fields.contains(&(current_type.as_str(), field_name))
                        && BARE_FIELD_TYPES.contains(&field_type.as_str())
                    {
                        hits.push(format!(
                            "line {} {current_type}.{field_name}: {field_type}",
                            idx + 1
                        ));
                    }
                }
            }
            for ch in line.chars() {
                match ch {
                    '{' => {
                        brace_depth += 1;
                        if let Some(name) = pending_type.take() {
                            in_type_body.push((brace_depth, name));
                        }
                    }
                    '}' => {
                        if in_type_body.last().is_some_and(|(d, _)| *d == brace_depth) {
                            in_type_body.pop();
                        }
                        brace_depth = brace_depth.saturating_sub(1);
                    }
                    ';' if pending_type.is_some() => pending_type = None,
                    _ => {}
                }
            }
        }
        hits
    }

    fn hits(text: &str, rule: &PortRule) -> Vec<String> {
        let mut found = fn_hits(text, rule);
        found.extend(field_hits(text, rule));
        found
    }

    struct Source<'a> {
        path: &'a str,
        text: &'a str,
    }

    fn check_rules(sources: &[Source<'_>], rules: &[PortRule]) -> Vec<String> {
        let mut found = Vec::new();
        for rule in rules {
            match sources.iter().find(|one| one.path == rule.file) {
                Some(one) => {
                    for hit in hits(one.text, rule) {
                        found.push(format!("{} {hit}", one.path));
                    }
                }
                None => found.push(format!("missing port file in sources(): {}", rule.file)),
            }
        }
        found
    }

    #[test]
    fn a_planted_bare_port_id_is_found() {
        let board_sample = r"
pub struct BatchItem {
    pub key: String,
}
pub trait TicketBoard {
    fn read_ticket(&self, key: &str, scope: TicketScope) -> Result<Ticket, Fail>;
    fn create_ticket(&self, fields: &Value) -> Result<String, Fail>;
    fn read_tickets(&self, keys: &[TicketKey], scope: TicketScope) -> Vec<BatchItem>;
}
";
        let found = hits(board_sample, &RULES[0]);
        assert_eq!(found.len(), 3, "{found:?}");

        let branch_sample = r"
pub trait Branches {
    fn branches_named(&self, repo: &Repo, key: &str) -> Result<Vec<String>, HostError>;
}
";
        assert_eq!(hits(branch_sample, &RULES[1]).len(), 1);

        let clean_branch = r"
pub trait Branches {
    fn branches_named(&self, repo: &Repo, key: &TicketKey) -> Result<Vec<String>, HostError>;
}
";
        let clean = hits(clean_branch, &RULES[1]);
        assert!(clean.is_empty(), "{clean:?}");

        let account_sample = r"
pub trait Account {
    fn unreadable(&self, host: &str, repo: &str) -> Option<Unread>;
}
";
        assert_eq!(hits(account_sample, &RULES[3]).len(), 1);

        let repo_sample = r"
pub struct Repo {
    pub repo: String,
    pub name: RepoName,
}
impl Repo {
    pub fn at(host: &str, repo: &str) -> Repo { todo!() }
}
";
        assert_eq!(hits(repo_sample, &RULES[6]).len(), 2);
    }

    #[test]
    fn no_core_port_uses_a_bare_id() {
        let all = sources();
        let files: Vec<Source<'_>> = all
            .iter()
            .map(|(_, path, text)| Source { path, text })
            .collect();
        let found = check_rules(&files, &RULES);
        assert!(
            found.is_empty(),
            "core ports or models still use bare string ids: {found:?}"
        );
    }

    #[test]
    fn a_missing_rule_file_is_reported() {
        let missing = [PortRule {
            file: "crates/core/src/renamed_port.rs",
            fns: &["read_ticket"],
            params: &["key"],
            ret_fns: &[],
            fields: &[],
        }];
        let found = check_rules(&[], &missing);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("crates/core/src/renamed_port.rs"),
            "{found:?}"
        );
    }
}

mod skills_name_no_gh {
    use regex::Regex;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect(&path, out);
            } else {
                out.push(path);
            }
        }
    }

    #[test]
    fn no_skill_or_review_prompt_calls_gh() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        collect(&root.join("skills-prw"), &mut files);
        for prompt in [
            "crates/features/reviews/src/start.rs",
            "crates/features/reviews/src/checkspass.rs",
            "crates/features/reviews/src/textpass.rs",
        ] {
            files.push(root.join(prompt));
        }
        let call =
            Regex::new(r"(^|[\s`(])gh (api|pr|run|repo|issue|search|release|auth)\b|Bash\(gh")
                .unwrap();
        let mut hits = Vec::new();
        for path in files {
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let shipped = if path.extension().is_some_and(|e| e == "rs") {
                text.split("#[cfg(test)]").next().unwrap_or_default()
            } else {
                text.as_str()
            };
            for (at, line) in shipped.lines().enumerate() {
                if call.is_match(line) {
                    hits.push(format!("{}:{}: {}", path.display(), at + 1, line.trim()));
                }
            }
        }
        assert!(hits.is_empty(), "gh still named:\n{}", hits.join("\n"));
    }
}

mod no_gh {
    use super::code_shape::is_test_crate;
    use regex::Regex;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect(&path, out);
            } else {
                out.push(path);
            }
        }
    }

    #[test]
    fn crates_src_has_no_gh() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        collect(&root.join("crates"), &mut files);
        let word = Regex::new(r"\bgh\b").unwrap();
        let mut hits = Vec::new();
        for path in files {
            let rel = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .to_string_lossy()
                .into_owned();
            if path.extension().is_none_or(|ext| ext != "rs")
                || !rel.contains("/src/")
                || rel.contains("/tests/")
                || is_test_crate(&rel)
                || rel == "crates/types/src/oldpaths.rs"
                || rel == "crates/features/guard/src/keptoff.rs"
            {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let shipped = text.split("#[cfg(test)]").next().unwrap_or_default();
            for (at, line) in shipped.lines().enumerate() {
                if word.is_match(line) {
                    hits.push(format!("{rel}:{}: {}", at + 1, line.trim()));
                }
            }
        }
        assert!(hits.is_empty(), "gh still in src:\n{}", hits.join("\n"));
    }
}

mod code_growth {
    use super::code_shape::{
        code, ident_at, is_ident, off_line, parens, skip_space, sources, starts_word,
    };
    use std::collections::{BTreeMap, HashMap};
    use std::fmt::Write as _;

    const LONG_LIMIT: usize = 100;
    const MIN_TOKENS: usize = 40;
    const SHINGLE_LEN: usize = 6;
    const SHARE_NUM: usize = 1;
    const SHARE_DEN: usize = 3;

    pub(crate) const RULE_TEXT: &str = "long_lines: per crate, sum over non-test fns of (lines - 100) where lines > 100, \
counting from the `fn` line to its matching closing brace (nested closures count once inside their fn). \
near_same_lines: non-test fns of 40+ word tokens (strings and comments blanked, names kept), compared by 6-token runs; \
a pair counts when Jaccard overlap exceeds 1/3 (shared / union > 1/3), adding the shorter fn's lines to each crate in the pair (ticketboard excluded).";

    #[derive(Default)]
    pub(crate) struct Growth {
        pub long_lines: usize,
        pub long_places: Vec<String>,
        pub near_same_lines: usize,
        pub near_same_places: Vec<String>,
    }

    #[derive(Clone)]
    pub(crate) struct Func {
        crate_key: String,
        file: String,
        line: usize,
        name: String,
        lines: usize,
        shingles: Vec<u64>,
    }

    fn skip_generics(b: &[u8], mut k: usize) -> usize {
        if b.get(k) != Some(&b'<') {
            return k;
        }
        let mut depth = 0usize;
        while k < b.len() {
            match b[k] {
                b'<' => depth += 1,
                b'>' if k > 0 && b[k - 1] != b'-' => depth = depth.saturating_sub(1),
                _ => {}
            }
            k += 1;
            if depth == 0 {
                break;
            }
        }
        k
    }

    fn fn_span(b: &[u8], at: usize) -> Option<(&str, usize)> {
        let start = skip_space(b, at + 2);
        let name = ident_at(b, start);
        if name.is_empty() {
            return None;
        }
        let mut k = skip_space(b, skip_generics(b, skip_space(b, start + name.len())));
        if b.get(k) != Some(&b'(') {
            return None;
        }
        (_, k) = parens(b, k);
        let mut paren_depth = 0usize;
        let body_open = loop {
            if k >= b.len() {
                return None;
            }
            match b[k] {
                b'(' | b'[' => paren_depth += 1,
                b')' | b']' => paren_depth = paren_depth.saturating_sub(1),
                b';' if paren_depth == 0 => return None,
                b'{' if paren_depth == 0 => break k,
                _ => {}
            }
            k += 1;
        };
        let mut depth = 0usize;
        for (pos, &byte) in b.iter().enumerate().skip(body_open) {
            match byte {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((name, pos));
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn tokenize(b: &[u8]) -> Vec<&[u8]> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if is_ident(b[i]) {
                let start = i;
                while i < b.len() && is_ident(b[i]) {
                    i += 1;
                }
                out.push(&b[start..i]);
            } else {
                i += 1;
            }
        }
        out
    }

    fn hash_token(tok: &[u8]) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &byte in tok {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }

    fn hash_shingle(window: &[u64]) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &tok in window {
            h ^= tok;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }

    fn shingles_of(b: &[u8]) -> Vec<u64> {
        let tokens = tokenize(b);
        if tokens.len() < MIN_TOKENS {
            return Vec::new();
        }
        let hashed: Vec<u64> = tokens.iter().map(|t| hash_token(t)).collect();
        let mut out: Vec<u64> = hashed.windows(SHINGLE_LEN).map(hash_shingle).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    pub(crate) fn extract_fns(crate_key: &str, file: &str, blanked: &str) -> Vec<Func> {
        let b = blanked.as_bytes();
        let mut out = Vec::new();
        let (mut i, mut line) = (0usize, 1usize);
        while i < b.len() {
            if b[i] == b'\n' {
                line += 1;
                i += 1;
                continue;
            }
            if starts_word(b, i, "fn") {
                if let Some((name, close)) = fn_span(b, i) {
                    let span_newlines = b[i..=close]
                        .iter()
                        .fold(0usize, |n, &c| n + usize::from(c == b'\n'));
                    let lines = span_newlines + 1;
                    let shingles = if crate_key == "ticketboard" {
                        Vec::new()
                    } else {
                        shingles_of(&b[i..=close])
                    };
                    out.push(Func {
                        crate_key: crate_key.to_string(),
                        file: file.to_string(),
                        line,
                        name: name.to_string(),
                        lines,
                        shingles,
                    });
                    line += span_newlines;
                    i = close + 1;
                    continue;
                }
            }
            i += 1;
        }
        out
    }

    pub(crate) fn analyze(files: &[(String, String, String)]) -> (BTreeMap<String, Growth>, usize) {
        let mut fns = Vec::new();
        for (crate_key, path, blanked) in files {
            fns.extend(extract_fns(crate_key, path, blanked));
        }
        analyze_fns(fns)
    }

    pub(crate) fn analyze_fns(mut fns: Vec<Func>) -> (BTreeMap<String, Growth>, usize) {
        fns.sort_by(|a, b| {
            a.file
                .cmp(&b.file)
                .then(a.line.cmp(&b.line))
                .then(a.name.cmp(&b.name))
        });

        let mut by_crate: BTreeMap<String, Growth> = BTreeMap::new();
        let mut long_entries: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
        for f in &fns {
            if f.lines > LONG_LIMIT {
                let excess = f.lines - LONG_LIMIT;
                let g = by_crate.entry(f.crate_key.clone()).or_default();
                g.long_lines += excess;
                long_entries.entry(f.crate_key.clone()).or_default().push((
                    excess,
                    format!(
                        "{}:{} {} (+{excess}, {} lines)",
                        f.file, f.line, f.name, f.lines
                    ),
                ));
            }
        }
        for (k, mut entries) in long_entries {
            entries.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            by_crate.entry(k).or_default().long_places =
                entries.into_iter().map(|(_, s)| s).collect();
        }

        let eligible: Vec<&Func> = fns.iter().filter(|f| !f.shingles.is_empty()).collect();
        let mut index: HashMap<u64, Vec<usize>> = HashMap::new();
        for (idx, f) in eligible.iter().enumerate() {
            for &h in &f.shingles {
                index.entry(h).or_default().push(idx);
            }
        }

        let mut counts = vec![0usize; eligible.len()];
        let mut touched = Vec::new();
        let mut pair_entries: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
        let mut pair_count = 0usize;

        for (a, fa) in eligible.iter().enumerate() {
            for &h in &fa.shingles {
                if let Some(list) = index.get(&h) {
                    for &b in list {
                        if b <= a {
                            continue;
                        }
                        if counts[b] == 0 {
                            touched.push(b);
                        }
                        counts[b] += 1;
                    }
                }
            }
            for b in touched.drain(..) {
                let shared = counts[b];
                counts[b] = 0;
                let fb = eligible[b];
                let union = fa.shingles.len() + fb.shingles.len() - shared;
                if shared * SHARE_DEN > union * SHARE_NUM {
                    pair_count += 1;
                    let shorter = fa.lines.min(fb.lines);
                    let place = format!(
                        "{}:{} {} <-> {}:{} {} ({shorter} lines)",
                        fa.file, fa.line, fa.name, fb.file, fb.line, fb.name
                    );
                    by_crate
                        .entry(fa.crate_key.clone())
                        .or_default()
                        .near_same_lines += shorter;
                    pair_entries
                        .entry(fa.crate_key.clone())
                        .or_default()
                        .push((shorter, place.clone()));
                    if fb.crate_key != fa.crate_key {
                        by_crate
                            .entry(fb.crate_key.clone())
                            .or_default()
                            .near_same_lines += shorter;
                        pair_entries
                            .entry(fb.crate_key.clone())
                            .or_default()
                            .push((shorter, place));
                    }
                }
            }
        }
        for (k, mut entries) in pair_entries {
            entries.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            by_crate.entry(k).or_default().near_same_places =
                entries.into_iter().map(|(_, s)| s).collect();
        }

        (by_crate, pair_count)
    }

    fn fn_of_lines(name: &str, total: usize) -> String {
        let mut out = format!("fn {name}() {{\n");
        for i in 0..total.saturating_sub(2) {
            let _ = writeln!(out, "    let v{i} = {i};");
        }
        out.push_str("}\n");
        out
    }

    fn body_of_tokens(prefix: &str, statements: usize, lit: &str) -> String {
        let mut out = String::new();
        for i in 0..statements {
            let _ = writeln!(out, "    let {prefix}_{i} = {lit};");
        }
        out
    }

    #[test]
    fn a_planted_long_fn_and_closure_are_counted() {
        let mut with_closure = String::from("fn closed() {\n    let f = || {\n");
        for i in 0..108 {
            let _ = writeln!(with_closure, "        let x{i} = {i};");
        }
        with_closure.push_str("    };\n    f();\n}\n");
        let text = format!(
            "{}\n{}\n{}",
            fn_of_lines("long_one", 130),
            fn_of_lines("at_limit", 100),
            with_closure
        );
        let files = vec![(
            "core".to_string(),
            "crates/core/src/x.rs".to_string(),
            code(&text),
        )];
        let (found, _) = analyze(&files);
        let core = &found["core"];
        assert_eq!(core.long_lines, 30 + 13);
        assert_eq!(core.long_places.len(), 2);
    }

    #[test]
    fn planted_near_same_pairs_follow_the_rules() {
        let same_a = format!("fn a() {{\n{}}}\n", body_of_tokens("item", 20, "\"first\""));
        let same_b = format!(
            "fn b() {{\n{}}}\n",
            body_of_tokens("item", 20, "\"second\"")
        );
        let diff_names = format!(
            "fn c() {{\n{}}}\n",
            body_of_tokens("other", 20, "\"third\"")
        );
        let short_a = format!(
            "fn sa() {{\n{}    tail;\n}}\n",
            body_of_tokens("tiny", 18, "\"x\"")
        );
        let short_b = format!(
            "fn sb() {{\n{}    tail;\n}}\n",
            body_of_tokens("tiny", 18, "\"y\"")
        );
        assert_eq!(tokenize(code(&short_a).as_bytes()).len(), 39);
        assert_eq!(tokenize(code(&short_b).as_bytes()).len(), 39);
        let files_ab = vec![
            (
                "alpha".to_string(),
                "crates/alpha/src/a.rs".to_string(),
                code(&format!("{same_a}{short_a}")),
            ),
            (
                "beta".to_string(),
                "crates/beta/src/b.rs".to_string(),
                code(&format!("{same_b}{diff_names}{short_b}")),
            ),
        ];
        let mut files_ba = files_ab.clone();
        files_ba.reverse();
        let (found_ab, pairs_ab) = analyze(&files_ab);
        let (found_ba, pairs_ba) = analyze(&files_ba);
        assert_eq!(pairs_ab, 1);
        assert_eq!(pairs_ba, 1);
        assert_eq!(found_ab["alpha"].near_same_lines, 22);
        assert_eq!(found_ab["beta"].near_same_lines, 22);
        assert_eq!(
            found_ab["alpha"].near_same_places,
            found_ba["alpha"].near_same_places
        );
        assert_eq!(
            found_ab["beta"].near_same_places,
            found_ba["beta"].near_same_places
        );
        let single = vec![(
            "alpha".to_string(),
            "crates/alpha/src/a.rs".to_string(),
            code(&same_a),
        )];
        let (_, self_pairs) = analyze(&single);
        assert_eq!(self_pairs, 0);
    }

    #[test]
    fn off_line_reports_both_places_on_rise_and_nothing_on_drop() {
        let places = vec!["crates/a/src/x.rs:1 a <-> crates/b/src/y.rs:1 b (12 lines)".to_string()];
        let over = off_line("alpha", "near_same_lines", 12, 0, &places).unwrap();
        assert!(over.contains("alpha"));
        assert!(over.contains("crates/a/src/x.rs:1 a"));
        assert!(over.contains("crates/b/src/y.rs:1 b"));
        assert!(over.contains("12"));
        assert!(over.contains("base 0"));
        assert_eq!(off_line("alpha", "near_same_lines", 0, 12, &[]), None);
        assert_eq!(off_line("alpha", "near_same_lines", 12, 12, &places), None);
    }

    #[test]
    fn crates_count_both_long_and_near_same_lines() {
        let body = body_of_tokens("item", 20, "\"a\"");
        let pair_text = format!(
            "fn a() {{\n{body}}}\nfn b() {{\n{body}}}\n{}",
            fn_of_lines("big", 115)
        );
        let files = vec![(
            "alpha".to_string(),
            "crates/alpha/src/x.rs".to_string(),
            code(&pair_text),
        )];
        let (found, _) = analyze(&files);
        assert_eq!(found["alpha"].long_lines, 15);
        assert!(found["alpha"].near_same_lines > 0);
        assert!(sources().iter().any(|(k, _, _)| k == "core"));
    }
}

mod note_owners {
    use super::code_shape::{is_ident, literal_end, sources};
    use std::collections::{BTreeMap, BTreeSet};

    fn strip_comments_and_tests(text: &str) -> String {
        let mut bytes = text.as_bytes().to_vec();
        let src = bytes.clone();
        let mut i = 0;
        while i < src.len() {
            if src[i] == b'/' && matches!(src.get(i + 1), Some(b'/' | b'*')) {
                if let Some(end) = literal_end(&src, i) {
                    let limit = end.min(bytes.len());
                    for b in &mut bytes[i..limit] {
                        if *b != b'\n' {
                            *b = b' ';
                        }
                    }
                    i = end.max(i + 1);
                    continue;
                }
            }
            if let Some(end) = literal_end(&src, i) {
                i = end.max(i + 1);
            } else {
                i += 1;
            }
        }
        let s = String::from_utf8_lossy(&bytes);
        if let Some(at) = s.find("#[cfg(test)]") {
            let mut depth = 0usize;
            let mut end = bytes.len();
            let mut in_body = false;
            for (k, &b) in bytes.iter().enumerate().skip(at + 12) {
                match b {
                    b';' if !in_body && depth == 0 => {
                        end = k + 1;
                        break;
                    }
                    b'{' => {
                        in_body = true;
                        depth += 1;
                    }
                    b'}' if in_body => {
                        depth -= 1;
                        if depth == 0 {
                            end = k + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            for b in &mut bytes[at..end] {
                if *b != b'\n' {
                    *b = b' ';
                }
            }
        }
        String::from_utf8(bytes).unwrap_or_default()
    }

    fn stem(path: &str) -> String {
        let file = path.rsplit('/').next().unwrap_or(path);
        let name = file.strip_suffix(".rs").unwrap_or(file);
        if name == "mod" {
            path.rsplit('/').nth(1).unwrap_or(name).to_ascii_lowercase()
        } else {
            name.to_ascii_lowercase()
        }
    }

    fn collect_consts(files: &[(String, String, String)]) -> Consts {
        let mut out = Consts::default();
        for (crate_key, path, text) in files {
            let cleaned = strip_comments_and_tests(text);
            let st = stem(path);
            let mut rest = cleaned.as_str();
            while let Some(pos) = rest.find("const ") {
                let after = &rest[pos + 6..];
                let name: String = after
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() {
                    if let Some(eq) = after.find('=') {
                        let header = &after[name.len()..eq];
                        let rhs = after[eq + 1..].trim_start();
                        if header.contains("str") && rhs.starts_with('"') {
                            if let Some(end) = literal_end(rhs.as_bytes(), 0) {
                                let val = rhs[1..end - 1].to_string();
                                out.per_file
                                    .insert((path.clone(), name.clone()), val.clone());
                                out.by_mod
                                    .entry((st.clone(), name.clone()))
                                    .or_default()
                                    .insert(val.clone());
                                out.by_crate
                                    .entry((crate_key.clone(), name.clone()))
                                    .or_default()
                                    .insert(val.clone());
                                out.by_ident.entry(name).or_default().insert(val);
                            }
                        }
                    }
                }
                rest = after;
            }
        }
        out
    }

    #[derive(Default)]
    struct Consts {
        per_file: BTreeMap<(String, String), String>,
        by_mod: BTreeMap<(String, String), BTreeSet<String>>,
        by_crate: BTreeMap<(String, String), BTreeSet<String>>,
        by_ident: BTreeMap<String, BTreeSet<String>>,
    }

    fn split_use_items(inner: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut depth = 0usize;
        let mut start = 0usize;
        for (i, ch) in inner.char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    out.push(&inner[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
        }
        out.push(&inner[start..]);
        out
    }

    fn find_in_use_tree(prefix: &str, tree: &str, ident: &str) -> Option<String> {
        let tree = tree.trim();
        if tree.is_empty() {
            return None;
        }
        if let Some(open) = tree.find('{') {
            let close = tree.rfind('}')?;
            let head = tree[..open].trim().trim_end_matches("::").trim();
            let next_prefix = match (prefix.is_empty(), head.is_empty()) {
                (true, _) => head.to_string(),
                (false, true) => prefix.to_string(),
                (false, false) => format!("{prefix}::{head}"),
            };
            for item in split_use_items(&tree[open + 1..close]) {
                if let Some(found) = find_in_use_tree(&next_prefix, item, ident) {
                    return Some(found);
                }
            }
            return None;
        }
        let (path, alias) = tree
            .split_once(" as ")
            .map_or((tree, None), |(p, a)| (p.trim(), Some(a.trim())));
        let local = alias.unwrap_or_else(|| path.rsplit("::").next().unwrap_or(path).trim());
        if local != ident {
            return None;
        }
        let full = if prefix.is_empty() {
            path.to_string()
        } else {
            format!("{prefix}::{path}")
        };
        let mut parts: Vec<&str> = full.split("::").map(str::trim).collect();
        parts.pop();
        parts.pop().map(str::to_ascii_lowercase)
    }

    fn imported_mod(cleaned: &str, ident: &str) -> Option<String> {
        let b = cleaned.as_bytes();
        let mut i = 0usize;
        while i < b.len() {
            if b[i..].starts_with(b"use")
                && (i == 0 || !is_ident(b[i - 1]))
                && b.get(i + 3).is_some_and(u8::is_ascii_whitespace)
            {
                let start = i + 3;
                if let Some(rel_end) = cleaned[start..].find(';') {
                    let stmt = &cleaned[start..start + rel_end];
                    if let Some(found) = find_in_use_tree("", stmt, ident) {
                        return Some(found);
                    }
                    i = start + rel_end + 1;
                    continue;
                }
            }
            i += 1;
        }
        None
    }

    fn resolve(
        consts: &Consts,
        crate_key: &str,
        path: &str,
        cleaned: &str,
        arg: &str,
    ) -> Option<String> {
        let arg = arg.trim();
        if arg.starts_with('"') && arg.ends_with('"') && arg.len() >= 2 {
            return Some(arg[1..arg.len() - 1].to_string());
        }
        let ident = arg.rsplit("::").next()?.trim();
        if !ident.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
            return None;
        }
        if let Some(qual) = arg.rsplit("::").nth(1) {
            let q = qual.trim().to_ascii_lowercase();
            if q != "self" {
                if let Some(vals) = consts.by_mod.get(&(q, ident.to_string())) {
                    if vals.len() == 1 {
                        return vals.iter().next().cloned();
                    }
                }
            }
        }
        if let Some(val) = consts.per_file.get(&(path.to_string(), ident.to_string())) {
            return Some(val.clone());
        }
        if let Some(m) = imported_mod(cleaned, ident) {
            if let Some(vals) = consts.by_mod.get(&(m, ident.to_string())) {
                if vals.len() == 1 {
                    return vals.iter().next().cloned();
                }
            }
        }
        if let Some(vals) = consts
            .by_crate
            .get(&(crate_key.to_string(), ident.to_string()))
        {
            if vals.len() == 1 {
                return vals.iter().next().cloned();
            }
        }
        consts
            .by_ident
            .get(ident)
            .filter(|vals| vals.len() == 1)
            .and_then(|vals| vals.iter().next().cloned())
    }

    fn violations(files: &[(String, String, String)]) -> Vec<String> {
        let filtered: Vec<(String, String, String)> = files
            .iter()
            .filter(|(_, p, _)| p != "crates/store/src/door.rs" && p != "crates/store/src/keep.rs")
            .cloned()
            .collect();
        let consts = collect_consts(&filtered);
        let mut writes: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
        for (crate_key, path, text) in &filtered {
            let cleaned = strip_comments_and_tests(text);
            let b = cleaned.as_bytes();
            let mut i = 0;
            while i < b.len() {
                if b[i] == b'"' || (b[i] == b'r' && b.get(i + 1) == Some(&b'"')) {
                    if let Some(end) = literal_end(b, i) {
                        i = end.max(i + 1);
                        continue;
                    }
                }
                for method in ["note_put", "note_del_under", "note_del", "note_claim"] {
                    if b[i..].starts_with(method.as_bytes()) && (i == 0 || !is_ident(b[i - 1])) {
                        let mut k = i + method.len();
                        while k < b.len() && b[k].is_ascii_whitespace() {
                            k += 1;
                        }
                        if b.get(k) == Some(&b'(') {
                            let arg_start = k + 1;
                            let mut depth = 0usize;
                            let mut arg_end = b.len();
                            for (p, &ch) in b.iter().enumerate().skip(arg_start) {
                                match ch {
                                    b'(' => depth += 1,
                                    b')' | b',' if depth == 0 => {
                                        arg_end = p;
                                        break;
                                    }
                                    b')' => depth -= 1,
                                    _ => {}
                                }
                            }
                            let arg = &cleaned[arg_start..arg_end];
                            if let Some(kind) = resolve(&consts, crate_key, path, &cleaned, arg) {
                                let line = cleaned[..i].matches('\n').count() + 1;
                                writes
                                    .entry(kind)
                                    .or_default()
                                    .entry(crate_key.clone())
                                    .or_default()
                                    .push(format!("{path}:{line}"));
                            }
                        }
                    }
                }
                i += 1;
            }
        }
        writes
            .into_iter()
            .filter(|(_, by_crate)| by_crate.len() >= 2)
            .map(|(kind, by_crate)| {
                let places: Vec<String> = by_crate
                    .into_iter()
                    .map(|(c, ls)| format!("{c} ({})", ls.join(", ")))
                    .collect();
                format!("note `{kind}` written by 2+ crates: {}", places.join("; "))
            })
            .collect()
    }

    #[test]
    fn each_note_kind_has_one_writer_crate() {
        let found = violations(&sources());
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    #[test]
    fn a_planted_two_crate_note_write_fails() {
        let same_crate = vec![
            (
                "alpha".to_string(),
                "crates/alpha/src/a.rs".to_string(),
                "fn f() { keep.note_put(\"mine\", k, v); }".to_string(),
            ),
            (
                "alpha".to_string(),
                "crates/alpha/src/b.rs".to_string(),
                "fn g() { keep.note_del(\"mine\", k); }".to_string(),
            ),
        ];
        assert_eq!(violations(&same_crate), Vec::<String>::new());

        let cross = vec![
            (
                "alpha".to_string(),
                "crates/alpha/src/a.rs".to_string(),
                "const SHARED: &str = \"shared\";\nfn f() { keep.note_put(SHARED, k, v); }"
                    .to_string(),
            ),
            (
                "beta".to_string(),
                "crates/beta/src/b.rs".to_string(),
                "fn g() { keep.note_del(\"shared\", k); }".to_string(),
            ),
        ];
        let found = violations(&cross);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("shared"), "{}", found[0]);
        assert!(found[0].contains("alpha"), "{}", found[0]);
        assert!(found[0].contains("beta"), "{}", found[0]);
    }

    #[test]
    fn a_planted_multiline_use_of_non_unique_const_fails() {
        let files = vec![
            (
                "alpha".to_string(),
                "crates/alpha/src/a.rs".to_string(),
                "pub const ASKED: &str = \"asked\";\nfn f() { keep.note_put(ASKED, k, v); }"
                    .to_string(),
            ),
            (
                "gamma".to_string(),
                "crates/gamma/src/g.rs".to_string(),
                "const ASKED: &str = \"other-asked\";".to_string(),
            ),
            (
                "beta".to_string(),
                "crates/beta/src/b.rs".to_string(),
                "use prw_alpha::a::{\n    Ctx,\n    ASKED,\n};\nfn g() { keep.note_del(ASKED, k); }"
                    .to_string(),
            ),
        ];
        let found = violations(&files);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("asked"), "{}", found[0]);
        assert!(found[0].contains("alpha"), "{}", found[0]);
        assert!(found[0].contains("beta"), "{}", found[0]);
    }
}

mod no_dropped_saves {
    use super::code_shape::{is_test_crate, literal_end, root};
    use regex::Regex;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect(&path, out);
            } else {
                out.push(path);
            }
        }
    }

    fn let_underscore_statements(code: &str) -> Vec<(usize, String)> {
        let b = code.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        let mut line = 1usize;
        while i < b.len() {
            if let Some(end) = literal_end(b, i) {
                for &byte in &b[i..end] {
                    if byte == b'\n' {
                        line += 1;
                    }
                }
                i = end;
                continue;
            }
            if b[i..].starts_with(b"let _ =")
                && (i == 0 || !b[i - 1].is_ascii_alphanumeric() && b[i - 1] != b'_')
            {
                let start = i;
                let start_line = line;
                let mut paren = 0usize;
                let mut brace = 0usize;
                while i < b.len() {
                    if let Some(end) = literal_end(b, i) {
                        for &byte in &b[i..end] {
                            if byte == b'\n' {
                                line += 1;
                            }
                        }
                        i = end;
                        continue;
                    }
                    match b[i] {
                        b'\n' => line += 1,
                        b'(' => paren += 1,
                        b')' => paren = paren.saturating_sub(1),
                        b'{' => brace += 1,
                        b'}' => brace = brace.saturating_sub(1),
                        b';' if paren == 0 && brace == 0 => {
                            i += 1;
                            break;
                        }
                        _ => {}
                    }
                    i += 1;
                }
                let stmt: String = code[start..i]
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                out.push((start_line, stmt));
                continue;
            }
            if b[i] == b'\n' {
                line += 1;
            }
            i += 1;
        }
        out
    }

    fn hits_in(rel: &str, text: &str, pattern: &Regex) -> Vec<String> {
        let shipped = text.split("#[cfg(test)]").next().unwrap_or_default();
        let mut hits = Vec::new();
        for (line, stmt) in let_underscore_statements(shipped) {
            if stmt.contains("notifier") {
                continue;
            }
            if pattern.is_match(&stmt) {
                hits.push(format!("{rel}:{line}: {stmt}"));
            }
        }
        hits
    }

    fn pattern() -> Regex {
        Regex::new(
            r"note_put|note_del|note_claim|serve_put|keep_read|\.forget\(|finish_ask|finish_no_answer|\.write\(|\.write_blocking\(|fs::write\(|git\.(reset|stash|checkout|branch|detach)|sessions\(\)\.(end|press)|sessions\.(end|press)|\.advance\(|\.enter\(|\.move_as\(|\.reap\(|\.close\(|Apply::of\(|Keep::on|Asks::on",
        )
        .unwrap()
    }

    #[test]
    fn a_planted_dropped_save_is_found() {
        let sample = r#"
fn sample() {
    let _ = write!(buf, "ok");
    let _ = notifier.send("t", n);
    let _ = keep::Keep::on(conn)
        .note_put("k", "id", "v");
    let _ = self.sessions.end(sid);
    let _ = card.enter(ctx, s, w, "");
    let _ = Apply::of(dir).set("k", &v, "by");
    let _ = prw_store::claimed::Claims(conn).keep_read(&read);
    let _ = Seen { state_dir }.forget(&id);
}
"#;
        let hits = hits_in("x.rs", sample, &pattern());
        assert_eq!(hits.len(), 6, "{hits:?}");
        assert!(hits[0].contains("x.rs:5:"), "{hits:?}");
        assert!(hits[1].contains("x.rs:7:"), "{hits:?}");
        assert!(hits[2].contains("x.rs:8:"), "{hits:?}");
        assert!(hits[3].contains("x.rs:9:"), "{hits:?}");
        assert!(hits[4].contains("x.rs:10:"), "{hits:?}");
        assert!(hits[5].contains("x.rs:11:"), "{hits:?}");
    }

    #[test]
    fn crates_src_has_no_dropped_saves() {
        let root = root();
        let mut files = Vec::new();
        collect(&root.join("crates"), &mut files);
        let pat = pattern();
        let mut hits = Vec::new();
        for path in files {
            let rel = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .to_string_lossy()
                .into_owned();
            if path.extension().is_none_or(|ext| ext != "rs")
                || !rel.contains("/src/")
                || rel.contains("/tests/")
                || rel.ends_with("/tests.rs")
                || is_test_crate(&rel)
            {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            hits.extend(hits_in(&rel, &text, &pat));
        }
        assert!(
            hits.is_empty(),
            "dropped saves still in src:\n{}",
            hits.join("\n")
        );
    }
}

mod network_drop_owner {
    use super::code_shape::{code, is_ident, sources};

    fn has_token(text: &str, token: &str) -> bool {
        let mut rest = text;
        let bytes = token.as_bytes();
        while let Some(pos) = rest.find(token) {
            let before_ok = pos == 0 || !is_ident(rest.as_bytes()[pos - 1]);
            let after_idx = pos + bytes.len();
            let after_ok = after_idx >= rest.len() || !is_ident(rest.as_bytes()[after_idx]);
            if before_ok && after_ok {
                return true;
            }
            rest = &rest[pos + 1..];
        }
        false
    }

    fn has_reach_call(text: &str) -> bool {
        let mut rest = text;
        let needle = "reach(";
        while let Some(pos) = rest.find(needle) {
            let before = &rest[..pos];
            let prev = before.as_bytes().last().copied();
            let is_method = prev == Some(b'.');
            let is_ident_part = prev.is_some_and(is_ident);
            let is_other_type = before.ends_with("::") && !before.ends_with("reach::");
            let is_fn_def = before
                .trim_end()
                .strip_suffix("fn")
                .is_some_and(|head| head.as_bytes().last().copied().is_none_or(|b| !is_ident(b)));
            if !is_method && !is_ident_part && !is_other_type && !is_fn_def {
                return true;
            }
            rest = &rest[pos + 1..];
        }
        false
    }

    fn allowed(path: &str) -> bool {
        path.starts_with("crates/core/")
            || path.starts_with("crates/adapters/")
            || path == "crates/store/src/keep.rs"
    }

    fn violations(files: &[(String, String, String)]) -> Vec<String> {
        let mut out = Vec::new();
        for (_, path, text) in files {
            if allowed(path) {
                continue;
            }
            let blanked = code(text);
            if has_token(&blanked, "says_network") {
                out.push(format!(
                    "{path} names `says_network` outside core/adapters/store fallback"
                ));
            }
            if has_reach_call(&blanked) {
                out.push(format!(
                    "{path} calls `reach(` outside core/adapters/store fallback"
                ));
            }
        }
        out
    }

    #[test]
    fn only_core_adapters_and_store_fallback_read_network_text() {
        let found = violations(&sources());
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    #[test]
    fn a_planted_network_text_reader_outside_owner_fails() {
        let files = vec![
            (
                "prw-adapters".to_string(),
                "crates/adapters/src/gitcli.rs".to_string(),
                "fn ok(s: &str) { let _ = prw_core::reach::reach(s); }".to_string(),
            ),
            (
                "prw-store".to_string(),
                "crates/store/src/keep.rs".to_string(),
                "fn ok(s: &str) -> bool { prw_core::reach::says_network(s) }".to_string(),
            ),
            (
                "prw-cards".to_string(),
                "crates/features/cards/src/github.rs".to_string(),
                "fn bad(s: &str) -> bool { says_network(s) }".to_string(),
            ),
            (
                "prw-push".to_string(),
                "crates/features/push/src/lease.rs".to_string(),
                "fn bad2(s: &str) { let _ = reach(s); }".to_string(),
            ),
            (
                "prw-tickets".to_string(),
                "crates/features/tickets/src/claimask.rs".to_string(),
                "fn ok2() { let _ = Claims::reach(conn, key); }".to_string(),
            ),
        ];
        let found = violations(&files);
        assert_eq!(found.len(), 2, "{found:?}");
    }
}

mod window_reading_owner {
    use super::code_shape::{code, is_ident, keyed_sources};

    const ALLOWED: [&str; 4] = [
        "crates/window/src/reading.rs",
        "crates/window/src/tray.rs",
        "crates/window/src/shell.rs",
        "crates/window/src/presence.rs",
    ];

    fn has_token(text: &str, token: &str) -> bool {
        let mut rest = text;
        let bytes = token.as_bytes();
        while let Some(pos) = rest.find(token) {
            let before_ok = pos == 0 || !is_ident(rest.as_bytes()[pos - 1]);
            let after_idx = pos + bytes.len();
            let after_ok = after_idx >= rest.len() || !is_ident(rest.as_bytes()[after_idx]);
            if before_ok && after_ok {
                return true;
            }
            rest = &rest[pos + 1..];
        }
        false
    }

    fn violations(files: &[(String, String, String)]) -> Vec<String> {
        let mut out = Vec::new();
        for (_, path, text) in files {
            if ALLOWED.contains(&path.as_str()) {
                continue;
            }
            let blanked = code(text);
            if has_token(&blanked, "try_recv") {
                out.push(format!(
                    "{path} calls try_recv outside Reading<T> or named event streams"
                ));
            }
        }
        out
    }

    #[test]
    fn window_only_uses_try_recv_in_reading_and_event_streams() {
        let found = violations(&keyed_sources("window"));
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    #[test]
    fn a_planted_window_try_recv_outside_reading_fails() {
        let files = vec![
            (
                "window".to_string(),
                "crates/window/src/planted.rs".to_string(),
                "fn poll(rx: Receiver<()>) { let _ = rx.try_recv(); }".to_string(),
            ),
            (
                "window".to_string(),
                "crates/window/src/reading.rs".to_string(),
                "fn recv(rx: Receiver<()>) { let _ = rx.try_recv(); }".to_string(),
            ),
            (
                "window".to_string(),
                "crates/window/src/shell.rs".to_string(),
                "fn poll(rx: Receiver<()>) { let _ = rx.try_recv(); }".to_string(),
            ),
        ];
        let found = violations(&files);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("planted.rs"), "{found:?}");
    }
}

mod bundle_ports {
    use super::code_shape::{code, is_ident, sources};

    const TARGETS: [(&str, &str); 5] = [
        ("push", "PushParts"),
        ("merge", "MergeParts"),
        ("fix", "Fixes"),
        ("rebase", "Rebases"),
        ("reviews", "ReviewParts"),
    ];

    const PORTS: [&str; 7] = [
        "Git",
        "GitHost",
        "Sessions",
        "Programs",
        "Provider",
        "Notifier",
        "TicketBoard",
    ];

    fn allowed_bundle(path: &str) -> Option<&'static str> {
        TARGETS.iter().find_map(|(crate_name, bundle)| {
            let prefix = format!("crates/features/{crate_name}/src/");
            path.starts_with(&prefix).then_some(*bundle)
        })
    }

    fn count_ports(body: &str) -> usize {
        let bytes = body.as_bytes();
        let mut count = 0;
        let mut i = 0;
        while i < bytes.len() {
            if body[i..].starts_with("dyn")
                && (i == 0 || !is_ident(bytes[i - 1]))
                && bytes.get(i + 3).is_some_and(u8::is_ascii_whitespace)
            {
                let mut j = i + 3;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                let start = j;
                while j < bytes.len() && (is_ident(bytes[j]) || bytes[j] == b':') {
                    j += 1;
                }
                if body[start..j]
                    .rsplit("::")
                    .next()
                    .is_some_and(|name| PORTS.contains(&name))
                {
                    count += 1;
                }
                i = j;
                continue;
            }
            i += 1;
        }
        count
    }

    fn struct_bodies(blanked: &str) -> Vec<(String, String)> {
        let bytes = blanked.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if blanked[i..].starts_with("struct")
                && (i == 0 || !is_ident(bytes[i - 1]))
                && bytes.get(i + 6).is_some_and(u8::is_ascii_whitespace)
            {
                let mut j = i + 6;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                let name_start = j;
                while j < bytes.len() && is_ident(bytes[j]) {
                    j += 1;
                }
                let name = blanked[name_start..j].to_string();
                let mut k = j;
                while k < bytes.len() && bytes[k] != b'{' && bytes[k] != b';' {
                    k += 1;
                }
                if k < bytes.len() && bytes[k] == b'{' {
                    let body_start = k + 1;
                    let mut depth = 1usize;
                    k += 1;
                    while k < bytes.len() && depth > 0 {
                        match bytes[k] {
                            b'{' => depth += 1,
                            b'}' => depth -= 1,
                            _ => {}
                        }
                        k += 1;
                    }
                    if depth == 0 && !name.is_empty() {
                        out.push((name, blanked[body_start..k - 1].to_string()));
                    }
                    i = k;
                    continue;
                }
            }
            i += 1;
        }
        out
    }

    fn violations(files: &[(String, String, String)]) -> Vec<String> {
        let mut out = Vec::new();
        for (_, path, text) in files {
            let Some(bundle) = allowed_bundle(path) else {
                continue;
            };
            let blanked = code(text);
            for (name, body) in struct_bodies(&blanked) {
                let ports = count_ports(&body);
                if ports >= 3 && name != bundle {
                    out.push(format!(
                        "{path} struct {name} holds {ports} port fields; only {bundle} may hold 3+"
                    ));
                }
            }
        }
        out
    }

    #[test]
    fn only_the_named_bundle_holds_three_or_more_ports() {
        let found = violations(&sources());
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    #[test]
    fn a_planted_struct_with_three_ports_fails() {
        let files = vec![
            (
                "prw-push".to_string(),
                "crates/features/push/src/parts.rs".to_string(),
                "pub struct PushParts<'a> { pub git: &'a dyn Git, pub host: &'a dyn GitHost, pub sessions: &'a dyn Sessions }".to_string(),
            ),
            (
                "prw-reviews".to_string(),
                "crates/features/reviews/src/planted.rs".to_string(),
                "pub struct Extra<'a> { a: &'a dyn Git, b: &'a dyn GitHost, c: &'a dyn Sessions }".to_string(),
            ),
        ];
        let found = violations(&files);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("Extra"), "{found:?}");
    }
}

mod writer_jobs {
    use super::code_shape::{code, is_ident, sources};
    use super::planted::Planted;
    use super::shape_base::{Cell, Keyed, Repo, Table};
    use std::path::Path;

    const FEATURES: &str = "crates/features/";
    const BACKEND: &str = "crates/features/backend/src/";
    const CALLS_OUT: [&str; 27] = [
        "parts",
        "BackendParts",
        "AppRuntime",
        "sessions()",
        "board()",
        "claude()",
        "programs()",
        "notifier()",
        "host()",
        "host_or()",
        "git()",
        "Arc<dyn",
        "Rebases",
        "PushParts",
        "ReviewParts",
        "MergeParts",
        "Fixes",
        "Checkouts::",
        "Launcher::",
        "Sender::",
        "End::",
        "git.",
        "host.",
        "sessions.",
        "programs.",
        "notifier.",
        "claude.",
    ];
    const WRITES: [&str; 4] = [
        ".write(",
        ".write_quiet(",
        ".write_blocking(",
        ".write_blocking_quiet(",
    ];
    const OPENERS: [&str; 5] = [
        "store::open(",
        "Store::open_app(",
        "Store::open_cli(",
        "open_for(",
        "open_private(",
    ];
    const OWN_CONNECTIONS: [&str; 3] = ["checker.rs", "livework.rs", "writer.rs"];
    const PRIVATE_OPENERS: [&str; 2] = [
        "crates/features/chat/src/session.rs",
        "crates/features/sessions/src/launch.rs",
    ];
    const BRIDGES: [&str; 2] = ["lane.rs", "presslane.rs"];

    fn at_word(text: &str, at: usize, word: &str) -> bool {
        let bytes = text.as_bytes();
        let before = at == 0 || !is_ident(bytes[at - 1]);
        let last = word.as_bytes()[word.len() - 1];
        let after = !is_ident(last) || bytes.get(at + word.len()).is_none_or(|b| !is_ident(*b));
        before && after
    }

    fn named(text: &str, word: &str) -> bool {
        text.match_indices(word)
            .any(|(at, _)| at_word(text, at, word))
    }

    fn calls_out(text: &str) -> Vec<&'static str> {
        CALLS_OUT
            .into_iter()
            .filter(|word| named(text, word))
            .collect()
    }

    fn closing(text: &str, open: usize) -> usize {
        let bytes = text.as_bytes();
        let (up, down) = (bytes[open], if bytes[open] == b'(' { b')' } else { b'}' });
        let mut depth = 0usize;
        for (k, byte) in bytes.iter().enumerate().skip(open) {
            if *byte == up {
                depth += 1;
            } else if *byte == down {
                depth -= 1;
                if depth == 0 {
                    return k;
                }
            }
        }
        bytes.len()
    }

    fn ident_after(text: &str, from: usize) -> &str {
        let bytes = text.as_bytes();
        let start = (from..bytes.len())
            .find(|k| !bytes[*k].is_ascii_whitespace())
            .unwrap_or(bytes.len());
        let end = (start..bytes.len())
            .find(|k| !is_ident(bytes[*k]))
            .unwrap_or(bytes.len());
        &text[start..end]
    }

    fn body_of(text: &str, keyword: &str, name: &str) -> Option<String> {
        text.match_indices(keyword)
            .filter(|(at, _)| at_word(text, *at, keyword))
            .find_map(|(at, _)| {
                let open = at + text[at..].find(['{', ';'])?;
                let header = &text[at..open];
                let hit = if keyword == "struct" {
                    ident_after(text, at + keyword.len()) == name
                } else {
                    header.contains("DbChange for")
                        && ident_after(text, at + header.find("DbChange for")? + 12) == name
                };
                (hit && text.as_bytes()[open] == b'{')
                    .then(|| text[open..=closing(text, open).min(text.len() - 1)].to_string())
            })
    }

    fn changes(text: &str) -> Vec<String> {
        text.match_indices("DbChange for")
            .map(|(at, _)| ident_after(text, at + 12).to_string())
            .collect()
    }

    fn beside_call(text: &str) -> bool {
        text.contains(".beside(") || text.contains("CtxLane::beside(") || named(text, "fn beside")
    }

    fn feature_opener_crate(path: &str) -> Option<String> {
        let rest = path.strip_prefix(FEATURES)?;
        let (crate_name, tail) = rest.split_once('/')?;
        if crate_name == "backend" || PRIVATE_OPENERS.contains(&path) {
            return None;
        }
        let is_test = path.contains("/tests/") || path.ends_with("/tests.rs");
        let in_src =
            tail.starts_with("src/") && Path::new(path).extension().is_some_and(|e| e == "rs");
        (in_src && !is_test).then(|| crate_name.to_string())
    }

    fn openers_table(files: &[Keyed]) -> Table {
        let mut table = Table::new();
        for (crate_name, path, text) in files {
            let blanked = code(text);
            let mut places = Vec::new();
            for (idx, line) in blanked.lines().enumerate() {
                for opener in OPENERS {
                    if line.contains(opener) {
                        places.push(format!("{path}:{}", idx + 1));
                    }
                }
            }
            if places.is_empty() {
                continue;
            }
            let cell = table
                .entry(crate_name.clone())
                .or_default()
                .entry("openers")
                .or_insert(Cell {
                    count: 0,
                    places: Vec::new(),
                });
            cell.count += places.len();
            cell.places.extend(places);
        }
        table
    }

    fn violations(files: &[(String, String, String)]) -> Vec<String> {
        let mut out = Vec::new();
        for (_, path, text) in files {
            if !path.starts_with(FEATURES) || !path.contains("/src/") {
                continue;
            }
            let blanked = code(text);
            for name in changes(&blanked) {
                let held = ["struct", "impl"]
                    .into_iter()
                    .filter_map(|keyword| body_of(&blanked, keyword, &name))
                    .collect::<String>();
                for word in calls_out(&held) {
                    out.push(format!("{path}: the change {name} names `{word}`"));
                }
            }
            for write in WRITES {
                for (at, _) in blanked.match_indices(write) {
                    let open = at + write.len() - 1;
                    let job = &blanked[open..closing(&blanked, open).min(blanked.len())];
                    for word in calls_out(job) {
                        out.push(format!("{path}: a writer job names `{word}`"));
                    }
                }
            }
            if beside_call(&blanked) {
                out.push(format!("{path}: runs a `beside` DB connection"));
            }
            if let Some(file) = path.strip_prefix(BACKEND) {
                if !BRIDGES.contains(&file) && named(&blanked, "LaneJob") {
                    out.push(format!(
                        "{path}: hands the writer a closure through `LaneJob`"
                    ));
                }
                if !OWN_CONNECTIONS.contains(&file) {
                    for opener in OPENERS {
                        if blanked.contains(opener) {
                            out.push(format!("{path}: opens a writing connection by `{opener}`"));
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn writer_jobs_are_plain_data_and_call_nothing_outside() {
        let found = violations(&sources());
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    #[test]
    fn feature_crate_openers_only_fall() {
        let judged = Repo::here().judge_with(
            Repo::handed().as_deref(),
            feature_opener_crate,
            openers_table,
        );
        eprintln!("opener guard: {}", judged.note);
        assert!(
            judged.red.is_empty(),
            "{}\n{}\n{}",
            judged.red.join("\n"),
            super::code_shape::NOBODY,
            judged.note
        );
    }

    #[test]
    fn a_planted_job_that_calls_out_fails() {
        let planted = |file: &str, text: &str| {
            vec![(
                "prw-backend".to_string(),
                format!("{BACKEND}{file}"),
                text.to_string(),
            )]
        };
        let feature_planted = |crate_name: &str, path: &str, text: &str| {
            vec![(crate_name.to_string(), path.to_string(), text.to_string())]
        };
        let cases = [
            planted(
                "seen.rs",
                "struct Seen { id: String }\nimpl DbChange for Seen { type Answer = (); fn apply(self, db: &mut Db) { rt.parts.board().read(); } }",
            ),
            planted(
                "held.rs",
                "struct Held { parts: Arc<dyn BackendParts> }\nimpl DbChange for Held { type Answer = (); fn apply(self, db: &mut Db) {} }",
            ),
            planted(
                "press.rs",
                "fn press(lane: &PressLane) { lane.write(move |ctx| runtime.parts.sessions().end(ctx)); }",
            ),
            planted(
                "door.rs",
                "fn door(rt: &AppRuntime) { rt.write(LaneJob(|db| keep(db))); }",
            ),
            planted(
                "chips.rs",
                "fn chips(rt: &AppRuntime) { let conn = store::open(&rt.state_dir.db()); }",
            ),
            planted(
                "presslane.rs",
                "fn open(dir: &StateDir) { let _ = Checker::open_for(dir); }",
            ),
            planted(
                "presslane.rs",
                "fn open(dir: &StateDir) { Checker::open_private(dir).unwrap(); }",
            ),
            feature_planted(
                "prw-rebase",
                "crates/features/rebase/src/now.rs",
                "fn press(lane: &impl CtxLane) { lane.write(move |ctx| Rebases::run(ctx)); }",
            ),
            feature_planted(
                "prw-reviews",
                "crates/features/reviews/src/start.rs",
                "fn step(lane: &impl CtxLane) { lane.write(move |ctx| self.sessions.info(&id)); }",
            ),
            feature_planted(
                "prw-rebase",
                "crates/features/rebase/src/now.rs",
                "fn press(lane: &impl CtxLane) { lane.beside(|ctx| run(ctx)); }",
            ),
            feature_planted(
                "prw-pr",
                "crates/features/pr/src/lane.rs",
                "pub trait CtxLane { fn beside<T>(&self, job: impl FnOnce(&mut Ctx) -> T); }",
            ),
        ];
        for case in &cases {
            let found = violations(case);
            assert!(
                !found.is_empty() && found.iter().all(|line| line.starts_with(&case[0].1)),
                "{case:?}: {found:?}"
            );
        }
        let clean = planted(
            "keep.rs",
            "struct Keep { keys: KeyMap, now: i64 }\nimpl DbChange for Keep { type Answer = (); fn apply(self, db: &mut Db) { Memory::on(db).keep_keys(&self.keys, self.now) } }\nfn keep(rt: &AppRuntime) { rt.write_blocking(Keep { keys, now }); }",
        );
        assert_eq!(violations(&clean), Vec::<String>::new());
        let clean_feature = feature_planted(
            "prw-updates",
            "crates/features/updates/src/appswap.rs",
            "fn ok() { let _ = here::beside(); let beside = 1; }",
        );
        assert_eq!(violations(&clean_feature), Vec::<String>::new());
        let bridge = planted(
            "lane.rs",
            "fn write(&self, job: F) { self.0.write_blocking_quiet(LaneJob(job)) }",
        );
        assert_eq!(violations(&bridge), Vec::<String>::new());

        let planted_repo = Planted::new();
        planted_repo.write(
            "crates/features/guard/src/week.rs",
            "fn old() { let _ = store::open(&dir); }\n",
        );
        let base = planted_repo.commit("base");
        planted_repo.main_is(&base);
        planted_repo.write(
            "crates/features/guard/src/week.rs",
            "fn old() { let _ = store::open(&dir); }\nfn extra() { let _ = store::open(&dir); }\n",
        );
        planted_repo.commit("add opener");
        let judged =
            Repo::at(planted_repo.root()).judge_with(None, feature_opener_crate, openers_table);
        assert!(
            judged
                .red
                .iter()
                .any(|line| line.contains("`guard` has 2 `openers`, base 1")),
            "{:?}",
            judged.red
        );
    }
}

mod safe_file_writes {
    use super::code_shape::is_test_crate;
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::code_shape::{code, root};

    fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect(&path, out);
            } else {
                out.push(path);
            }
        }
    }

    const ALLOWED: &[(&str, usize)] = &[
        ("crates/adapters/src/gitcli/tree.rs", 1),
        ("crates/adapters/src/github/releases.rs", 1),
        ("crates/adapters/src/session/endpoint/windows.rs", 1),
        ("crates/app/src/appshell.rs", 1),
        ("crates/app/src/runner.rs", 1),
        ("crates/core/src/sessionskills.rs", 1),
        ("crates/features/chat/src/attach.rs", 1),
        ("crates/features/install/src/merge.rs", 2),
        ("crates/features/reads/src/prtext.rs", 2),
        ("crates/features/sessions/src/compose.rs", 1),
    ];

    fn count_plain_writes(source: &str) -> usize {
        code(source).matches("fs::write(").count()
    }

    fn scan(root: &Path) -> BTreeMap<String, usize> {
        let mut files = Vec::new();
        collect(&root.join("crates"), &mut files);
        let mut counts = BTreeMap::new();
        for path in files {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if path.extension().is_none_or(|ext| ext != "rs")
                || !rel.contains("/src/")
                || rel.contains("/tests/")
                || rel.ends_with("/tests.rs")
                || is_test_crate(&rel)
                || rel == "crates/types/src/safefile.rs"
            {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let n = count_plain_writes(&text);
            if n > 0 {
                counts.insert(rel, n);
            }
        }
        counts
    }

    fn violations(found: &BTreeMap<String, usize>, allowed: &[(&str, usize)]) -> Vec<String> {
        let cap: BTreeMap<&str, usize> = allowed.iter().copied().collect();
        let mut problems = Vec::new();
        for (path, &n) in found {
            let max = cap.get(path.as_str()).copied().unwrap_or(0);
            if n > max {
                problems.push(format!(
                    "{path}: {n} plain fs::write( calls, allowed {max} (use SafeFile::write)"
                ));
            }
        }
        for &(path, max) in allowed {
            let actual = found.get(path).copied().unwrap_or(0);
            if actual < max {
                problems.push(format!(
                    "{path}: ALLOWED has {max} but found {actual}, lower the ratchet"
                ));
            }
        }
        problems
    }

    #[test]
    fn a_planted_plain_write_is_found() {
        let planted = "fn save(p: &Path) { let _ = std::fs::write(p, b\"x\"); }";
        assert_eq!(count_plain_writes(planted), 1);
        let mut found = BTreeMap::new();
        found.insert("crates/core/src/planted.rs".to_string(), 1);
        let problems = violations(&found, &[]);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("planted.rs"), "{problems:?}");
    }

    #[test]
    fn shipped_code_uses_safe_file_for_state_writes() {
        let found = scan(&root());
        let problems = violations(&found, ALLOWED);
        assert!(problems.is_empty(), "\n{}", problems.join("\n"));
    }
}

mod auto_review_name {
    use super::code_shape::root;
    use std::fs;
    use std::path::Path;

    const OLD_NAME: &str = concat!("Automatic ", "review");

    fn hits_in(text: &str) -> Vec<(usize, String)> {
        text.lines()
            .enumerate()
            .filter(|(_, line)| line.contains(OLD_NAME))
            .map(|(at, line)| (at + 1, line.trim().to_string()))
            .collect()
    }

    fn scan_dir(base: &Path, dir: &Path, exts: &[&str], found: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan_dir(base, &path, exts, found);
                continue;
            }
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !exts.contains(&ext) {
                continue;
            }
            let rel = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if let Ok(text) = fs::read_to_string(&path) {
                for (line, words) in hits_in(&text) {
                    found.push(format!("{rel}:{line}: {words}"));
                }
            }
        }
    }

    #[test]
    fn a_planted_old_switch_name_is_found() {
        let planted = format!("let label = \"{OLD_NAME} off\";");
        assert_eq!(hits_in(&planted).len(), 1);
    }

    #[test]
    fn no_screen_text_or_doc_says_automatic_review() {
        let base = root();
        let mut found = Vec::new();
        scan_dir(&base, &base.join("crates"), &["rs", "json"], &mut found);
        scan_dir(&base, &base.join("docs"), &["md"], &mut found);
        assert!(found.is_empty(), "\n{}", found.join("\n"));
    }
}

mod bare_ticket_workflow_docs {
    use super::code_shape::root;
    use std::fs;
    use std::path::Path;

    fn starts_bare(segment: &str) -> bool {
        let trimmed = segment.trim_start();
        let trimmed = trimmed.strip_prefix("$ ").unwrap_or(trimmed).trim_start();
        trimmed.starts_with("ticket-workflow ")
    }

    fn has_bare_cmd(snippet: &str) -> bool {
        snippet
            .split("&&")
            .flat_map(|part| part.split("||"))
            .flat_map(|part| part.split(';'))
            .any(starts_bare)
    }

    fn inline_spans(line: &str) -> Vec<&str> {
        let mut spans = Vec::new();
        let mut rest = line;
        while let Some(open) = rest.find('`') {
            let after_open = &rest[open + 1..];
            let Some(close) = after_open.find('`') else {
                break;
            };
            spans.push(&after_open[..close]);
            rest = &after_open[close + 1..];
        }
        spans
    }

    fn hits_in(text: &str) -> Vec<(usize, String)> {
        let mut hits = Vec::new();
        let mut in_fence = false;
        for (at, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("```") {
                in_fence = !in_fence;
                continue;
            }
            let bad = if in_fence {
                has_bare_cmd(line)
            } else {
                inline_spans(line).into_iter().any(has_bare_cmd)
            };
            if bad {
                hits.push((at + 1, line.trim().to_string()));
            }
        }
        hits
    }

    fn check_file(base: &Path, path: &Path, found: &mut Vec<String>) {
        let rel = path
            .strip_prefix(base)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if let Ok(text) = fs::read_to_string(path) {
            for (line, words) in hits_in(&text) {
                found.push(format!("{rel}:{line}: {words}"));
            }
        }
    }

    fn scan_user_docs(base: &Path, dir: &Path, found: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let rel = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() {
                if rel != "docs/using/ticket-workflow" {
                    scan_user_docs(base, &path, found);
                }
                continue;
            }
            if path.extension().is_some_and(|e| e == "md") {
                check_file(base, &path, found);
            }
        }
    }

    #[test]
    fn a_planted_bare_command_fails_and_prefixed_paths_pass() {
        let bad_fence = "```bash\nticket-workflow uninstall\n```\n";
        assert_eq!(hits_in(bad_fence).len(), 1);

        let bad_inline = "Run `ticket-workflow uninstall` in a terminal.\n";
        assert_eq!(hits_in(bad_inline).len(), 1);

        let ok = concat!(
            "Your `ticket-workflow` skill stays.\n",
            "Run `bin/ticket-workflow uninstall` from a checkout.\n",
            "Run `\"/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/ticket-workflow\" uninstall`.\n",
            "```bash\n",
            "bin/ticket-workflow uninstall\n",
            "\"/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/ticket-workflow\" uninstall\n",
            "```\n",
        );
        let ok_hits = hits_in(ok);
        assert!(ok_hits.is_empty(), "{ok_hits:?}");
    }

    #[test]
    fn no_bare_ticket_workflow_commands_in_user_docs() {
        let base = root();
        let mut found = Vec::new();
        check_file(&base, &base.join("README.md"), &mut found);
        check_file(&base, &base.join("docs/README.md"), &mut found);
        for sub in [
            "docs/install",
            "docs/configuration",
            "docs/reviews",
            "docs/troubleshooting",
            "docs/using",
        ] {
            scan_user_docs(&base, &base.join(sub), &mut found);
        }
        assert!(found.is_empty(), "\n{}", found.join("\n"));
    }
}

mod github_workflows {
    use super::code_shape::root;
    use std::fs;
    use std::path::Path;

    fn is_commit_sha(reference: &str) -> bool {
        let hex = reference
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase());
        reference.len() == 40 && hex
    }

    fn unpinned_uses(line: &str) -> Option<&str> {
        let trimmed = line.trim_start();
        let after_dash = trimmed.strip_prefix("- ").unwrap_or(trimmed).trim_start();
        let value = after_dash.strip_prefix("uses:")?.trim();
        let action = value.split('#').next().unwrap_or("").trim();
        if action.is_empty() || action.starts_with("./") || action.starts_with("docker://") {
            return None;
        }
        let reference = action.split_once('@').map_or("", |(_, r)| r);
        if is_commit_sha(reference) {
            None
        } else {
            Some(action)
        }
    }

    fn has_unverified_curl(line: &str) -> bool {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            return false;
        }
        (trimmed.contains("curl ") && trimmed.contains('|'))
            || trimmed.contains("https://sh.rustup.rs")
            || trimmed.contains("https://get.nexte.st/")
    }

    fn hits_in(text: &str) -> Vec<(usize, String)> {
        let mut hits = Vec::new();
        for (at, line) in text.lines().enumerate() {
            if let Some(action) = unpinned_uses(line) {
                hits.push((at + 1, format!("unpinned action: {action}")));
            }
            if has_unverified_curl(line) {
                hits.push((at + 1, format!("unverified curl: {}", line.trim())));
            }
        }
        hits
    }

    fn scan_yaml(base: &Path, dir: &Path, found: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan_yaml(base, &path, found);
                continue;
            }
            if !path.extension().is_some_and(|e| e == "yml" || e == "yaml") {
                continue;
            }
            let rel = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if let Ok(text) = fs::read_to_string(&path) {
                for (line, problem) in hits_in(&text) {
                    found.push(format!("{rel}:{line}: {problem}"));
                }
            }
        }
    }

    #[test]
    fn planted_unpinned_action_or_curl_pipe_fails() {
        let bad = concat!(
            "steps:\n",
            "  - uses: actions/checkout@v4\n",
            "  - run: curl -sSf https://sh.rustup.rs | sh\n",
            "  - run: curl -LsSf https://get.nexte.st/0.9.150/linux | tar zxf -\n",
        );
        let bad_hits = hits_in(bad);
        assert_eq!(bad_hits.len(), 3, "{bad_hits:?}");

        let ok = concat!(
            "steps:\n",
            "  - uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4.4.0\n",
            "  - uses: ./.github/actions/kept-build\n",
            "  - run: curl -fsSL https://example.com/archive.tar.gz -o archive.tar.gz\n",
        );
        let ok_hits = hits_in(ok);
        assert!(ok_hits.is_empty(), "{ok_hits:?}");
    }

    #[test]
    fn github_workflows_pin_actions_and_run_on_pull_request() {
        let base = root();
        let mut found = Vec::new();
        scan_yaml(&base, &base.join(".github/workflows"), &mut found);
        scan_yaml(&base, &base.join(".github/actions"), &mut found);
        assert!(found.is_empty(), "\n{}", found.join("\n"));

        let linux_check = fs::read_to_string(base.join(".github/workflows/linux-check.yml"))
            .expect("linux-check.yml");
        let has_pr = linux_check
            .lines()
            .any(|line| line.trim() == "pull_request:");
        assert!(has_pr, "linux-check.yml must trigger on pull_request");
    }
}

mod unsafe_ratchet {
    use super::code_shape::{
        blank_literals, ident_at, parens, root, skip_space, top_level_split, tracked,
    };
    use std::path::Path;

    const AUDITED: [&str; 21] = [
        "crates/adapters/src/session/endpoint/windows.rs",
        "crates/adapters/src/session/tests/host.rs",
        "crates/adapters/src/session/tests/launch.rs",
        "crates/adapters/src/session/tests/windows_endpoint.rs",
        "crates/adapters/src/tests/pid.rs",
        "crates/adapters/tests/localpty.rs",
        "crates/app/src/notifier.rs",
        "crates/core/src/processtree.rs",
        "crates/core/src/tests/providers.rs",
        "crates/features/tickets/src/tests/teammate.rs",
        "crates/processes/src/ancestors.rs",
        "crates/processes/src/processsnapshot.rs",
        "crates/processes/src/responsible.rs",
        "crates/store/src/tests/claimed.rs",
        "crates/testprograms/tests/stack_on_term.rs",
        "crates/window/src/dock.rs",
        "crates/window/src/macpanel.rs",
        "crates/window/tests/dock.rs",
        "crates/window/tests/profile/allocs.rs",
        "crates/window/tests/profile/clock.rs",
        "crates/window/tests/tray.rs",
    ];

    pub(super) fn is_audited(path: &str) -> bool {
        AUDITED.contains(&path)
    }

    fn is_word_byte(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_'
    }

    fn opens_unsafe_item(after: &str) -> bool {
        let rest = after.trim_start();
        rest.starts_with(['{', '('])
            || ["fn", "impl", "extern", "trait"].iter().any(|word| {
                rest.strip_prefix(word)
                    .is_some_and(|tail| !tail.bytes().next().is_some_and(is_word_byte))
            })
    }

    fn has_unsafe_item(code: &str) -> bool {
        code.match_indices("unsafe").any(|(at, word)| {
            let before = code[..at].bytes().next_back();
            let after = &code[at + word.len()..];
            !before.is_some_and(is_word_byte)
                && !after.bytes().next().is_some_and(is_word_byte)
                && opens_unsafe_item(after)
        })
    }

    fn contains_unsafe_code_ident(args: &str) -> bool {
        let b = args.as_bytes();
        let mut i = 0;
        while i < b.len() {
            let word = ident_at(b, i);
            if word.is_empty() {
                i += 1;
            } else {
                if word == "unsafe_code" {
                    return true;
                }
                i += word.len();
            }
        }
        false
    }

    fn attr_allows_unsafe_code(meta: &str) -> bool {
        let b = meta.as_bytes();
        let mut i = skip_space(b, 0);
        while i < b.len() {
            let name = ident_at(b, i);
            if name.is_empty() {
                i += 1;
                continue;
            }
            i += name.len();
            let after_space = skip_space(b, i);
            if b.get(after_space) == Some(&b'(') {
                let (inner, next) = parens(b, after_space);
                match name {
                    "allow" | "expect" if contains_unsafe_code_ident(inner) => return true,
                    "cfg_attr"
                        if top_level_split(inner, b',')
                            .into_iter()
                            .skip(1)
                            .any(attr_allows_unsafe_code) =>
                    {
                        return true;
                    }
                    _ => {}
                }
                i = next;
            } else {
                i = after_space;
            }
        }
        false
    }

    fn has_unsafe_lint_override(code: &str) -> bool {
        let b = code.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'#' {
                let mut j = skip_space(b, i + 1);
                if b.get(j) == Some(&b'!') {
                    j = skip_space(b, j + 1);
                }
                if b.get(j) == Some(&b'[') {
                    let (inner, after) = parens(b, j);
                    if attr_allows_unsafe_code(inner) {
                        return true;
                    }
                    i = after;
                    continue;
                }
            }
            i += 1;
        }
        false
    }

    fn is_crate_source(path: &str) -> bool {
        path.starts_with("crates/") && Path::new(path).extension().is_some_and(|e| e == "rs")
    }

    fn unreviewed(files: &[(String, String)], audited: &[&str]) -> Vec<String> {
        files
            .iter()
            .filter(|(path, source)| {
                let code = blank_literals(source);
                (has_unsafe_item(&code) || has_unsafe_lint_override(&code))
                    && !audited.contains(&path.as_str())
            })
            .map(|(path, _)| format!("{path}: unsafe outside the audited list"))
            .collect()
    }

    fn stale(files: &[(String, String)], audited: &[&str]) -> Vec<String> {
        audited
            .iter()
            .filter(|entry| {
                !files.iter().any(|(path, source)| {
                    path == *entry && has_unsafe_item(&blank_literals(source))
                })
            })
            .map(|entry| format!("{entry}: listed, but holds no unsafe"))
            .collect()
    }

    fn file(path: &str, source: &str) -> Vec<(String, String)> {
        vec![(path.to_string(), source.to_string())]
    }

    #[test]
    fn a_planted_unsafe_outside_the_list_fails() {
        for source in [
            "#[allow(unsafe_code)]\nfn a() {}",
            "#![expect(unsafe_code)]\nfn a() {}",
            "#[allow( unsafe_code )]\nfn a() {}",
            "#[allow(dead_code, unsafe_code)]\nfn a() {}",
            "#[allow(rust::unsafe_code)]\nfn a() {}",
            "#![cfg_attr(unix, expect(unsafe_code))]\nfn a() {}",
            "fn a() { unsafe { b() } }",
            "unsafe extern \"C\" { fn b(); }",
            "unsafe impl Send for A {}",
            "#[unsafe(method(a))]\nfn a() {}",
            "unsafe fn a() {}",
            "unsafe trait A {}",
        ] {
            let found = unreviewed(&file("crates/x/src/a.rs", source), &[]);
            assert_eq!(found.len(), 1, "{source}");
        }
    }

    #[test]
    fn unsafe_in_a_string_or_comment_is_no_hit() {
        for source in [
            "let a = \"unsafe { b() }\";",
            "// unsafe impl Send for A {}\nfn a() {}",
            "/* unsafe fn a() {} */",
            "#![forbid(unsafe_code)]\nfn unsafe_a() {}\nlet unsafe_op_in_unsafe_fn = 1;",
        ] {
            let found = unreviewed(&file("crates/x/src/a.rs", source), &[]);
            assert!(found.is_empty(), "{source}: {found:?}");
        }
    }

    #[test]
    fn an_audited_file_with_unsafe_passes_and_one_without_is_stale() {
        let with = file("crates/x/src/a.rs", "fn a() { unsafe { b() } }");
        assert_eq!(
            unreviewed(&with, &["crates/x/src/a.rs"]),
            Vec::<String>::new()
        );
        assert_eq!(stale(&with, &["crates/x/src/a.rs"]), Vec::<String>::new());
        let without = file("crates/x/src/a.rs", "fn a() {}");
        assert_eq!(stale(&without, &["crates/x/src/a.rs"]).len(), 1);
        let allow_only = file("crates/x/src/a.rs", "#![allow(unsafe_code)]\nfn a() {}");
        assert_eq!(stale(&allow_only, &["crates/x/src/a.rs"]).len(), 1);
        assert_eq!(stale(&[], &["crates/x/src/gone.rs"]).len(), 1);
    }

    #[test]
    fn the_audited_list_is_sorted() {
        assert!(AUDITED.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn the_workspace_denies_unsafe_code() {
        let manifest = std::fs::read_to_string(root().join("Cargo.toml")).expect("Cargo.toml");
        let lints = manifest
            .split("[workspace.lints.rust]")
            .nth(1)
            .and_then(|tail| tail.split("\n[").next())
            .expect("[workspace.lints.rust]");
        assert!(
            lints
                .lines()
                .any(|line| line.trim() == "unsafe_code = \"deny\""),
            "[workspace.lints.rust] must hold unsafe_code = \"deny\""
        );
    }

    #[test]
    fn unsafe_is_only_in_the_audited_files() {
        let files: Vec<(String, String)> = tracked()
            .into_iter()
            .filter(|path| is_crate_source(path))
            .filter_map(|path| {
                let source = std::fs::read_to_string(root().join(&path)).ok()?;
                Some((path, source))
            })
            .collect();
        let mut found = unreviewed(&files, &AUDITED);
        found.extend(stale(&files, &AUDITED));
        assert!(found.is_empty(), "{found:#?}");
    }
}
