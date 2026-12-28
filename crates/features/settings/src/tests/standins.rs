use prw_core::cli::loginstatus::LoginStatus;
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::programs::MockPrograms;
use prw_types::statedir::StateDir;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

pub(crate) struct StandIns {
    dir: PathBuf,
    prev_path: Option<OsString>,
    prev_places: Option<OsString>,
    prev_claude_dir: Option<OsString>,
}

impl StandIns {
    pub(crate) fn both_signed_in() -> Self {
        Self::signed_in(&[Cli::Claude, Cli::Agy])
    }

    pub(crate) fn signed_out() -> Self {
        Self::signed_in(&[])
    }

    pub(crate) fn signed_in(clis: &[Cli]) -> Self {
        Self::with_programs(clis, true)
    }

    pub(crate) fn claude_only_without_agy() -> Self {
        Self::with_programs(&[Cli::Claude], false)
    }

    fn with_programs(clis: &[Cli], install_agy: bool) -> Self {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("prw-settings-standins-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let bin = dir.join("bin");
        fs::create_dir_all(&bin).unwrap();

        Self::write_script(
            &bin,
            "claude",
            if clis.contains(&Cli::Claude) {
                r#"{"loggedIn":true}"#
            } else {
                r#"{"loggedIn":false}"#
            },
        );
        if install_agy {
            Self::write_script(
                &bin,
                "agy",
                if clis.contains(&Cli::Agy) {
                    "gemini-4-neon  Gemini 4 Neon"
                } else {
                    ""
                },
            );
        }

        let prev_path = std::env::var_os("PATH");
        let prev_places = std::env::var_os("PRW_PLACES");
        let prev_claude_dir = std::env::var_os("CLAUDE_CONFIG_DIR");
        std::env::set_var("PATH", &bin);
        std::env::set_var("PRW_PLACES", &bin);
        std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude"));
        Providers::clear_cache();

        Self {
            dir,
            prev_path,
            prev_places,
            prev_claude_dir,
        }
    }

    fn write_script(bin: &Path, name: &str, output: &str) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = bin.join(name);
            let body = if output.is_empty() {
                "#!/bin/sh\n".to_string()
            } else {
                format!("#!/bin/sh\nprintf '%s\\n' '{output}'\n")
            };
            fs::write(&path, body).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        #[cfg(windows)]
        {
            let path = bin.join(format!("{name}.cmd"));
            let body = if output.is_empty() {
                "@echo off\r\n".to_string()
            } else {
                format!("@echo {output}\r\n")
            };
            fs::write(&path, body).unwrap();
        }
    }

    fn restore(key: &str, prev: Option<&OsStr>) {
        match prev {
            Some(value) => std::env::set_var(key, value),
            None => std::env::remove_var(key),
        }
    }
}

pub(crate) fn programs_signing_in(
    sign_in: impl FnMut(Cli, &StateDir) -> LoginStatus + Send + 'static,
) -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs
        .expect_mac_name()
        .returning(|| "Ann's Mac".to_string());
    programs.expect_sign_in().returning(sign_in);
    programs
}

impl Drop for StandIns {
    fn drop(&mut self) {
        Self::restore("PATH", self.prev_path.as_deref());
        Self::restore("PRW_PLACES", self.prev_places.as_deref());
        Self::restore("CLAUDE_CONFIG_DIR", self.prev_claude_dir.as_deref());
        Providers::clear_cache();
        let _ = fs::remove_dir_all(&self.dir);
    }
}
