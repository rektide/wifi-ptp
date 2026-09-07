//! Successful device behavior is exercised only through this fake backend.

use std::{collections::VecDeque, io};
use wiptpn_phc::{
    abi,
    device::Backend,
    metadata::PosixTime,
    observation::{Bracket, Completion, Method, OffsetSample, SampleCount, bracket, capture},
    status::{Failure, FailureKind, Outcome},
};

fn time(sec: i64, nsec: u32) -> abi::Time {
    abi::Time {
        sec,
        nsec,
        reserved: 0,
    }
}
fn count(n: u8) -> SampleCount {
    SampleCount::new(n).unwrap()
}
fn caps() -> abi::Caps {
    abi::Caps {
        max_adj: 100,
        n_alarm: 0,
        n_ext_ts: 0,
        n_per_out: 0,
        pps: 0,
        n_pins: 0,
        cross_timestamping: 0,
        adjust_phase: 0,
        max_phase_adj: 0,
        rsv: [0; 11],
    }
}
fn precise() -> abi::Precise {
    abi::Precise {
        device: time(10, 11),
        sys_realtime: time(20, 21),
        sys_monoraw: time(30, 31),
        rsv: [0; 4],
    }
}
fn extended(n: u8) -> abi::Extended {
    abi::Extended {
        n_samples: n.into(),
        clockid: libc::CLOCK_REALTIME,
        rsv: [0; 2],
        ts: [[time(20, 10), time(10, 11), time(20, 20)]; 25],
    }
}

struct Fake {
    calls: Vec<&'static str>,
    host_calls: u32,
    host_error: Option<i32>,
    host_sequence: VecDeque<libc::timespec>,
    caps: Result<abi::Caps, i32>,
    read: Result<libc::timespec, i32>,
    precise: VecDeque<Result<abi::Precise, i32>>,
    extended: Option<Result<abi::Extended, i32>>,
    expected_count: u8,
}

impl Fake {
    fn new(n: u8) -> Self {
        Self {
            calls: Vec::new(),
            host_calls: 0,
            host_error: None,
            host_sequence: VecDeque::new(),
            caps: Ok(caps()),
            read: Ok(libc::timespec {
                tv_sec: 10,
                tv_nsec: 11,
            }),
            precise: VecDeque::new(),
            extended: None,
            expected_count: n,
        }
    }
}

impl Backend for Fake {
    fn host_time(&mut self) -> io::Result<libc::timespec> {
        self.host_calls += 1;
        if let Some(errno) = self.host_error {
            return Err(io::Error::from_raw_os_error(errno));
        }
        if let Some(time) = self.host_sequence.pop_front() {
            return Ok(time);
        }
        Ok(libc::timespec {
            tv_sec: 100,
            tv_nsec: self.host_calls.into(),
        })
    }
    fn capabilities(&mut self) -> io::Result<abi::Caps> {
        self.calls.push("getcaps");
        self.caps.map_err(io::Error::from_raw_os_error)
    }
    fn read_time(&mut self) -> io::Result<libc::timespec> {
        self.calls.push("clock_gettime");
        self.read.map_err(io::Error::from_raw_os_error)
    }
    fn precise(&mut self) -> io::Result<abi::Precise> {
        self.calls.push("precise");
        self.precise
            .pop_front()
            .expect("unexpected precise call")
            .map_err(io::Error::from_raw_os_error)
    }
    fn extended(&mut self, n: SampleCount) -> io::Result<abi::Extended> {
        self.calls.push("extended");
        assert_eq!(n.get(), self.expected_count);
        self.extended
            .take()
            .expect("unexpected extended call")
            .map_err(io::Error::from_raw_os_error)
    }
}

#[test]
fn precise_runtime_success_is_not_inferred_from_caps_and_is_bounded() {
    let mut fake = Fake::new(25);
    // The advertisement is false; runtime success is retained independently.
    fake.precise = (0..25).map(|_| Ok(precise())).collect();
    let report = capture(&mut fake, Method::Auto, count(25));
    assert_eq!(report.completion, Completion::Complete);
    assert_eq!(report.completed_samples, 25);
    assert_eq!(report.offsets.len(), 25);
    assert_eq!(fake.calls.len(), 27);
    assert_eq!(fake.host_calls, 54);
    assert!(!fake.calls.contains(&"extended"));
    assert_eq!(
        report
            .capabilities
            .result
            .value()
            .unwrap()
            .cross_timestamping,
        0
    );
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["offsets"][0]["result"]["value"]["device"]["sec"], "10");
    assert_eq!(
        json["offsets"][0]["host_observation"]["clock"],
        "CLOCK_MONOTONIC_RAW"
    );
    assert_eq!(
        json["offsets"][0]["result"]["value"]["system_clocks"][0],
        "CLOCK_REALTIME"
    );
}

