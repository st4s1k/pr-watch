use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use prw_core::branches::MockBranches;
use prw_core::git::{Files, MockGit};
use prw_core::here::Here;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::GithubError;
use prw_types::statedir::StateDir;

use crate::appswap::AppSwap;

pub(crate) const INSIDE: &str = "Contents/Resources/pr-watch";
pub(crate) const NEWEST: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

pub(crate) struct World {
    pub folder: PathBuf,
    pub state_dir: StateDir,
    pub git: MockGit,
    pub branches: MockBranches,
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
        std::env::set_var("PRW_NOTIFY_LOG", folder.join("notices.log"));
        World {
            state_dir: StateDir::new(folder.join("state")),
            folder,
            git: MockGit::new(),
            branches: MockBranches::new(),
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
        self.branches
            .expect_release_list()
            .returning(|_, _| Err(GithubError::NoGh));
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
        self.branches
            .expect_download()
            .returning(move |_, _, _, name, folder| {
                write_asset(folder, name, &archive, &digest);
                Ok(())
            });
    }
}

pub(crate) fn write_asset(folder: &Path, name: &str, archive: &[u8], digest: &str) {
    let bytes = if name.ends_with(".sha256") {
        format!("{digest}  PR-Watch.zip\n").into_bytes()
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

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}
