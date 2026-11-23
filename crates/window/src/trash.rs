// The last step of an uninstall: the app moves itself to the Trash (the person drags nothing). The Mac does it with the file manager.
use crate::systemerror::SystemError;
use objc2_foundation::{NSFileManager, NSString, NSURL};
use std::path::Path;

pub struct Trash;

impl Trash {
    /// Moves the file or folder at `path` to the Trash; why not, in the system's words.
    pub fn put(path: &Path) -> Result<(), SystemError> {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&url, None)
            .map_err(|error| SystemError::Trash(error.to_string()))
    }
}
