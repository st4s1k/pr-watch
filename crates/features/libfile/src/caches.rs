use prw_types::binary::Binary;
use prw_types::computer::Computer;
use prw_types::hostpath::HostPath;
use prw_types::System;
use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};

use super::archive::Archive;
use super::folder::Folder;
use super::{fail, search, text, Failure, Reply, USAGE};

enum Base {
    Home,
    Checkout,
}

struct Row {
    name: &'static str,
    base: Base,
    root: &'static str,
    only: &'static [&'static str],
}

impl Row {
    fn reads(&self, file: &Path) -> bool {
        self.only.is_empty()
            || file
                .extension()
                .is_some_and(|ext| self.only.iter().any(|only| ext == *only))
    }
}

const ROWS: [Row; 7] = [
    Row {
        name: "Maven",
        base: Base::Home,
        root: ".m2/repository",
        only: &["jar", "pom"],
    },
    Row {
        name: "Gradle",
        base: Base::Home,
        root: ".gradle/caches/modules-2",
        only: &["jar", "pom"],
    },
    Row {
        name: "npm, yarn and pnpm",
        base: Base::Checkout,
        root: "node_modules",
        only: &[],
    },
    Row {
        name: "Python",
        base: Base::Checkout,
        root: ".venv/lib",
        only: &[],
    },
    Row {
        name: "Go",
        base: Base::Home,
        root: "go/pkg/mod",
        only: &[],
    },
    Row {
        name: "Cargo",
        base: Base::Home,
        root: ".cargo/registry/src",
        only: &[],
    },
    Row {
        name: "NuGet",
        base: Base::Home,
        root: ".nuget/packages",
        only: &[],
    },
];

pub struct Caches {
    home: PathBuf,
    checkout: Option<PathBuf>,
}

impl Caches {
    pub fn here(home: &Path) -> Caches {
        Caches::at(home, &env::current_dir().unwrap_or_default())
    }

    pub fn at(home: &Path, dir: &Path) -> Caches {
        Caches {
            home: home.to_path_buf(),
            checkout: checkout_of(dir),
        }
    }

    pub fn check(&self, real: &Path, shown: &str) -> Result<(), Failure> {
        let inside = ROWS.iter().any(|row| {
            self.root(row)
                .is_some_and(|root| real != root && real.starts_with(&root))
                && (real.is_dir() || (real.is_file() && row.reads(real)))
        });
        if inside {
            Ok(())
        } else {
            Err(fail(
                2,
                format!("{shown} is not in a package cache: only {}", Self::said()),
            ))
        }
    }

    pub fn path_first(flag: &str) -> Failure {
        fail(
            2,
            format!(
                "{flag} comes after the path: {} libfile <cache, folder or jar> {flag} <text>; the caches: {}",
                Binary::name(),
                Self::said()
            ),
        )
    }

    pub fn check_search(&self, real: &Path, shown: &str) -> Result<(), Failure> {
        let inside = ROWS.iter().any(|row| {
            self.root(row).is_some_and(|root| real.starts_with(&root))
                && (real.is_dir() || row.reads(real))
        });
        if inside {
            Ok(())
        } else {
            Err(fail(
                2,
                format!("{shown} is not in a package cache: only {}", Self::said()),
            ))
        }
    }

    pub fn reads_plain(&self, real: &Path, file: &str) -> bool {
        ROWS.iter().any(|row| {
            row.reads(Path::new(file)) && self.root(row).is_some_and(|root| real.starts_with(&root))
        })
    }

    fn root(&self, row: &Row) -> Option<PathBuf> {
        let (base, linkable) = match row.base {
            Base::Home => (&self.home, true),
            Base::Checkout => (self.checkout.as_ref()?, false),
        };
        let base = HostPath::canonical(base).ok()?;
        let root = HostPath::canonical(&base.join(row.root)).ok()?;
        (linkable || root == base.join(row.root)).then_some(root)
    }

    fn said() -> String {
        let rows: Vec<String> = ROWS
            .iter()
            .map(|row| match row.base {
                Base::Home => format!(
                    "{} (~/{}{})",
                    row.name,
                    row.root,
                    if row.only.is_empty() {
                        ""
                    } else {
                        ", jars and poms"
                    }
                ),
                Base::Checkout => format!("{} (this checkout's {})", row.name, row.root),
            })
            .collect();
        rows.join("; ")
    }
}

pub fn in_a_cache(shown: &str, home: &str, dir: &Path) -> bool {
    let home = Path::new(home);
    let full = dir.join(expand(shown, home));
    let caches = Caches::at(home, dir);
    if let Ok(real) = HostPath::canonical(&full) {
        return caches.check_search(&real, shown).is_ok();
    }
    if full.components().any(|part| part == Component::ParentDir) {
        return false;
    }
    full.ancestors()
        .skip(1)
        .find_map(|folder| HostPath::canonical(folder).ok())
        .is_some_and(|real| real.is_dir() && caches.check_search(&real, shown).is_ok())
}

fn checkout_of(dir: &Path) -> Option<PathBuf> {
    let real = HostPath::canonical(dir).ok()?;
    real.ancestors()
        .find(|folder| folder.join(".git").exists())
        .map(Path::to_path_buf)
}

pub fn read(args: &[String]) -> Reply {
    let (shown, entry) = match args {
        [flag] if flag == "--help" || flag == "-h" => {
            return Ok(format!("{}\n", Binary::said(USAGE)))
        }
        [flag, ..] if flag.starts_with("--") && flag != "--help" => {
            here()?;
            return Err(Caches::path_first(flag));
        }
        [path] => (path, ""),
        [path, flag, ..] if flag.starts_with("--") => {
            let query = search::parse(&args[1..])?;
            let (home, caches) = here()?;
            let real = resolve(path, &home)?;
            return search::run(&caches, &real, path, &query);
        }
        [path, entry] => (path, entry.as_str()),
        _ => return Err(fail(2, Binary::said(USAGE))),
    };
    let (home, caches) = here()?;
    let real = resolve(shown, &home)?;
    caches.check(&real, shown)?;
    if real.is_dir() {
        Folder {
            caches: &caches,
            real: &real,
            shown,
        }
        .read(entry)
    } else if real.extension().is_some_and(|ext| ext == "jar") {
        Archive { real: &real, shown }.read(entry)
    } else if entry.is_empty() {
        text(
            fs::read(&real).map_err(|why| fail(2, format!("{shown} could not be read: {why}")))?,
            shown,
        )
    } else {
        Err(fail(
            2,
            format!("{shown} is not a jar or a folder: it has no entry {entry}"),
        ))
    }
}

fn here() -> Result<(PathBuf, Caches), Failure> {
    let home = Computer::user_dir().ok_or_else(|| fail(2, "HOME is not set".into()))?;
    let caches = Caches::here(&home);
    Ok((home, caches))
}

fn resolve(shown: &str, home: &Path) -> Result<PathBuf, Failure> {
    HostPath::canonical(&expand(shown, home)).map_err(|_| fail(2, format!("no such file: {shown}")))
}

fn expand(path: &str, home: &Path) -> PathBuf {
    HostPath::expand_home(System::current(), path, Some(home))
}

#[cfg(test)]
#[path = "tests/caches.rs"]
mod tests;
