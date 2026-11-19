//! The package caches `libfile` may read: one row each. A path counts only by its real path (links followed) inside a
//! row's root, so a link or a `..` out of a cache reads nothing.
use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};

use super::archive::Archive;
use super::folder::Folder;
use super::{fail, search, text, Failure, Reply, USAGE};

/// Where a row's root is: under the home folder, or under the checkout the command runs in.
enum Base {
    Home,
    Checkout,
}

struct Row {
    name: &'static str,
    base: Base,
    root: &'static str,
    /// The extensions a file may have to be read (empty: any file).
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
    /// The caches for the home folder and the checkout the command runs in.
    pub fn here(home: &str) -> Caches {
        Caches::at(home, &env::current_dir().unwrap_or_default())
    }

    /// The caches for the home folder and the checkout that holds the folder `dir`.
    pub fn at(home: &str, dir: &Path) -> Caches {
        Caches {
            home: PathBuf::from(home),
            checkout: checkout_of(dir),
        }
    }

    /// Ok when the real path `real` is a file inside a cache (a jar or pom, in a jar cache) or a folder inside one (below the root);
    /// else exit 2 naming the caches. `shown` is the path as it was written.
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
                format!("{shown} is not in a package cache: only {}", self.said()),
            ))
        }
    }

    /// The failure for a flag where the path goes: exit 2, saying a path goes first and which caches there are.
    pub fn path_first(&self, flag: &str) -> Failure {
        fail(
            2,
            format!(
                "{flag} comes after the path: prw libfile <cache, folder or jar> {flag} <text>; the caches: {}",
                self.said()
            ),
        )
    }

    /// Ok when `real` is a cache's root, a folder in one, or a file in one (a jar or pom, in a jar cache): what a search
    /// may start from. Else exit 2 naming the caches.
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
                format!("{shown} is not in a package cache: only {}", self.said()),
            ))
        }
    }

    /// True when the plain file `file`, in the folder `real`, may be read: its cache reads that extension.
    pub fn reads_plain(&self, real: &Path, file: &str) -> bool {
        ROWS.iter().any(|row| {
            row.reads(Path::new(file)) && self.root(row).is_some_and(|root| real.starts_with(&root))
        })
    }

    /// A row's root, as a real path (None: the folder is not there, there is no checkout, or the checkout's root is
    /// a link: a pull request can commit one, `node_modules -> ..`, to lead a read out of the checkout).
    fn root(&self, row: &Row) -> Option<PathBuf> {
        let (base, linkable) = match row.base {
            Base::Home => (&self.home, true),
            Base::Checkout => (self.checkout.as_ref()?, false),
        };
        let base = fs::canonicalize(base).ok()?;
        let root = fs::canonicalize(base.join(row.root)).ok()?;
        (linkable || root == base.join(row.root)).then_some(root)
    }

    fn said(&self) -> String {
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

/// True when `shown` (`~` is `home`, a relative path is from `dir`) is a cache, or a file or folder in one, that `prw libfile` reads: the guard
/// names `libfile` when it refuses a read of it. A path that is not there (a guessed version) counts when its nearest
/// folder that is there is in a cache: the session needs the word to look the right one up.
pub fn in_a_cache(shown: &str, home: &str, dir: &Path) -> bool {
    let full = dir.join(expand(shown, home));
    let caches = Caches::at(home, dir);
    if let Ok(real) = fs::canonicalize(&full) {
        return caches.check_search(&real, shown).is_ok();
    }
    if full.components().any(|part| part == Component::ParentDir) {
        return false;
    }
    full.ancestors()
        .skip(1)
        .find_map(|folder| fs::canonicalize(folder).ok())
        .is_some_and(|real| real.is_dir() && caches.check_search(&real, shown).is_ok())
}

/// The nearest folder up from `dir` that holds `.git` (a folder, or a file in a worktree).
fn checkout_of(dir: &Path) -> Option<PathBuf> {
    let real = fs::canonicalize(dir).ok()?;
    real.ancestors()
        .find(|folder| folder.join(".git").exists())
        .map(Path::to_path_buf)
}

/// The reply for the arguments of `libfile`: they choose a read of a folder, a jar or a file, or a search.
pub fn read(args: &[String]) -> Reply {
    let (shown, entry) = match args {
        [flag] if flag == "--help" || flag == "-h" => return Ok(format!("{USAGE}\n")),
        [flag, ..] if flag.starts_with("--") && flag != "--help" => {
            let (_, caches) = here()?;
            return Err(caches.path_first(flag));
        }
        [path] => (path, ""),
        [path, flag, ..] if flag.starts_with("--") => {
            let query = search::parse(&args[1..])?;
            let (home, caches) = here()?;
            let real = resolve(path, &home)?;
            return search::run(&caches, &real, path, &query);
        }
        [path, entry] => (path, entry.as_str()),
        _ => return Err(fail(2, USAGE.into())),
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
    fs::canonicalize(expand(shown, home)).map_err(|_| fail(2, format!("no such file: {shown}")))
}

/// `path` with a leading `~/` as the home folder.
fn expand(path: &str, home: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => Path::new(home).join(rest),
        None if path == "~" => PathBuf::from(home),
        None => PathBuf::from(path),
    }
}
