use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;

use prw_types::clock;

use crate::safefile::SafeFile;

const PACKED: &str = ".log.gz";
const WAITING: &str = ".part";
const DAY_LEN: usize = "YYYY-MM-DD".len();

pub struct ArchivedDay {
    folder: PathBuf,
    pub name: String,
    pub day: String,
}

impl ArchivedDay {
    pub(crate) fn new(folder: &Path, name: &str, day: &str) -> Self {
        Self {
            folder: folder.to_path_buf(),
            name: name.to_string(),
            day: day.to_string(),
        }
    }

    pub fn packed(path: &Path) -> Option<Self> {
        Self::named(path, PACKED)
    }

    pub(crate) fn waiting(path: &Path) -> Option<Self> {
        Self::named(path, WAITING)
    }

    fn named(path: &Path, ending: &str) -> Option<Self> {
        let stem = path.file_name()?.to_str()?.strip_suffix(ending)?;
        let (name, day) = stem.split_at_checked(stem.len().checked_sub(DAY_LEN)?)?;
        clock::parse(day)?;
        Some(Self::new(path.parent()?, name.strip_suffix('-')?, day))
    }

    fn path(&self, ending: &str) -> PathBuf {
        self.folder
            .join(format!("{}-{}{ending}", self.name, self.day))
    }

    pub(crate) fn part(&self) -> PathBuf {
        self.path(WAITING)
    }

    pub fn expired(&self, now: i64, keep_days: u32) -> bool {
        clock::parse(&self.day).is_some_and(|then| now - then > i64::from(keep_days) * clock::DAY)
    }

    pub fn text(&self) -> io::Result<String> {
        Ok(String::from_utf8_lossy(&self.readable()?).into_owned())
    }

    fn readable(&self) -> io::Result<Vec<u8>> {
        let packed = fs::read(self.path(PACKED))?;
        let mut lines = Vec::new();
        if MultiGzDecoder::new(packed.as_slice())
            .read_to_end(&mut lines)
            .is_err()
        {
            let last_end = lines.iter().rposition(|byte| *byte == b'\n');
            lines.truncate(last_end.map_or(0, |at| at + 1));
        }
        Ok(lines)
    }

    pub(crate) fn pack(&self) -> io::Result<()> {
        let older = match self.readable() {
            Err(why) if why.kind() == io::ErrorKind::NotFound => Vec::new(),
            read => read?,
        };
        let part = self.part();
        SafeFile::place(&self.path(PACKED), |temp| {
            let mut packed = GzEncoder::new(File::create_new(temp)?, Compression::default());
            packed.write_all(&older)?;
            io::copy(&mut File::open(&part)?, &mut packed)?;
            packed.finish()?.sync_all()
        })?;
        fs::remove_file(part)
    }
}

#[cfg(test)]
#[path = "tests/archivedday.rs"]
mod tests;
