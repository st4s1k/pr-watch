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
";
    assert_eq!(
        Quotes::hits(text),
        vec![6, 8, 10, 12, 13, 14, 16, 18, 20, 23, 25, 27]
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
