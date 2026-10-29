//! `prw libfile [<cache, folder or jar>] --find <name>` and `<path> --grep <text> [--include <glob>]`: which package,
//! file or jar entry in a cache holds a name or a text. The read forms need the exact path; these find it. Same
//! caches, same checks. `--find` with no path looks in every known cache.
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use super::caches::Caches;
use super::{fail, lines, Failure, Reply, USAGE};

/// At most this many files (entries of a jar count) are read in one `--grep`, and this many names are shown.
const MAX_READ: usize = 3000;
const MAX_SHOWN: usize = 100;
/// A file or entry longer than this is read only as far as this.
const MAX_BYTES: u64 = 4 << 20;

pub enum Query {
    Find(String),
    Grep {
        text: String,
        include: Option<String>,
    },
}

/// The query in `flags` (what follows the path), or a usage failure.
pub fn parse(flags: &[String]) -> Result<Query, Failure> {
    let usage = || fail(2, USAGE.into());
    if flags.get(1).is_some_and(|word| word.is_empty()) {
        return Err(usage());
    }
    match flags {
        [flag, name] if flag == "--find" => Ok(Query::Find(name.clone())),
        [flag, text] if flag == "--grep" => Ok(Query::Grep {
            text: text.clone(),
            include: None,
        }),
        [flag, text, inc, glob] if flag == "--grep" && inc == "--include" => Ok(Query::Grep {
            text: text.clone(),
            include: Some(glob.clone()),
        }),
        _ => Err(usage()),
    }
}

/// `--find` with no path: each known cache that is there, in caches.rs's order, its hits as absolute paths.
pub fn run_default(caches: &Caches, query: &Query) -> Reply {
    let Query::Find(name) = query else {
        return Err(fail(2, USAGE.into()));
    };
    let mut out = String::new();
    for root in caches.roots() {
        let mut hits = Hits::default();
        if let Ok(names) = found(caches, &root, name, &mut hits) {
            let base = root.to_string_lossy();
            hits.names = names.iter().map(|hit| format!("{base}/{hit}")).collect();
        }
        if let Ok(shown) = hits.said(&root.to_string_lossy(), query) {
            out.push_str(&shown);
        }
    }
    if out.is_empty() {
        return Err(fail(
            1,
            format!("no folder, file or entry holds {name} in any known cache"),
        ));
    }
    Ok(out)
}

pub fn run(caches: &Caches, real: &Path, shown: &str, query: &Query) -> Reply {
    caches.check_search(real, shown)?;
    let is_jar = real.is_file() && real.extension().is_some_and(|ext| ext == "jar");
    if !real.is_dir() && !is_jar {
        return Err(fail(
            2,
            format!("{shown} is not a jar or a folder: nothing to search in it"),
        ));
    }
    let unreadable =
        |why: &dyn std::fmt::Display| fail(2, format!("{shown} could not be read: {why}"));
    let mut hits = Hits::default();
    match query {
        Query::Find(name) if is_jar => {
            let archive = open(real).map_err(|why| unreadable(&why))?;
            let needle = name.to_lowercase();
            hits.names.extend(
                archive
                    .file_names()
                    .flatten()
                    .filter(|entry| entry.to_lowercase().contains(&needle))
                    .map(String::from),
            );
        }
        Query::Find(name) => {
            let names = found(caches, real, name, &mut hits).map_err(|why| unreadable(&why))?;
            hits.names = names;
        }
        Query::Grep { text, include } => {
            let grep = Grep {
                text: text.as_bytes(),
                include: include.as_deref(),
            };
            if is_jar {
                grep.in_jar(real, "", &mut hits)
                    .map_err(|why| unreadable(&why))?;
            } else {
                grep.in_folder(caches, real, "", &mut hits)
                    .map_err(|why| unreadable(&why))?;
            }
        }
    }
    hits.said(shown, query)
}

#[derive(Default)]
struct Hits {
    names: Vec<String>,
    read: usize,
    capped: bool,
}

impl Hits {
    /// Counts one file read; false (and a note for the end) once the cap is reached.
    fn spend(&mut self) -> bool {
        if self.read >= MAX_READ {
            self.capped = true;
            return false;
        }
        self.read += 1;
        true
    }

    fn said(mut self, shown: &str, query: &Query) -> Reply {
        if self.names.is_empty() {
            let what = match query {
                Query::Find(name) => format!("no folder or entry holds {name}"),
                Query::Grep { text, .. } => format!("no file holds {text}"),
            };
            let more = if self.capped {
                format!(" in the first {} files read", self.read)
            } else {
                String::new()
            };
            return Err(fail(1, format!("{what} in {shown}{more}")));
        }
        self.names.sort();
        let total = self.names.len();
        self.names.truncate(MAX_SHOWN);
        let mut out = lines(&self.names);
        if total > MAX_SHOWN {
            out.push_str(&format!(
                "-- {total} found, the first {MAX_SHOWN} shown: narrow the name or the --include\n"
            ));
        }
        if self.capped {
            out.push_str(&format!(
                "-- stopped after {} files read: search a smaller folder\n",
                self.read
            ));
        }
        Ok(out)
    }
}

fn open(jar: &Path) -> Result<ZipArchive<File>, Box<dyn std::error::Error>> {
    Ok(ZipArchive::new(File::open(jar)?)?)
}

