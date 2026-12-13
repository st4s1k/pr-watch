use crate::buildsdisk::{BuildsDisk, CompactReport};
use crate::diskfull::DiskFull;
use crate::error::IoAt;
use crate::reader::procs::{self, Proc};
use crate::Error;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

pub trait World {
    fn procs(&self) -> Result<Vec<Proc>, Error>;
    fn cwds(&self) -> Result<Vec<(String, PathBuf)>, Error>;
    fn free_gb(&self, at: &Path) -> f64;
    fn now(&self) -> SystemTime;
    fn builds_disk(&self) -> PathBuf;
    fn builds_image(&self) -> PathBuf;
    fn builds_image_exists(&self) -> bool;
    fn builds_mounted(&self) -> bool;
    fn attach_builds(&self) -> Result<CompactReport, Error>;
    fn builds_waste_gb(&self) -> f64;
    fn builds_image_gb(&self) -> f64;
    fn builds_want(&self) -> PathBuf;
    fn builds_used_gb(&self) -> f64;
    fn builds_free_gb(&self) -> Option<f64>;
    fn compact_builds(&self) -> Result<CompactReport, Error>;
    fn recreate_builds(&self) -> Result<CompactReport, Error>;
    fn linux_target_gb(&self) -> Option<f64> {
        None
    }
    fn linux_test_running(&self) -> bool {
        false
    }
    fn remove_linux_target(&self) -> Result<(), Error> {
        Ok(())
    }
}

pub struct Real {
    pub disk: BuildsDisk,
}

impl Real {
    pub fn here() -> Real {
        Real {
            disk: BuildsDisk::here(),
        }
    }
}

impl World for Real {
    fn builds_disk(&self) -> PathBuf {
        self.disk.mount().to_path_buf()
    }

    fn builds_image(&self) -> PathBuf {
        self.disk.image().to_path_buf()
    }

    fn builds_image_exists(&self) -> bool {
        self.disk.image().is_file()
    }

    fn builds_mounted(&self) -> bool {
        self.disk.mounted()
    }

    fn attach_builds(&self) -> Result<CompactReport, Error> {
        self.disk.attach()
    }

    fn builds_waste_gb(&self) -> f64 {
        self.disk.waste_gb()
    }

    fn builds_image_gb(&self) -> f64 {
        self.disk.image_gb()
    }

    fn builds_want(&self) -> PathBuf {
        self.disk.want()
    }

    fn builds_used_gb(&self) -> f64 {
        DiskFull::used_gb(self.disk.mount())
    }

    fn builds_free_gb(&self) -> Option<f64> {
        self.disk.free_gb()
    }

    fn compact_builds(&self) -> Result<CompactReport, Error> {
        self.disk.compact_again()
    }

    fn recreate_builds(&self) -> Result<CompactReport, Error> {
        self.disk.recreate()
    }

    fn procs(&self) -> Result<Vec<Proc>, Error> {
        procs::ps()
    }

    fn cwds(&self) -> Result<Vec<(String, PathBuf)>, Error> {
        let out = Command::new("lsof")
            .args(["-a", "-d", "cwd", "-Fpn"])
            .output()
            .at("lsof")?;
        if !out.status.success() {
            return Err(Error::Failed(format!("lsof: {}", out.status)));
        }
        let (mut found, mut pid) = (vec![], "");
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        for line in said.lines() {
            if let Some(p) = line.strip_prefix('p') {
                pid = p;
            } else if let Some(path) = line.strip_prefix('n') {
                found.push((pid.to_string(), PathBuf::from(path)));
            }
        }
        Ok(found)
    }

    fn free_gb(&self, at: &Path) -> f64 {
        DiskFull::free_gb(at)
    }

    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn linux_target_gb(&self) -> Option<f64> {
        crate::cmds::linuxtest::DockerTarget::here().size_gb()
    }

    fn linux_test_running(&self) -> bool {
        crate::cmds::linuxtest::DockerTarget::here().running()
    }

    fn remove_linux_target(&self) -> Result<(), Error> {
        crate::cmds::linuxtest::DockerTarget::here().remove()
    }
}
