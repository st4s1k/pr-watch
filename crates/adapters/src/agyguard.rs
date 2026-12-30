use std::io::Write as _;
use std::path::{Path, PathBuf};

use prw_core::cli::Cli;
use prw_core::TurnError;
#[cfg(unix)]
use prw_types::computer::Computer;
#[cfg(not(unix))]
use prw_types::safefile::SafeFile;

use crate::provider::HostProvider;

#[cfg(unix)]
const UNIX_RWX_BITS: u32 = 0o0777;

pub struct AgyGuardDir {
    root: PathBuf,
}

impl AgyGuardDir {
    pub fn create(readable: &[PathBuf]) -> Result<Self, TurnError> {
        let root = std::env::temp_dir().join(Self::random_name()?);
        Self::create_at(root, readable)
    }

    pub fn create_at(root: PathBuf, readable: &[PathBuf]) -> Result<Self, TurnError> {
        let command = HostProvider::read_only_guard_command(Cli::Agy, readable)?;
        let hooks = Cli::Agy.provider().guard_hook_settings(&command);
        Self::create_private_new_dir(&root)?;
        let guard = Self { root };
        let agents = guard.root.join(".agents");
        Self::create_private_new_dir(&agents)?;
        Self::write_private_new_file(&agents.join("hooks.json"), hooks.as_bytes())?;
        Ok(guard)
    }

    pub fn path(&self) -> &Path {
        &self.root
    }

    fn random_name() -> Result<String, TurnError> {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut bytes = [0u8; 16];
        getrandom4::fill(&mut bytes).map_err(|why| TurnError::Said(why.to_string()))?;
        let mut hex = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            hex.push(HEX[usize::from(byte >> 4)] as char);
            hex.push(HEX[usize::from(byte & 0x0f)] as char);
        }
        Ok(format!("prw-agy-turn-{}-{hex}", std::process::id()))
    }

    fn create_private_new_dir(path: &Path) -> Result<(), TurnError> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(path)
                .map_err(|why| TurnError::Said(why.to_string()))?;
        }
        #[cfg(not(unix))]
        {
            std::fs::create_dir(path).map_err(|why| TurnError::Said(why.to_string()))?;
            SafeFile::set_private_dir_mode(path).map_err(|why| TurnError::Said(why.to_string()))?;
        }
        Self::verify_owned_dir(path)
    }

    fn verify_owned_dir(path: &Path) -> Result<(), TurnError> {
        let meta =
            std::fs::symlink_metadata(path).map_err(|why| TurnError::Said(why.to_string()))?;
        if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
            return Err(TurnError::Said(format!(
                "guard folder {} is not a private directory",
                path.display()
            )));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            let me = Computer::user_id();
            if meta.uid() != me {
                return Err(TurnError::Said(format!(
                    "guard folder {} is not owned by the current user",
                    path.display()
                )));
            }
            if meta.permissions().mode() & UNIX_RWX_BITS != 0o700 {
                return Err(TurnError::Said(format!(
                    "guard folder {} does not have 0700 permissions",
                    path.display()
                )));
            }
        }
        Ok(())
    }

    fn write_private_new_file(path: &Path, bytes: &[u8]) -> Result<(), TurnError> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
        }
        let mut file = options
            .open(path)
            .map_err(|why| TurnError::Said(why.to_string()))?;
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .map_err(|why| TurnError::Said(why.to_string()))?;
        drop(file);
        #[cfg(windows)]
        SafeFile::set_private_file_mode(path).map_err(|why| TurnError::Said(why.to_string()))?;
        Self::verify_owned_file(path)
    }

    fn verify_owned_file(path: &Path) -> Result<(), TurnError> {
        let meta =
            std::fs::symlink_metadata(path).map_err(|why| TurnError::Said(why.to_string()))?;
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return Err(TurnError::Said(format!(
                "guard hooks file {} is not a private file",
                path.display()
            )));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            let me = Computer::user_id();
            if meta.uid() != me || meta.permissions().mode() & UNIX_RWX_BITS != 0o600 {
                return Err(TurnError::Said(format!(
                    "guard hooks file {} is not a private file owned by the current user",
                    path.display()
                )));
            }
        }
        Ok(())
    }
}

impl Drop for AgyGuardDir {
    fn drop(&mut self) {
        if Self::verify_owned_dir(&self.root).is_err() {
            return;
        }
        match std::fs::remove_dir_all(&self.root) {
            Ok(()) => {}
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {}
            Err(why) => {
                tracing::warn!(path = %self.root.display(), %why, "could not remove agy guard dir");
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/agyguard.rs"]
mod tests;
