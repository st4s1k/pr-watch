use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnPath {
    ToolOutput,
    Scratchpad,
}

impl OwnPath {
    pub(crate) fn canonical_prefix(path: &Path) -> PathBuf {
        let mut rest = Vec::new();
        let mut head = path.to_path_buf();
        loop {
            if let Ok(real) = head.canonicalize() {
                return rest.iter().rev().fold(real, |p, part| p.join(part));
            }
            match (
                head.file_name().map(std::borrow::ToOwned::to_owned),
                head.parent(),
            ) {
                (Some(name), Some(parent)) => {
                    rest.push(name);
                    head = parent.to_path_buf();
                }
                _ => return path.to_path_buf(),
            }
        }
    }

    pub(crate) fn in_roots(resolved: &Path, roots: &[PathBuf]) -> bool {
        roots.iter().any(|root| {
            resolved.starts_with(root) || resolved.starts_with(Self::canonical_prefix(root))
        })
    }
}