#[test]
fn only_genuine_unsupported_errors_trigger_auto_fallback() {
    for errno in [libc::EOPNOTSUPP, libc::ENOTTY] {
        let mut fake = Fake::new(25);
        let mut advertised = caps();
        advertised.cross_timestamping = 1;
        fake.caps = Ok(advertised);
        fake.precise.push_back(Err(errno));
        fake.extended = Some(Ok(extended(25)));
        let report = capture(&mut fake, Method::Auto, count(25));
        assert_eq!(report.completion, Completion::Complete);
        assert_eq!(report.completed_samples, 25);
        assert_eq!(
            fake.calls,
            ["getcaps", "clock_gettime", "precise", "extended"]
        );
        let Outcome::Error { error } = &report.offsets[0].result else {
            panic!()
        };
        assert_eq!(error.errno, Some(errno));
        assert_eq!(error.kind, FailureKind::Unsupported);
        let OffsetSample::Extended {
            samples,
            returned_clockid,
            ..
        } = report.offsets[1].result.value().unwrap()
        else {
            panic!()
        };
        assert_eq!(*returned_clockid, 0);
        assert_eq!(samples.len(), 25);
        assert_eq!(samples[0].system_before.nsec, 10);
        assert_eq!(samples[0].phc.nsec, 11);
        assert_eq!(samples[0].system_after.nsec, 20);
        assert_eq!(
            samples[0].bracket,
            Bracket::Valid {
                width_ns: "10".into()
            }
        );
    }
}

#[test]
fn permission_device_invalid_and_io_errors_are_not_masked_by_fallback() {
    for errno in [
        libc::EACCES,
        libc::EPERM,
        libc::EIO,
        libc::ENODEV,
        libc::ENOENT,
        libc::ENXIO,
        libc::EINVAL,
        libc::EFAULT,
        libc::EINTR,
        libc::EAGAIN,
        libc::ENOSYS,
    ] {
        let mut fake = Fake::new(1);
        fake.precise.push_back(Err(errno));
        let report = capture(&mut fake, Method::Auto, count(1));
        assert_eq!(report.completion, Completion::Failed, "errno {errno}");
        assert_eq!(fake.calls, ["getcaps", "clock_gettime", "precise"]);
        let Outcome::Error { error } = &report.offsets[0].result else {
            panic!()
        };
        assert_eq!(error.errno, Some(errno));
    }
}

#[test]
fn explicit_precise_never_falls_back_and_explicit_extended_never_probes_precise() {
    let mut fake = Fake::new(1);
    fake.precise.push_back(Err(libc::EOPNOTSUPP));
    let report = capture(&mut fake, Method::Precise, count(1));
    assert_eq!(report.completion, Completion::Unsupported);
    assert_eq!(fake.calls, ["getcaps", "clock_gettime", "precise"]);
    let mut fake = Fake::new(1);
    fake.extended = Some(Ok(extended(1)));
    assert_eq!(
        capture(&mut fake, Method::Extended, count(1)).completion,
        Completion::Complete
    );
    assert_eq!(fake.calls, ["getcaps", "clock_gettime", "extended"]);
}

#[test]
fn partial_precise_failure_retains_prior_samples_and_does_not_switch_methods() {
    for errno in [libc::EOPNOTSUPP, libc::EIO] {
        let mut fake = Fake::new(3);
        fake.precise = [Ok(precise()), Err(errno)].into();
        let report = capture(&mut fake, Method::Auto, count(3));
        assert_eq!(report.completed_samples, 1);
        assert_eq!(report.offsets.len(), 2);
        assert_eq!(
            fake.calls,
            ["getcaps", "clock_gettime", "precise", "precise"]
        );
        assert_ne!(report.completion, Completion::Complete);
    }
}

