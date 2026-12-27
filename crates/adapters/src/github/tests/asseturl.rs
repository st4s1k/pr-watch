use super::AssetUrl;

fn allowed(host: &str, url: &str) -> bool {
    AssetUrl::check(host, url).is_ok()
}

#[test]
fn an_asset_address_on_a_github_host_over_https_is_allowed() {
    for url in [
        "https://api.github.com/repos/acme/pr-watch/releases/assets/9",
        "https://github.com/acme/pr-watch/releases/download/v1/a.zip",
        "https://objects.githubusercontent.com/a",
    ] {
        assert!(allowed("github.com", url), "{url}");
    }
}

#[test]
fn an_asset_address_on_the_enterprise_host_is_allowed() {
    assert!(allowed(
        "git.example.com",
        "https://git.example.com/api/v3/repos/acme/pr-watch/releases/assets/9"
    ));
}

#[test]
fn an_asset_address_on_another_host_or_over_http_is_refused() {
    for url in [
        "https://evil.example/a",
        "http://api.github.com/repos/acme/pr-watch/releases/assets/9",
        "http://169.254.169.254/latest/meta-data",
        "file:///etc/passwd",
        "https://github.com.evil.example/a",
    ] {
        assert!(!allowed("github.com", url), "{url}");
    }
}

#[test]
fn a_path_on_the_api_host_is_allowed() {
    assert!(allowed(
        "github.com",
        "repos/acme/pr-watch/releases/assets/9"
    ));
}
