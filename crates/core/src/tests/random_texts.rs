use proptest::prelude::*;
use serde_json::json;
use testkit::Texts;

use crate::cli::limithit::LimitHit;
use crate::cli::models::Models;
use crate::environment::Environment;
use crate::jira::adf::{links, plain, to_adf};
use crate::jira::confluence::{fallback_name, is_url, parse_address, parse_page_json};
use crate::lent::wanted;
use crate::redact::Redact;

fn markdown() -> BoxedStrategy<String> {
    Texts::new()
        .pieces(&["h2. ", "~~", "_", "![", "http://x.test/a", "```rust\n", "|---|"])
        .samples(&[
            "# Title\n\nA **bold** and *stress* and `code` with [a link](https://x.test/p) here.\n\n- one\n- two\n\n1. first\n2. second\n",
            "| a | b |\n|---|---|\n| **1** | [x](u) |\n\n```rust\nlet a = 1;\n```\n> quoted *text*\n",
            "**\u{e9}**`\u{2014}`[\u{65e5}\u{672c}](https://x.test/\u{e9})",
        ])
        .strategy()
}

fn addresses() -> BoxedStrategy<String> {
    Texts::new()
        .pieces(&[
            "https://", "http://", "/wiki/", "pages/", "12345", "?pageId=", "#", "+", "%20",
            "edit-v2/",
        ])
        .samples(&[
            "https://acme.test/wiki/spaces/ENG/pages/123456/Architecture+Decisions",
            "https://acme.test/wiki/pages/viewpage.action?pageId=99",
        ])
        .strategy()
}

proptest! {
    #[test]
    fn a_markdown_text_is_turned_into_a_document_without_stopping(text in markdown()) {
        let doc = to_adf(&text);
        let _ = links(&doc);
        let _ = plain(&doc);
        prop_assert_eq!(to_adf(&text), doc);
    }

    #[test]
    fn a_page_address_is_read_or_refused_without_stopping(text in addresses()) {
        let _ = is_url(&text);
        let _ = parse_address(&text);
        let _ = fallback_name(&text);
    }

    #[test]
    fn a_page_answer_with_any_text_in_it_is_read_or_refused(
        id in addresses(),
        title in markdown(),
        date in Texts::new().samples(&["2026-01-02T03:04:05Z"]).strategy(),
        value in markdown()
    ) {
        let body = json!({
            "id": id,
            "title": title,
            "version": {"number": 3, "createdAt": date},
            "body": {"atlas_doc_format": {"value": value}},
        });
        let _ = parse_page_json(&body);
    }

    #[test]
    fn a_line_of_the_environment_list_is_read_or_refused(
        text in Texts::new().pieces(&["|", " | ", "a|b|c|d"]).samples(&["dev | acme/orders | deploy.yml | v.*"]).strategy()
    ) {
        let _ = Environment::of_line(&text);
    }

    #[test]
    fn what_a_model_is_told_to_run_is_found_in_any_text(
        text in Texts::new()
            .pieces(&["git rebase --onto ", "git cherry-pick ", "abcdef0123456", "--continue"])
            .samples(&["run git rebase --onto abcdef0 1234567. then git cherry-pick abcdef0123."])
            .strategy()
    ) {
        let _ = wanted(&text);
    }

    #[test]
    fn a_model_list_and_a_limit_line_are_read_without_stopping(
        text in Texts::new()
            .samples(&["claude-opus  Opus 5\nclaude-sonnet\tSonnet 5 (high)\n", "You've hit your limit \u{2022} resets 5pm\n"])
            .strategy()
    ) {
        let _ = Models::parse_agy(&text);
        let lines: Vec<String> = text.lines().map(String::from).collect();
        let _ = LimitHit::screen_tail(&lines);
        let _ = LimitHit::says(&text);
        let _ = LimitHit::starts(&text);
    }
}

const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwx";

proptest! {
    #[test]
    fn a_text_is_cleared_of_its_secrets_without_stopping(
        text in Texts::new()
            .pieces(&[
                "password", "token", "secret", "api_key", "password:", "token=", "Authorization: ", "Bearer ", "token ", "ghp_", "xox", "://", "@", "?t=", "&sig=", "#", TOKEN,
                "\u{43f}\u{430}\u{440}\u{43e}\u{43b}\u{44c}", "\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{6587}\u{5b57}",
            ])
            .samples(&[
                "Authorization: Bearer abcdefghijklmnop failed for password: \u{43f}\u{430}\u{440}\u{43e}\u{43b}\u{44c}",
                "clone https://me:hunter2@host.test/repo?token=abc&x=1#frag",
                "GH_TOKEN=\"\u{e9}\u{e9}\" error at 2026-12-17T10:20:30Z id 0123456789abcdef",
            ])
            .strategy()
    ) {
        let cleared = Redact(&text).text();
        if text.contains(TOKEN) {
            prop_assert!(!cleared.contains(TOKEN), "{cleared}");
        }
    }
}