/// What under `dir` has a name holding `name`, any case, as paths from `dir`: a folder with no folder in it, else the
/// folders in it (a package's versions); a file where the cache allows it, a jar always; and the entries of every
/// jar, as `<jar>!<entry>`. Links are not followed. Each jar opened counts as a read (the cap in `Hits`).
fn found(caches: &Caches, dir: &Path, name: &str, hits: &mut Hits) -> std::io::Result<Vec<String>> {
    let needle = name.to_lowercase();
    let mut names = BTreeSet::new();
    walk(caches, dir, "", &needle, hits, &mut names)?;
    Ok(names.into_iter().collect())
}

fn walk(
    caches: &Caches,
    dir: &Path,
    prefix: &str,
    needle: &str,
    hits: &mut Hits,
    names: &mut BTreeSet<String>,
) -> std::io::Result<()> {
    let holds = |text: &str| text.to_lowercase().contains(needle);
    let kids = subfolders(dir)?;
    for item in fs::read_dir(dir)? {
        let item = item?;
        let file = item.file_name().to_string_lossy().into_owned();
        let shown = format!("{prefix}{file}");
        let kind = item.file_type()?;
        if kind.is_dir() {
            if holds(&file) && subfolders(&item.path()).unwrap_or_default().is_empty() {
                names.insert(shown.clone());
            }
            walk(
                caches,
                &item.path(),
                &format!("{shown}/"),
                needle,
                hits,
                names,
            )
            .ok();
        } else if kind.is_file() && file.ends_with(".jar") {
            if holds(&file) {
                names.insert(shown.clone());
            }
            if hits.spend() {
                if let Ok(archive) = open(&item.path()) {
                    names.extend(
                        archive
                            .file_names()
                            .flatten()
                            .filter(|entry| holds(entry))
                            .map(|entry| format!("{shown}!{entry}")),
                    );
                }
            }
        } else if kind.is_file() && caches.reads_plain(dir) && holds(&file) {
            names.insert(shown);
        }
    }
    if !prefix.is_empty()
        && !kids.is_empty()
        && holds(
            prefix
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or(""),
        )
    {
        names.extend(kids.iter().map(|(kid, _)| format!("{prefix}{kid}")));
    }
    Ok(())
}

/// The folders directly in `dir` (a link is not followed), by name.
fn subfolders(dir: &Path) -> std::io::Result<Vec<(String, PathBuf)>> {
    let mut folders = Vec::new();
    for item in fs::read_dir(dir)? {
        let item = item?;
        if item.file_type()?.is_dir() {
            folders.push((item.file_name().to_string_lossy().into_owned(), item.path()));
        }
    }
    Ok(folders)
}

struct Grep<'a> {
    text: &'a [u8],
    include: Option<&'a str>,
}

impl Grep<'_> {
    fn wanted(&self, name: &str) -> bool {
        let base = name.rsplit('/').next().unwrap_or(name);
        self.include.is_none_or(|glob| glob_matches(glob, base))
    }

    fn holds(&self, source: &mut dyn Read) -> bool {
        let mut bytes = Vec::new();
        source.take(MAX_BYTES).read_to_end(&mut bytes).is_ok()
            && bytes.windows(self.text.len()).any(|at| at == self.text)
    }

    /// Every file under `dir` (links skipped, so nothing leads out of the cache); a jar is searched entry by entry,
    /// shown as `<jar>!<entry>`; other files only where the cache allows plain files.
    fn in_folder(
        &self,
        caches: &Caches,
        dir: &Path,
        prefix: &str,
        hits: &mut Hits,
    ) -> std::io::Result<()> {
        for item in fs::read_dir(dir)? {
            let item = item?;
            let name = format!("{prefix}{}", item.file_name().to_string_lossy());
            let kind = item.file_type()?;
            if kind.is_dir() {
                self.in_folder(caches, &item.path(), &format!("{name}/"), hits)?;
            } else if kind.is_file() && name.ends_with(".jar") {
                self.in_jar(&item.path(), &name, hits).ok();
            } else if kind.is_file()
                && caches.reads_plain(dir)
                && self.wanted(&name)
                && hits.spend()
                && self.holds(&mut File::open(item.path())?)
            {
                hits.names.push(name);
            }
        }
        Ok(())
    }

    fn in_jar(&self, jar: &Path, shown: &str, hits: &mut Hits) -> std::io::Result<()> {
        let mut archive = open(jar).map_err(|why| std::io::Error::other(why.to_string()))?;
        for at in 0..archive.len() {
            let Ok(mut entry) = archive.by_index(at) else {
                continue;
            };
            let Ok(name) = entry.name().map(String::from) else {
                continue;
            };
            if entry.is_dir() || !self.wanted(&name) || !hits.spend() {
                continue;
            }
            if self.holds(&mut entry) {
                hits.names.push(if shown.is_empty() {
                    name
                } else {
                    format!("{shown}!{name}")
                });
            }
        }
        Ok(())
    }
}

/// `glob` ("*" any run, "?" one character) against the whole of `name`.
fn glob_matches(glob: &str, name: &str) -> bool {
    fn go(glob: &[char], name: &[char]) -> bool {
        match glob.split_first() {
            None => name.is_empty(),
            Some(('*', rest)) => (0..=name.len()).any(|skip| go(rest, &name[skip..])),
            Some(('?', rest)) => !name.is_empty() && go(rest, &name[1..]),
            Some((one, rest)) => name.first() == Some(one) && go(rest, &name[1..]),
        }
    }
    go(
        &glob.chars().collect::<Vec<_>>(),
        &name.chars().collect::<Vec<_>>(),
    )
}