#[test]
fn unsupported_both_methods_preserves_both_errors() {
    let mut fake = Fake::new(1);
    fake.precise.push_back(Err(libc::ENOTTY));
    fake.extended = Some(Err(libc::EOPNOTSUPP));
    let report = capture(&mut fake, Method::Auto, count(1));
    assert_eq!(report.completion, Completion::Unsupported);
    assert_eq!(report.offsets.len(), 2);
    assert!(report.offsets.iter().all(|o| o.result.is_unsupported()));
}

#[test]
fn prerequisites_fail_without_offset_calls() {
    let mut fake = Fake::new(1);
    fake.caps = Err(libc::EPERM);
    let report = capture(&mut fake, Method::Auto, count(1));
    assert_eq!(report.completion, Completion::Failed);
    assert!(report.clock_read.is_none());
    assert_eq!(fake.calls, ["getcaps"]);
    let mut fake = Fake::new(1);
    fake.read = Err(libc::EIO);
    let report = capture(&mut fake, Method::Auto, count(1));
    assert_eq!(report.completion, Completion::Failed);
    assert_eq!(fake.calls, ["getcaps", "clock_gettime"]);
    let mut fake = Fake::new(1);
    fake.read = Ok(libc::timespec {
        tv_sec: i64::MAX,
        tv_nsec: i64::MAX,
    });
    let report = capture(&mut fake, Method::Auto, count(1));
    assert_eq!(report.completion, Completion::InvalidData);
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(
        json["clock_read"]["result"]["value"]["nsec"],
        i64::MAX.to_string()
    );
}

#[test]
fn backward_invalid_and_reserved_brackets_are_flagged_not_negative_uncertainty() {
    assert_eq!(
        bracket(time(2, 0), time(1, 999_999_999)),
        Bracket::Invalid {
            reason: "backward_host_bracket"
        }
    );
    for bad in [1_000_000_000, u32::MAX] {
        assert_eq!(
            bracket(time(1, bad), time(2, 0)),
            Bracket::Invalid {
                reason: "invalid_host_nanoseconds"
            }
        );
        assert_eq!(
            bracket(time(1, 0), time(2, bad)),
            Bracket::Invalid {
                reason: "invalid_host_nanoseconds"
            }
        );
    }
    let mut before = time(1, 0);
    before.reserved = 1;
    assert_eq!(
        bracket(before, time(2, 0)),
        Bracket::Invalid {
            reason: "nonzero_host_reserved_field"
        }
    );
}

#[test]
fn negative_times_follow_exported_timespec_semantics_and_huge_width_does_not_overflow() {
    assert_eq!(
        bracket(time(-1, 900_000_000), time(0, 100_000_000)),
        Bracket::Valid {
            width_ns: "200000000".into()
        }
    );
    assert_eq!(
        bracket(time(-2, 900_000_000), time(-1, 100_000_000)),
        Bracket::Valid {
            width_ns: "200000000".into()
        }
    );
    assert_eq!(
        bracket(time(i64::MIN, 0), time(i64::MAX, 999_999_999)),
        Bracket::Valid {
            width_ns: "18446744073709551615999999999".into()
        }
    );
    assert_eq!(
        bracket(time(1, 1), time(1, 1)),
        Bracket::Valid {
            width_ns: "0".into()
        }
    );
}

#[test]
fn all_fullwidth_raw_values_survive_json_without_floats() {
    let mut raw = precise();
    raw.device = time(i64::MIN, u32::MAX);
    raw.sys_realtime = time(i64::MAX, 999_999_999);
    raw.device.reserved = u32::MAX;
    raw.rsv = [u32::MAX; 4];
    let json = serde_json::to_value(OffsetSample::precise(raw)).unwrap();
    assert_eq!(
        json["device"]["sec"]
            .as_str()
            .unwrap()
            .parse::<i64>()
            .unwrap(),
        i64::MIN
    );
    assert_eq!(
        json["sys_realtime"]["sec"]
            .as_str()
            .unwrap()
            .parse::<i64>()
            .unwrap(),
        i64::MAX
    );
    assert_eq!(json["device"]["nsec"].as_u64(), Some(u32::MAX.into()));
    assert_eq!(json["device"]["reserved"].as_u64(), Some(u32::MAX.into()));
    assert_eq!(json["reserved"][0].as_u64(), Some(u32::MAX.into()));
    assert_eq!(json["fields_valid"], false);
    let json = serde_json::to_value(PosixTime::from(libc::timespec {
        tv_sec: i64::MIN,
        tv_nsec: i64::MIN,
    }))
    .unwrap();
    assert_eq!(json["sec"], i64::MIN.to_string());
    assert_eq!(json["nsec"], i64::MIN.to_string());
}

