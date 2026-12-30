use crate::BundleError;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FileTree {
    reject_symlinks: bool,
}

impl FileTree {
    pub(crate) fn skipping_symlinks() -> Self {
        Self {
            reject_symlinks: false,
        }
    }

    pub(crate) fn rejecting_symlinks() -> Self {
        Self {
            reject_symlinks: true,
        }
    }

    pub(crate) fn for_each(
        self,
        dir: &Path,
        on_file: &mut impl FnMut(&Path) -> Result<(), BundleError>,
    ) -> Result<(), BundleError> {
        self.find(dir, &mut |path| {
            on_file(path)?;
            Ok(None::<()>)
        })?;
        Ok(())
    }

    pub(crate) fn find<T>(
        self,
        dir: &Path,
        on_file: &mut impl FnMut(&Path) -> Result<Option<T>, BundleError>,
    ) -> Result<Option<T>, BundleError> {
        let mut entries: Vec<PathBuf> = fs::read_dir(dir)
            .map_err(|err| BundleError::Failed(format!("read {}: {err}", dir.display())))?
            .map(|entry| {
                entry
                    .map(|item| item.path())
                    .map_err(|err| BundleError::Failed(format!("read {}: {err}", dir.display())))
            })
            .collect::<Result<_, _>>()?;
        entries.sort();

        for path in entries {
            let meta = fs::symlink_metadata(&path)
                .map_err(|err| BundleError::Failed(format!("stat {}: {err}", path.display())))?;
            let ft = meta.file_type();
            if ft.is_symlink() {
                if self.reject_symlinks {
                    return Err(BundleError::Failed(format!(
                        "refusing to pack symlink {}",
                        path.display()
                    )));
                }
                continue;
            }
            if ft.is_dir() {
                if let Some(found) = self.find(&path, on_file)? {
                    return Ok(Some(found));
                }
            } else if ft.is_file() {
                if let Some(found) = on_file(&path)? {
                    return Ok(Some(found));
                }
            }
        }
        Ok(None)
    }

    pub(crate) fn slash_path(path: &Path) -> String {
        path.components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/")
    }
}
