# Linux PTP ABI evidence

The Rust boundary reuses `libc`'s PTP definitions, not locally invented layouts.
[`oracle.c`](/crates/phc-observer/abi/oracle.c) independently compiles the Linux
header and exports sizes, alignment, every used member's offset and width,
selected integer signedness and the three observation ioctl numbers. The
[`fixture`](/crates/phc-observer/abi/linux-ptp.json) contains results for native
x86-64 and cross-compiled aarch64. The Rust test compares its actual definitions
to those results and additionally type-checks signed/unsigned fields.

Pinned header: [`torvalds/linux` at df290809 (7.3-rc2)](https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/include/uapi/linux/ptp_clock.h).
SHA256: `972019a826a8bec0f726eee9c421f483c9c517840756229904e953a13a763acf`.
It is byte-identical to `/usr/local/src/linux/include/uapi/linux/ptp_clock.h`
at `66498c75b4f8017f62d720d9b59675bdf3abce91`.

From the repository root, with Clang, `llvm-objcopy` and both target Linux UAPI
header sets installed:

```sh
crates/phc-observer/abi/check-oracle.py \
  --header /usr/local/src/linux/include/uapi/linux/ptp_clock.h
cargo test -p wiptpn-phc libc_matches_independent_c_oracle
```

The script rejects a different header hash. Pass `--write` deliberately to
regenerate the fixture. It extracts compiled `.ptp_abi` object sections without
executing target code; all artifacts stay under `.test-agent/phc-observer/`.
The oracle uses target-specific installed `linux/types.h`, `linux/ioctl.h`
and `asm/*` dependencies, rather than pretending x86 headers prove aarch64.
The recorded run used Debian Clang 21.1.8. No 32-bit or other-architecture claim
is made. C cross-compilation proves the UAPI layout, **not aarch64 runtime or
hardware behavior**.
