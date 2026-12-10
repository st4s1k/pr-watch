use prw_store::registry::Registry;
use prw_types::failure::{refused, Failure};
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::parts::BackendParts;
use crate::routes::Backend;

pub struct ReadPath;

impl ReadPath {
    pub fn get(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        registry: &Registry,
        path: &str,
    ) -> (u16, Value) {
        let (route, ask) = Backend::split_path(path);
        Backend::get_inner(state_dir, parts, registry, None, route, &ask)
    }

    pub fn read(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        registry: &Registry,
        path: &str,
    ) -> Result<String, Failure> {
        let (status, body) = Self::get(state_dir, parts, registry, path);
        if status == 200 {
            Ok(body.to_string())
        } else {
            Err(refused(format!("{path} answered {status}: {body}")))
        }
    }
}
