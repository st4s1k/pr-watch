use super::*;

#[test]
fn the_host_of_each_kind_of_address() {
    assert_eq!(Machine::host_of("https://github.com/a/b.git"), "github.com");
    assert_eq!(
        Machine::host_of("https://user@git.example.com/a/b"),
        "git.example.com"
    );
    assert_eq!(Machine::host_of("git@github.com:a/b.git"), "github.com");
    assert_eq!(Machine::host_of("ssh://git@host.io:22/a/b"), "host.io");
}
