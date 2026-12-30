use egui::{Context, OutputCommand};
use prw_ui::weburl::WebUrl;

fn opened_urls(ctx: &Context) -> Vec<String> {
    ctx.output(|out| {
        out.commands
            .iter()
            .filter_map(|command| match command {
                OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                _ => None,
            })
            .collect()
    })
}

#[test]
fn web_url_allows_only_http_and_https_schemes() {
    for allowed in [
        "https://github.com/org/repo",
        "http://localhost:8080/check",
        "HTTPS://EXAMPLE.COM/path",
        "HTTP://example.com",
    ] {
        assert!(WebUrl::is_allowed(allowed), "{allowed}");
        let ctx = Context::default();
        assert!(WebUrl::open(&ctx, allowed), "{allowed}");
        assert_eq!(opened_urls(&ctx), [allowed], "{allowed}");
    }

    for rejected in [
        "",
        "https://",
        "http://",
        "file:///Applications/Test.app",
        "FILE:///Applications/Test.app",
        "file:/Applications/Test.app",
        "smb://host/share",
        "applescript://com.apple.scripteditor",
        "javascript:alert(1)",
        "data:text/html,hello",
    ] {
        assert!(!WebUrl::is_allowed(rejected), "{rejected}");
        let ctx = Context::default();
        assert!(!WebUrl::open(&ctx, rejected), "{rejected}");
        assert_eq!(opened_urls(&ctx), Vec::<String>::new(), "{rejected}");
    }
}
