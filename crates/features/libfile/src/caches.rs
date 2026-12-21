use prw_types::binary::Binary;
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
    pub fn here(home: &str) -> Caches {
        Caches::at(home, &env::current_dir().unwrap_or_default())
    }

    pub fn at(home: &str, dir: &Path) -> Caches {
        Caches {
            home: PathBuf::from(home),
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
        let base = prw_types::hostpath::HostPath::canonical(base).ok()?;
        let root = prw_types::hostpath::HostPath::canonical(&base.join(row.root)).ok()?;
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
    let full = dir.join(expand(shown, home));
    let caches = Caches::at(home, dir);
    if let Ok(real) = prw_types::hostpath::HostPath::canonical(&full) {
        return caches.check_search(&real, shown).is_ok();
    }
    if full.components().any(|part| part == Component::ParentDir) {
        return false;
    }
    full.ancestors()
        .skip(1)
        .find_map(|folder| prw_types::hostpath::HostPath::canonical(folder).ok())
        .is_some_and(|real| real.is_dir() && caches.check_search(&real, shown).is_ok())
}

fn checkout_of(dir: &Path) -> Option<PathBuf> {
    let real = prw_types::hostpath::HostPath::canonical(dir).ok()?;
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

fn here() -> Result<(String, Caches), Failure> {
    let home = env::var("HOME").map_err(|_| fail(2, "HOME is not set".into()))?;
    let caches = Caches::here(&home);
    Ok((home, caches))
}

fn resolve(shown: &str, home: &str) -> Result<PathBuf, Failure> {
    prw_types::hostpath::HostPath::canonical(&expand(shown, home))
        .map_err(|_| fail(2, format!("no such file: {shown}")))
}

fn expand(path: &str, home: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => Path::new(home).join(rest),
        None if path == "~" => PathBuf::from(home),
        None => PathBuf::from(path),
    }
}