#[test]
fn malformed_extended_is_retained_and_never_reported_complete() {
    for change in 0..7 {
        let mut raw = extended(1);
        match change {
            0 => raw.ts[0][0].nsec = u32::MAX,
            1 => raw.ts[0][1].nsec = u32::MAX,
            2 => raw.ts[0][2].sec -= 1,
            3 => raw.clockid = libc::CLOCK_MONOTONIC_RAW,
            4 => raw.n_samples = 26,
            5 => raw.rsv[0] = 1,
            6 => raw.n_samples = 0,
            _ => unreachable!(),
        }
        let mut fake = Fake::new(1);
        fake.extended = Some(Ok(raw));
        let report = capture(&mut fake, Method::Extended, count(1));
        assert_eq!(
            report.completion,
            Completion::InvalidData,
            "change {change}"
        );
        assert!(report.offsets[0].result.value().is_some()); // ioctl succeeded, data did not validate
    }
}

#[test]
fn precise_zero_is_annotated_not_replaced_and_invalid_is_not_fallback() {
    let mut raw = precise();
    raw.sys_monoraw = time(0, 0);
    let OffsetSample::Precise {
        all_zero_fields,
        fields_valid,
        sys_monoraw,
        ..
    } = OffsetSample::precise(raw)
    else {
        panic!()
    };
    assert_eq!(all_zero_fields, ["sys_monoraw"]);
    assert_eq!(sys_monoraw.sec, "0");
    assert!(fields_valid); // structural validity, not a per-field hardware validity guarantee
    raw.device.nsec = u32::MAX;
    let mut fake = Fake::new(1);
    fake.precise.push_back(Ok(raw));
    let report = capture(&mut fake, Method::Auto, count(1));
    assert_eq!(report.completion, Completion::InvalidData);
    assert_eq!(fake.calls, ["getcaps", "clock_gettime", "precise"]);
}

#[test]
fn host_observation_failure_is_visible_without_discarding_device_results() {
    let mut fake = Fake::new(1);
    fake.host_error = Some(libc::EINVAL);
    fake.precise.push_back(Ok(precise()));
    let report = capture(&mut fake, Method::Auto, count(1));
    assert_eq!(report.completion, Completion::Complete);
    let host = &report.offsets[0].host_observation;
    assert_eq!(host.validation, "unavailable_host_bracket");
    let Outcome::Error { error } = &host.before else {
        panic!()
    };
    assert_eq!(error.errno, Some(libc::EINVAL));
}

#[test]
fn host_call_brackets_also_flag_backward_and_invalid_raw_values() {
    for (after_nsec, expected) in [
        (0, "backward_host_bracket"),
        (i64::MAX, "invalid_nanoseconds"),
    ] {
        let mut fake = Fake::new(1);
        fake.caps = Err(libc::EIO);
        fake.host_sequence = [
            libc::timespec {
                tv_sec: 10,
                tv_nsec: 10,
            },
            libc::timespec {
                tv_sec: 10,
                tv_nsec: after_nsec,
            },
        ]
        .into();
        let report = capture(&mut fake, Method::Auto, count(1));
        assert_eq!(report.capabilities.host_observation.validation, expected);
        assert_eq!(
            report
                .capabilities
                .host_observation
                .after
                .value()
                .unwrap()
                .nsec,
            after_nsec.to_string()
        );
    }
}

#[test]
fn unknown_errno_is_exact_and_non_os_validation_has_no_fake_errno() {
    let failure = Failure::from(io::Error::from_raw_os_error(12345));
    assert_eq!(failure.errno, Some(12345));
    assert_eq!(failure.errno_name, None);
    let failure = Failure::from(io::Error::new(
        io::ErrorKind::InvalidData,
        "invalid fake data",
    ));
    assert_eq!(failure.errno, None);
    assert_eq!(failure.kind, FailureKind::InvalidData);
}
