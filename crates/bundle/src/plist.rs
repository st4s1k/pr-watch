use crate::{BuildEnv, BuildRequest, BuildVersion, BundleError};
use std::fmt::Write as _;
use std::path::Path;

pub struct InfoPlist;

impl InfoPlist {
    pub fn render(
        template: &str,
        request: &BuildRequest,
        version: &BuildVersion,
        repo_dir: &Path,
        env: &BuildEnv,
    ) -> Result<String, BundleError> {
        let title = Self::escape_xml(&request.title());
        let bundle_id = Self::escape_xml(request.bundle_id());
        let executable = Self::escape_xml(request.executable());
        let short = Self::escape_xml(&version.short);

        let mut rendered = template
            .replace("__NAME__", &title)
            .replace("__ID__", &bundle_id)
            .replace("__EXECUTABLE__", &executable)
            .replace("__SHORT_VERSION__", &short)
            .replace("__VERSION__", &short);

        if request.link.is_some() {
            let Some(pos) = rendered.rfind("</dict>") else {
                return Err(BundleError::Failed(
                    "Info.plist template has no closing </dict>".to_string(),
                ));
            };
            let mut block = String::from("  <key>LSEnvironment</key>\n  <dict>\n");
            let escaped_repo = Self::escape_xml(&repo_dir.display().to_string());
            let _ = writeln!(
                block,
                "    <key>PRW_RELEASE_DIR</key><string>{escaped_repo}</string>"
            );
            if let Some(cfg) = env.custom_config() {
                let escaped_cfg = Self::escape_xml(&cfg.display().to_string());
                let _ = writeln!(
                    block,
                    "    <key>PR_WATCH_CONFIG</key><string>{escaped_cfg}</string>"
                );
            }
            block.push_str("  </dict>\n");
            rendered.insert_str(pos, &block);
        }

        Ok(rendered)
    }

    pub fn escape_xml(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for ch in text.chars() {
            match ch {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                other => out.push(other),
            }
        }
        out
    }
}
