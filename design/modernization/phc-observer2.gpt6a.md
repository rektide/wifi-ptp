---
type: ImplementationReport
title: Read-only onboard PHC observation instrument
description: Source, ABI, implementation and verification evidence for a bounded Rust PHC observer, independent of radio timing.
resource: /design/modernization/phc-observer2.gpt6a.md
status: draft
generated: { by: "model:openai/gpt-6-astra", at: "2026-09-06" }
tags: [wiptpn, phc, rust, observation, linux-uapi]
sources:
  - { resource: /design/modernization/observation2.gpt6a.md, title: Authorized observation contract }
  - { resource: "https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/include/uapi/linux/ptp_clock.h", title: Pinned current Linux PTP UAPI }
  - { resource: "https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/ptp/ptp_chardev.c", title: Pinned current Linux PTP handlers }
---

# Architectural checkpoint

The authorized slice is a small **read-only observer of existing onboard PHCs**,
not a PTP daemon, new PHC, radio backend, clock correlation model or servo.
Canonical ticket: **`wiptpn-modern-phc-observe`**, owned by the parent tracker.

The current `libc` crate provides the complete used PTP structures and ioctl
constants, including `ptp_sys_offset_extended.clockid`. Reuse is preferable to
duplicating this UAPI. The independent [C oracle and fixture](/crates/phc-observer/abi/README.md)
check x86-64 and aarch64 layouts, all used field offsets/widths, selected signedness
and request values. No other ABI is claimed. The narrow [Rust ABI module](/crates/phc-observer/src/abi.rs)
wraps only `PTP_CLOCK_GETCAPS`, `PTP_SYS_OFFSET_PRECISE`,
`PTP_SYS_OFFSET_EXTENDED`, and `clock_gettime`.

## Verified source semantics

The archive checkout was absent; inspected the provided local Linux source and
fetched only the two pinned upstream PTP files. The current header is byte-identical
to the local `66498c75…` source. The pinned handler differs only in an unrelated
queue allocation helper (`kzalloc` → `kzalloc_obj` at line 139).

