//! Failures retain exact errno; classification never replaces the underlying code.

use serde::Serialize;
use std::io;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    Unsupported,
    Unavailable,
    PermissionDenied,
    InvalidData,
    OsError,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Failure {
    pub kind: FailureKind,
    pub errno: Option<i32>,
    pub errno_name: Option<&'static str>,
    pub message: String,
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        let errno = error.raw_os_error();
        let (kind, name) = match errno {
            Some(libc::EOPNOTSUPP) => (FailureKind::Unsupported, Some("EOPNOTSUPP")),
            Some(libc::ENOTTY) => (FailureKind::Unsupported, Some("ENOTTY")),
            Some(libc::ENOENT) => (FailureKind::Unavailable, Some("ENOENT")),
            Some(libc::ENODEV) => (FailureKind::Unavailable, Some("ENODEV")),
            Some(libc::ENXIO) => (FailureKind::Unavailable, Some("ENXIO")),
            Some(libc::EPERM) => (FailureKind::PermissionDenied, Some("EPERM")),
            Some(libc::EACCES) => (FailureKind::PermissionDenied, Some("EACCES")),
            Some(libc::EINVAL) => (FailureKind::OsError, Some("EINVAL")),
            Some(libc::EIO) => (FailureKind::OsError, Some("EIO")),
            Some(libc::EINTR) => (FailureKind::OsError, Some("EINTR")),
            Some(libc::EAGAIN) => (FailureKind::OsError, Some("EAGAIN")),
            Some(libc::EFAULT) => (FailureKind::OsError, Some("EFAULT")),
            Some(libc::ELOOP) => (FailureKind::OsError, Some("ELOOP")),
            None if error.kind() == io::ErrorKind::InvalidData => (FailureKind::InvalidData, None),
            _ => (FailureKind::OsError, None),
        };
        Self {
            kind,
            errno,
            errno_name: name,
            message: error.to_string(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome<T> {
    Success { value: T },
    Error { error: Failure },
}

impl<T> From<io::Result<T>> for Outcome<T> {
    fn from(result: io::Result<T>) -> Self {
        match result {
            Ok(value) => Self::Success { value },
            Err(error) => Self::Error {
                error: error.into(),
            },
        }
    }
}

impl<T> Outcome<T> {
    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Success { value } => Some(value),
            Self::Error { .. } => None,
        }
    }

    pub fn is_unsupported(&self) -> bool {
        matches!(self, Self::Error { error } if error.kind == FailureKind::Unsupported)
    }
}
