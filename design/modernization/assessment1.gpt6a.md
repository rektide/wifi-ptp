---
type: ArchitecturalAssessment
title: A real start toward Linux Wi-Fi timing and AES67
description: Synthesized outcome, implemented instruments, endpoint and one-way answers, and an opportunity-driven course with preserved alternatives.
resource: /design/modernization/assessment1.gpt6a.md
status: draft
generated: { by: "model:openai/gpt-6-astra", at: "2026-09-06" }
tags: [wiptpn, wifi, ptp, aes67, rust, ath11k, opportunity]
sources:
  - { resource: /design/modernization/direction1.gpt6a.md, title: Clarified user direction }
  - { resource: /design/modernization/trunk1.gpt6a.md, title: Current upstream and hardware evidence }
  - { resource: /design/modernization/protocol0.gpt6a.md, title: Original implementation and synchronization limits }
  - { resource: /design/modernization/aes67-paths1.gpt6a.md, title: Audio interoperability and clock opportunities }
---

# Outcome: build the instruments, not a pretend PHC

**There is a credible project here, and useful code is already committed.** It should be a modern, standard-interface timing effort—not a mechanical reapplication of `ath9k.diff`, nor a new `/dev/ptpN` that hides unproven timestamps.

The user controls Linux/OpenWrt at both ends, names the **Netgear RAX120 v2** as the ath11k AP, and places **PTP for AES67** at the center of the ambition. That AP control is a substantial advantage: we can eventually terminate or regenerate timing at the wireless boundary instead of leaving the AP's Ethernet-to-air queue as an opaque transit delay. It does not remove radio/host correlation or firmware requirements.

