use crate::tools::remove_if_exists;
use crate::{
    BuildEnv, BuildRequest, BuildVersion, BundleError, BundleTools, CargoPlan, InfoPlist, Outputs,
};
use prw_types::hostpath::HostPath;
use prw_types::safefile::SafeFile;
use prw_types::System;
use sha2::{Digest as _, Sha256};
use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static WORK_COUNTER: AtomicUsize = AtomicUsize::new(0);

const BUNDLE_BINARIES: [&str; 4] = [
    "pr-watch-app",
    "pr-watch",
    "ticket-workflow",
    "pr-watch-session",
];
const TOOL_BINARIES: [&str; 3] = ["pr-watch", "ticket-workflow", "pr-watch-session"];
const STANDALONE_TOOLS: [&str; 2] = ["pr-watch", "ticket-workflow"];

pub struct Upstream;

impl Upstream {
    pub fn parse_remote(url: &str) -> Option<String> {
        let trimmed = url.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('/')
            || HostPath::is_whole(System::current(), trimmed)
            || HostPath::from_file_uri(System::current(), trimmed).is_some()
        {
            return None;
        }
        let without_scheme = trimmed
            .strip_prefix("https://")
            .or_else(|| trimmed.strip_prefix("http://"))
            .or_else(|| trimmed.strip_prefix("ssh://"))
            .unwrap_or(trimmed);
        let without_user = without_scheme
            .strip_prefix("git@")
            .unwrap_or(without_scheme);
        let (host, rest) = if let Some((h, r)) = without_user.split_once('/') {
            if let Some((colon_h, colon_r)) = h.split_once(':') {
                if colon_r.is_empty() {
                    (h, r.to_string())
                } else {
                    (colon_h, format!("{colon_r}/{r}"))
                }
            } else {
                (h, r.to_string())
            }
        } else {
            return None;
        };
        let host = host.split(':').next().unwrap_or(host);
        let slug = rest.strip_suffix(".git").unwrap_or(&rest);
        let slug = slug.trim_matches('/');
        let mut parts = slug.split('/');
        let owner = parts.next().filter(|s| !s.is_empty())?;
        let repo = parts.next().filter(|s| !s.is_empty())?;
        if parts.next().is_some() || host.is_empty() {
            return None;
        }
        Some(format!("{host}/{owner}/{repo}"))
    }
}

struct WorkDir {
    path: PathBuf,
}

impl WorkDir {
    fn create_in(base: &Path) -> Result<Self, BundleError> {
        let pid = std::process::id();
        for _ in 0..64 {
            let n = WORK_COUNTER.fetch_add(1, Ordering::SeqCst);
            let candidate = base.join(format!("pr-watch-app.{pid}-{n}"));
            match fs::create_dir(&candidate) {
                Ok(()) => return Ok(Self { path: candidate }),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(err) => {
                    return Err(BundleError::Failed(format!(
                        "create {}: {err}",
                        candidate.display()
                    )));
                }
            }
        }
        Err(BundleError::Failed(
            "could not create a temporary build folder".to_string(),
        ))
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.path) {
            if err.kind() != std::io::ErrorKind::NotFound {
                eprintln!("warning: remove {}: {err}", self.path.display());
            }
        }
    }
}

pub struct Bundler<T> {
    tools: T,
}

impl<T: BundleTools> Bundler<T> {
    pub fn new(tools: T) -> Self {
        Self { tools }
    }

    pub fn into_tools(self) -> T {
        self.tools
    }

    fn remove_if_exists(path: &Path) -> Result<(), BundleError> {
        remove_if_exists(path)
    }

