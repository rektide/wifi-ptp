//! Source-specific observations, not a synchronization model or clock servo.

use crate::{
    abi::{self, MAX_SAMPLES},
    device::Backend,
    metadata::{HOST_CLOCK, PosixTime},
    status::Outcome,
};
use serde::Serialize;
use std::io;

#[derive(Clone, Copy, Debug, Default, clap::ValueEnum, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    Auto,
    Precise,
    Extended,
}

#[derive(Debug, Serialize)]
pub struct HostCallBracket {
    pub clock: &'static str,
    pub meaning: &'static str,
    pub before: Outcome<PosixTime>,
    pub after: Outcome<PosixTime>,
    pub validation: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Observation<T> {
    pub operation: &'static str,
    pub host_observation: HostCallBracket,
    pub result: Outcome<T>,
}

fn call<B: Backend, T>(
    backend: &mut B,
    operation: &'static str,
    f: impl FnOnce(&mut B) -> io::Result<T>,
) -> Observation<T> {
    let _span = tracing::info_span!("phc_observation", operation).entered();
    let before = backend.host_time();
    let result = f(backend).into();
    let after = backend.host_time();
    let validation = match (&before, &after) {
        (Ok(a), Ok(b)) => {
            if !(0..1_000_000_000).contains(&a.tv_nsec) || !(0..1_000_000_000).contains(&b.tv_nsec)
            {
                "invalid_nanoseconds"
            } else if (a.tv_sec, a.tv_nsec) > (b.tv_sec, b.tv_nsec) {
                "backward_host_bracket"
            } else {
                "normalized_nonnegative_bracket"
            }
        }
        _ => "unavailable_host_bracket",
    };
    Observation {
        operation,
        host_observation: HostCallBracket {
            clock: HOST_CLOCK,
            meaning: "userspace call bracket, not a hardware cross-latch",
            before: before.map(Into::into).into(),
            after: after.map(Into::into).into(),
            validation,
        },
        result,
    }
}

#[derive(Debug, Serialize)]
pub struct Capabilities {
    pub max_adj: i32,
    pub n_alarm: i32,
    pub n_ext_ts: i32,
    pub n_per_out: i32,
    pub pps: i32,
    pub n_pins: i32,
    pub cross_timestamping: i32,
    pub adjust_phase: i32,
    pub max_phase_adj: i32,
    pub reserved: [i32; 11],
}

impl From<abi::Caps> for Capabilities {
    fn from(c: abi::Caps) -> Self {
        Self {
            max_adj: c.max_adj,
            n_alarm: c.n_alarm,
            n_ext_ts: c.n_ext_ts,
            n_per_out: c.n_per_out,
            pps: c.pps,
            n_pins: c.n_pins,
            cross_timestamping: c.cross_timestamping,
            adjust_phase: c.adjust_phase,
            max_phase_adj: c.max_phase_adj,
            reserved: c.rsv,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PtpTime {
    pub sec: String,
    pub nsec: u32,
    pub reserved: u32,
}

impl From<abi::Time> for PtpTime {
    fn from(t: abi::Time) -> Self {
        Self {
            sec: t.sec.to_string(),
            nsec: t.nsec,
            reserved: t.reserved,
        }
    }
}

fn valid_time(t: abi::Time) -> bool {
    t.nsec < 1_000_000_000 && t.reserved == 0
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Bracket {
    Valid { width_ns: String },
    Invalid { reason: &'static str },
}

/// Uses the inspected kernel export convention (normalized timespec64), not the
/// UAPI comment's sign-magnitude reading. This is width, NOT accuracy/uncertainty.
pub fn bracket(before: abi::Time, after: abi::Time) -> Bracket {
    if before.nsec >= 1_000_000_000 || after.nsec >= 1_000_000_000 {
        return Bracket::Invalid {
            reason: "invalid_host_nanoseconds",
        };
    }
    if before.reserved != 0 || after.reserved != 0 {
        return Bracket::Invalid {
            reason: "nonzero_host_reserved_field",
        };
    }
    let nanos = |time: abi::Time| i128::from(time.sec) * 1_000_000_000 + i128::from(time.nsec);
    let width = nanos(after) - nanos(before);
    if width < 0 {
        Bracket::Invalid {
            reason: "backward_host_bracket",
        }
    } else {
        Bracket::Valid {
            width_ns: width.to_string(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ExtendedSample {
    pub system_before: PtpTime,
    pub phc: PtpTime,
    pub system_after: PtpTime,
    pub phc_fields_valid: bool,
    pub bracket: Bracket,
}

#[derive(Debug, Serialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum OffsetSample {
    Precise {
        device: PtpTime,
        sys_realtime: PtpTime,
        sys_monoraw: PtpTime,
        system_clocks: [&'static str; 2],
        reserved: [u32; 4],
        /// Zero fields are retained; the ioctl gives no per-field validity flag.
        all_zero_fields: Vec<&'static str>,
        caveat: &'static str,
        fields_valid: bool,
    },
    Extended {
        requested_samples: u8,
        returned_samples: u32,
        requested_system_clock: &'static str,
        returned_clockid: i32,
        reserved: [u32; 2],
        arithmetic: &'static str,
        samples: Vec<ExtendedSample>,
        fields_valid: bool,
    },
}

impl OffsetSample {
    pub fn precise(raw: abi::Precise) -> Self {
        let fields = [
            ("device", raw.device),
            ("sys_realtime", raw.sys_realtime),
            ("sys_monoraw", raw.sys_monoraw),
        ];
        let all_zero_fields = fields
            .iter()
            .filter(|(_, t)| t.sec == 0 && t.nsec == 0 && t.reserved == 0)
            .map(|(name, _)| *name)
            .collect();
        let fields_valid = fields.iter().all(|(_, t)| valid_time(*t)) && raw.rsv == [0; 4];
        Self::Precise {
            device: raw.device.into(),
            sys_realtime: raw.sys_realtime.into(),
            sys_monoraw: raw.sys_monoraw.into(),
            reserved: raw.rsv,
            system_clocks: ["CLOCK_REALTIME", "CLOCK_MONOTONIC_RAW"],
            all_zero_fields,
            caveat: "precise is an API name, not measured accuracy; zero fields have no per-field validity indication",
            fields_valid,
        }
    }

    pub fn extended(raw: abi::Extended, requested: SampleCount) -> Self {
        let samples: Vec<_> = raw
            .ts
            .iter()
            .take(raw.n_samples.min(u32::from(MAX_SAMPLES)) as usize)
            .map(|&[before, phc, after]| ExtendedSample {
                system_before: before.into(),
                phc: phc.into(),
                system_after: after.into(),
                phc_fields_valid: valid_time(phc),
                bracket: bracket(before, after),
            })
            .collect();
        let fields_valid = raw.n_samples == u32::from(requested.get())
            && raw.clockid == libc::CLOCK_REALTIME
            && raw.rsv == [0; 2]
            && samples
                .iter()
                .all(|s| s.phc_fields_valid && matches!(s.bracket, Bracket::Valid { .. }));
        Self::Extended {
            requested_samples: requested.get(),
            returned_samples: raw.n_samples,
            requested_system_clock: "CLOCK_REALTIME",
            returned_clockid: raw.clockid,
            reserved: raw.rsv,
            samples,
            fields_valid,
            arithmetic: "width=(after.sec-before.sec)*1e9+after.nsec-before.nsec, normalized timespec64 exports; not an accuracy bound",
        }
    }

    pub fn fields_valid(&self) -> bool {
        match self {
            Self::Precise { fields_valid, .. } | Self::Extended { fields_valid, .. } => {
                *fields_valid
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Completion {
    Complete,
    Unsupported,
    Failed,
    InvalidData,
}

fn failure_completion<T>(result: &Outcome<T>) -> Completion {
    if result.is_unsupported() {
        Completion::Unsupported
    } else {
        Completion::Failed
    }
}

#[derive(Debug, Serialize)]
pub struct Capture {
    pub requested_method: Method,
    pub requested_count: u8,
    pub completed_samples: u8,
    pub completion: Completion,
    pub capabilities: Observation<Capabilities>,
    pub clock_read: Option<Observation<PosixTime>>,
    pub offsets: Vec<Observation<OffsetSample>>,
}

/// Bounded operation count. Driver calls can still block: this is not a hard
/// wall-clock deadline and we cannot safely cancel an ioctl executing in-kernel.
#[tracing::instrument(skip(backend))]
pub fn capture<B: Backend>(backend: &mut B, method: Method, count: SampleCount) -> Capture {
    let capabilities = call(backend, "PTP_CLOCK_GETCAPS", |b| {
        b.capabilities().map(Into::into)
    });
    let completion = failure_completion(&capabilities.result);
    let mut report = Capture {
        requested_method: method,
        requested_count: count.get(),
        completed_samples: 0,
        completion,
        capabilities,
        clock_read: None,
        offsets: Vec::new(),
    };
    if report.capabilities.result.value().is_none() {
        return report;
    }
    let read = call(backend, "clock_gettime(dynamic PHC clock ID)", |b| {
        b.read_time().map(PosixTime::from)
    });
    let read_ok = read
        .result
        .value()
        .is_some_and(|time| time.normalized_nanoseconds);
    report.completion = if read.result.value().is_some() {
        Completion::InvalidData
    } else {
        failure_completion(&read.result)
    };
    report.clock_read = Some(read);
    if !read_ok {
        return report;
    }

    if method != Method::Extended {
        for index in 0..count.get() {
            let observation = call(backend, "PTP_SYS_OFFSET_PRECISE", |b| {
                b.precise().map(OffsetSample::precise)
            });
            let fallback =
                method == Method::Auto && index == 0 && observation.result.is_unsupported();
            let completion = match observation.result.value() {
                Some(sample) if sample.fields_valid() => Completion::Complete,
                Some(_) => Completion::InvalidData,
                None => failure_completion(&observation.result),
            };
            report.offsets.push(observation);
            if fallback {
                break;
            }
            report.completion = completion;
            if completion != Completion::Complete {
                return report;
            }
            report.completed_samples += 1;
        }
        if report.completed_samples == count.get() {
            return report;
        }
    }
    let observation = call(backend, "PTP_SYS_OFFSET_EXTENDED", |b| {
        b.extended(count)
            .map(|raw| OffsetSample::extended(raw, count))
    });
    report.completion = match observation.result.value() {
        Some(sample) if sample.fields_valid() => {
            report.completed_samples = count.get();
            Completion::Complete
        }
        Some(_) => Completion::InvalidData,
        None => failure_completion(&observation.result),
    };
    report.offsets.push(observation);
    report
}

/// One finite batch, constrained at the API boundary as well as at the CLI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampleCount(u8);

impl SampleCount {
    pub fn new(value: u8) -> Result<Self, String> {
        if (1..=MAX_SAMPLES).contains(&value) {
            Ok(Self(value))
        } else {
            Err(format!("sample count must be between 1 and {MAX_SAMPLES}"))
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl std::str::FromStr for SampleCount {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(
            value
                .parse()
                .map_err(|_| "sample count must be an integer from 1 to 25")?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_count() {
        for n in 0..=u8::MAX {
            assert_eq!(SampleCount::new(n).is_ok(), (1..=25).contains(&n));
        }
        for bad in [
            "-1",
            "256",
            "NaN",
            "inf",
            "1.5",
            "0",
            "26",
            "999999999999999999",
        ] {
            assert!(bad.parse::<SampleCount>().is_err(), "{bad}");
        }
    }
}
