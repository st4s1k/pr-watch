use super::baseline::Baseline;
use super::warning::Warning;
use super::MAIN;
use crate::cmds::devsetup::Setup;
use crate::error::IoAt;
use crate::program::{Program, PROGRAM};
use crate::Error;
use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const ARGS: &str = "[--write] <workspace folder>...";
pub const HELP: &str = "clippy on each folder that holds a Cargo.toml: it fails on a warning the folder's clippy_baseline.json does not count (none without the file), on a count above today's, and on a count above origin/main's. unwrap and expect under a tests/ folder are not counted.\n--write: today's counts become the baseline first. Exit 0 every folder passes, 1 not, 2 a wrong call.";

pub struct Lints {
    folder: PathBuf,
    scoped: bool,
}

impl Lints {
    pub const STEP: &'static str = "clippy";
    pub const ARGS: [&'static str; 3] = ["clippy", "--all-targets", "--message-format=json"];
    pub const BASELINE: &'static str = "clippy_baseline.json";

    pub fn of(folder: &Path) -> Lints {
        Lints {
            folder: folder.to_path_buf(),
            scoped: false,
        }
    }

    pub fn beside(root: &Path, args: &[String]) -> Lints {
        let manifest = args
            .iter()
            .skip_while(|word| *word != "--manifest-path")
            .nth(1);
        let folder = manifest.and_then(|manifest| Path::new(manifest).parent());
        Lints {
            scoped: args.iter().any(|word| word == "-p" || word == "--package"),
            ..Lints::of(&folder.map_or_else(|| root.to_path_buf(), |folder| root.join(folder)))
        }
    }

    pub fn command_line() -> String {
        format!("{{TOOLS}}/{PROGRAM} run lints")
    }

    pub fn verdict(&self, output: &str, passed: bool) -> Vec<String> {
        if !passed {
            return Self::errors(output);
        }
        match self.kept() {
            Ok(kept) => self.judge(&Warning::all(output), &kept, self.before().as_ref()),
            Err(why) => vec![why.to_string()],
        }
    }

    fn errors(output: &str) -> Vec<String> {
        let said: Vec<String> = output
            .lines()
            .filter_map(|line| match Warning::message(line) {
                Some(message) if message["level"] == "error" => message["rendered"]
                    .as_str()
                    .map(|text| text.trim_end().to_string()),
                Some(_) => None,
                None => (!line.starts_with('{')).then(|| line.to_string()),
            })
            .collect();
        if said.is_empty() {
            vec!["cargo clippy failed".to_string()]
        } else {
            said
        }
    }

    fn judge(
        &self,
        found: &BTreeSet<Warning>,
        kept: &Baseline,
        before: Option<&Baseline>,
    ) -> Vec<String> {
        let today = Baseline::of(found);
        let new = found
            .iter()
            .filter(|w| today.count(&w.file, &w.lint) > kept.count(&w.file, &w.lint))
            .map(|w| format!("new warning: {} {}:{}", w.lint, w.file, w.line));
        let above = kept
            .rows()
            .filter(|(file, _, _)| !self.scoped || found.iter().any(|w| w.file == *file))
            .filter_map(|(file, lint, count)| {
            let have = today.count(file, lint);
            (count > have).then(|| {
                format!(
                    "{} counts {count} {lint} in {file}, today there are {have}: write it with `prw-dev run lints --write {}`",
                    Self::BASELINE,
                    self.folder.display()
                )
            })
        });
        let grew = kept.rows().filter_map(|(file, lint, count)| {
            let was = before?.count(file, lint);
            (count > was).then(|| {
                format!(
                    "{} grew: {lint} in {file} was {was}, now {count}: a baseline only shrinks",
                    Self::BASELINE
                )
            })
        });
        new.chain(above).chain(grew).collect()
    }

    fn file(&self) -> PathBuf {
        self.folder.join(Self::BASELINE)
    }

    fn kept(&self) -> Result<Baseline, Error> {
        let file = self.file();
        match fs::read_to_string(&file) {
            Ok(text) => Ok(Baseline::read(&text)?),
            Err(why) if why.kind() == ErrorKind::NotFound => Ok(Baseline::default()),
            Err(why) => Err(why).at(file.display().to_string()),
        }
    }

    fn before(&self) -> Option<Baseline> {
        let base = Setup::git(&self.folder, &["merge-base", MAIN, "HEAD"])?;
        let there = format!("{base}:./{}", Self::BASELINE);
        Baseline::read(&Setup::git(&self.folder, &["show", &there])?).ok()
    }

    fn write(&self, output: &str) -> Result<(), Error> {
        let counts = serde_json::to_string_pretty(&Baseline::of(&Warning::all(output)))?;
        let file = self.file();
        fs::write(&file, counts + "\n").at(file.display().to_string())
    }

    fn run(&self, write: bool) -> Result<Vec<String>, Error> {
        let ran = Command::new(Program::cargo_of_env())
            .args(Self::ARGS)
            .current_dir(&self.folder)
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output()
            .at(self.folder.display().to_string())?;
        let output = String::from_utf8_lossy(&ran.stdout);
        if write && ran.status.success() {
            self.write(&output)?;
        }
        Ok(self.verdict(&output, ran.status.success()))
    }

    pub fn main(args: &[String]) -> i32 {
        let write = args.iter().any(|word| word == "--write");
        let folders: Vec<&String> = args.iter().filter(|word| *word != "--write").collect();
        if folders.is_empty() || folders.iter().any(|word| word.starts_with('-')) {
            eprintln!("usage: prw-dev run lints {ARGS}");
            return 2;
        }
        let mut code = 0;
        for folder in folders {
            let bad = Lints::of(Path::new(folder))
                .run(write)
                .unwrap_or_else(|why| vec![why.to_string()]);
            if bad.is_empty() {
                println!("lints pass: {folder}");
            } else {
                println!("{}\nlints fail: {folder}", bad.join("\n"));
                code = 1;
            }
        }
        code
    }
}
