use clap::{CommandFactory, Parser, Subcommand};
use serde::Serialize;
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};
use wiptpn_phc::{
    device::{LinuxDevice, OpenedIdentity, SelectedDevice},
    inventory::{self, DiscoveredClock},
    metadata::Session,
    observation::{self, Capture, Completion, Method, SampleCount},
    status::Outcome,
};

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Read-only Linux PHC discovery and bounded observations",
    long_about = "Read-only Linux PHC discovery and bounded observations.\nNo command defaults to sysfs-only list: no /dev/ptpN is opened.\nOnly observe with an explicit /dev/ptpN performs clock reads. No adjustment,\nPPS/pin/event enablement, radio control, module loading or daemon setup.\n\nJSON preserves raw clock fields; precise names an API, not measured accuracy.\nPHC presence does not mean synchronized time or Wi-Fi packet timestamp support.\nRecords include device identities and boot/session IDs that can link host recordings.\nReview before sharing. Host call metadata uses CLOCK_MONOTONIC_RAW, not a cross-latch."
)]
struct Cli {
    /// Diagnostic tracing to stderr; JSON remains on stdout.
    #[arg(long, global = true)]
    verbose: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Enumerate /sys/class/ptp, never open device nodes (also the default).
    List,
    /// Open one exact PHC node O_RDONLY; query caps/time and one bounded batch.
    Observe {
        #[arg(long)]
        device: SelectedDevice,
        /// 1..25; precise makes count calls, extended makes one count-sample call.
        #[arg(long, default_value = "5")]
        count: SampleCount,
        /// Auto tries precise, falling back only on ENOTTY/EOPNOTSUPP before any sample.
        #[arg(long, value_enum, default_value = "auto")]
        method: Method,
    },
    /// Generate shell completion without inventory or device access.
    Completions {
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
}

#[derive(Serialize)]
struct ListReport {
    schema: &'static str,
    session: Session,
    sysfs_root: &'static str,
    clocks: Outcome<Vec<DiscoveredClock>>,
}

#[derive(Serialize)]
struct DeviceReport {
    schema: &'static str,
    session: Session,
    requested_device: PathBuf,
    /// Best-effort sysfs metadata, not an atomic identity binding to the opened fd.
    sysfs_discovery: DiscoveredClock,
    open: Outcome<OpenedIdentity>,
    capture: Option<Capture>,
}

fn emit(value: &impl Serialize) -> Result<(), Box<dyn std::error::Error>> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, value)?;
    writeln!(stdout)?;
    Ok(())
}

fn main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    if cli.verbose {
        tracing_subscriber::fmt()
            .with_writer(io::stderr)
            .without_time()
            .init();
    }
    let complete = match cli.command.unwrap_or(Command::List) {
        Command::Completions { shell } => {
            clap_complete::generate(shell, &mut Cli::command(), "wiptpn-phc", &mut io::stdout());
            true
        }
        Command::List => {
            let session = Session::read();
            let clocks: Outcome<_> = inventory::list(Path::new(inventory::SYSFS_PTP)).into();
            let success = clocks.value().is_some();
            emit(&ListReport {
                schema: "wiptpn.phc.list.v1",
                session,
                sysfs_root: inventory::SYSFS_PTP,
                clocks,
            })?;
            success
        }
        Command::Observe {
            device,
            count,
            method,
        } => {
            let session = Session::read();
            let sysfs_discovery =
                inventory::clock_identity(Path::new(inventory::SYSFS_PTP), device.name());
            let (open, capture) = match LinuxDevice::open(&device) {
                Ok(mut backend) => {
                    let identity = backend.identity.clone();
                    let capture = observation::capture(&mut backend, method, count);
                    (Outcome::Success { value: identity }, Some(capture))
                }
                Err(error) => (
                    Outcome::Error {
                        error: error.into(),
                    },
                    None,
                ),
            };
            let complete = capture
                .as_ref()
                .is_some_and(|capture| capture.completion == Completion::Complete);
            emit(&DeviceReport {
                schema: "wiptpn.phc.observe.v1",
                session,
                requested_device: device.path().to_owned(),
                sysfs_discovery,
                open,
                capture,
            })?;
            complete
        }
    };
    Ok(if complete {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_list_and_device_access_is_explicit() {
        assert!(
            Cli::try_parse_from(["wiptpn-phc"])
                .unwrap()
                .command
                .is_none()
        );
        assert!(Cli::try_parse_from(["wiptpn-phc", "observe"]).is_err());
        assert!(Cli::try_parse_from(["wiptpn-phc", "observe", "--device", "/dev/null"]).is_err());
        for invalid in ["0", "26", "-1", "1.5", "inf"] {
            assert!(
                Cli::try_parse_from([
                    "wiptpn-phc",
                    "observe",
                    "--device",
                    "/dev/ptp0",
                    "--count",
                    invalid
                ])
                .is_err()
            );
        }
        for command in ["settime", "adjust", "pps", "pins", "enable", "serve"] {
            assert!(Cli::try_parse_from(["wiptpn-phc", command]).is_err());
        }
    }

    #[test]
    fn clap_schema_is_consistent() {
        Cli::command().debug_assert();
    }
}