- Header SHA256: `972019a826a8bec0f726eee9c421f483c9c517840756229904e953a13a763acf`.
- Pinned handler SHA256: `413c8bc9ac8605af5d2a5a6712db3cd4f9387838ee0ebd74f04ddbe050a643b8`.
- [GETCAPS](https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/ptp/ptp_chardev.c#L181-L199)
  advertises precise support by callback presence; it does not establish runtime success.
- [Precise handler](https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/ptp/ptp_chardev.c#L317-L344)
  requests realtime and exports device, realtime and monoraw fields. A missing
  driver callback is `EOPNOTSUPP`; driver errors propagate. The initialized
  cross-timestamp structure can retain zero fields; zero is preserved, not
  equated to a valid simultaneous measurement or synthesized “unsupported.”
- [Extended handler](https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/ptp/ptp_chardev.c#L350-L405)
  returns `[system-before, PHC, system-after]`. We request `CLOCK_REALTIME = 0`,
  compatible with the pre-6.12 reserved-field layout. The collector limits count
  to **1–25**, even though this handler checks only the upper bound.
- [Dispatch](https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/ptp/ptp_chardev.c#L504-L580)
  allows these observation requests on a read-only descriptor. Unknown commands
  return `ENOTTY`. Auto fallback is restricted to `EOPNOTSUPP` and `ENOTTY`, not
  `EINVAL`, permissions, I/O errors, disappearance or arbitrary failures.

## Negative times and derived bracket width

The UAPI header says the seconds sign applies to the whole value. **The inspected
export paths instead copy normalized `timespec64` fields**, including from
`ktime_to_timespec64`. The local [negative nanosecond conversion](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/kernel/time/time.c#L530-L555)
explicitly says negative seconds point to the earlier second and nanoseconds
count forward from it. We preserve raw `sec`, `nsec` and `reserved` fields rather
than applying sign-magnitude normalization. Derived bracket width assumes this
observed export convention: `sec * 1_000_000_000 + nsec`, using `i128` arithmetic.
Invalid nanoseconds or reserved fields invalidate derivation; backward realtime
brackets are flagged, never rendered as a negative uncertainty. A nonnegative
bracket width is **not a numerical accuracy guarantee**, nor a bound immune to
realtime clock steps within the bracket.

## Host observation metadata

Following the parent’s common recording direction, operation metadata uses
**`CLOCK_MONOTONIC_RAW`**, explicitly named, plus a recording/session identity and
readable boot ID with errors preserved. These are host call/receipt brackets,
not hardware cross-latches. They do not relabel the ioctl's realtime samples or
join a PHC to radio timestamps. Seconds and derived nanosecond widths are decimal
strings in JSON; raw nanosecond fields retain their exact integer widths.
Device identity and boot ID can identify/link a host: recordings need a privacy
warning and deliberate sharing.

# Cross-references

- [Authorized observation brief](/design/modernization/observation2.gpt6a.md):
  independent management and PHC slices and shared recording constraints.
- [Assessment](/design/modernization/assessment1.gpt6a.md): why instrumentation
  precedes clock estimators and audio precision claims.
- [Linux interfaces](/design/modernization/linux-interfaces0.gpt6a.md): a PHC,
  management timestamping and ordinary packet timestamping are separate capabilities.
- [ABI reproduction](/crates/phc-observer/abi/README.md): independently checked
  source layout evidence, not a hardware-validation claim.

# Implementation checkpoint

The executable and library live under [`crates/phc-observer/`](/crates/phc-observer/README.md),
package/bin **`wiptpn-phc`**, with a minimal root Rust workspace and locked current
dependencies. No root README, index, tracker, wl code or kernel file was changed.
The sole additional root change ignores Cargo's `/target/` output.

- Default/help/completion/list do not open any PHC. Explicit `observe --device
  /dev/ptpN` uses `O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK`, then verifies a
  character device and records fd-derived identity separately from best-effort sysfs.
- [`Backend`](/crates/phc-observer/src/device.rs) exposes only host read, PHC read,
  capabilities, precise and extended. No write, raw ioctl or feature-enable seam.
- Bounded policy and source-specific records are in
  [`observation.rs`](/crates/phc-observer/src/observation.rs). Auto attempts precise
  regardless of advertised callback availability, but only the initial unsupported
  result permits an extended fallback. Failure after any precise sample preserves
  prior samples and stops. Invalid samples retain their raw fields.
- Full-width PTP seconds and all POSIX sec/nsec values use decimal strings;
  PTP u32 nanoseconds/reserved values are exactly representable JSON integers.
  Structurally valid precise zeros remain annotated, not falsely assigned validity.
- Host observation failures do not erase valid device results. They retain exact
  error/validation fields, and a successful device completion is not presented as
  complete provenance or precision. Session/boot ID errors are also retained.
- This is a finite operation count, not guaranteed kernel-call termination.
  The JSON document is emitted after capture; abrupt termination may lose it.
  Streaming capture, clock steering, servos, radio joins and audio are out of scope.

The [crate README](/crates/phc-observer/README.md) documents commands, schemas,
fallback/status policy, clock domains, privacy and exit-code meaning.

# Verification outcome

At implementation checkpoint `822f5af4` (following ABI checkpoint `c55f4541`):

| Check | Result |
|---|---|
| `cargo nextest run --workspace` | **23 passed**, 0 skipped, across four binaries |
| `cargo test --workspace` | **23 passed**; no doctests defined |
| `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| `cargo fmt --all --check` | Pass |
| `cargo check --workspace --all-targets --target aarch64-unknown-linux-gnu` | Pass, compile/type-check only |
| aarch64 `cargo clippy --workspace --all-targets … -- -D warnings` | Pass, no target execution |
| Independent pinned-header C oracle | Both x86-64 and aarch64 fixtures agree |
| ELF object identity (`readelf -h`) | Confirms distinct AMD x86-64 and AArch64 target objects |
| `--help`, default invocation, `list` | Exit 0; default/list report successful empty inventory |
| Explicit absent `/dev/ptp4294967295` | Exit 1, exact `ENOENT`, no capture attempted |

CLI checks were run under `strace` after verifying the absent device path did not
exist (including as a symlink). Default/list never opened a `/dev/ptp…` path. The
absent-device trace shows `O_RDONLY | O_NONBLOCK | O_NOFOLLOW | O_CLOEXEC`, failed
open, and **no PTP ioctl**. Scratch traces/output remain under
`.test-agent/phc-observer/`; boot/session metadata was not promoted into the repo.

The scripted tests cover all bounded count values, C/Rust ABI agreement, the
read-only operation set and selection restrictions, advertised/runtime divergence,
precise success, explicit method selection, genuine unsupported fallback,
permission/EIO/EINVAL/device errors without fallback, mid-batch partial failure,
both methods unsupported, invalid read prerequisites, negative/exported and huge
times, exact JSON values, zero precise fields, invalid/backward/reserved extended
brackets, wrong returned count/clock ID, failed/invalid/backward host metadata, and
missing/empty/invalid sysfs attributes. Tests never open a PHC.

Independent two-axis review was attempted through the required review skill, but
the harness rejected nested subagents at depth limit 1. **Parent independent review
is still needed**; no external review approval is claimed. Particular review seams
are the [small ABI wrappers](/crates/phc-observer/src/abi.rs),
[fallback/validation policy](/crates/phc-observer/src/observation.rs), and
[scripted coverage](/crates/phc-observer/tests/scripted_observation.rs).

**No numerical PHC measurement, physical accuracy result, aarch64 runtime result,
radio-clock correlation or synchronization result is claimed.** No live PHC was
opened, no `ptp4l`/`phc_ctl` was installed, and no daemon, module, pin, PPS or clock
configuration was changed. The next authorized step is parent review of these
observation records, not an automatic servo or live hardware experiment.
