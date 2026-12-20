use prw_dev::quotes::Quotes;
use prw_dev::toolsland::notes::Notes;

#[test]
fn all_maintainer_quote_forms_are_flagged_at_their_exact_lines() {
    let text = "\
---
name: sample
date: 2026-01-02
---

The maintainer, 2026-01-02, 16:14: \"always build cleanly\".

A note (the maintainer, 2026-01-02: \"keep it simple\").

Why: the maintainer (2026-01-02): \"users wait too long\".

On 2026-01-02 the maintainer asked \"can this run faster?\"
And the maintainer said: \"yes, keep it small\".
Also the maintainer picked \"option two\".

\"Every step stays reversible\" (the maintainer, 2026-01-02).

We discussed the layout with the maintainer. They said: \"put the toggle on top\".

Curly form: the maintainer said \u{201c}curly quotes count too\u{201d}.

Wrapped across two lines: the maintainer (2026-01-02):
\"split across lines\".

Multi-quote: the maintainer (2026-01-02): \"first part\", \"second part\", and \"third part\".

Then (2026-01-03): \"follow-up quote\" in the maintainer paragraph.

Comma forms: the maintainer, 2026-01-02, \"comma form\", and the maintainer, \"bare comma form\".
";
    assert_eq!(
        Quotes::hits(text),
        vec![6, 8, 10, 12, 13, 14, 16, 18, 20, 23, 25, 27, 29]
    );
}

#[test]
fn non_quotes_titles_screen_text_code_and_decision_itself_pass() {
    let text = "\
---
name: non-quotes
date: 2026-01-02
---

# Non-quotes and DECISIONS \"Keep the board small\"

The maintainer asked for it on 2026-01-02.

On the board the maintainer reads \"Blocked\" and clicks \"Retry\".

Follows DECISIONS \"Keep the board small\" and see \"Order matters\".

Confirmation line: \"dev chat pick, maintainer away\".

We told the maintainer \"the build takes five minutes\".

Maintainer points at a reference (repo, widget): read its code (2026-01-02 changed to \"by nesting\").

Maintainer's reserve = share of the week left, set on the board (\"kept for your own work\").

Inline code `the maintainer said \"ignore me\"` is ignored.

```markdown
The maintainer (2026-01-02): \"inside fenced code\".
```

~~~text
\"also inside tilde fence\" (the maintainer, 2026-01-02).
~~~
";
    assert!(Quotes::hits(text).is_empty(), "{:?}", Quotes::hits(text));

    let decision = include_str!("../../../decisions/no-file-in-the-repo-quotes-the-maintainer.md");
    assert!(
        Quotes::hits(decision).is_empty(),
        "{:?}",
        Quotes::hits(decision)
    );
}

#[test]
fn notes_strip_meta_drops_only_frontmatter_session_and_modified_lines() {
    let input = "---\nname: rule\noriginSessionId: abc-123\ndescription: keep this\nmodified: 2026-12-17T00:00:00Z\n---\n\nBody mentions originSessionId: and modified: here.\n";
    let want = "---\nname: rule\ndescription: keep this\n---\n\nBody mentions originSessionId: and modified: here.\n";
    assert_eq!(Notes::strip_meta(input), want);

    let crlf = "---\r\noriginSessionId: x\r\nname: y\r\nmodified: z\r\n---\r\n\r\nBody\r\n";
    assert_eq!(
        Notes::strip_meta(crlf),
        "---\r\nname: y\r\n---\r\n\r\nBody\r\n"
    );

    let plain = "No frontmatter here.\noriginSessionId: kept\nmodified: kept\n";
    assert_eq!(Notes::strip_meta(plain), plain);
}

#[test]
fn extended_maintainer_and_pronoun_quote_forms_are_flagged() {
    let text = "\
Why: the maintainer (2026-01-02), on the panel edge: \"labels clip on narrow panes\".

The maintainer, 2026-01-03, on [sample-1], \"retry needs a clear reason\".

Why: the maintainer, after v1.2.0: \"one switch is enough\".

Why: the maintainer, on the new box, \"keep the header inside\".

Why: the maintainer (2026-01-04), after a session asked \"should I notify?\" in a hidden pane: \"keep alerts visible\", then \"ok\".

The chat sets urgent on the maintainer's word: \"urgent is allowed when needed\".

Then (2026-01-05, the maintainer's \"like the index\"): files split by month.

The maintainer reviewed the blocker. He said \"not a merge stop\". His words: \"warn once instead\", then \"yes\".

The maintainer asked the build session \"why not reuse the same branch?\".

Why: the maintainer, 2026-01-06, picked option B to halve the buttons and said \"looks good\" on every mockup.

The maintainer approved the two mockups (`a.png` and `b.png`) with \"go\".
";
    assert_eq!(
        Quotes::hits(text),
        vec![1, 3, 5, 7, 9, 11, 13, 15, 17, 19, 21]
    );
}

#[test]
fn bare_comma_and_prose_around_maintainer_do_not_false_flag() {
    let text = "\
For the maintainer, \"Blocked\" means wait.

To the maintainer, \"Blocked\" means wait.

Once checked by the maintainer, \"Blocked\" clears.

The maintainer noted the layout. Then (2026-11-23), \"Clear\" stays on the bar.

The maintainer approved mockups/a.png on 2026-01-02 with a waiting \"now\".

On 2026-01-02, the maintainer agreed that the \"Close\" button read like closing the PR.

The maintainer approved showing \"Waits for you\" in amber.

The maintainer said yes to \"Plan once, parts reuse\" on 2026-01-02.

The title has its own line, two at most, then \"…\". The maintainer picked row 3 on 2026-01-02.

The comment says \"Rebased on main.\", then \"Diff is unchanged.\" The maintainer approved it on 2026-01-02.
";
    assert!(Quotes::hits(text).is_empty(), "{:?}", Quotes::hits(text));
}

#[test]
fn multi_backtick_code_span_does_not_mask_following_quote() {
    let text = "\
Use tables and ```` ```sql ```` code blocks cleanly.
On 2026-01-02, the maintainer: \"run the test suite\".
";
    assert_eq!(Quotes::hits(text), vec![2]);
}

#[test]
fn maintainer_to_and_on_context_forms_are_flagged() {
    let text = "\
Then (2026-01-02), the maintainer to that session: \"only before the check\".

Why, the maintainer on caching, 2026-01-02: \"do not cache errors\".

Built with no maintainer to ask, reading \"missing\".

Tested by the maintainer on 2026-01-02: \"ready\".
";
    assert_eq!(Quotes::hits(text), vec![1, 3]);
}

#[test]
fn trailing_emphasis_after_sentence_end_does_not_hide_maintainer_quote() {
    let text = "\
Queue item: **Use actions instead of steps.** The maintainer, on the status table: \"what does steps mean here?\".

_Done._ The maintainer, on retries: \"keep one retry\".

Approved by **the maintainer** on 2026-01-02: \"ready\".
";
    assert_eq!(Quotes::hits(text), vec![1, 3]);
}
