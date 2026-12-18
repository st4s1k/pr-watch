use std::path::PathBuf;

pub struct FileProfileStore(pub PathBuf);

#[cfg(feature = "dev")]
impl prw_window::profile::ProfileStore for FileProfileStore {
    fn label(&self) -> String {
        self.0.display().to_string()
    }

    fn save(&self, bytes: &[u8]) -> Result<(), prw_window::profile::SaveError> {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(&self.0, bytes)?;
        Ok(())
    }

    fn load(&self) -> Result<Vec<u8>, prw_window::profile::SaveError> {
        Ok(std::fs::read(&self.0)?)
    }
}
