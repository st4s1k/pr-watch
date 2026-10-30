//! The package caches `libfile` may read: one row each. A path counts only by its real path (links followed) inside a
//! row's root, so a link or a `..` out of a cache reads nothing.
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use super::{fail, Failure};

/// Where a row's root is: under the home folder, or under the checkout the command runs in.
enum Base {
    Home,
    Checkout,
}

struct Row {
    name: &'static str,
    base: Base,
    root: &'static str,
    jars_only: bool,
}

const ROWS: [Row; 7] = [
    Row {
        name: "Maven",
        base: Base::Home,
        root: ".m2/repository",
        jars_only: true,
    },
    Row {
        name: "Gradle",
        base: Base::Home,
        root: ".gradle/caches/modules-2",
        jars_only: true,
    },
    Row {
        name: "npm, yarn and pnpm",
        base: Base::Checkout,
        root: "node_modules",
        jars_only: false,
    },
    Row {
        name: "Python",
        base: Base::Checkout,
        root: ".venv/lib",
        jars_only: false,
    },
    Row {
        name: "Go",
        base: Base::Home,
        root: "go/pkg/mod",
        jars_only: false,
    },
    Row {
        name: "Cargo",
        base: Base::Home,
        root: ".cargo/registry/src",
        jars_only: false,
    },
    Row {
        name: "NuGet",
        base: Base::Home,
        root: ".nuget/packages",
        jars_only: false,
    },
];

pub struct Caches {
    home: PathBuf,
    checkout: Option<PathBuf>,
}

impl Caches {
    /// The caches for the home folder and the checkout the command runs in.
    pub fn here(home: &str) -> Caches {
        Caches {
            home: PathBuf::from(home),
            checkout: env::current_dir().ok().and_then(|dir| checkout_of(&dir)),
        }
    }

    /// Ok when the real path `real` is a file inside a cache (a jar, in a jar cache) or a folder inside one (below the root);
    /// else exit 2 naming the caches. `shown` is the path as it was written.
    pub fn check(&self, real: &Path, shown: &str) -> Result<(), Failure> {
        let inside = ROWS.iter().any(|row| {
            self.root(row)
                .is_some_and(|root| real != root && real.starts_with(&root))
                && (!row.jars_only
                    || real.is_dir()
                    || (real.is_file() && real.extension().is_some_and(|ext| ext == "jar")))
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

    /// Ok when `real` is a cache's root, a folder in one, or a file in one (a jar, in a jar cache): what a search
    /// may start from. Else exit 2 naming the caches.
    pub fn check_search(&self, real: &Path, shown: &str) -> Result<(), Failure> {
        let inside = ROWS.iter().any(|row| {
            self.root(row).is_some_and(|root| real.starts_with(&root))
                && (real.is_dir()
                    || !row.jars_only
                    || real.extension().is_some_and(|ext| ext == "jar"))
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

    /// True when the real path `real` is in a cache whose plain files may be read (not a jars-only one).
    pub fn reads_plain(&self, real: &Path) -> bool {
        ROWS.iter()
            .any(|row| !row.jars_only && self.root(row).is_some_and(|root| real.starts_with(&root)))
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
                    if row.jars_only { ", jars" } else { "" }
                ),
                Base::Checkout => format!("{} (this checkout's {})", row.name, row.root),
            })
            .collect();
        rows.join("; ")
    }
}

/// The nearest folder up from `dir` that holds `.git` (a folder, or a file in a worktree).
fn checkout_of(dir: &Path) -> Option<PathBuf> {
    let real = fs::canonicalize(dir).ok()?;
    real.ancestors()
        .find(|folder| folder.join(".git").exists())
        .map(Path::to_path_buf)
}
