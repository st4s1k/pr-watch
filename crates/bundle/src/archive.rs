use crate::tree::FileTree;
use crate::BundleError;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub struct ArchivePacker;

impl ArchivePacker {
    fn collect_files(stage_dir: &Path) -> Result<Vec<PathBuf>, BundleError> {
        let mut out = Vec::new();
        FileTree::rejecting_symlinks().for_each(stage_dir, &mut |path| {
            let rel = path.strip_prefix(stage_dir).map_err(|err| {
                BundleError::Failed(format!("relative path {}: {err}", path.display()))
            })?;
            out.push(rel.to_path_buf());
            Ok(())
        })?;
        Ok(out)
    }

    #[cfg(unix)]
    fn tar_mode(_rel: &Path, meta: &fs::Metadata) -> u32 {
        use std::os::unix::fs::PermissionsExt as _;
        if (meta.permissions().mode() & 0o111) != 0 {
            0o755
        } else {
            0o644
        }
    }

    #[cfg(not(unix))]
    fn tar_mode(rel: &Path, _meta: &fs::Metadata) -> u32 {
        if rel == Path::new("pr-watch-app") || rel.starts_with("bin") {
            0o755
        } else {
            0o644
        }
    }

    fn create_output(dst: &Path) -> Result<File, BundleError> {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|err| {
                BundleError::Failed(format!("create {}: {err}", parent.display()))
            })?;
        }
        File::create(dst)
            .map_err(|err| BundleError::Failed(format!("create {}: {err}", dst.display())))
    }

    pub fn pack_tar_gz(stage_dir: &Path, top_name: &str, dst: &Path) -> Result<(), BundleError> {
        let files = Self::collect_files(stage_dir)?;
        let out_file = Self::create_output(dst)?;
        let gz = GzEncoder::new(out_file, Compression::default());
        let mut builder = tar::Builder::new(gz);

        for rel in files {
            let full = stage_dir.join(&rel);
            let meta = fs::metadata(&full)
                .map_err(|err| BundleError::Failed(format!("stat {}: {err}", full.display())))?;
            let mut input = File::open(&full)
                .map_err(|err| BundleError::Failed(format!("read {}: {err}", full.display())))?;
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(tar::EntryType::Regular);
            header.set_size(meta.len());
            header.set_mode(Self::tar_mode(&rel, &meta));
            header.set_cksum();
            let entry_name = format!("{top_name}/{}", FileTree::slash_path(&rel));
            builder
                .append_data(&mut header, &entry_name, &mut input)
                .map_err(|err| {
                    BundleError::Failed(format!("pack {entry_name} into {}: {err}", dst.display()))
                })?;
        }

        let gz = builder
            .into_inner()
            .map_err(|err| BundleError::Failed(format!("finish {}: {err}", dst.display())))?;
        gz.finish()
            .map_err(|err| BundleError::Failed(format!("finish {}: {err}", dst.display())))?;
        Ok(())
    }

    pub fn pack_zip(stage_dir: &Path, top_name: &str, dst: &Path) -> Result<(), BundleError> {
        let files = Self::collect_files(stage_dir)?;
        let out_file = Self::create_output(dst)?;
        let mut zip = ZipWriter::new(out_file);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        for rel in files {
            let full = stage_dir.join(&rel);
            let mut input = File::open(&full)
                .map_err(|err| BundleError::Failed(format!("read {}: {err}", full.display())))?;
            let entry_name = format!("{top_name}/{}", FileTree::slash_path(&rel));
            zip.start_file(&entry_name, options).map_err(|err| {
                BundleError::Failed(format!("pack {entry_name} into {}: {err}", dst.display()))
            })?;
            io::copy(&mut input, &mut zip).map_err(|err| {
                BundleError::Failed(format!("write {entry_name} into {}: {err}", dst.display()))
            })?;
        }

        zip.finish()
            .map_err(|err| BundleError::Failed(format!("finish {}: {err}", dst.display())))?;
        Ok(())
    }
}
