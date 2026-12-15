pub struct HelpLinks;

impl HelpLinks {
    pub const DOCS_URL: &str = "https://github.com/st4s1k/pr-watch/tree/main/docs";

    pub const BUG_REPORT_HOVER: &str =
        "Opens GitHub's bug report form with only the app version and OS filled in";

    #[cfg(target_os = "macos")]
    pub const CURRENT_OS: &str = "macOS";
    #[cfg(target_os = "windows")]
    pub const CURRENT_OS: &str = "Windows";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    pub const CURRENT_OS: &str = "Linux";

    #[cfg(target_os = "macos")]
    pub const CURRENT_BUG_REPORT_URL: &str = concat!(
        "https://github.com/st4s1k/pr-watch/issues/new?template=bug_report.yml&version=",
        env!("CARGO_PKG_VERSION"),
        "&os=macOS"
    );
    #[cfg(target_os = "windows")]
    pub const CURRENT_BUG_REPORT_URL: &str = concat!(
        "https://github.com/st4s1k/pr-watch/issues/new?template=bug_report.yml&version=",
        env!("CARGO_PKG_VERSION"),
        "&os=Windows"
    );
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    pub const CURRENT_BUG_REPORT_URL: &str = concat!(
        "https://github.com/st4s1k/pr-watch/issues/new?template=bug_report.yml&version=",
        env!("CARGO_PKG_VERSION"),
        "&os=Linux"
    );

    pub fn bug_report_url(version: &str, os: &str) -> String {
        format!(
            "https://github.com/st4s1k/pr-watch/issues/new?template=bug_report.yml&version={version}&os={os}"
        )
    }

    pub fn current_bug_report_url() -> String {
        Self::bug_report_url(env!("CARGO_PKG_VERSION"), Self::CURRENT_OS)
    }
}