    fn copy_file(src: &Path, dst: &Path) -> Result<(), BundleError> {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|err| {
                BundleError::Failed(format!("create {}: {err}", parent.display()))
            })?;
        }
        fs::copy(src, dst).map_err(|err| {
            BundleError::Failed(format!(
                "copy {} to {}: {err}",
                src.display(),
                dst.display()
            ))
        })?;
        Ok(())
    }

    fn install_executable(&mut self, src: &Path, dst: &Path) -> Result<(), BundleError> {
        Self::copy_file(src, dst)?;
        self.tools.set_executable(dst)
    }

    fn sha256_file(path: &Path) -> Result<String, BundleError> {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut file = File::open(path)
            .map_err(|err| BundleError::Failed(format!("read {}: {err}", path.display())))?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = file
                .read(&mut buf)
                .map_err(|err| BundleError::Failed(format!("read {}: {err}", path.display())))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let digest = hasher.finalize();
        let mut hex = String::with_capacity(64);
        for byte in digest {
            hex.push(HEX[(byte >> 4) as usize] as char);
            hex.push(HEX[(byte & 0x0f) as usize] as char);
        }
        Ok(hex)
    }

    fn write_checksum(file_path: &Path, sha_path: &Path) -> Result<String, BundleError> {
        let hash = Self::sha256_file(file_path)?;
        let file_name = file_path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                BundleError::Failed(format!("invalid file name: {}", file_path.display()))
            })?;
        let line = Outputs::checksum_line(&hash, file_name);
        SafeFile::write(sha_path, line.as_bytes())
            .map_err(|err| BundleError::Failed(format!("write {}: {err}", sha_path.display())))?;
        Ok(hash)
    }

    fn join_binaries(
        &mut self,
        request: &BuildRequest,
        target_dir: &Path,
        work: &Path,
    ) -> Result<(), BundleError> {
        let archs = request.resolved_archs()?;
        for name in BUNDLE_BINARIES {
            let mut built = Vec::with_capacity(archs.len());
            for arch in &archs {
                let release_dir = target_dir.join(arch.triple()).join("release");
                built.push(release_dir.join(name));
                if request.edition.ships_standalone_tools() && STANDALONE_TOOLS.contains(&name) {
                    let dsym_src = release_dir.join(format!("{name}.dSYM"));
                    if dsym_src.is_dir() {
                        let dsym_parent = work.join(format!("dSYM-{name}")).join(arch.name());
                        fs::create_dir_all(&dsym_parent).map_err(|err| {
                            BundleError::Failed(format!("create {}: {err}", dsym_parent.display()))
                        })?;
                        let dsym_dst = dsym_parent.join(format!("{name}.dSYM"));
                        self.tools.ditto(&dsym_src, &dsym_dst)?;
                        let relocations = dsym_dst.join("Contents/Resources/Relocations");
                        Self::remove_if_exists(&relocations)?;
                    }
                }
            }
            let dest = work.join(name);
            if built.len() == 1 {
                Self::copy_file(&built[0], &dest)?;
            } else {
                self.tools.lipo(&built, &dest)?;
            }
            self.tools.strip_debug(&dest)?;
        }
        Ok(())
    }

    fn populate_shared_files(
        &mut self,
        repo_dir: &Path,
        env: &BuildEnv,
        version: &BuildVersion,
        dest: &Path,
    ) -> Result<(), BundleError> {
        let files = self.tools.release_files(repo_dir)?;
        for rel in files.paths() {
            Self::copy_file(&repo_dir.join(rel), &dest.join(rel))?;
        }
        SafeFile::write(
            &dest.join("VERSION"),
            format!("{}\n", version.full).as_bytes(),
        )
        .map_err(|err| BundleError::Failed(format!("write VERSION: {err}")))?;

        let upstream = env
            .pr_watch_upstream
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.tools
                    .origin_url(repo_dir)
                    .and_then(|url| Upstream::parse_remote(&url))
            });
        if let Some(upstream) = upstream {
            SafeFile::write(&dest.join("UPSTREAM"), format!("{upstream}\n").as_bytes())
                .map_err(|err| BundleError::Failed(format!("write UPSTREAM: {err}")))?;
        } else {
            self.tools.say(
                "no GitHub origin remote: this app cannot look for updates (set PR_WATCH_UPSTREAM=host/owner/repo)",
            );
        }
        Ok(())
    }

    fn populate_resources(
        &mut self,
        repo_dir: &Path,
        env: &BuildEnv,
        version: &BuildVersion,
        work: &Path,
        app: &Path,
    ) -> Result<(), BundleError> {
        let res = app.join("Contents/Resources/pr-watch");
        let res_bin = res.join("bin");
        fs::create_dir_all(&res_bin)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", res_bin.display())))?;

        self.populate_shared_files(repo_dir, env, version, &res)?;
        for tool in TOOL_BINARIES {
            self.install_executable(&work.join(tool), &res_bin.join(tool))?;
        }
        self.tools
            .symlink(Path::new("ticket-workflow"), &res_bin.join("prw"))?;
        Ok(())
    }

    fn populate_link_bins(&mut self, repo_dir: &Path, work: &Path) -> Result<(), BundleError> {
        let repo_bin = repo_dir.join("bin");
        fs::create_dir_all(&repo_bin)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", repo_bin.display())))?;
        for tool in TOOL_BINARIES {
            self.install_executable(&work.join(tool), &repo_bin.join(tool))?;
        }
        self.tools
            .symlink(Path::new("ticket-workflow"), &repo_bin.join("prw"))
    }

    fn swap_linked_app(&mut self, link: &Path, title: &str, app: &Path) -> Result<(), BundleError> {
        let parent = link.parent().unwrap_or_else(|| Path::new("."));
        let stage = parent.join(format!(".{title}.new.app"));
        let old = parent.join(format!(".{title}.old.app"));
        fs::create_dir_all(parent)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", parent.display())))?;
        Self::remove_if_exists(&stage)?;
        Self::remove_if_exists(&old)?;
        self.tools.ditto(app, &stage)?;
        match fs::symlink_metadata(link) {
            Ok(_) => {
                fs::rename(link, &old).map_err(|err| {
                    BundleError::Failed(format!("move {}: {err}", link.display()))
                })?;
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(BundleError::Failed(format!(
                    "stat {}: {err}",
                    link.display()
                )));
            }
        }
        fs::rename(&stage, link)
            .map_err(|err| BundleError::Failed(format!("move {}: {err}", stage.display())))?;
        Self::remove_if_exists(&old)?;
        self.tools.say(&format!("app: {}", link.display()));
        Ok(())
    }

    fn write_release_outputs(
        &mut self,
        request: &BuildRequest,
        repo_dir: &Path,
        version: &BuildVersion,
        work: &Path,
        app: &Path,
    ) -> Result<Option<String>, BundleError> {
        let outputs = Outputs::for_request(request, version, repo_dir);
        let Some(app_out) = outputs.app.as_deref() else {
            return Ok(None);
        };
        let out = request.out_dir(repo_dir);
        fs::create_dir_all(&out)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", out.display())))?;
        Self::remove_if_exists(app_out)?;
        self.tools.ditto(app, app_out)?;

        let archs_text = request
            .resolved_archs()?
            .into_iter()
            .map(crate::Arch::name)
            .collect::<Vec<_>>()
            .join(" ");
        self.tools.say(&format!(
            "app: {} ({}, {})",
            app_out.display(),
            version.full,
            archs_text
        ));

        if request.edition.ships_standalone_tools() {
            for (tool, artifact) in STANDALONE_TOOLS.into_iter().zip(&outputs.tools) {
                Self::remove_if_exists(&artifact.binary)?;
                Self::remove_if_exists(&artifact.sha256)?;
                if let Some(dsym_zip) = artifact.dsym_zip.as_deref() {
                    Self::remove_if_exists(dsym_zip)?;
                }
                let src_bin = app_out.join("Contents/Resources/pr-watch/bin").join(tool);
                self.install_executable(&src_bin, &artifact.binary)?;
                Self::write_checksum(&artifact.binary, &artifact.sha256)?;
                self.tools
                    .say(&format!("{tool}: {}", artifact.binary.display()));
                let dsym_dir = work.join(format!("dSYM-{tool}"));
                if let Some(dsym_zip) = artifact.dsym_zip.as_deref() {
                    if dsym_dir.is_dir() {
                        self.tools.ditto_zip(&dsym_dir, dsym_zip, false)?;
                        self.tools.say(&format!("symbols: {}", dsym_zip.display()));
                    }
                }
            }
        }

        let Some(zip_path) = outputs.archive.as_deref() else {
            return Ok(None);
        };
        let Some(zip_sha) = outputs.archive_sha256.as_deref() else {
            return Ok(None);
        };
        Self::remove_if_exists(zip_path)?;
        Self::remove_if_exists(zip_sha)?;
        self.tools.ditto_zip(app_out, zip_path, true)?;
        Self::write_checksum(zip_path, zip_sha)?;
        self.tools.say(&format!("zip: {}", zip_path.display()));

        if !request.wants_dmg() {
            return Ok(None);
        }
        let Some(dmg_path) = outputs.dmg.as_deref() else {
            return Ok(None);
        };
        let Some(dmg_sha) = outputs.dmg_sha256.as_deref() else {
            return Ok(None);
        };
        self.write_dmg(request, work, app, dmg_path, dmg_sha)
            .map(Some)
    }

    fn write_dmg(
        &mut self,
        request: &BuildRequest,
        work: &Path,
        app: &Path,
        dmg_path: &Path,
        dmg_sha: &Path,
    ) -> Result<String, BundleError> {
        let dmg_stage = work.join("dmg");
        fs::create_dir_all(&dmg_stage)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", dmg_stage.display())))?;
        self.tools.ditto(
            app,
            &dmg_stage.join(format!("{}.app", request.edition.name())),
        )?;
        self.tools
            .symlink(Path::new("/Applications"), &dmg_stage.join("Applications"))?;
        Self::remove_if_exists(dmg_path)?;
        Self::remove_if_exists(dmg_sha)?;
        self.tools
            .hdiutil_create(request.edition.name(), &dmg_stage, dmg_path)?;
        if self.tools.hdiutil_verify(dmg_path).is_err() {
            let base = "the DMG is broken (hdiutil verify, the lines above): no app could open it";
            return match Self::remove_if_exists(dmg_path) {
                Ok(()) => Err(BundleError::Failed(base.to_string())),
                Err(rm_err) => Err(BundleError::Failed(format!(
                    "{base}; also failed to {rm_err}"
                ))),
            };
        }
        let dmg_hash = Self::write_checksum(dmg_path, dmg_sha)?;
        self.tools.say(&format!("dmg: {}", dmg_path.display()));
        Ok(dmg_hash)
    }

    fn run_macos(
        &mut self,
        request: &BuildRequest,
        repo_dir: &Path,
        env: &BuildEnv,
        version: &BuildVersion,
    ) -> Result<Option<String>, BundleError> {
        self.tools.ensure_macos()?;

        let linked = request.link.is_some();
        let work = WorkDir::create_in(&self.tools.temp_dir())?;
        let title = request.title();
        let app_dir_name = format!("{title}.app");
        let app = work.path().join(&app_dir_name);
        fs::create_dir_all(app.join("Contents/MacOS"))
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", app.display())))?;
        fs::create_dir_all(app.join("Contents/Resources"))
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", app.display())))?;

        let target_dir = env.target_dir(repo_dir);
        self.join_binaries(request, &target_dir, work.path())?;

        self.install_executable(
            &work.path().join("pr-watch-app"),
            &app.join("Contents/MacOS").join(request.executable()),
        )?;

        let template_path = repo_dir.join("crates/window/assets/Info.plist.template");
        let template = fs::read_to_string(&template_path).map_err(|err| {
            BundleError::Failed(format!("read {}: {err}", template_path.display()))
        })?;
        let rendered = InfoPlist::render(&template, request, version, repo_dir, env)?;
        let plist_path = app.join("Contents/Info.plist");
        SafeFile::write(&plist_path, rendered.as_bytes())
            .map_err(|err| BundleError::Failed(format!("write {}: {err}", plist_path.display())))?;
        self.tools.plutil_lint(&plist_path)?;

        self.tools.draw_icon(
            &work.path().join("pr-watch-app"),
            &app.join("Contents/Resources/AppIcon.icns"),
        )?;

        if linked {
            self.populate_link_bins(repo_dir, work.path())?;
        } else {
            self.populate_resources(repo_dir, env, version, work.path(), &app)?;
            let checker = self.tools.leak_check();
            if let Some(hit) = checker.scan(work.path(), &app_dir_name)? {
                return Err(BundleError::Failed(hit.message()));
            }
        }

        let bin_dir = if linked {
            repo_dir.join("bin")
        } else {
            app.join("Contents/Resources/pr-watch/bin")
        };
        let sign_bins: Vec<PathBuf> = TOOL_BINARIES.into_iter().map(|b| bin_dir.join(b)).collect();
        self.tools.codesign_adhoc(&sign_bins)?;
        self.tools.codesign_adhoc(std::slice::from_ref(&app))?;
        self.tools.codesign_verify(&app)?;

        if let Some(link) = &request.link {
            self.swap_linked_app(link, &title, &app)?;
            return Ok(None);
        }

        self.write_release_outputs(request, repo_dir, version, work.path(), &app)
    }

    fn run_portable(
        &mut self,
        request: &BuildRequest,
        repo_dir: &Path,
        env: &BuildEnv,
        version: &BuildVersion,
    ) -> Result<Option<String>, BundleError> {
        let archs = request.resolved_archs()?;
        let arch = *archs
            .first()
            .ok_or_else(|| BundleError::Usage("--arch needs arm64 or x86_64".to_string()))?;
        let outputs = Outputs::for_request(request, version, repo_dir);
        let work = WorkDir::create_in(&self.tools.temp_dir())?;
        let stage = work.path().join(&outputs.stage_name);
        let stage_bin = stage.join("bin");
        fs::create_dir_all(&stage_bin)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", stage_bin.display())))?;

        let release_dir = env
            .target_dir(repo_dir)
            .join(arch.triple_for(request.system))
            .join("release");
        let app_bin = request.binary_name("pr-watch-app");
        self.install_executable(&release_dir.join(&app_bin), &stage.join(&app_bin))?;
        for tool in TOOL_BINARIES {
            let file_name = request.binary_name(tool);
            self.install_executable(&release_dir.join(&file_name), &stage_bin.join(&file_name))?;
        }
        self.populate_shared_files(repo_dir, env, version, &stage)?;

        let checker = self.tools.leak_check();
        if let Some(hit) = checker.scan(work.path(), &outputs.stage_name)? {
            return Err(BundleError::Failed(hit.message()));
        }

        let out = request.out_dir(repo_dir);
        fs::create_dir_all(&out)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", out.display())))?;

        let Some(archive_path) = outputs.archive.as_deref() else {
            return Ok(None);
        };
        let Some(archive_sha) = outputs.archive_sha256.as_deref() else {
            return Ok(None);
        };
        Self::remove_if_exists(archive_path)?;
        Self::remove_if_exists(archive_sha)?;
        match request.system {
            System::Linux => self
                .tools
                .pack_tar_gz(&stage, &outputs.stage_name, archive_path)?,
            System::Windows => self
                .tools
                .pack_zip(&stage, &outputs.stage_name, archive_path)?,
            System::Mac => unreachable!(),
        }
        let archive_hash = Self::write_checksum(archive_path, archive_sha)?;
        self.tools
            .say(&format!("archive: {}", archive_path.display()));

        if request.edition.ships_standalone_tools() {
            for (tool, artifact) in STANDALONE_TOOLS.into_iter().zip(&outputs.tools) {
                Self::remove_if_exists(&artifact.binary)?;
                Self::remove_if_exists(&artifact.sha256)?;
                let src_bin = stage_bin.join(request.binary_name(tool));
                self.install_executable(&src_bin, &artifact.binary)?;
                Self::write_checksum(&artifact.binary, &artifact.sha256)?;
                self.tools
                    .say(&format!("{tool}: {}", artifact.binary.display()));
            }
        }

        Ok(Some(archive_hash))
    }

    pub fn run(
        &mut self,
        request: &BuildRequest,
        repo_dir: &Path,
        env: &BuildEnv,
    ) -> Result<Option<String>, BundleError> {
        let linked = request.link.is_some();
        let version = self
            .tools
            .resolve_version(request.version.as_deref(), repo_dir);
        let built_for = self.tools.built_for(repo_dir, linked);
        let plan = CargoPlan::for_request(request, repo_dir, env, &built_for)?;

        let cargo = self.tools.find_cargo(env)?;
        for call in &plan.calls {
            self.tools.run_cargo(&cargo, call)?;
        }
        if request.compile_only {
            return Ok(None);
        }

        match request.system {
            System::Mac => self.run_macos(request, repo_dir, env, &version),
            System::Linux | System::Windows => self.run_portable(request, repo_dir, env, &version),
        }
    }
}
