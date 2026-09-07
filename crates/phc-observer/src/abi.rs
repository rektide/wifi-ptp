//! Narrow UAPI surface, verified against `abi/oracle.c` and its pinned fixture.
//! Only observation requests are wrapped; no arbitrary ioctl or clock setter.

use std::{io, os::fd::AsRawFd, os::fd::BorrowedFd};

pub use libc::{
    ptp_clock_caps as Caps, ptp_clock_time as Time, ptp_sys_offset_extended as Extended,
    ptp_sys_offset_precise as Precise,
};

pub const MAX_SAMPLES: u8 = libc::PTP_MAX_SAMPLES as u8;

/// Linux's fd-to-clockid encoding, using unsigned shift as in testptp.c.
/// This process-local value is valid only while the owning descriptor is open.
pub fn dynamic_clock_id(fd: BorrowedFd<'_>) -> libc::clockid_t {
    ((!fd.as_raw_fd() as u32) << 3 | 3) as libc::clockid_t
}

pub fn clock_time(clock: libc::clockid_t) -> io::Result<libc::timespec> {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: time is a live, correctly aligned timespec for the entire call.
    if unsafe { libc::clock_gettime(clock, &mut time) } == -1 {
        Err(io::Error::last_os_error())
    } else {
        Ok(time)
    }
}

pub fn get_caps(fd: BorrowedFd<'_>) -> io::Result<Caps> {
    // SAFETY: the verified C structure contains only integers; all-zero is valid.
    let mut caps: Caps = unsafe { std::mem::zeroed() };
    // SAFETY: request matches Caps exactly; storage outlives this synchronous call.
    if unsafe { libc::ioctl(fd.as_raw_fd(), libc::PTP_CLOCK_GETCAPS, &mut caps) } == -1 {
        Err(io::Error::last_os_error())
    } else {
        Ok(caps)
    }
}

pub fn precise(fd: BorrowedFd<'_>) -> io::Result<Precise> {
    // SAFETY: the verified C structure contains only integers; zero reserved fields.
    let mut sample: Precise = unsafe { std::mem::zeroed() };
    // SAFETY: request matches Precise exactly and storage is valid through the call.
    if unsafe { libc::ioctl(fd.as_raw_fd(), libc::PTP_SYS_OFFSET_PRECISE, &mut sample) } == -1 {
        Err(io::Error::last_os_error())
    } else {
        Ok(sample)
    }
}

pub fn extended(
    fd: BorrowedFd<'_>,
    count: crate::observation::SampleCount,
) -> io::Result<Extended> {
    // SAFETY: all fields are integers. Zero is also the legacy reserved-field ABI.
    let mut sample: Extended = unsafe { std::mem::zeroed() };
    sample.n_samples = u32::from(count.get());
    sample.clockid = libc::CLOCK_REALTIME;
    // SAFETY: matching request/type, live writable storage and a bounded count.
    if unsafe { libc::ioctl(fd.as_raw_fd(), libc::PTP_SYS_OFFSET_EXTENDED, &mut sample) } == -1 {
        Err(io::Error::last_os_error())
    } else {
        Ok(sample)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::BTreeMap,
        mem::{align_of, offset_of, size_of, size_of_val},
    };

    #[test]
    fn libc_matches_independent_c_oracle() {
        let mut actual = BTreeMap::<String, u64>::new();
        macro_rules! structure {
            ($t:ty, $name:literal) => {{
                actual.insert(concat!($name, ".size").into(), size_of::<$t>() as u64);
                actual.insert(concat!($name, ".align").into(), align_of::<$t>() as u64);
            }};
        }
        macro_rules! fields {
            ($t:ty, $name:literal, $($f:ident),+) => {{
                // SAFETY: oracle-tested UAPI structures contain only integer fields.
                let value: $t = unsafe { std::mem::zeroed() };
                $(actual.insert(concat!($name, ".", stringify!($f), ".offset").into(), offset_of!($t, $f) as u64);
                  actual.insert(concat!($name, ".", stringify!($f), ".size").into(), size_of_val(&value.$f) as u64);)+
            }};
        }
        structure!(Time, "ptp_clock_time");
        fields!(Time, "ptp_clock_time", sec, nsec, reserved);
        structure!(Caps, "ptp_clock_caps");
        fields!(
            Caps,
            "ptp_clock_caps",
            max_adj,
            n_alarm,
            n_ext_ts,
            n_per_out,
            pps,
            n_pins,
            cross_timestamping,
            adjust_phase,
            max_phase_adj,
            rsv
        );
        structure!(Precise, "ptp_sys_offset_precise");
        fields!(
            Precise,
            "ptp_sys_offset_precise",
            device,
            sys_realtime,
            sys_monoraw,
            rsv
        );
        structure!(Extended, "ptp_sys_offset_extended");
        fields!(
            Extended,
            "ptp_sys_offset_extended",
            n_samples,
            clockid,
            rsv,
            ts
        );
        // These assignments check exact Rust field types, not merely their sizes.
        let t = Time {
            sec: i64::MIN,
            nsec: u32::MAX,
            reserved: u32::MAX,
        };
        let _: (i64, u32, u32) = (t.sec, t.nsec, t.reserved);
        // SAFETY: integer-only C layout.
        let c: Caps = unsafe { std::mem::zeroed() };
        let _: [i32; 11] = c.rsv;
        let _: [i32; 9] = [
            c.max_adj,
            c.n_alarm,
            c.n_ext_ts,
            c.n_per_out,
            c.pps,
            c.n_pins,
            c.cross_timestamping,
            c.adjust_phase,
            c.max_phase_adj,
        ];
        // SAFETY: integer-only C layout.
        let e: Extended = unsafe { std::mem::zeroed() };
        let _: (u32, i32, [u32; 2]) = (e.n_samples, e.clockid, e.rsv);
        for (name, signed) in [
            ("ptp_clock_time.sec", 1),
            ("ptp_clock_time.nsec", 0),
            ("ptp_clock_time.reserved", 0),
            ("ptp_clock_caps.max_adj", 1),
            ("ptp_sys_offset_extended.n_samples", 0),
            ("ptp_sys_offset_extended.clockid", 1),
        ] {
            actual.insert(format!("{name}.signed"), signed);
        }
        for (name, value) in [
            ("PTP_MAX_SAMPLES", u64::from(MAX_SAMPLES)),
            (
                "PTP_CLOCK_GETCAPS",
                u64::from(libc::PTP_CLOCK_GETCAPS as u32),
            ),
            (
                "PTP_SYS_OFFSET_PRECISE",
                u64::from(libc::PTP_SYS_OFFSET_PRECISE as u32),
            ),
            (
                "PTP_SYS_OFFSET_EXTENDED",
                u64::from(libc::PTP_SYS_OFFSET_EXTENDED as u32),
            ),
        ] {
            actual.insert(name.into(), value);
        }
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../abi/linux-ptp.json")).unwrap();
        for target in ["x86_64-linux-gnu", "aarch64-linux-gnu"] {
            let expected: BTreeMap<String, u64> =
                serde_json::from_value(fixture["targets"][target].clone()).unwrap();
            assert_eq!(actual, expected, "C oracle for {target}");
        }
    }
}
