//! Two lines `start-pass` and `self-start` print of the PR's picture, read at the last check (no GitHub call): whether
//! GitHub can merge it, and what became of its base PR.
use prw_pr::picture::Picture;

/// `mergeable: ...` and `base PR: ...`, each ending in a newline.
pub fn lines(pic: &Picture) -> String {
    format!("mergeable: {}\nbase PR: {}\n", mergeable(pic), base(pic))
}

fn mergeable(pic: &Picture) -> String {
    if pic.conflicts {
        "conflicts with its base".into()
    } else if pic.merge_state.is_empty() {
        "unknown".into()
    } else {
        pic.merge_state.to_lowercase()
    }
}

fn base(pic: &Picture) -> String {
    if pic.main.is_empty() {
        "unknown".into()
    } else if pic.base == pic.main {
        format!("none, it is into {}", pic.main)
    } else if pic.base_pr > 0 {
        format!("#{} is still open", pic.base_pr)
    } else if pic.mine {
        format!("no open PR has branch {}: it merged or closed", pic.base)
    } else {
        format!("unknown, the base is {}", pic.base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pic() -> Picture {
        Picture {
            main: "main".into(),
            base: "main".into(),
            merge_state: "CLEAN".into(),
            ..Picture::default()
        }
    }

    #[test]
    fn a_clean_pr_into_main_has_no_base_pr() {
        assert_eq!(
            lines(&pic()),
            "mergeable: clean\nbase PR: none, it is into main\n"
        );
    }

    #[test]
    fn a_conflicting_pr_says_so_before_the_merge_state() {
        let pic = Picture {
            conflicts: true,
            merge_state: "DIRTY".into(),
            ..pic()
        };
        assert!(lines(&pic).starts_with("mergeable: conflicts with its base\n"));
    }

    #[test]
    fn a_stacked_pr_whose_base_branch_has_no_open_pr_says_it_merged() {
        let pic = Picture {
            base: "feature/a".into(),
            mine: true,
            ..pic()
        };
        assert!(lines(&pic).ends_with("no open PR has branch feature/a: it merged or closed\n"));
    }

    #[test]
    fn a_stacked_pr_under_an_open_pr_names_it() {
        let pic = Picture {
            base: "feature/a".into(),
            base_pr: 12,
            mine: true,
            ..pic()
        };
        assert!(lines(&pic).ends_with("#12 is still open\n"));
    }

    #[test]
    fn an_unread_picture_says_unknown() {
        assert_eq!(
            lines(&Picture::default()),
            "mergeable: unknown\nbase PR: unknown\n"
        );
    }
}
