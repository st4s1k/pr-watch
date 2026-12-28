mod writing_tells {
    use crate::common;

    use std::fs;
    use std::path::Path;

    use common::PRW;
    use testkit::Sandbox;

    const TELLS: &[(u32, &str)] = &[
        (26, "# Title\n\nThis is the nexus of the change.\n"),
        (26, "# Title\n\nNexus of the change is here.\n"),
        (13, "# Title\n\nThe build is slow \u{2014} very slow.\n"),
        (13, "# Title\n\nPages 3\u{2013}5 are slow.\n"),
        (
            14,
            "# Title\n\nThe fix is simple: change the port to a free one.\n",
        ),
        (
            14,
            "# Title\n\nThe build is slow for one reason: the cache is cold.\n",
        ),
        (
            14,
            "# Title\n\nThe cache on this Mac: cold since the update.\n",
        ),
        (33, "# Title\n\nParser rejects bad date \u{2192} exit 2.\n"),
        (33, "# Title\n\nParser rejects bad date -> exit 2.\n"),
        (33, "# Title\n\n\u{2705} the build is green.\n"),
        (7, "# Title\n\nWe delve into the tests.\n"),
        (26, "# Title\n\nThe paradigm of this tool is small.\n"),
        (31, "# Title\n\nWe utilize the cache.\n"),
        (31, "# Title\n\nWe leverage the cache.\n"),
        (31, "# Title\n\nNumerous tests fail.\n"),
        (31, "# Title\n\nStop in the event that it fails.\n"),
        (8, "# Title\n\nThe cache serves as the store.\n"),
        (8, "# Title\n\nThe tool boasts a fast start.\n"),
        (9, "# Title\n\nIt is not just fast, but also small.\n"),
        (20, "# Title\n\nThe cache is fixed. I hope this helps.\n"),
        (20, "# Title\n\nLet me know if it fails.\n"),
        (20, "# Title\n\nCertainly! The cache is fixed.\n"),
        (22, "# Title\n\nGreat question. The cache is fixed.\n"),
        (
            22,
            "# Title\n\nYou\u{2019}re absolutely right about the cache.\n",
        ),
        (23, "# Title\n\nWe clear it in order to start clean.\n"),
        (
            23,
            "# Title\n\nIt fails due to the fact that the port is taken.\n",
        ),
        (
            23,
            "# Title\n\nIt is important to note that the port is taken.\n",
        ),
        (17, "# Title\n\n## Release Notes Follow The Standard\n"),
        (
            16,
            "# Title\n\n- **Performance:** Performance improved by 4%.\n",
        ),
        (18, "# Title\n\nThe build is done \u{1F680} today.\n"),
        (19, "# Title\n\nThe \u{201C}cache\u{201D} is fixed.\n"),
    ];

    const PLAIN: &[&str] = &[
    "# Title\n\nWe push the jar to Sonatype Nexus.\n",
    "# Title\n\nAvoid \"utilize\" and \"leverage\" and \"in the event that\" here.\n",
    "# Title\n\nThe word `utilize` is a tell.\n",
    "# Title\n\n```\nWe utilize the cache \u{2014} very much. -> done\n```\n",
    "# Title\n\nAs in \"Parser rejects bad date \u{2192} exit 2\", an arrow is a tell.\n",
    "# Title\n\nThe fix has two steps:\n\n1. Change the port.\n2. Restart.\n",
    "# Title\n\nFor example: \"Of course!\" is a tell.\n",
    "# Title\n\nIt starts at 10:30 and ends at 11:45.\n",
    "# Title\n\n- **Schema in TypeScript.** Tables live in one file.\n",
    "# Title\n\n- **Why:** the port is taken.\n",
    "# Title\n\nState: waiting (after the build). Opened: 2026-11-10 16:42.\n",
    "# Title\n\nThen (2026-11-10): the picker shows wide tiles.\n",
    "# Title\n\nWhy: the old look was easier to scan.\n",
    "# Title\n\n- Then (2026-11-10): the picker shows wide tiles.\n1. Why: the old look was easier to scan.\n",
    "# Title\n\n## Rust Code Review Tool\n\nAsk the Rust Code Review Tool about it.\n",
    "# Title\n\n## Release notes follow the standard\n",
    "# Title\n\nThe cache is plain and small.\n",
];

    fn run(s: &Sandbox, name: &str, text: &str) -> (i32, String) {
        let path = s.home().join(name);
        fs::write(&path, text).unwrap();
        let run = s.prw(&["writing", "check", &path.to_string_lossy()]);
        (run.code, run.out)
    }

    #[test]
    fn writing_check_reports_each_ai_tell_with_its_line_and_rule() {
        let s = Sandbox::new(PRW);
        for (id, text) in TELLS {
            let (code, out) = run(&s, "tell.md", text);
            let line = text
                .lines()
                .position(|l| !l.is_empty() && !l.starts_with("# "))
                .unwrap()
                + 1;
            assert_eq!(code, 1, "rule {id} in {text:?}: {out}");
            assert!(
                out.contains(&format!("tell.md:{line}: unslop {id}: ")),
                "rule {id} in {text:?}: {out}"
            );
        }
    }

    #[test]
    fn writing_check_flags_a_pronoun_for_a_person_and_passes_they() {
        let s = Sandbox::new(PRW);
        let (code, out) = run(
            &s,
            "p.md",
            "# Title\n\nHe said at 22:12, \"why do I need to nudge you?\"\n",
        );
        assert_eq!(code, 1, "{out}");
        assert!(
            out.contains("p.md:3: pronoun \"He\": name the person or use they"),
            "{out}"
        );
        assert_eq!(out.matches("pronoun \"").count(), 1, "{out}");
        let (code, out) = run(
            &s,
            "p.md",
            "# Title\n\nThey said at 22:12, \"why do I need to nudge you?\"\n",
        );
        assert_eq!(code, 0, "{out}");
        assert!(!out.contains("pronoun"), "{out}");
    }

    #[test]
    fn writing_check_does_not_flag_a_pronoun_in_backticks_or_a_quote() {
        let s = Sandbox::new(PRW);
        let text = "# Title\n\nThe word `he` is flagged. They wrote \"he said so\" in the note.\n";
        let (code, out) = run(&s, "q.md", text);
        assert_eq!(code, 0, "{out}");
        assert!(!out.contains("pronoun"), "{out}");
    }

    #[test]
    fn writing_check_skips_code_quotes_and_names_and_leaves_plain_text_alone() {
        let s = Sandbox::new(PRW);
        for text in PLAIN {
            let (code, out) = run(&s, "plain.md", text);
            assert_eq!(code, 0, "{text:?}: {out}");
            assert!(!out.contains("unslop"), "{text:?}: {out}");
        }
    }

    #[test]
    fn writing_std_passes_its_own_check() {
        let s = Sandbox::new(PRW);
        let skill =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills-prw/prw-writing-std/SKILL.md");
        let run = s.prw(&["writing", "check", &skill.to_string_lossy()]);
        assert_eq!(run.code, 0, "{}{}", run.out, run.err);
        assert!(!run.out.contains("unslop"), "{}", run.out);
    }

    const LABEL_LINES: &str = "# Title\n\nRepo: team-repo-orders\nWhy this repo: the story names team-repo-orders, module orders-api\nBase: main, nothing it needs is only in an open PR\nAlso in: web: the order page's Cancel button\nTests not run here: the IT suite\nNot run by CI: the contract tests\n";

    #[test]
    fn a_line_that_starts_with_a_label_of_up_to_four_words_and_a_colon_is_no_tell() {
        let s = Sandbox::new(PRW);
        let (_, out) = run(&s, "plan.md", LABEL_LINES);
        assert!(!out.contains("unslop 14"), "{out}");
    }

    const REVIEW_JSON: &str = "{\n  \"verdict\": \"approve\",\n  \"body\": \"The cache is plain and small.\",\n  \"note\": \"Nothing else to add.\"\n}\n";

    #[test]
    fn a_json_file_is_checked_by_its_string_values_so_its_key_colons_are_no_tell() {
        let s = Sandbox::new(PRW);
        let (md, out) = run(
            &s,
            "review.md",
            "# Title\n\nThe cache is plain and small.\n",
        );
        assert_eq!(md, 0, "{out}");
        let (code, out) = run(&s, "review.json", REVIEW_JSON);
        assert_eq!(code, 0, "{out}");
    }

    #[test]
    fn a_json_value_with_a_mid_sentence_colon_is_flagged_on_its_own_line() {
        let s = Sandbox::new(PRW);
        let text = "{\n  \"verdict\": \"approve\",\n  \"body\": \"The build is slow for one reason: the cache is cold.\"\n}\n";
        let (code, out) = run(&s, "review.json", text);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("review.json:3: unslop 14: "), "{out}");
    }

    #[test]
    fn writing_check_flags_pr_watch_and_ai_tool_mentions_in_outward_files() {
        let s = Sandbox::new(PRW);
        for (text, phrase) in [
            (
                "# Status\n\nApproved this scope on PR Watch before planning.\n",
                "PR Watch",
            ),
            (
                "# Status\n\nSynced via ticket-workflow after rebase.\n",
                "ticket-workflow",
            ),
            (
                "# Status\n\nReviewed by Claude before handover.\n",
                "Claude",
            ),
        ] {
            let (code, out) = run(&s, "JIRA-COMMENT.md", text);
            assert_eq!(code, 1, "{phrase}: {out}");
            assert!(
                out.contains(&format!(
                    "JIRA-COMMENT.md:3: unslop 34: tool or AI self-mention \"{phrase}\""
                )),
                "{phrase}: {out}"
            );
        }
    }
}
