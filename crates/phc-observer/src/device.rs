//! The sole device-opening boundary and the fakeable read-only operation set.

use crate::{abi, inventory::is_ptp_name, observation::SampleCount};
use serde::Serialize;
use std::{
    fs::{File, OpenOptions},
    io,
    os::{
        fd::AsFd,
        unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
    },
    path::Path,
    str::FromStr,
};

pub const OPEN_FLAGS: i32 = libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK;

#[derive(Clone, Debug)]
pub struct SelectedDevice(String);

impl FromStr for SelectedDevice {
    type Err = String;

    fn from_str(path: &str) -> Result<Self, Self::Err> {
        if path.strip_prefix("/dev/").is_some_and(is_ptp_name) {
            Ok(Self(path.to_owned()))
        } else {
            Err(
                "select an exact /dev/ptpN path (no aliases, relative paths or other devices)"
                    .into(),
            )
        }
    }
}

impl SelectedDevice {
    pub fn path(&self) -> &Path {
        Path::new(&self.0)
    }
    pub fn name(&self) -> &str {
        &self.0[5..]
    }
}

/// Deliberately has no write, adjust, pin/PPS, event enablement or raw ioctl method.
pub trait Backend {
    fn host_time(&mut self) -> io::Result<libc::timespec>;
    fn capabilities(&mut self) -> io::Result<abi::Caps>;
    fn read_time(&mut self) -> io::Result<libc::timespec>;
    fn precise(&mut self) -> io::Result<abi::Precise>;
    fn extended(&mut self, count: SampleCount) -> io::Result<abi::Extended>;
}

#[derive(Clone, Debug, Serialize)]
pub struct OpenedIdentity {
    pub access_mode: &'static str,
    pub device_major: u32,
    pub device_minor: u32,
    /// Process-local descriptor encoding; never a persistent clock identity.
    pub process_local_dynamic_clock_id: i32,
}

pub struct LinuxDevice {
    file: File,
    pub identity: OpenedIdentity,
}

impl LinuxDevice {
    #[tracing::instrument]
    pub fn open(selected: &SelectedDevice) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(OPEN_FLAGS)
            .open(selected.path())?;
        let stat = file.metadata()?;
        if !stat.file_type().is_char_device() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "selected node is not a character device",
            ));
        }
        let identity = OpenedIdentity {
            access_mode: "O_RDONLY",
            device_major: libc::major(stat.rdev()),
            device_minor: libc::minor(stat.rdev()),
            process_local_dynamic_clock_id: abi::dynamic_clock_id(file.as_fd()),
        };
        Ok(Self { file, identity })
    }
}

impl Backend for LinuxDevice {
    fn host_time(&mut self) -> io::Result<libc::timespec> {
        abi::clock_time(libc::CLOCK_MONOTONIC_RAW)
    }
    fn capabilities(&mut self) -> io::Result<abi::Caps> {
        abi::get_caps(self.file.as_fd())
    }
    fn read_time(&mut self) -> io::Result<libc::timespec> {
        abi::clock_time(abi::dynamic_clock_id(self.file.as_fd()))
    }
    fn precise(&mut self) -> io::Result<abi::Precise> {
        abi::precise(self.file.as_fd())
    }
    fn extended(&mut self, count: SampleCount) -> io::Result<abi::Extended> {
        abi::extended(self.file.as_fd(), count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_selection_and_open_flags_are_read_only() {
        assert_eq!(OPEN_FLAGS & libc::O_ACCMODE, libc::O_RDONLY);
        assert_eq!(
            OPEN_FLAGS & (libc::O_CREAT | libc::O_TRUNC | libc::O_APPEND),
            0
        );
        assert_ne!(OPEN_FLAGS & libc::O_NOFOLLOW, 0);
        assert_ne!(OPEN_FLAGS & libc::O_CLOEXEC, 0);
        for bad in [
            "ptp0",
            "/dev/null",
            "/dev/ptp",
            "/dev/ptp-1",
            "/dev/ptp0/../null",
            "/dev//ptp0",
            "/dev/ptp0/",
            "/dev/ptp０",
        ] {
            assert!(bad.parse::<SelectedDevice>().is_err(), "{bad}");
        }
        assert_eq!(
            "/dev/ptp25".parse::<SelectedDevice>().unwrap().name(),
            "ptp25"
        );
    }
}
