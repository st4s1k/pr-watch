use std::collections::HashSet;

use prw_core::log::OrLog;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_store::keep;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::act::NOT_STARTED;

pub const NEXT_PUSH: &str = "from the next push (repo just added)";
const HELD: &str = "firstlook";

pub struct FirstLook;

impl FirstLook {
    fn file(state_dir: &StateDir) -> std::path::PathBuf {
        state_dir.config().with_file_name("looked-repos.json")
    }

    fn looked(state_dir: &StateDir) -> HashSet<String> {
        std::fs::read_to_string(Self::file(state_dir))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub(crate) fn signature(picture: &Picture) -> String {
        let speakers: HashSet<&str> = picture.said.iter().map(|said| said.by.as_str()).collect();
        format!(
            "{}|{}|{}",
            picture.head_str(),
            speakers.len(),
            picture.reviews.len()
        )
    }

    pub fn mark(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[(String, bool)],
        known: &HashSet<String>,
        found: &[Picture],
    ) -> Result<(), Failure> {
        let mut done = Self::looked(state_dir);
        let before = done.len();
        for (repo, read_well) in repos {
            if !read_well || known.contains(repo) || !done.insert(repo.clone()) {
                continue;
            }
            for picture in found
                .iter()
                .filter(|one| PrKey::repo_of(&one.key) == Some(repo.as_str()) && !one.mine)
            {
                keep::Keep::on(ctx.conn).note_put(HELD, &picture.key, &Self::signature(picture))?;
                keep::Keep::on(ctx.conn).note_put(NOT_STARTED, &picture.key, NEXT_PUSH)?;
            }
        }
        if done.len() != before {
            prw_core::safefile::SafeFile::write(
                &Self::file(state_dir),
                serde_json::to_string(&done).unwrap_or_default().as_bytes(),
            )
            .or_log("first look");
        }
        Ok(())
    }

    pub fn holds(ctx: &mut Ctx, key: &str) -> Result<bool, Failure> {
        let Some(kept) = keep::Keep::on(ctx.conn).note_get(HELD, key)? else {
            return Ok(false);
        };
        if kept == Self::signature(&ctx.picture(key)?) {
            return Ok(true);
        }
        keep::Keep::on(ctx.conn).note_del(HELD, key)?;
        keep::Keep::on(ctx.conn).note_del(NOT_STARTED, key)?;
        Ok(false)
    }
}
