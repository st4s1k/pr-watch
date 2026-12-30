use crate::{BuildRequest, BuildVersion};
use prw_types::System;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolArtifact {
    pub binary: PathBuf,
    pub sha256: PathBuf,
    pub dsym_zip: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outputs {
    pub app: Option<PathBuf>,
    pub stage_name: String,
    pub tools: Vec<ToolArtifact>,
    pub archive: Option<PathBuf>,
    pub archive_sha256: Option<PathBuf>,
    pub dmg: Option<PathBuf>,
    pub dmg_sha256: Option<PathBuf>,
}

impl Outputs {
    pub fn for_request(request: &BuildRequest, version: &BuildVersion, repo_dir: &Path) -> Self {
        if let Some(link) = &request.link {
            return Self {
                app: Some(link.clone()),
                stage_name: format!("{}.app", request.title()),
                tools: Vec::new(),
                archive: None,
                archive_sha256: None,
                dmg: None,
                dmg_sha256: None,
            };
        }

        let out = request.out_dir(repo_dir);
        let prefix = request.edition.prefix();
        match request.system {
            System::Mac => {
                let stage_name = format!("{}.app", request.edition.name());
                let app = Some(out.join(&stage_name));
                let tools = if request.edition.ships_standalone_tools() {
                    ["pr-watch", "ticket-workflow"]
                        .into_iter()
                        .map(|tool| {
                            let base = format!("{tool}-{}", version.full);
                            ToolArtifact {
                                binary: out.join(&base),
                                sha256: out.join(format!("{base}.sha256")),
                                dsym_zip: Some(out.join(format!("{base}.dSYM.zip"))),
                            }
                        })
                        .collect()
                } else {
                    Vec::new()
                };

                let zip_name = format!("{prefix}-{}.zip", version.full);
                let archive = Some(out.join(&zip_name));
                let archive_sha256 = Some(out.join(format!("{zip_name}.sha256")));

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
                    stage_name,
                    tools,
                    archive,
                    archive_sha256,
                    dmg,
                    dmg_sha256,
                }
            }
            System::Linux | System::Windows => {
                let arch = request.primary_arch_name();
                let (os_tag, ext, tool_ext) = match request.system {
                    System::Linux => ("linux", "tar.gz", ""),
                    System::Windows => ("windows", "zip", ".exe"),
                    System::Mac => unreachable!(),
                };
                let stage_name = format!("{prefix}-{}-{os_tag}-{arch}", version.full);
                let archive_name = format!("{stage_name}.{ext}");
                let tools = if request.edition.ships_standalone_tools() {
                    ["pr-watch", "ticket-workflow"]
                        .into_iter()
                        .map(|tool| {
                            let base = format!("{tool}-{}-{os_tag}-{arch}{tool_ext}", version.full);
                            ToolArtifact {
                                binary: out.join(&base),
                                sha256: out.join(format!("{base}.sha256")),
                                dsym_zip: None,
                            }
                        })
                        .collect()
                } else {
                    Vec::new()
                };

                Self {
                    app: None,
                    stage_name,
                    tools,
                    archive: Some(out.join(&archive_name)),
                    archive_sha256: Some(out.join(format!("{archive_name}.sha256"))),
                    dmg: None,
                    dmg_sha256: None,
                }
            }
        }
    }

    pub fn checksum_line(hash: &str, file_name: &str) -> String {
        format!("{hash}  {file_name}\n")
    }
}
