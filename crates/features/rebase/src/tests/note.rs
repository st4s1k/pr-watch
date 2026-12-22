use prw_pr::rangediff::Compared;

use super::{Why, GITHUB_COMMENT_MAX};

#[test]
fn patches_names_every_changed_file_when_more_than_five() {
    let files: Vec<String> = (1..=12).map(|n| format!("src/file_{n}.rs")).collect();
    let compared = Compared {
        same: Some(false),
        files: files.clone(),
        paired: None,
    };

    let text = Why::Main.patches(&compared);

    for file in &files {
        assert!(text.contains(file), "{text}");
    }
    assert!(!text.contains("more"), "{text}");
}

#[test]
fn comment_cuts_whole_file_names_at_github_limit_and_says_why() {
    let total = 1200;
    let files: Vec<String> = (0..total)
        .map(|n| format!("crates/features/very/long/path/module_{n:04}_with_a_long_file_name.rs"))
        .collect();
    let compared = Compared {
        same: Some(false),
        files: files.clone(),
        paired: None,
    };
    let words = Why::Main.words("main", "1234567890", "abcdef1234", "fedcba4321");

    let comment = Why::Main.comment(&words, &compared, "cargo test");

    assert!(
        comment.chars().count() <= GITHUB_COMMENT_MAX,
        "len {}",
        comment.chars().count()
    );
    let prefix = "The rebase changed the patches in ";
    let suffix = " files that GitHub's comment size leaves no room for: worth a second look.";
    let start = comment.find(prefix).expect("patches line") + prefix.len();
    let end = comment.find(suffix).expect("overflow reason");
    let middle = &comment[start..end];
    let (named_part, omitted_str) = middle.rsplit_once(" and ").expect("and N");
    let omitted: usize = omitted_str.parse().expect("omitted count");
    let named: Vec<&str> = named_part.split(", ").collect();
    assert_eq!(named.len() + omitted, total);
    let last_expected = format!("`{}`", files[named.len() - 1]);
    assert_eq!(*named.last().unwrap(), last_expected);
}

#[test]
fn comment_that_just_fits_github_limit_is_not_cut() {
    let words = Why::Main.words("main", "1234567890", "abcdef1234", "fedcba4321");
    let one = Compared {
        same: Some(false),
        files: vec!["x".into()],
        paired: None,
    };
    let base_len = Why::Main.comment(&words, &one, "").chars().count() - 1;
    let name_len = GITHUB_COMMENT_MAX - base_len;
    let exact_file = "a".repeat(name_len);
    let compared = Compared {
        same: Some(false),
        files: vec![exact_file.clone()],
        paired: None,
    };

    let comment = Why::Main.comment(&words, &compared, "");

    assert_eq!(comment.chars().count(), GITHUB_COMMENT_MAX);
    assert!(comment.contains(&format!("`{exact_file}`")));
    assert!(!comment.contains("leaves no room for"));
}
