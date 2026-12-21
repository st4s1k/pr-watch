use crate::ticketpress::{Comment, Comments};

fn comment(id: &str, parent: Option<&str>, full: &str) -> Comment {
    Comment {
        key: "API-7".into(),
        id: id.into(),
        who: format!("Writer {id}"),
        full: full.into(),
        parent: parent.map(str::to_string),
        ..Default::default()
    }
}

fn read(rows: Vec<Comment>) -> Comments {
    Comments {
        ok: Some(true),
        message: String::new(),
        rows,
    }
}

fn order(all: &Comments) -> Vec<(String, Vec<String>)> {
    all.threads_of("API-7")
        .into_iter()
        .map(|(first, replies)| {
            (
                first.id.clone(),
                replies.iter().map(|reply| reply.id.clone()).collect(),
            )
        })
        .collect()
}

#[test]
fn first_comments_show_the_newest_on_top_as_jira_does() {
    let all = read(vec![
        comment("dec8", None, "2026-12-08T23:13:45.123+0200"),
        comment("dec14", None, "2026-12-14T09:00:00.000+0200"),
        comment("dec15", None, "2026-12-15T16:20:00.000+0200"),
    ]);

    let ids: Vec<String> = order(&all).into_iter().map(|(first, _)| first).collect();

    assert_eq!(ids, ["dec15", "dec14", "dec8"]);
}

#[test]
fn a_thread_with_a_new_reply_moves_to_the_top_and_reads_top_down_inside() {
    let all = read(vec![
        comment("dec8", None, "2026-12-08T10:00:00.000+0000"),
        comment("dec14", None, "2026-12-14T10:00:00.000+0000"),
        comment("dec15", None, "2026-12-15T10:00:00.000+0000"),
        comment("dec16-reply", Some("dec8"), "2026-12-16T10:00:00.000+0000"),
        comment("dec10-reply", Some("dec8"), "2026-12-10T10:00:00.000+0000"),
    ]);

    assert_eq!(
        order(&all),
        [
            (
                "dec8".to_string(),
                vec!["dec10-reply".to_string(), "dec16-reply".to_string()]
            ),
            ("dec15".to_string(), vec![]),
            ("dec14".to_string(), vec![]),
        ]
    );
}

#[test]
fn times_compare_as_instants_across_offsets() {
    let all = read(vec![
        comment("utc-2113", None, "2026-12-08T23:13:00.000+0200"),
        comment("utc-2230", None, "2026-12-08T22:30:00.000+0000"),
    ]);

    let ids: Vec<String> = order(&all).into_iter().map(|(first, _)| first).collect();

    assert_eq!(ids, ["utc-2230", "utc-2113"]);
}

#[test]
fn a_comment_with_no_readable_time_sorts_last_and_none_is_lost() {
    let all = read(vec![
        comment("blank", None, ""),
        comment("dec8", None, "2026-12-08T10:00:00.000+0000"),
        comment("garbled", None, "yesterday"),
        comment("dec9", None, "2026-12-09T10:00:00.000+0000"),
    ]);

    let threads = order(&all);
    let ids: Vec<&str> = threads.iter().map(|(first, _)| first.as_str()).collect();

    assert_eq!(ids, ["dec9", "dec8", "blank", "garbled"]);
    assert_eq!(all.count_of("API-7"), 4);
}
