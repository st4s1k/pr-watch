use prw_pr::check::Report;
use prw_pr::picture::Picture;

pub(crate) fn one_pr(before: Picture, found: Picture) -> Report {
    Report {
        repos: 1,
        calls: 0,
        names: 0,
        read: Vec::new(),
        unread: Vec::new(),
        seen: ["orders".to_string()].into(),
        failed: Vec::new(),
        slow: Vec::new(),
        stuck: Vec::new(),
        worked: Vec::new(),
        prs: Vec::new(),
        found: vec![Picture {
            key: "orders#1".into(),
            ..found
        }],
        before: [(
            "orders#1".to_string(),
            Picture {
                key: "orders#1".into(),
                ..before
            },
        )]
        .into(),
        jira: prw_tickets::Step {
            state: "done",
            summary: String::new(),
            lines: Vec::new(),
            seconds: 0.0,
        },
        slack: prw_pr::check::JiraStep::skipped("off"),
        main: Vec::new(),
        gone_servers: Vec::new(),
    }
}
