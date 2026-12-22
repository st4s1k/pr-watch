use prw_dev::session::probe::Probe;

const ENDED: &str = "Claude Code can't use your Claude subscription, usually because your plan has ended or a payment is past due · Pay or renew at https://claude.ai/settings/billing (if you just paid, try again shortly)";

#[test]
fn a_probe_is_an_answer_a_refusal_or_unclear() {
    assert_eq!(Probe::of(true, "ok\n", ""), Probe::Answered);
    assert_eq!(Probe::of(false, ENDED, ""), Probe::Refused);
    assert_eq!(Probe::of(false, "", ENDED), Probe::Refused);
    for (out, err) in [
        ("", ""),
        ("", "a text nobody knows"),
        ("API Error: 503", ""),
        ("", "getaddrinfo ENOTFOUND api.anthropic.com"),
        ("You've hit your weekly limit · resets 6pm", ""),
        (
            "Failed to authenticate. API Error: 503 Service Unavailable",
            "",
        ),
    ] {
        assert_eq!(Probe::of(false, out, err), Probe::Unclear, "{out} {err}");
    }
    assert_eq!(Probe::of(true, " \n", ""), Probe::Unclear, "no words");
}
