---
type: Research
title: Modern Linux Wi-Fi timing interfaces are separate capabilities
description: A source-grounded contract for distinguishing PHCs, data-packet timestamps, management-frame timing, and raw radio observations.
status: draft
generated: { by: "model:openai/gpt-6-astra", at: "2026-09-06" }
tags: [linux, mac80211, ptp, timestamping, architecture]
sources:
  - id: linux-baseline
    resource: https://github.com/torvalds/linux/tree/66498c75b4f8017f62d720d9b59675bdf3abce91
    title: Exact local Linux source baseline
---

# The design problem

We want modern Wi-Fi timing without mistaking a familiar interface name for a complete implementation. The initial request and boundaries live in [`brief0.gpt6a.md`](/design/modernization/brief0.gpt6a.md). This document independently examines the Linux interface contract; the ath11k and historical-protocol audits own device feasibility and original Wi-PTP behavior.

All kernel findings below were read from `/usr/local/src/linux` at `66498c75b4f8017f62d720d9b59675bdf3abce91`. Its Makefile says 7.2.0; the commit identity, not a guessed release label, defines our patch target.

**A registered `/dev/ptpN`, a timestamp in radiotap, and hardware timestamps on PTP UDP packets are three different things.** Neither of the first two proves the third. Likewise, an nl80211 operation named `SET_HW_TIMESTAMP` is not the Ethernet/socket timestamp-configuration operation.

# Three existing Linux interfaces

## 1. A clock device: PHC

