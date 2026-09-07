# Passive ath11k management-RX timing observation

[`0001-wifi-ath11k-trace-raw-management-rx-time.patch`](/patches/ath11k/0001-wifi-ath11k-trace-raw-management-rx-time.patch)
adds **raw firmware metadata**, not a PHC, packet hardware timestamp interface,
or PTP implementation. It is an AI-authored, unsigned review artifact; no human
Developer Certificate of Origin sign-off has been invented.

## Scope and source identities

- **Local compile target:** Linux commit
  `66498c75b4f8017f62d720d9b59675bdf3abce91` (its Makefile reports 7.2.0),
  exported from `/usr/local/src/linux` without changing that checkout.
- **Separate pinned trunk comparison:**
  `df2908090cda368b01ff43709f51890076c56157`, verified as **Linux 7.3-rc2** in
  the [trunk audit](/design/modernization/trunk1.gpt6a.md). Our two-file application
  check is not a trunk build; the separate audit owns the broader source comparison.
- **Intended hardware investigation:** Netgear **RAX120 v2 running OpenWrt**.
  Primary OpenWrt sources establish the board's **IPQ8074/hw2.0 AHB ath11k**
  family, **aarch64** target, and enabled host monitor-support gate. These
  source-level identities do not prove firmware timing behavior on the actual
  unit. The inspected OpenWrt main at `fe4bb132561130e85cc87f27691e55ca9ac5cd20`
  uses qualcommax **kernel 6.18 + wireless backports 7.2 release 2 + downstream
  patches**, not the unmodified local kernel or Linux 7.3-rc2. The installed
  router's exact build, firmware and patch stack still need inventory. See the
  [primary-source board/stack mapping](/design/modernization/trunk1.gpt6a.md#3-rax120-v2-primary-source-identity-not-a-guessed-pci-chipset).
  Our x86-64/PCI configuration is source-compatibility coverage, **not** an
  aarch64/AHB router build or runtime test.

Only `drivers/net/wireless/ath/ath11k/trace.h` and `wmi.c` change. The hook is in
`ath11k_pull_mgmt_rx_params_tlv()`, immediately after the existing frame-fit
check and before `skb_trim`/`skb_put`/`skb_pull` and frame byte-order correction.
The existing TLV parser has already checked the fixed-header minimum size;
the fixed header and frame pointers have passed the existing presence checks.
No new frame validation policy or packet-path behavior is introduced.

## Event contract

Event: **`ath11k:ath11k_mgmt_rx_time_raw`**.

| Trace fields | Source and representation |
|---|---|
| `device`, `driver` | Existing ath11k `dev_name` / `dev_driver_string` convention |
| `pdev_id` | Original `ev->pdev_id`, preserved as `u32`, not the narrowed host parameter |
| `channel`, `chan_freq`, `rate`, `phy_mode` | Corresponding WMI fields, each raw `u32` |
| `status`, `flags` | Corresponding raw `u32` validity/error/context words; no interpretation |
| `frame_len` | Original `ev->buf_len`, `u32`; not the skb length or a frame read |
| `rx_tsf_l32`, `rx_tsf_u32` | Original low/high WMI words, each `u32`, including zero/high-bit values |
| `tsf_delta` | Original `u32`; no signed cast, unit conversion, addition, or subtraction |

The event follows the existing WMI scalar convention. It neither changes
endianness handling nor reconstructs a counter in the kernel. All numeric
fields are four-byte unsigned trace fields; the two identity strings are the
only variable-length fields. No frame bytes, addresses, sequence fields, or
payload are recorded. Device strings can still identify a system; handle traces
as diagnostic data rather than assume they are anonymous.

**The trace record's host timestamp is delivery/observation time only**, under
the selected host trace clock. It is not a simultaneous host/radio cross-latch,
a bound on firmware transport latency, or an over-air timestamp. Raw-field
units, latch/reference point, clock domain, validity, and continuity remain
unverified. Zero is not automatically invalid, a backward change is not
automatically wrap, and `tsf_delta` is not a proven correction.

This is a normal `TRACE_EVENT`, using the existing tracing-disabled inline
stubs. Its prototype has **12 arguments: `ab` plus 11 `u32` scalars**. That is
the limit of this target's [BPF trace argument conversion](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/trace/bpf_probe.h#L30-L49).
Adding another argument would require revisiting the interface; no such
extension is part of this patch.

There are no new driver allocations, ownership/lifetime changes, firmware
requests, register accesses, RX-status writes, clock adjustments, or capability
advertisements. Enabled tracing still consumes host CPU and trace-buffer space;
passive observation does not mean zero measurement overhead.

## Verification checkpoint

Verified on 2026-09-06 with GCC 15.2.0, GNU make 4.4.1, GNU binutils 2.47,
`ARCH=x86_64`, and at most eight jobs. All build variants use their own
out-of-tree configuration/generated files. Each occupies about 14 MiB.

| Candidate configuration/check | Result |
|---|---|
| Driver tracing on | `modules_prepare`, `wmi.o`, `trace.o`: PASS |
| All tracing off | `modules_prepare`, `wmi.o`: PASS; no ath11k tracepoint references |
| Global tracing on / driver tracing off | `modules_prepare`, `wmi.o`: PASS; no ath11k tracepoint references |
| BPF/perf tracing on | `modules_prepare`, `wmi.o`, `trace.o`: PASS; new BPF callback defined and `bpf_trace_run12` referenced |
| Compiler/build warning/error log scan | No diagnostics in the four final build logs |
| Local forward/reverse patch dry-runs | PASS, `--fuzz=0`, no offsets |
| Pinned-trunk two-file dry-run | PASS, `--fuzz=0`, no offsets; **not compiled** |
| Strict checkpatch, intentional `--no-signoff` | 0 errors, 0 warnings, 0 checks |
| Static patch/contract checks | PASS: patch exactly matches candidate; only the event and approved call added; 11 direct `u32` fields |
| Original checkout selected before/after fingerprints | Identical |

The two touched files fetched from pinned trunk are byte-identical to their
local-base counterparts. That establishes only this two-file application
result, not unchanged surrounding contracts or a trunk build. Independently,
the [trunk audit](/design/modernization/trunk1.gpt6a.md#1-local-to-trunk-delta-no-new-ath11k-time-provider-appeared)
compared all 18 selected ath11k files, including the two touched here, and found
them byte-identical. Neither result is an OpenWrt backports/patch-stack build.

The all-tracing-off `wmi.o` executable `.text` section is byte-identical to its
unpatched baseline under the same resolved configuration. The whole ELF is not
identical: line-number/identifier metadata changes when source lines are added.
No `.ko`, `vmlinux`, or `Module.symvers` was produced. No install/reload, clock
change, live trace enablement, or router operation was performed.

Initial commit **`f13a5910`** preserves `candidate0`, including its four passing
builds and four initial checkpatch style checks. The subsequent `candidate1`
revision only aligns continuation lines and uses the same-line trace macro
opening convention already present in `ath11k_ps_timekeeper`; fields, hook,
and behavior are unchanged. Both candidates and the pristine source/config/
object baseline are preserved separately using independent copy-on-write
source files, never hardlinked mutable files.

Final owned scratch evidence:

- [`candidate1-final-checks1.log`](/.test-agent/kernel-probe/logs/candidate1-final-checks1.log):
  contract, diagnostics, baseline preservation, source fingerprints and artifact checks.
- [`candidate1-tracing-on.log`](/.test-agent/kernel-probe/logs/candidate1-tracing-on.log),
  [`candidate1-tracing-off.log`](/.test-agent/kernel-probe/logs/candidate1-tracing-off.log),
  [`candidate1-driver-tracing-off.log`](/.test-agent/kernel-probe/logs/candidate1-driver-tracing-off.log),
  [`candidate1-tracing-bpf.log`](/.test-agent/kernel-probe/logs/candidate1-tracing-bpf.log):
  complete compiler/preparation commands, config assertions, symbols and hashes.
- [`candidate1-patch-application.log`](/.test-agent/kernel-probe/logs/candidate1-patch-application.log)
  and [`candidate0-trunk-application.log`](/.test-agent/kernel-probe/logs/candidate0-trunk-application.log):
  final application checks plus pinned upstream raw URLs and source checksums.
- [`candidate1-checkpatch-no-signoff.log`](/.test-agent/kernel-probe/logs/candidate1-checkpatch-no-signoff.log):
  strict style result. With the default sign-off check enabled, the sole error
  is the intentionally missing `Signed-off-by`.

Scratch logs are ignored and are not distributed with this tracked patch.
An author self-review found no remaining standards or specification deviation.
Independent nested reviewers could not be launched because the harness limits
subagent depth; this does not replace the parent's/human's review.

## Reproduce safely

Use an **unused** owned scratch destination. Never run these builds with
`-C /usr/local/src/linux`, never point `O=` at its outputs, and never use
`mrproper` or another cleaning target to make the user's checkout suitable.
Required local tools include GCC 15, binutils, make, flex, bison, bc, Perl, and
the host development libraries used by objtool (available in the tested
environment). No compiler or dependency installation is performed here.

The following is a Bash recipe, run from this project's root. It streams the
exact tracked source from Git, rather than copying the user's existing config
or build products. The source repository may have a promisor remote; lazy
fetching is deliberately disabled. If the archive fails, stop and preserve the
failed attempt instead of cleaning or modifying the original source.

```bash
set -euo pipefail
repo=$PWD
work="$repo/.test-agent/kernel-probe/reproduce-new"
patchfile="$repo/patches/ath11k/0001-wifi-ath11k-trace-raw-management-rx-time.patch"
configs="$repo/patches/ath11k/configs"
commit=66498c75b4f8017f62d720d9b59675bdf3abce91
export GIT_OPTIONAL_LOCKS=0 GIT_NO_LAZY_FETCH=1
test ! -e "$work"
mkdir -p "$work/source" "$work/tmp" "$work/logs"
git -C /usr/local/src/linux archive "$commit" |
  tar -x --no-same-owner -C "$work/source"
patch -d "$work/source" --dry-run --batch --fuzz=0 -p1 < "$patchfile"
patch -d "$work/source" --batch --fuzz=0 -p1 < "$patchfile"
patch -d "$work/source" --dry-run --reverse --batch --fuzz=0 -p1 < "$patchfile"

run_make() {
  env -i PATH=/usr/bin:/bin HOME="$HOME" TMPDIR="$work/tmp" LC_ALL=C \
    GIT_OPTIONAL_LOCKS=0 GIT_NO_LAZY_FETCH=1 \
    KBUILD_BUILD_USER=kernel-probe KBUILD_BUILD_HOST=offline \
    KBUILD_BUILD_TIMESTAMP='2026-09-06 00:00:00 +0000' KBUILD_BUILD_VERSION=1 \
    make -C "$work/source" O="$out" ARCH=x86_64 \
    CC=/usr/bin/gcc-15 HOSTCC=/usr/bin/gcc-15 LOCALVERSION= -j8 "$@"
}

for mode in tracing-on tracing-off driver-tracing-off tracing-bpf; do
  out="$work/build-$mode"
  mkdir "$out"
  cat "$configs/x86_64-base.fragment" "$configs/$mode.fragment" > "$out/requested"
  run_make KCONFIG_ALLCONFIG="$out/requested" allnoconfig > "$work/logs/$mode-config.log" 2>&1
  # Enabled requests must survive Kconfig dependency resolution exactly.
  while IFS= read -r setting; do
    grep -Fx -- "$setting" "$out/.config"
  done < <(grep '^CONFIG_' "$out/requested")
  grep -Fx 'CONFIG_ATH11K=m' "$out/.config"
  grep -Fx 'CONFIG_ATH11K_PCI=m' "$out/.config"
  if [[ "$mode" == tracing-bpf ]]; then
    grep -Fx 'CONFIG_BPF_EVENTS=y' "$out/.config"
  fi
  objects=(drivers/net/wireless/ath/ath11k/wmi.o)
  if [[ "$mode" == tracing-on || "$mode" == tracing-bpf ]]; then
    objects+=(drivers/net/wireless/ath/ath11k/trace.o)
  else
    ! grep -q '^CONFIG_ATH11K_TRACING=y' "$out/.config"
  fi
  run_make V=1 modules_prepare > "$work/logs/$mode-prepare.log" 2>&1
  run_make V=1 "${objects[@]}" > "$work/logs/$mode-objects.log" 2>&1
done
```

Do not force `trace.o` into driver-tracing-off configurations: the ath11k
Makefile omits that object there. `wmi.o` checks the disabled call-site stubs.
The `driver-tracing-off` variant leaves global tracing on; `tracing-bpf` enables
the BPF/perf trace-generation path and must resolve `CONFIG_BPF_EVENTS=y`.

Run `scripts/checkpatch.pl --no-tree --strict --no-signoff - < "$patchfile"`
from the exported source. Use **stdin**: this checkpatch version otherwise
auto-detects a Git-tracked patch artifact as a source file and checks the patch
text rather than its kernel changes. `--no-signoff` is intentional for an
unsigned AI-generated review artifact, not a substitute for a human's eventual
DCO review. Inspect `nm -u wmi.o` for the new tracepoint only in enabled variants;
in the BPF variant, `trace.o` should contain
`__bpf_trace_ath11k_mgmt_rx_time_raw` and reference `bpf_trace_run12`.

These are targeted object builds, not a full module link/modpost or kernel
build. `modules_prepare` does not produce a complete `Module.symvers`.

## Next authorized-hardware capture requirements

No deployment is authorized by this document. Before a separate router build
or capture, obtain:

1. **Exact device/software inventory:** RAX120 v2 board identity; actual SoC and
   radio IDs/revisions; bus and pdev/radio mapping; OpenWrt release/build commit,
   kernel/backports/ath11k source revisions and patches; firmware and board-data
   identity; resolved tracing configuration. Use the source-proven
   IPQ8074/hw2.0 AHB mapping as the expected family, not a replacement for
   inventory of the running unit. OpenWrt exposes driver tracing through
   `CONFIG_PACKAGE_MAC80211_TRACING`; verify the actual package/kernel config
   rather than use the x86-64/PCI fragment as a router recipe.
2. **An operator-approved build/recovery plan** for that exact OpenWrt source
   stack. Check this patch against the actual files and cross-compile/link the
   relevant modules before considering installation. The local x86-64 result
   provides neither router ABI compatibility nor a safe deployment procedure.
3. **A capture manifest:** boot/session identity, host endianness, device/driver
   strings, pdev mapping, AP/STA role, interfaces, channel/association state,
   firmware restart history, selected trace clock and event `format`, capture
   start/end markers, buffer sizes, and per-CPU lost/overrun-event statistics.
   Use bounded, access-controlled capture files; account for tracing overhead.
4. **Initial evidence goal:** show that this event appears during expected
   management RX and retains each original firmware word unchanged. Record
   zeros, high-bit values, gaps and discontinuities instead of imposing units,
   wrap rules, or validity assumptions.
5. **Separate frame association evidence when needed:** this scalar event does
   not identify beacons/BSSIDs/sequence numbers. Existing raw WMI capture can
   provide frame context in a separately approved, privacy-controlled session,
   but its offline decoder and byte-order/length validation are another slice.
   Adjacent host trace times alone are not proof of a frame or radio-clock join.
   If the source-supported monitor path is used as a second view, account for
   the [OpenWrt monitor length/flag/warning changes](/design/modernization/trunk1.gpt6a.md#downstream-monitor-behavior-must-be-part-of-the-experiment)
   before assuming frame positions, loss rates or host-delivery behavior match
   unmodified upstream code.
6. **Later controlled state changes:** test association, channel changes,
   power-state changes and firmware recovery only when individually authorized.
   Keep epochs separate. Measuring host delivery time alongside raw words does
   not prove cross-timestamp precision or a continuous clock in silence.

TX/WBM/HTT PPDU probes, raw-WMI decoding, and PHC/socket timestamp integration
remain explicitly out of scope. No AES67/PTP accuracy or sample-clock result is
claimed.

## Cross-references

- [ath11k audit, §7.2](/design/modernization/ath11k0.gpt6a.md#72-recommended-first-kernel-change-scalar-management-rx-observation):
  source-grounded hook, field provenance, and diagnostic-only scope.
- [Current direction](/design/modernization/direction1.gpt6a.md): Rust netlink
  work is the higher-priority opportunity; preserve upstream-trunk and OpenWrt
  paths without relabeling the local compile proof.
- [Trunk and RAX120 v2 audit](/design/modernization/trunk1.gpt6a.md): independently
  establishes Linux 7.3-rc2, unchanged inspected ath11k source, primary OpenWrt
  IPQ8074/hw2.0 AHB/aarch64 mapping, host monitor support, and the distinct
  kernel/backports/downstream-patch composition.
- [Linux interface contract](/design/modernization/linux-interfaces0.gpt6a.md):
  raw observations, PHCs, management timing, and ordinary packet timestamps are
  distinct capabilities.
