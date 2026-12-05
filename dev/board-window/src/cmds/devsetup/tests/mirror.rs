use super::*;

fn tags(list: &[&str]) -> Vec<String> {
    list.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn missing_releases_go_oldest_first_by_number() {
    let from = tags(&["v1.10.0", "v1.9.2", "v1.2.0", "v1.9.1"]);
    let have = tags(&["v1.2.0"]);
    assert_eq!(
        Mirror::missing(&from, &have),
        tags(&["v1.9.1", "v1.9.2", "v1.10.0"])
    );
    assert_eq!(Mirror::missing(&have, &from), Vec::<String>::new());
}

#[test]
fn the_host_and_name_of_each_address() {
    assert_eq!(
        (
            Mirror::host_of("git@git.example.com:team/repo.git"),
            Mirror::repo_of("git@git.example.com:team/repo.git")
        ),
        ("git.example.com".into(), "team/repo".into())
    );
    assert_eq!(
        (
            Mirror::host_of("https://github.com/st4s1k/pr-watch.git"),
            Mirror::repo_of("https://github.com/st4s1k/pr-watch.git")
        ),
        ("github.com".into(), "st4s1k/pr-watch".into())
    );
}

#[test]
fn another_shape_of_address_stays_as_it_is() {
    for address in ["ssh://git@host:22/a/b", "/x/origin.git"] {
        assert_eq!(Mirror::host_of(address), address);
    }
    assert_eq!(Mirror::host_of("https://user@host/a/b"), "user@host");
}
