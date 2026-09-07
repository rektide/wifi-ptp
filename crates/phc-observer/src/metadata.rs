//! Host observation identity, separate from PHC/ioctl sample clock domains.

use crate::{abi, status::Outcome};
use serde::Serialize;
use std::{fs, io, path::Path};

pub const HOST_CLOCK: &str = "CLOCK_MONOTONIC_RAW";
pub const PRIVACY: &str = "Records contain device identity and boot/session IDs; boot ID can link recordings from the same host boot. Review before sharing.";

#[derive(Clone, Debug, Serialize)]
pub struct PosixTime {
    /// Decimal seconds string avoids loss in JSON consumers using binary64 numbers.
    pub sec: String,
    /// Also a string so even an invalid, full-width returned C long is retained.
    pub nsec: String,
    pub normalized_nanoseconds: bool,
}

impl From<libc::timespec> for PosixTime {
    fn from(time: libc::timespec) -> Self {
        Self {
            sec: time.tv_sec.to_string(),
            nsec: time.tv_nsec.to_string(),
            normalized_nanoseconds: (0..1_000_000_000).contains(&time.tv_nsec),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Session {
    pub session_id: Outcome<String>,
    pub session_id_source: &'static str,
    pub boot_id: Outcome<String>,
    pub boot_id_source: &'static str,
    pub host_observation_clock: &'static str,
    pub started: Outcome<PosixTime>,
    pub privacy: &'static str,
}

impl Session {
    pub fn read() -> Self {
        Self {
            session_id: read_label(Path::new("/proc/sys/kernel/random/uuid")).into(),
            session_id_source: "/proc/sys/kernel/random/uuid (fresh per read)",
            boot_id: read_label(Path::new("/proc/sys/kernel/random/boot_id")).into(),
            boot_id_source: "/proc/sys/kernel/random/boot_id",
            host_observation_clock: HOST_CLOCK,
            started: abi::clock_time(libc::CLOCK_MONOTONIC_RAW)
                .map(Into::into)
                .into(),
            privacy: PRIVACY,
        }
    }
}

pub fn read_label(path: &Path) -> io::Result<String> {
    let text = fs::read_to_string(path)?;
    let text = text.trim_end_matches('\n');
    if text.is_empty() {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "empty attribute",
        ))
    } else {
        Ok(text.to_owned())
    }
}
