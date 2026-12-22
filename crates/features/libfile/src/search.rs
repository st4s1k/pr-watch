use prw_types::binary::Binary;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use super::caches::Caches;
use super::{fail, lines, Failure, Reply, USAGE};

const MAX_READ: usize = 3000;
const MAX_SHOWN: usize = 100;
const MAX_BYTES: u64 = 4 << 20;

pub enum Query {
    Find(String),
    Grep {
        text: String,
        include: Option<String>,
    },
}

pub fn parse(flags: &[String]) -> Result<Query, Failure> {
    let usage = || fail(2, Binary::said(USAGE));
    if flags.get(1).is_some_and(std::string::String::is_empty) {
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
    unread: usize,
}

impl Hits {
    fn spend(&mut self) -> bool {
        if self.read >= MAX_READ {
            self.capped = true;
            return false;
        }
        self.read += 1;
        true
    }

    fn note(&mut self, name: String, holds: &std::io::Result<bool>) {
        match holds {
            Ok(true) => self.names.push(name),
            Ok(false) => {}
            Err(_) => self.unread += 1,
        }
    }

    fn unread(&self) -> Option<String> {
        match self.unread {
            0 => None,
            1 => Some("1 folder or file could not be read".to_string()),
            n => Some(format!("{n} folders or files could not be read")),
        }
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
            let unread = self
                .unread()
                .map(|unread| format!("; {unread}"))
                .unwrap_or_default();
            return Err(fail(1, format!("{what} in {shown}{more}{unread}")));
        }
        self.names.sort();
        let total = self.names.len();
        self.names.truncate(MAX_SHOWN);
        let mut out = lines(&self.names);
        if total > MAX_SHOWN {
            let _ = writeln!(
                out,
                "-- {total} found, the first {MAX_SHOWN} shown: narrow the name or the --include"
            );
        }
        if self.capped {
            let _ = writeln!(
                out,
                "-- stopped after {} files read: search a smaller folder",
                self.read
            );
        }
        if let Some(unread) = self.unread() {
            let _ = writeln!(out, "-- {unread}");
        }
        Ok(out)
    }
}

fn open(jar: &Path) -> Result<ZipArchive<File>, Box<dyn std::error::Error>> {
    Ok(ZipArchive::new(File::open(jar)?)?)
}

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
            if walk(
                caches,
                &item.path(),
                &format!("{shown}/"),
                needle,
                hits,
                names,
            )
            .is_err()
            {
                hits.unread += 1;
            }
        } else if kind.is_file() && item.path().extension().is_some_and(|e| e == "jar") {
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
                } else {
                    hits.unread += 1;
                }
            }
        } else if kind.is_file() && caches.reads_plain(dir, &file) && holds(&file) {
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

    fn holds(&self, source: &mut dyn Read) -> std::io::Result<bool> {
        let mut bytes = Vec::new();
        source.take(MAX_BYTES).read_to_end(&mut bytes)?;
        Ok(bytes.windows(self.text.len()).any(|at| at == self.text))
    }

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
                if self
                    .in_folder(caches, &item.path(), &format!("{name}/"), hits)
                    .is_err()
                {
                    hits.unread += 1;
                }
            } else if kind.is_file() && item.path().extension().is_some_and(|e| e == "jar") {
                if self.in_jar(&item.path(), &name, hits).is_err() {
                    hits.unread += 1;
                }
            } else if kind.is_file()
                && caches.reads_plain(dir, &name)
                && self.wanted(&name)
                && hits.spend()
            {
                let holds = File::open(item.path()).and_then(|mut file| self.holds(&mut file));
                hits.note(name, &holds);
            }
        }
        Ok(())
    }

    fn in_jar(&self, jar: &Path, shown: &str, hits: &mut Hits) -> std::io::Result<()> {
        let mut archive = open(jar).map_err(|why| std::io::Error::other(why.to_string()))?;
        for at in 0..archive.len() {
            let listed = archive
                .by_index_data(at)
                .and_then(|entry| Ok((entry.name()?.into_owned(), entry.is_dir())));
            let Ok((name, is_dir)) = listed else {
                hits.unread += 1;
                continue;
            };
            if is_dir || !self.wanted(&name) {
                continue;
            }
            let Ok(mut entry) = archive.by_index(at) else {
                hits.unread += 1;
                continue;
            };
            if !hits.spend() {
                continue;
            }
            let shown = if shown.is_empty() {
                name
            } else {
                format!("{shown}!{name}")
            };
            hits.note(shown, &self.holds(&mut entry));
        }
        Ok(())
    }
}

fn glob_matches(glob: &str, name: &str) -> bool {
    let glob: Vec<char> = glob.chars().collect();
    let name: Vec<char> = name.chars().collect();
    let mut g = 0;
    let mut n = 0;
    let mut star: Option<(usize, usize)> = None;

    while n < name.len() {
        if g < glob.len() && glob[g] == '*' {
            g += 1;
            star = Some((g, n));
        } else if g < glob.len() && (glob[g] == '?' || glob[g] == name[n]) {
            g += 1;
            n += 1;
        } else if let Some((after_star, matched_from)) = star {
            let next = matched_from + 1;
            star = Some((after_star, next));
            g = after_star;
            n = next;
        } else {
            return false;
        }
    }

    while g < glob.len() && glob[g] == '*' {
        g += 1;
    }
    g == glob.len()
}

#[cfg(test)]
#[path = "tests/search.rs"]
mod tests;
