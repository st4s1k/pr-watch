use std::path::{Component, Path, PathBuf};

pub(crate) struct Archive<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) name: &'a str,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum ArchiveError {
    #[error("{0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("{0}")]
    Read(#[from] std::io::Error),
    #[error("{} is a link", .0.display())]
    Link(PathBuf),
    #[error("{} leaves the folder", .0.display())]
    Outside(PathBuf),
}

impl Archive<'_> {
    pub(crate) fn unpack(&self, into: &Path) -> Result<(), ArchiveError> {
        if self.name.ends_with(".tar.gz") {
            self.unpack_tar(into)
        } else {
            self.unpack_zip(into)
        }
    }

    fn unpack_zip(&self, into: &Path) -> Result<(), ArchiveError> {
        zip::ZipArchive::new(std::io::Cursor::new(self.bytes))
            .and_then(|mut zip| zip.extract(into))
            .map_err(ArchiveError::Zip)
    }

    fn unpack_tar(&self, into: &Path) -> Result<(), ArchiveError> {
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(self.bytes));
        for entry in tar.entries().map_err(ArchiveError::from)? {
            let mut entry = entry.map_err(ArchiveError::from)?;
            let path = entry.path().map_err(ArchiveError::from)?.into_owned();
            let kind = entry.header().entry_type();
            if kind.is_symlink() || kind.is_hard_link() {
                return Err(ArchiveError::Link(path));
            }
            if !Self::stays_inside(&path) {
                return Err(ArchiveError::Outside(path));
            }
            let written = entry.unpack_in(into).map_err(ArchiveError::from)?;
            if !written {
                return Err(ArchiveError::Outside(path));
            }
        }
        Ok(())
    }

    fn stays_inside(path: &Path) -> bool {
        path.components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
    }
}

#[cfg(test)]
#[path = "tests/archive.rs"]
mod tests;
