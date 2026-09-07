//! Sysfs-only enumeration. It does not open any clock device or load a driver.

use crate::{metadata::read_label, status::Outcome};
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const SYSFS_PTP: &str = "/sys/class/ptp";

#[derive(Clone, Debug, Serialize)]
pub struct DiscoveredClock {
    pub sysfs_name: String,
    pub sysfs_path: PathBuf,
    /// Expected node name, not proof that the node exists or is accessible.
    pub expected_device_path: PathBuf,
    pub clock_name: Outcome<String>,
    pub device: Outcome<PathBuf>,
    pub driver: Outcome<PathBuf>,
    pub sysfs_device_number: Outcome<String>,
}

pub fn is_ptp_name(name: &str) -> bool {
    name.strip_prefix("ptp").is_some_and(|suffix| {
        !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    })
}

pub fn clock_identity(root: &Path, name: &str) -> DiscoveredClock {
    let path = root.join(name);
    DiscoveredClock {
        sysfs_name: name.to_owned(),
        expected_device_path: Path::new("/dev").join(name),
        clock_name: read_label(&path.join("clock_name")).into(),
        device: fs::canonicalize(path.join("device")).into(),
        driver: fs::canonicalize(path.join("device/driver")).into(),
        sysfs_device_number: read_label(&path.join("dev")).into(),
        sysfs_path: path,
    }
}

#[tracing::instrument]
pub fn list(root: &Path) -> io::Result<Vec<DiscoveredClock>> {
    let mut clocks = Vec::new();
    for entry in fs::read_dir(root)? {
        let name = entry?.file_name();
        if let Some(name) = name.to_str().filter(|name| is_ptp_name(name)) {
            clocks.push(clock_identity(root, name));
        }
    }
    clocks.sort_by(|a, b| a.sysfs_name.cmp(&b.sysfs_name));
    Ok(clocks)
}