The PTP class exports a clock that applications can read and adjust using a file-descriptor-derived POSIX clock ID. A driver supplies `ptp_clock_info` and registers it with `ptp_clock_register`. Optional operations can be unsupported. This establishes a **clock API**, not a promise that any packet is timestamped by that clock. See [Linux PTP driver API](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/Documentation/driver-api/ptp.rst#L29-L74).

An adjustable clock need not physically steer the radio oscillator. The target's iwlwifi MVM driver maintains an adjusted time mapping, updates that mapping in `adjfine`, and adds a phase delta in `adjtime`; `settime` explicitly returns `-EOPNOTSUPP`. It also handles wrap tracking. This is useful precedent for separating the synchronization clock from radio scheduling, **not a recommendation to copy its implementation wholesale**. See [iwlwifi MVM clock conversion](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/intel/iwlwifi/mvm/ptp.c#L23-L84) and [clock operations](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/intel/iwlwifi/mvm/ptp.c#L209-L315).

Host/device cross-timestamping is another independent capability. The same driver chooses a firmware synchronized-time request when advertised, otherwise a sampling loop. Merely pairing an asynchronous firmware event with its host callback time does not establish simultaneous sampling. See [iwlwifi cross-timestamp paths](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/intel/iwlwifi/mvm/ptp.c#L86-L195).

## 2. Ordinary data packets: socket hardware timestamping

The standard data path needs all of the following, with honest capability reporting:

- An advertised timestamp provider/PHC and supported TX modes/RX filters.
- Configuration through the current `ndo_hwtstamp_set/get` path (ethtool tsconfig netlink, with legacy ioctl compatibility).
- Incoming hardware timestamps in `skb_hwtstamps(skb)->hwtstamp`.
- Requested outgoing timestamps associated with the correct original packet, retained until a timestamp or terminal failure is known, and returned using the socket timestamp machinery.
- The same clock conversion for packet timestamps and clock reads.

The [kernel timestamping contract](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/Documentation/networking/timestamping.rst#L536-L672) explicitly describes these configuration and delivery requirements. `SKBTX_IN_PROGRESS` is a promise to complete the hardware path, not a convenient way to suppress software timestamps. A late software fallback after hardware failure would silently change timestamp semantics and is explicitly discouraged there.

**The target's shared mac80211 netdev interfaces do not currently provide this complete generic bridge.** Its [ethtool operation table](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/mac80211/ethtool.c#L244-L254) lacks `get_ts_info`; the ordinary, monitor, and 802.3-offload netdev operation tables in [iface.c](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/mac80211/iface.c#L941-L1073) lack `ndo_hwtstamp_set/get`. Consequently a clean ordinary-packet Wi-Fi PTP implementation is potentially a **mac80211 plus driver patch series**, not just a new PHC file inside ath11k. Scope this only after radio observations are proven.

The modern software `SOF_TIMESTAMPING_TX_COMPLETION` option is not a substitute for an over-air timestamp: the [documentation](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/Documentation/networking/timestamping.rst#L100-L150) says it timestamps the kernel's receipt of hardware completion reports, which may batch several packets. This can diagnose host/firmware latency; it cannot erase it.

## 3. Wi-Fi management timing: nl80211

The [nl80211 handler](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/wireless/nl80211.c#L19230-L19250) checks `hw_timestamp_max_peers` and passes a peer-address/enable request through cfg80211. [mac80211 forwards it only when the driver implements `set_hw_timestamp`](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/mac80211/cfg.c#L5906-L5919).

The target's concrete iwlwifi implementation translates this into **TM and FTM protocols for a specific peer**, with a firmware-capability gate and a one-peer restriction. See [peer configuration](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/intel/iwlwifi/mvm/mac80211.c#L6332-L6348) and [firmware command validation](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/intel/iwlwifi/mvm/time-sync.c#L128-L173).

Its timestamp events match a pending management skb using peer and dialog token, convert firmware times, and report frame plus acknowledgment timing through mac80211. See [event correlation and delivery](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/intel/iwlwifi/mvm/time-sync.c#L15-L125). The [nl80211 timestamp attribute definitions](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/uapi/linux/nl80211.h#L2928-L2953) explicitly describe device-clock timestamps and warn of resets on device/firmware restart.

This is a real upstream wireless-timing precedent. It is **not evidence that stock `ptp4l` can hardware-timestamp normal UDP PTP traffic on that interface**, and does not imply ath11k has corresponding firmware support.

# Proposed architectural contract

These are independent axes, not a staircase where one feature implies all the others:

| Capability | Evidence required | Does not establish |
|---|---|---|
| Readable radio clock | Live read path, units, width, domain and reset behavior | Packet event timing |
| RX observation | Which frame/PPDU, reference point, validity, local clock domain | TX timing or UTC |
| TX observation | Actual event point, successful attempt/retry meaning, packet association | A continuous readable clock |
| Host correlation | Cross-latch or bounded sampling method with uncertainty | Network path symmetry |
| Adjustable logical clock | Continuous conversion across frequency changes and explicit epoch handling | Raw radio counter stability |
| Ordinary PTP transport | Working configuration, capability reporting, RX and TX socket delivery | Accuracy under all wireless loads |
| TM/FTM transport | Firmware support, peer control, dialog association and consumer | Ordinary UDP/L2 PTP compatibility |

For a future virtual PHC, the conceptual mapping is `logical_ns = epoch_ns + scale * (raw - anchor_raw)`. This is a design formula, not implementation code. Frequency changes must re-anchor continuously; clock steps, wraps, delayed timestamps from an earlier mapping segment, and firmware restarts require explicit handling. A raw TSF discontinuity must not be silently interpreted as a multi-year wrap or passed to a host-clock servo as a valid time correction.

An observation should preserve raw fields and provenance before interpretation: radio/vdev identity, source event, frame correlation, raw width/unit **when verified**, validity, and an epoch/reset context. A trace record may also contain host trace time, but must label that as host processing time rather than a hardware cross-timestamp.

## Coherent slices worth preserving

1. **Read-only inventory and software baseline.** Identify the actual chip, firmware, kernel, AP/STA role, and advertised interfaces. A missing command is an unavailable observation, not a negative hardware result.
2. **Passive driver diagnostics.** Expose existing candidate observations through opt-in tracing without inventing a PHC, changing firmware commands, or claiming a socket timestamp capability. Prove field behavior on hardware before converting it.
3. **Choose the useful product from evidence.** Receive-only relative radio timing, management-frame measurement, and ordinary-packet PTP have different requirements. Preserve all as options; do not force every experiment through a fictitious `/dev/ptpN`.
4. **Only then add a continuous clock and the appropriate transport integration.** A successful data-PHC route should use standard userspace rather than disable its checks. A management route should explicitly name its userspace/protocol requirements.

Potential module grouping if implementation grows: `clock/` for domain/epoch conversion, `observation/` for RX/TX correlation, and `transport/` for socket versus management delivery. Alternative grouping: per-driver mechanisms with a small mac80211 contract. Neither warrants a generic shared framework before two real backends need it.

# Verification and limits

- Read the target PHC API, socket timestamping documentation, mac80211 operation tables, nl80211 peer timestamp handler, and iwlwifi MVM PHC/time-sync implementation.
- Searched mac80211 for `get_ts_info`, `ndo_hwtstamp_*`, and related hooks; distinguished peer management configuration from data-netdev configuration.
- This document does not test Intel or Qualcomm hardware and makes no timing-accuracy claim.
- The target has `CONFIG_ATH11K=m` but `CONFIG_ATH11K_TRACING` disabled in its existing configuration. A diagnostic trace patch needs a separately enabled test build; the user's existing configuration remains untouched.

# Cross-references

- [`brief0.gpt6a.md`](/design/modernization/brief0.gpt6a.md): user intent, exact baselines, safety boundary, and tracker identity policy.
- [`linuxptp.patch`](/linuxptp.patch): historical bypasses to compare against the modern standard-interface contract, not an integration strategy to retain.

# Addendum: verify the software baseline too

A subsequent source search found **no `skb_tx_timestamp`, `skb_tstamp_tx`, or `SKBTX_SW_TSTAMP` references in either `net/mac80211/` or `drivers/net/wireless/`** at this baseline. The normal software TX timestamp hook is documented and defined in [skbuff.h](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/linux/skbuff.h#L4736-L4752). By contrast, the [generic ethtool helper](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/ethtool/ioctl.c#L70-L79) advertises software TX/RX timestamping. An advertised default must not stand in for actual event delivery.

This negative search is a concrete reason to investigate, not by itself a complete runtime proof that every wireless software-timestamp path fails. Before documenting stock `ptp4l -S` as a working baseline, use a socket test that requests timestamps and verifies the TX error queue and RX ancillary data without adjusting any clock. Distinguish ordinary `TX_SOFTWARE`, scheduler `TX_SCHED`, and `TX_COMPLETION`; obtaining one does not demonstrate another. Test normal and 802.3-offload paths where supported.

**`wiptpn-modern-software`** tracks this verification and, if necessary, a separate minimal software timestamp-plumbing patch. This can provide a useful broadly applicable result independently of whether ath11k firmware ultimately permits full hardware PTP.

# Addendum: reuse virtual-clock machinery only after proving its parent clock

There is a promising alternative to growing a private affine-clock framework in each wireless driver: Linux already implements [PTP virtual clocks](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/ptp/ptp_vclock.c). These provide phase/frequency adjustment using `timecounter`, inherit supported parent cross-timestamp operations, and can convert packet timestamps through `ptp_convert_timestamp`. The [parent-clock API](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/linux/ptp_clock_kernel.h#L134-L160) distinguishes a free-running cycle counter from adjusted clock reads. This is an option to evaluate, **not implemented ath11k support**.

The fit has important constraints. At this baseline the vclock's [`cyclecounter` masks to 32 bits of its nanosecond input and refreshes every two seconds](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/ptp/ptp_vclock.c#L149-L189). Its raw read wrapper calls the parent's `getcycles64` but does not propagate that callback's error. A parent that is only an occasionally arriving firmware event, can return stale/failed samples, or jumps with BSS synchronization is therefore **not automatically a safe parent**. Missing reads, stalls, suspend, reset, and recovery must be addressed before using this machinery. Generic reuse does not remove the radio-clock proof obligation.

The design opportunity remains attractive: leave radio scheduling time alone, expose a verified stable raw domain, and discipline a separate logical time domain for applications. Evaluate generic vclocks versus a driver-owned conversion only once the hardware evidence establishes which invariants actually hold.
