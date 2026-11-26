use crate::systemerror::SystemError;
use objc2_foundation::{NSFileManager, NSString, NSURL};
use std::path::Path;

pub struct Trash;

impl Trash {
    pub fn put(path: &Path) -> Result<(), SystemError> {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&url, None)
            .map_err(|error| SystemError::Trash(error.to_string()))
    }
}
