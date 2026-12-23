use proptest::prelude::*;
use serde_json::json;
use testkit::Texts;

use crate::filenames::FileNames;
use crate::handsteps::HandSteps;
use crate::minehanded::HandedBody;
use crate::minereview::MineReview;

const NOW: i64 = 1_800_000_000;

fn words() -> BoxedStrategy<String> {
    Texts::new()
        .pieces(&[
            " It conflicts in ", " Run exactly: ", "git rebase --onto ", "0123456789abcdef0123456789abcdef01234567", "src/a.rs,", "src/b.rs.", "#L12", "#L", "@", "/", ".", ",", "by hand:",
            "## After the merge (by hand)\n", "1. ", "- [ ] ", "\u{3000}", "\u{a0}",
        ])
        .samples(&[
            "Rebase failed. It conflicts in src/a/x.rs, src/b/y.rs. Run exactly: git rebase --onto 0123456789abcdef0123456789abcdef01234567 main",
            "## Summary\n\nDone.\n\n## After the merge, in dev (by hand)\n\n1. Open the page\n2. [x] Press Reload\n\n**By hand:** check \u{e9}\u{2014}\n",
            "https://github.test/acme/orders/blob/main/src/a.rs#L12",
            "docs/note.md and ./src/lib.rs, a/b.c/d-e.f, \u{65e5}\u{672c}/\u{8a9e}.rs",
        ])
        .strategy()
}

proptest! {
    #[test]
    fn a_text_about_files_is_cut_down_to_file_names_without_stopping(text in words()) {
        let once = FileNames::of(&text);
        prop_assert!(once.chars().count() <= text.chars().count());
    }

    #[test]
    fn a_hand_over_text_is_split_into_words_files_and_a_command(what in words(), id in words()) {
        let pr = json!({"handed": [{"id": id.clone(), "what": what, "why": id.clone(), "by": "me"}]});
        let _ = HandedBody::build(&pr, &id, NOW);
    }

    #[test]
    fn a_description_is_read_for_its_steps_by_hand(body in words()) {
        let steps = HandSteps::read(&body);
        let _ = steps.shown(&[], true);
    }

    #[test]
    fn a_review_with_any_text_in_it_is_drawn_without_stopping(
        summary in words(),
        file in words(),
        link in words(),
        problem in words(),
        head in words()
    ) {
        let finding = json!({"id": "F1", "severity": "major", "problem": problem, "file": file, "line": 3, "where": ""});
        let fixed = json!({"id": "F2", "problem": problem, "file": file, "link": link, "where": ""});
        let pr = json!({
            "repo": "orders", "number": 12, "current": true, "head": head, "url": link,
            "mineState": {"kind": "clean"},
            "review": {"head": head, "previousHead": head, "summary": summary, "findings": [finding], "fixed": [fixed]},
        });
        let _ = MineReview::of(&pr, &crate::pageheader::PageHeader::default(), NOW);
    }
}
