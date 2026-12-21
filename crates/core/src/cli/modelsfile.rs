use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

use prw_types::loads::{Load, Loads};

use crate::cli::model::Model;

pub(crate) struct ModelsFile {
    modified: Option<SystemTime>,
    len: u64,
    models: Option<Vec<Model>>,
}

impl ModelsFile {
    fn kept() -> &'static Mutex<HashMap<PathBuf, ModelsFile>> {
        static KEPT: OnceLock<Mutex<HashMap<PathBuf, ModelsFile>>> = OnceLock::new();
        KEPT.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub(crate) fn read(path: &Path) -> Option<Vec<Model>> {
        let meta = fs::metadata(path).ok()?;
        let (modified, len) = (meta.modified().ok(), meta.len());
        let mut kept = Self::kept().lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(seen) = kept
            .get(path)
            .filter(|seen| seen.modified == modified && seen.len == len)
        {
            return seen.models.clone();
        }
        Loads::note(Load::Models);
        let models = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .filter(|list: &Vec<Model>| !list.is_empty());
        kept.insert(
            path.to_path_buf(),
            ModelsFile {
                modified,
                len,
                models: models.clone(),
            },
        );
        models
    }
}
