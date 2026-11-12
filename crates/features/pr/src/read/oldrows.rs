//! A repo's old long name (`acme/team-orders#202`, or without the owner `team-orders#202`) is not a row's name any
//! more: at the start of a check each such row folds into the row under the repo's short name (`orders#202`), so one PR
//! has one row.
use crate::engine::{Ctx, PR};
use prw_core::door;
use prw_core::fold::fold;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::wire::Failure;

impl Ctx<'_> {
    /// Fold every row under a watched repo's long name into the short-name row.
    pub fn fold_old_rows(&mut self, repos: &[Repo]) -> Result<(), Failure> {
        let kept = door::list(self.conn, self.reg, Some(PR))?;
        for repo in repos {
            for prefix in old_prefixes(repo) {
                for row in &kept {
                    let old = row.key.strip_prefix(&prefix);
                    if let Some(number) = old.and_then(|number| number.parse().ok()) {
                        let new = PrKey::new(&repo.name, number).to_string();
                        fold(self.conn, &row.key, &new)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// The key starts a repo's old rows can have: `owner/name#` and `name#`, but never the short name's own.
fn old_prefixes(repo: &Repo) -> Vec<String> {
    let bare = repo.repo.rsplit('/').next().unwrap_or(&repo.repo);
    let mut starts = vec![format!("{}#", repo.repo), format!("{bare}#")];
    starts.dedup();
    starts.retain(|start| *start != format!("{}#", repo.name));
    starts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(long: &str, name: &str) -> Repo {
        Repo {
            repo: long.into(),
            name: name.into(),
            host: String::new(),
            me: String::new(),
            folder: String::new(),
        }
    }

    #[test]
    fn a_long_name_folds_with_and_without_its_owner() {
        assert_eq!(
            old_prefixes(&repo("acme/team-orders", "orders")),
            ["acme/team-orders#", "team-orders#"]
        );
    }

    #[test]
    fn the_short_name_is_never_an_old_row() {
        assert_eq!(
            old_prefixes(&repo("acme/orders", "orders")),
            ["acme/orders#"]
        );
    }
}
