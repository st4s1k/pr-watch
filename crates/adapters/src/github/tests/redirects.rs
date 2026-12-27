use reqwest::Url;

use super::Redirects;

fn trusted(url: &str, origin: Option<&str>) -> bool {
    Redirects::trusted(&Url::parse(url).expect("a url"), origin)
}

#[test]
fn a_redirect_to_a_github_host_over_https_is_followed() {
    for url in [
        "https://github.com/acme/pr-watch/releases/download/v1/a.zip",
        "https://api.github.com/repos/acme/pr-watch/releases/assets/9",
        "https://objects.githubusercontent.com/a",
        "https://release-assets.githubusercontent.com/a",
    ] {
        assert!(trusted(url, Some("api.github.com")), "{url}");
    }
}

#[test]
fn a_redirect_to_the_enterprise_host_it_began_on_is_followed() {
    assert!(trusted(
        "https://git.example.com/a",
        Some("git.example.com")
    ));
}

#[test]
fn a_redirect_to_another_host_or_over_plain_http_is_refused() {
    for url in [
        "https://evil.example/a",
        "https://github.com.evil.example/a",
        "https://notgithub.com/a",
        "https://evilgithubusercontent.com/a",
        "http://github.com/a",
        "http://169.254.169.254/latest",
    ] {
        assert!(!trusted(url, Some("api.github.com")), "{url}");
    }
}
