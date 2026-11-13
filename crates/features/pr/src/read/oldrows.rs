//! A repo's old long name (`acme/team-orders#202`, or without the owner `team-orders#202`) is not a row's name any
//! more: `Ctx::fold_old_rows` folds each such row into the row under the repo's short name (`orders#202`), so one PR
//! has one row. These are the key starts it looks for.
use prw_core::settings::Repo;

/// The key starts a repo's old rows can have: `owner/name#` and `name#`, but never the short name's own.
pub(crate) fn old_prefixes(repo: &Repo) -> Vec<String> {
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
