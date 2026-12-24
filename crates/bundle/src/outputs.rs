use crate::{BuildRequest, BuildVersion};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolArtifact {
    pub binary: PathBuf,
    pub sha256: PathBuf,
    pub dsym_zip: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outputs {
    pub app: PathBuf,
    pub tools: Vec<ToolArtifact>,
    pub zip: Option<PathBuf>,
    pub zip_sha256: Option<PathBuf>,
    pub dmg: Option<PathBuf>,
    pub dmg_sha256: Option<PathBuf>,
}

impl Outputs {
    pub fn for_request(request: &BuildRequest, version: &BuildVersion, repo_dir: &Path) -> Self {
        if let Some(link) = &request.link {
            return Self {
                app: link.clone(),
                tools: Vec::new(),
                zip: None,
                zip_sha256: None,
                dmg: None,
                dmg_sha256: None,
            };
        }

        let out = request.out_dir(repo_dir);
        let app = out.join(format!("{}.app", request.edition.name()));
        let tools = if request.edition.ships_standalone_tools() {
            ["pr-watch", "ticket-workflow"]
                .into_iter()
                .map(|tool| {
                    let base = format!("{tool}-{}", version.full);
                    ToolArtifact {
                        binary: out.join(&base),
                        sha256: out.join(format!("{base}.sha256")),
                        dsym_zip: out.join(format!("{base}.dSYM.zip")),
                    }
                })
                .collect()
        } else {
            Vec::new()
        };

        let prefix = request.edition.prefix();
        let zip_name = format!("{prefix}-{}.zip", version.full);
        let zip = Some(out.join(&zip_name));
        let zip_sha256 = Some(out.join(format!("{zip_name}.sha256")));

        let (dmg, dmg_sha256) = if request.wants_dmg() {
            let dmg_name = format!("{prefix}-{}.dmg", version.full);
            (
                Some(out.join(&dmg_name)),
                Some(out.join(format!("{dmg_name}.sha256"))),
            )
        } else {
            (None, None)
        };

        Self {
            app,
            tools,
            zip,
            zip_sha256,
            dmg,
            dmg_sha256,
        }
    }

    pub fn checksum_line(hash: &str, file_name: &str) -> String {
        format!("{hash}  {file_name}\n")
    }
}
