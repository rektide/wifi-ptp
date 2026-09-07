# `wiptpn-phc`: read-only PHC observations

A small Linux instrument for **existing** PTP hardware clocks, independent of
Wi-Fi transport. It never sets time, frequency or phase; enables PPS, pins or
external events; loads drivers; or configures a clock daemon. A PHC's existence
does not mean it is synchronized, supplies Wi-Fi timestamps, or represents UTC/TAI.

## Safe entry points

Run from the repository root:

```sh
cargo run -p wiptpn-phc -- --help
cargo run -p wiptpn-phc             # default: sysfs-only list
cargo run -p wiptpn-phc -- list
cargo run -p wiptpn-phc -- completions zsh
```

List reads `/sys/class/ptp` and reports the clock name, expected device path,
resolved device/driver paths and sysfs major/minor text. It never opens a clock
node. Empty inventory is successful; missing/inaccessible sysfs remains an error,
not “no clocks.” Missing per-device attributes retain their own errors. Device
metadata may race hotplug; it is not an atomic binding to a later opened fd.

## Explicit device observation

**Only when an operator deliberately selects a real device:**

```sh
cargo run -p wiptpn-phc -- observe --device /dev/ptp0 --count 5
cargo run -p wiptpn-phc -- observe --device /dev/ptp0 --method extended --count 25
```

`observe` accepts only exact `/dev/ptpN` names, opens `O_RDONLY` with no-follow,
close-on-exec and nonblocking flags, and verifies a character device. Symlink
aliases are deliberately rejected. It records the opened device's major/minor
and process-local fd-derived clock ID, then queries `PTP_CLOCK_GETCAPS`, calls
dynamic-clock `clock_gettime`, and collects one bounded batch:

| Method | Behavior |
|---|---|
| `auto` (default) | Try precise; only an initial `EOPNOTSUPP` or `ENOTTY` falls back to extended. |
| `precise` | Exactly the requested number of precise ioctl calls unless one fails/returns invalid fields. No fallback. |
| `extended` | One extended ioctl requesting the selected sample count. No precise probe. |

Count is always **1–25**, default 5. Successful precise samples followed by failure
are retained and the run stops, rather than silently mixing methods. Capability
advertising is recorded independently: it neither suppresses a runtime probe nor
counts as one succeeding. Capability/read prerequisites failing stop later calls.
There is no user-space retry loop, sleeping interval, legacy `PTP_SYS_OFFSET`
fallback or unbounded capture. This is a finite **operation-count** bound, not a
hard wall-clock deadline: a kernel/driver call can block despite `O_NONBLOCK`.

## Recording contract

Output is one pretty-printed JSON document, schema `wiptpn.phc.list.v1` or
`wiptpn.phc.observe.v1`. `--verbose` adds tracing on stderr. Device-open and each
operation's outcomes distinguish success from errors with **exact numeric errno**,
known symbolic name and a coarse category. Unknown errno numbers are retained.
Invalid returned fields are preserved as a successful syscall with invalid data,
not mislabeled as kernel rejection. Partial records survive ordinary operation
errors. Abrupt process termination can prevent this buffered final report;
streaming/recovery recording is not implemented.

- `sec` is a decimal string everywhere. PTP `nsec` and reserved fields are exact
  `u32` JSON numbers; POSIX `nsec` is a string too, retaining even invalid full-width
  `long` values. Derived widths are decimal `i128`-computed strings, never floats.
- Extended samples keep **system-before, PHC, system-after**, returned count,
  reserved fields, and returned clock ID. The requested system clock is always
  **`CLOCK_REALTIME`**, including compatibility with the pre-6.12 reserved layout.
  Width uses normalized `timespec64` exports (`sec * 1e9 + nsec`), documented against
  the header's conflicting negative-time comment in the [source report](/design/modernization/phc-observer2.gpt6a.md#negative-times-and-derived-bracket-width).
  Bad nanoseconds/reserved fields and backward host brackets are flagged. Width
  is not an accuracy guarantee; even a positive realtime bracket may contain a step.
- Precise keeps raw `device`, `sys_realtime`, `sys_monoraw` and reserved fields.
  **“Precise” names an API, not a measured accuracy.** All-zero fields are annotated,
  not replaced or claimed valid: the API has no per-field validity indicator.
- Every clock operation has an independent host call bracket named
  **`CLOCK_MONOTONIC_RAW`**. That metadata is not a hardware cross-latch or exact
  mapping to an ioctl sample. Invalid/backward/unavailable host metadata is visible.
- A fresh session UUID and boot ID are read from `/proc/sys/kernel/random/uuid`
  and `/proc/sys/kernel/random/boot_id`. Their errors are preserved. IDs and device
  information can identify/link host recordings: **review before sharing**.
- A dynamic clock ID is valid only within the originating process while its fd is
  open; the output ID cannot be reused as a persistent clock handle. Match device,
  boot and session evidence carefully; no radio correlation is derived here.

Exit 0 means list succeeded or all requested device observations completed with
structurally valid fields. Exit 1 means open/operation failure, unsupported sampling,
or invalid device sample data. Clap syntax errors exit 2. Best-effort identity or
host-metadata failures remain nested in otherwise successful output; **exit 0 is
not proof of complete provenance or good clock quality**.

## Architecture and verification

- [`src/abi.rs`](/crates/phc-observer/src/abi.rs): narrow safe wrappers over
  independently checked `libc` PTP types/constants. No generic ioctl method.
- [`src/device.rs`](/crates/phc-observer/src/device.rs): sole open boundary and
  fakeable backend containing only observation operations.
- [`src/observation.rs`](/crates/phc-observer/src/observation.rs): bounded policy,
  raw observation records and validation; not a general clock framework.
- [`src/inventory.rs`](/crates/phc-observer/src/inventory.rs),
  [`src/metadata.rs`](/crates/phc-observer/src/metadata.rs),
  [`src/status.rs`](/crates/phc-observer/src/status.rs): discovery, host identity
  and exact failure preservation.

```sh
crates/phc-observer/abi/check-oracle.py --header /usr/local/src/linux/include/uapi/linux/ptp_clock.h
cargo nextest run --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
cargo check --workspace --all-targets --target aarch64-unknown-linux-gnu
```

The [C oracle](/crates/phc-observer/abi/README.md) independently checks x86-64 and
aarch64 UAPI structures/constants. Rust cross-checking does not execute aarch64
code. Tests use a [scripted backend](/crates/phc-observer/tests/scripted_observation.rs)
and [fake sysfs](/crates/phc-observer/tests/inventory.rs), with scratch under
`.test-agent/phc-observer/`. No tests open a live PHC. This development host has an
empty `/sys/class/ptp`; **no numerical hardware result is claimed**.