The selected first investment is **reusable Rust netlink control/discovery plus passive ath11k observations**. These open several experiments without requiring an early decision that every device must expose the same clock interface. The [Rekon praxis contribution](file:///home/rektide/src/rekon/praxis/README.md) generalizes the method: chase the actual upstream frontier, act on known interfaces now, and preserve other worthwhile courses rather than labeling all uncertainty “later.”

# What is real in the source today

The inspected frontier is **Linux 7.3-rc2**, commit `df2908090cda368b01ff43709f51890076c56157`. All 18 inspected ath11k files are byte-identical to the reproducible local target, `66498c75…`; the relevant nl80211 timestamp-control contract is unchanged. This is a scoped comparison, not a whole-kernel equivalence claim. [Current-trunk evidence](/design/modernization/trunk1.gpt6a.md)

| Backend | Concrete starting point | Useful course | Still not established |
|---|---|---|---|
| **RAX120 v2 / ath11k** | OpenWrt source maps it to IPQ8074/hw2.0 AHB; host monitor support; WMI RX TSF words and existing TX-PPDU statistics | Passive radio observations, common-view/beacon study, firmware-gated AP FTM responder | Continuous readable clock, common RX/TX domain, per-skb/retry TX association, ordinary packet PHC/PTP |
| **Intel iwlwifi** | Real management-frame/ACK timestamp control, event handling and PHC implementations; MVM capabilities are firmware-gated | Standard nl80211 timing experiments; MVM PMSR when separately advertised | Universal device support, ordinary UDP PTP hardware timestamps, RF accuracy; new MLD's PMSR advertisement needs particular scrutiny |
| **Selected MediaTek mt76** | Actual TSF read operations and RX timing metadata | Clock/read-RX and beacon-relative exploration | The inspected paths do not provide the same management timestamp control or a full PTP backend |

**Intel and MediaTek are not fantasy targets; they offer different entry points.** Reuse common transport and observation conventions, not a falsely uniform capability promise.

OpenWrt is its own target: inspected main uses **qualcommax kernel 6.18, wireless backports 7.2 release 2, downstream patches, firmware and board-data packages**. The actual installed image remains unknown. A current upstream patch is not automatically a deployable RAX120 module. The [trunk report](/design/modernization/trunk1.gpt6a.md#3-rax120-v2-primary-source-identity-not-a-guessed-pci-chipset) records the board chain and a downstream monitor-length/logging patch that matters to measurements.

# Answers to the original deployment questions

**Station means the client role in the usual AP/client topology. PTP roles are independent:** an AP need not be the grandmaster, and a station can provide time.

| Situation | What is needed / what benefits |
|---|---|
| Full hardware-timestamped PTP exchange | Correct TX **and** RX timestamps at both PTP terminations, using coherent clocks. The two ends need not use the same driver or patch. |
| Only one endpoint enhanced | It can reduce that endpoint's timestamp error. The other endpoint's software/firmware/queue uncertainty remains; no fixed improvement factor follows. |
| AP merely forwards PTP | It need not implement PTP for ordinary end-to-end transport to pass, assuming network policy permits it. Its queue/residence asymmetry remains; a bridge is not a transparent clock. |
| Controlled AP terminates timing | A promising boundary/gateway topology: isolate the wired reference, local radio mapping and wireless hop. A private management-timing gateway is not automatically an IEEE 1588 boundary clock. |
| Receive-only listener | Useful relative/frequency/common-view methods are possible under stated assumptions. No reverse traffic does not magically reveal unknown one-way delay. |

For a one-way observation, after compatible units/reference points:

```text
receive_time - transmit_time = clock_offset + forward_path_delay
```

One unknown measurement cannot separate those two unknowns. Known/bounded delay, shared reception of the same beacon, or occasional two-way calibration can make a useful service. Rate tracking can also be useful when delay is sufficiently stable. AP beacon TSF is not inherently UTC/TAI. **Two-step PTP** means a later Follow_Up carries the TX timestamp; it is not the same distinction as **two-way** delay measurement. [Protocol/deployment audit](/design/modernization/protocol0.gpt6a.md)

A promising separate course could require less new AP code: existing FTM-responder firmware may supply remote event times in raw FTM frames, while a capable client's management events supply local frame/ACK times. Keep those frames and investigate their exact units, pairing and clock domain rather than retaining only RTT. This is a [bounded synchronization hypothesis](/design/modernization/pmsr-next1.gpt6a.md#addendum-keep-raw-ftm-frames-not-only-range-summaries), not an implemented offset estimator or a claim that the new control alone provides PTP.

# Implemented instruments and their actual claims

## Rust standard-interface work

In `/home/rektide/src/wl-nl80211-nan`:

- Generic `src/timing/` and `handle.timing().set_hw_timestamp(...)`.
- Typed IFINDEX/WDEV peer/all-peer control; enable is a zero-length flag, disable is its absence.
- Existing optional frame/ACK timestamps retain their device-clock meanings and raw attributes.
- Read-only `cargo run --example timing`, merging split wiphy advertisements and showing interface identities. It does not enable timestamps or send frames.

The [implementation report](file:///home/rektide/src/nan-rs/.design/timing/implementation0.gpt6a.md) records code review boundaries and tests. The initial reviewed checkpoint has **165 default tests**, **161 no-default**, **161 smol**, plus passing doctests/Clippy/changed-file formatting. Whole-tree formatting still reports two pre-existing, untouched comment-wrapping differences.

Keep default ACK forwarding for the current convenience request: the library's shared adapter classifies an explicitly forwarded successful ACK as `NetlinkError { code: None }`. This documented existing limitation is separate from the future ACK-aware PMSR request path; no global transport behavior was silently changed.

**Completed follow-on:** the inspector now decodes PMSR/FTM capability advertisements rather than leaving them as raw hex. Separate envelope, family, FTM, role and ranging-type schemas preserve unknown data, duplicates and absent versus zero values. Actual emitted-u8 and documented-u32 antenna counts retain their original widths; role-limit IDs retain their correct nested meaning. Active ranging requests, successful-ACK cookies, results and session ownership remain a separate slice. [Capability implementation report](file:///home/rektide/src/nan-rs/.design/timing/capabilities1.gpt6a.md) · [PMSR opportunity and source requirements](/design/modernization/pmsr-next1.gpt6a.md)

The final Rust checkpoint is `f74804e5`: **178 default tests, 171 no-default, 171 smol, 2 doctests**, with passing Clippy, feature/example checks and changed-file formatting. In addition to the two pre-existing whole-tree formatting differences, strict rustdoc reports six pre-existing broken links outside timing; these were deliberately left untouched. Source-derived fixtures and a no-wiphy runtime check are not radio validation. Parent review covered the nonrecursive schema boundaries, mixed widths, namespace collisions, opaque peer/result retention and inspector semantics; the capability-only slice is complete.

## ath11k kernel patch

[`patches/ath11k/0001-wifi-ath11k-trace-raw-management-rx-time.patch`](/patches/ath11k/0001-wifi-ath11k-trace-raw-management-rx-time.patch) adds one opt-in raw management-RX trace event. It changes only `trace.h` and `wmi.c`, preserves 11 original `u32` fields, and touches no frame contents, firmware commands, RX timestamp status, clock or advertised capability.

Four targeted x86-64 object-build configurations pass: driver tracing on, all tracing off, global tracing on/driver tracing off, and BPF/perf tracing. The patch applies with fuzz zero to both local and pinned-trunk files. **Trunk was not compiled; neither OpenWrt/aarch64 nor a complete module was built.** Strict checkpatch is clean with the intentional no-signoff exemption; the patch is an unsigned review artifact, not a human DCO attestation. [Patch contract and reproduction](/patches/ath11k/README.md)

Host trace time remains **event delivery time**, not a hardware cross-timestamp. This event alone cannot identify a beacon/BSSID, establish TSF units or prove continuity in silence. Those are measurement questions, not omissions to cover with an invented conversion.

The independent [Python/sysfs inventory](/tools/inventory/README.md) is also implemented with 18 passing tests. Python need not be installed on OpenWrt just for this; use the Rust inspector or the documented minimal manual inventory instead.

# How this becomes useful for AES67

Keep four results distinct: **shared reference time, RTP sample identity, real ADC/DAC sample-clock behavior, and delivery before the playout deadline**. A disciplined host clock does not tune a free-running USB DAC, and a larger buffer does not remove indefinite sample-rate drift.

We do not need to write another audio engine first. The inspected **PipeWire** source already offers PHC/TAI-backed graph timing, reference-timestamp receive behavior and explicit sender ASRC/buffering machinery. **GStreamer** offers application-local PTP and reference-timestamp recording; its inspected userspace-timestamp helper is also an alternative baseline if kernel software-TX delivery is missing. These are reusable components, not claims about installed versions or wireless precision. [Detailed audio paths and primary evidence](/design/modernization/aes67-paths1.gpt6a.md)

The most informative bench comparison is:

| Media path | Time reference | What it isolates |
|---|---|---|
| Ethernet | Verified wired reference | Audio engine, SDP/RTP mapping and physical sample-clock baseline |
| Wi-Fi | Keep a wired timing reference | Wireless delivery/deadline behavior without radio-clock uncertainty |
| Wi-Fi | Wireless timing; wired reference only measures | Added wireless-clock phase/rate/holdover error |

Do not let the measurement reference secretly discipline the clock being tested. Preserve packet gaps/deadlines, clock epochs, actual ALSA timestamp type/fallback, buffer state/xruns and ASRC ratio. Until a valid cross-clock relationship is known, report interarrival variation—not falsely precise one-way latency.

# Selected next actions versus enduring alternatives

| Course | Disposition | Why / next decisive evidence |
|---|---|---|
| Reusable Rust timing and capability inspection | **Selected and implemented in coherent slices** | High reuse; discovers actual supporting devices without a PHC bet |
| RAX120 raw RX observation | **Patch implemented; target operation pending** | Exact OpenWrt/firmware/tracing inventory, then a reviewed build/capture plan |
| PMSR request/result instrument | **Concrete adjacent next course** | Typed capabilities first; then ACK-cookie/early-event handling and a supporting peer pair. RTT alone cancels clock offset. |
| Software PTP baseline | **Independent investigation** | Verify actual socket TX/RX timestamp delivery. Generic advertisements did not prove it in the inspected wireless paths. |
| SDP/RTP/audio observation bundle | **High-opportunity next experiment** | Replayable sample/reference records and the three-condition bench, reusing existing media tooling |
| Full ath11k ordinary-packet PTP | **Ambitious preserved course** | Readable continuous clock, coherent conversion, correct TX/RX packet association and standard mac80211/socket exposure |
| Common-view/receive-only relative time | **Distinct useful destination** | Validated beacon/local RX pairing and differential-delay/epoch bounds; valuable even if full PTP succeeds elsewhere |
| Management-timed audio gateway | **Bolder preserved course** | Full peer-event correlation and clock mapping; explicit standard-facing PTP/interoperability boundary |
| MediaTek radio-clock backend or separate timing link | **Preserved alternative** | Actual device inventory and measured local cross-clock costs, not a mandatory hardware replacement |

The map is not a promise to implement every row. The next experiment should make a consequential uncertainty observable or produce reusable behavior; a non-PHC result can be worthwhile in its own right.

# Starting on the actual devices

From `/home/rektide/src/wl-nl80211-nan`, the implemented read-only entry point is:

```sh
cargo run --example timing -- --help
cargo run --example timing
```

On the controlled OpenWrt router, a minimal manual starting report is `ubus call system board` and `iw phy`. Record failures/missing tools rather than installing or reconfiguring automatically. Do not publish full wireless configuration dumps containing credentials. Actual client radio models, firmware and audio device identities will choose the best first peer/bench experiment.

No router was contacted, no live driver was replaced, no host clock was adjusted, and `/usr/local/src/linux` contents were left untouched. This build host has no visible wireless device; all radio precision and AES67 interoperability claims remain untested.

# Ownership, evidence and navigation

Work is committed across `wifi-ptp-now` (research/patches/tools), `wl-nl80211-nan` (generic transport), `nan-rs` (related design reports and NAN-specific integration), and `rekon` (general praxis). Generic timing/audio consumers are not automatically NAN modules.

The canonical Beads tracker remains **`wifi-ptp-now/.beads`**, prefix **`wiptpn`**, epic **`wiptpn-modern`**. No second `wiptpn` store was created. The user-permitted shared-prefix namespace clash is explicitly recorded in `wiptpn-modern-tracker`; qualify repository identity before any future cross-store import/sync.

The supporting documents serve different evidence levels: [ath11k0](/design/modernization/ath11k0.gpt6a.md) traces device paths in depth; [trunk1](/design/modernization/trunk1.gpt6a.md) refreshes those facts and grounds the router/backend matrix; [protocol0](/design/modernization/protocol0.gpt6a.md) critiques the original ABI and explains mathematical/topological limits; [Linux interfaces](/design/modernization/linux-interfaces0.gpt6a.md) separates transport and clock contracts; [AES67 paths](/design/modernization/aes67-paths1.gpt6a.md) prevents an attractive network clock from standing in for physical audio success. Implementation reports and build logs support narrower claims than any of those destinations. The [index](/design/modernization/index.md) is the maintained entry point.
