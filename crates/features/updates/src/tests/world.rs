use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use prw_core::git::{Files, MockGit};
use prw_core::here::Here;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::releasefeed::MockReleaseFeed;
use prw_core::HostError;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::appswap::AppSwap;
use crate::releases::Edition;

pub(crate) const INSIDE: &str = "Contents/Resources/pr-watch";
pub(crate) const NEWEST: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

pub(crate) const LIST_UNREAD: &str =
    "no newer release known: GitHub's release list could not be read (GitHub is not configured)";

pub(crate) struct World {
    pub folder: PathBuf,
    pub state_dir: StateDir,
    pub git: MockGit,
    pub feed: MockReleaseFeed,
    pub programs: MockPrograms,
    pub notifier: MockNotifier,
}

impl World {
    pub fn new(name: &str) -> World {
        let folder =
            std::env::temp_dir().join(format!("prw-updates-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("state")).expect("a state folder");
        std::env::set_var("HOME", folder.join("home"));
        World {
            state_dir: StateDir::new(folder.join("state")),
            folder,
            git: MockGit::new(),
            feed: MockReleaseFeed::new(),
            programs: MockPrograms::new(),
            notifier: MockNotifier::new(),
        }
    }

    pub fn config(&self, text: &str) {
        fs::write(self.state_dir.config(), text).expect("a config");
    }

    pub fn checkout(&self) -> Here {
        let dir = self.folder.join("copy");
        fs::create_dir_all(&dir).expect("a checkout");
        Here { dir, app: None }
    }

    pub fn app(&self, upstream: &str) -> Here {
        let app = self.folder.join("Apps/PR Watch.app");
        let dir = app.join(INSIDE);
        fs::create_dir_all(&dir).expect("an app");
        fs::write(dir.join("VERSION"), "v1.0.0").expect("a version");
        fs::write(dir.join("UPSTREAM"), upstream).expect("an upstream");
        Here {
            dir,
            app: Some(app),
        }
    }

    pub fn linux_app(&self, upstream: &str) -> Here {
        let prefix = Edition::for_app(None).prefix();
        let app = self
            .folder
            .join(format!("Apps/{prefix}-v1.0.0-linux-x86_64"));
        fs::create_dir_all(app.join("bin")).expect("a linux app");
        fs::write(app.join("pr-watch-app"), b"old-app").expect("app bin");
        fs::write(app.join("bin/pr-watch"), b"old-prw").expect("prw bin");
        fs::write(app.join("VERSION"), "v1.0.0").expect("a version");
        fs::write(app.join("UPSTREAM"), upstream).expect("an upstream");
        Here {
            dir: app.clone(),
            app: Some(app),
        }
    }

    pub fn windows_app(&self, upstream: &str) -> Here {
        let prefix = Edition::for_app(None).prefix();
        let app = self
            .folder
            .join(format!("Apps/{prefix}-v1.0.0-windows-x86_64"));
        fs::create_dir_all(app.join("bin")).expect("a windows app");
        fs::write(app.join("pr-watch-app.exe"), b"old-app").expect("app exe");
        fs::write(app.join("bin/pr-watch.exe"), b"old-prw").expect("prw exe");
        fs::write(app.join("VERSION"), "v1.0.0").expect("a version");
        fs::write(app.join("UPSTREAM"), upstream).expect("an upstream");
        Here {
            dir: app.clone(),
            app: Some(app),
        }
    }

    pub fn tracks_main(&mut self) {
        self.git
            .expect_expanded_url()
            .returning(|_| Some("https://github.com/acme/pr-watch.git".into()));
        self.git
            .expect_remotes()
            .returning(|_| Ok(vec!["origin".into()]));
        self.git
            .expect_upstream_branch()
            .returning(|_| Ok("origin/main".into()));
        self.git.expect_head_remote().returning(|_| None);
    }

    pub fn one_release_behind(&mut self, changed: &'static [&'static str]) {
        self.tracks_main();
        self.feed
            .expect_list()
            .returning(|_, _| Err(HostError::NoProgram));
        self.git.expect_fetch_from().returning(|_, _, _| Ok(()));
        self.git
            .expect_newest_tag()
            .returning(|_| Some("v1.0.0".into()));
        self.git
            .expect_tags_merged()
            .returning(|_, _| Ok(vec!["v1.0.0".into(), "v1.1.0".into()]));
        self.git
            .expect_resolve()
            .returning(|_, _| NEWEST.parse().ok());
        self.git
            .expect_head()
            .returning(|_| Ok("aaaaaaa".parse().unwrap()));
        self.git
            .expect_files()
            .withf(|_, which| *which == Files::Tracked)
            .returning(|_, _| Ok(changed.iter().map(ToString::to_string).collect()));
        self.git
            .expect_count()
            .returning(|_, from, _| Ok(u32::from(from == "HEAD")));
        self.git
            .expect_titles()
            .returning(|_, _, _, _| Ok(vec![("bbbbbbb".into(), "second".into())]));
        self.git
            .expect_show()
            .returning(|_, _, _| Err(prw_core::git::Failed::Said("no file".into())));
        self.git
            .expect_changed()
            .returning(|_, _, _| Ok(Vec::new()));
    }

    pub fn publishes(&mut self, version: &str, sha: Option<&str>) {
        let archive = zipped(version);
        let digest = sha.map_or_else(|| AppSwap::sha256_hex(&archive), String::from);
        self.feed
            .expect_download()
            .returning(move |_, _, _, name, folder| {
                write_asset(folder, name, &archive, &digest);
                Ok(())
            });
    }

    pub fn publishes_editions(&mut self, version: &str, taken: Edition) {
        let assets: Vec<_> = [Edition::App, Edition::Plus]
            .into_iter()
            .flat_map(|edition| {
                let zip = edition.zip_name(version);
                [
                    json!({"name": zip}),
                    json!({"name": format!("{zip}.sha256")}),
                ]
            })
            .collect();
        let list = json!([{
            "tag_name": version,
            "draft": false,
            "prerelease": false,
            "published_at": "2026-12-16T00:00:00Z",
            "body": "Notes",
            "html_url": format!("https://github.com/acme/pr-watch/releases/tag/{version}"),
            "assets": assets
        }])
        .to_string();
        self.feed
            .expect_list()
            .returning(move |_, _| Ok(list.clone()));
        let archive = zipped(version);
        let digest = AppSwap::sha256_hex(&archive);
        let zip = taken.zip_name(version);
        self.feed
            .expect_download()
            .withf(move |_, _, _, name, _| name.starts_with(&zip))
            .returning(move |_, _, _, name, folder| {
                write_asset(folder, name, &archive, &digest);
                Ok(())
            });
        self.programs
            .expect_verify_signature()
            .returning(|_| Ok(()));
        self.programs
            .expect_team_of()
            .returning(|_| Some("T".into()));
    }

    pub fn serves(&mut self, archive_of: fn(&str) -> Vec<u8>) {
        self.feed
            .expect_download()
            .returning(move |_, _, tag, name, folder| {
                let archive = archive_of(tag);
                write_asset(folder, name, &archive, &AppSwap::sha256_hex(&archive));
                Ok(())
            });
    }
}

pub(crate) fn write_asset(folder: &Path, name: &str, archive: &[u8], digest: &str) {
    let bytes = if name.ends_with(".sha256") {
        let asset = name.strip_suffix(".sha256").unwrap_or("PR-Watch.zip");
        format!("{digest}  {asset}\n").into_bytes()
    } else {
        archive.to_vec()
    };
    fs::write(folder.join(name), bytes).expect("an asset");
}

pub(crate) fn zipped(version: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file(
        format!("PR Watch.app/{INSIDE}/VERSION"),
        zip::write::SimpleFileOptions::default(),
    )
    .expect("an entry");
    zip.write_all(version.as_bytes()).expect("written");
    zip.finish().expect("an archive").into_inner()
}

pub(crate) fn tarred_linux(version: &str) -> Vec<u8> {
    tarred_linux_for(Edition::App, version)
}

pub(crate) fn tarred_linux_for(edition: Edition, version: &str) -> Vec<u8> {
    let root = format!("{}-{version}-linux-x86_64", edition.prefix());
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut builder = tar::Builder::new(gz);
    for (rel, body, mode) in [
        ("pr-watch-app", b"new-linux-app".as_slice(), 0o755u32),
        ("bin/pr-watch", b"new-linux-prw".as_slice(), 0o755u32),
        ("VERSION", version.as_bytes(), 0o644u32),
        ("UPSTREAM", b"github.com/acme/pr-watch".as_slice(), 0o644u32),
        ("LICENSE-MIT", b"mit".as_slice(), 0o644u32),
        ("LICENSE-APACHE", b"apache".as_slice(), 0o644u32),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(mode);
        header.set_cksum();
        builder
            .append_data(&mut header, format!("{root}/{rel}"), body)
            .expect("tar entry");
    }
    let gz = builder.into_inner().expect("tar finish");
    gz.finish().expect("gz finish")
}

pub(crate) fn zipped_windows(version: &str) -> Vec<u8> {
    zipped_windows_for(Edition::App, version)
}

pub(crate) fn zipped_windows_for(edition: Edition, version: &str) -> Vec<u8> {
    let root = format!("{}-{version}-windows-x86_64", edition.prefix());
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (rel, body) in [
        ("pr-watch-app.exe", b"new-win-app".as_slice()),
        ("bin/pr-watch.exe", b"new-win-prw".as_slice()),
        ("VERSION", version.as_bytes()),
        ("UPSTREAM", b"github.com/acme/pr-watch".as_slice()),
        ("LICENSE-MIT", b"mit".as_slice()),
        ("LICENSE-APACHE", b"apache".as_slice()),
    ] {
        zip.start_file(
            format!("{root}/{rel}"),
            zip::write::SimpleFileOptions::default(),
        )
        .expect("win entry");
        zip.write_all(body).expect("win written");
    }
    zip.finish().expect("win archive").into_inner()
}

pub(crate) fn tarred_without_app() -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut builder = tar::Builder::new(gz);
    let body = b"nothing here";
    let mut header = tar::Header::new_gnu();
    header.set_size(body.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    builder
        .append_data(&mut header, "README.txt", &body[..])
        .expect("tar entry");
    let gz = builder.into_inner().expect("tar finish");
    gz.finish().expect("gz finish")
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}
