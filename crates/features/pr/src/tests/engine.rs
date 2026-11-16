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
        Ctx::old_prefixes(&repo("acme/team-orders", "orders")),
        ["acme/team-orders#", "team-orders#"]
    );
}

#[test]
fn the_short_name_is_never_an_old_row() {
    assert_eq!(
        Ctx::old_prefixes(&repo("acme/orders", "orders")),
        ["acme/orders#"]
    );
}
