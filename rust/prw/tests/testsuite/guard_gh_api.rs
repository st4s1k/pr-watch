//! `gh api` for a session is a read. A GET is a read whichever way it is written (`-X GET`, `-XGET`, `--method GET`,
//! `--method=GET`), with or without `-f` and `-F` fields, because with GET they are query parameters; a search path
//! with `-f` fields is a read. Every other method, `--input`, a `-f` field on any other path and a mutation stay
//! refused.
use crate::common::guardworld::{bash, limits, refused, world, KINDS};

#[test]
fn a_get_and_a_search_are_reads_and_every_other_gh_api_call_is_refused() {
    let (s, folder) = world();
    for kind in KINDS.iter().filter(|kind| **kind != "conflict") {
        let limits = limits(kind, &folder, &[]);
        let run = |command: &str| bash(&s, &limits, &folder, command);
        for command in [
            "gh api repos/o/r/pulls",
            "gh api -X GET repos/o/r/pulls",
            "gh api -XGET repos/o/r/pulls",
            "gh api --method GET repos/o/r/pulls",
            "gh api --method=GET repos/o/r/pulls",
            "gh api -X get repos/o/r/pulls",
            "gh api -X GET repos/o/r/pulls -f per_page=5",
            "gh api --method GET search/code -F q=x",
            "gh api search/code -f q=x",
            "gh api search/issues -f q=repo:o/r",
        ] {
            let said = run(command);
            assert_eq!(said.code, 0, "{kind}: {command}: {}", said.err);
        }
        for command in [
            "gh api -X POST repos/o/r/merges",
            "gh api -XPOST repos/o/r/merges",
            "gh api --method POST repos/o/r/merges",
            "gh api --method=DELETE repos/o/r/git/refs/heads/x",
            "gh api -X PUT repos/o/r/pulls/1/merge",
            "gh api -X",
            "gh api --method",
            "gh api repos/o/r/issues -f title=x",
            "gh api repos/o/r/issues -F title=x",
            "gh api repos/o/r/issues -ftitle=x",
            "gh api repos/o/r/issues --field=title=x",
            "gh api --input body.json repos/o/r/issues",
            "gh api -X GET --input body.json repos/o/r/issues",
            "gh api search/code -X POST -f q=x",
            "gh api search/code --input body.json",
            "gh api graphql -f query=mutation{x}",
            "gh api -X GET graphql -f query=mutation{x}",
        ] {
            assert!(refused(&run(command)), "{kind}: {command}");
        }
    }
}
