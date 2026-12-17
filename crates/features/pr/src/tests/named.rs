use super::*;

fn say(id: &str, by: &str, at: &str, body: &str) -> Thread {
    Thread {
        id: id.into(),
        by: by.into(),
        at: at.into(),
        body: body.into(),
        url: format!("https://x/pull/1#issuecomment-{id}"),
        kind: "conversation".into(),
        ..Thread::default()
    }
}

fn says() -> Vec<Thread> {
    vec![
        say("1", "lena", "10:00", "Rename the flag."),
        say("2", "omar", "10:01", "Why a count?"),
        say("3", "lena", "10:02", "Also add a test."),
    ]
}

#[test]
fn a_link_outranks_a_quote_and_a_quote_an_at() {
    let all = says();
    assert_eq!(
        Comment::of("11:00", "see #issuecomment-2 > Rename the flag. @lena").answers(&all),
        ["2"]
    );
    assert_eq!(
        Comment::of("11:00", "> Rename the flag.\n@omar ok").answers(&all),
        ["1"]
    );
    assert_eq!(Comment::of("11:00", "@lena ok").answers(&all), ["3"]);
}

#[test]
fn a_reply_that_names_nothing_answers_the_latest_and_one_naming_a_stranger_none() {
    let all = says();
    assert_eq!(Comment::of("11:00", "Done.").answers(&all), ["3"]);
    assert_eq!(
        Comment::of("11:00", "@kim done").answers(&all),
        Vec::<String>::new()
    );
    assert!(
        Comment::of("10:00", "Done.").answers(&all).is_empty(),
        "nothing said before it"
    );
}

#[test]
fn a_quote_in_a_quote_and_an_at_in_code_name_nothing() {
    let all = says();
    assert_eq!(
        Comment::of("11:00", ">> Rename the flag.\nDone").answers(&all),
        ["3"]
    );
    assert_eq!(
        Comment::of("11:00", "use `@omar` here").answers(&all),
        ["3"]
    );
}

#[test]
fn a_reply_starts_with_the_link_and_the_quote_unless_it_links_already() {
    let all = says();
    let named = Comment::quoting(&all[0], "Done.");
    assert_eq!(
        named,
        "> [lena](https://x/pull/1#issuecomment-1): Rename the flag.\n\nDone."
    );
    assert_eq!(Comment::quoting(&all[0], &named), named);
    let mut line = all[0].clone();
    line.kind.clear();
    assert_eq!(Comment::quoting(&line, "Done."), "Done.");
}

#[test]
fn a_long_line_is_cut_after_a_word() {
    let long = "word ".repeat(40);
    let cut = quotable(&long);
    assert!(
        cut.ends_with("word…") && cut.chars().count() <= QUOTE + 1,
        "{cut}"
    );
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::{Comment, Thread};
    use super::says;

    fn replies() -> BoxedStrategy<String> {
        Texts::new()
            .pieces(&[
                "> ",
                "@lena",
                "@omar-1",
                "#issuecomment-1",
                "`",
                "```",
                "Rename the flag.",
                "[a](https://x/pull/1#issuecomment-2)",
                "\u{e9}",
                "\u{200b}",
            ])
            .samples(&[
                "> Rename the flag.\n\nDone, @lena.",
                "> [lena](https://x/pull/1#issuecomment-1): Rename the flag.\n\nok",
                "see https://x/pull/1#issuecomment-2 and `@omar` in code",
            ])
            .strategy()
    }

    proptest! {
        #[test]
        fn a_reply_is_matched_to_the_comments_it_answers_without_stopping(
            reply in replies(),
            body in replies(),
            url in replies()
        ) {
            let mut all = says();
            all.push(Thread {
                body: body.clone(),
                url,
                kind: "conversation".into(),
                at: "10:03".into(),
                by: "cy".into(),
                ..Thread::default()
            });
            let _ = Comment::of("10:09", &reply).answers(&all);
            for say in &all {
                let quoted = Comment::quoting(say, &reply);
                prop_assert!(quoted.ends_with(&reply));
            }
        }
    }
}
