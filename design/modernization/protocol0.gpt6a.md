---
type: ProtocolAudit
title: Wi-PTP mechanisms, endpoint requirements, and one-way limits
description: Source-audited legacy TSF timestamp conversion and clock behavior, deployment choices, and scientifically defensible modern experiments.
resource: /design/modernization/protocol0.gpt6a.md
status: draft
generated: { by: "model:openai/gpt-6-astra", at: "2026-09-06" }
tags: [wifi, ptp, tsf, ath9k, ath11k, protocol, modernization]
sources:
  - id: original-paper
    resource: https://www.usenix.org/system/files/atc21-chen.pdf
    title: "Understanding Precision Time Protocol in Today's Wi-Fi Networks: A Measurement Study"
    author: "Paizhuo Chen and Zhice Yang"
  - id: original-code
    resource: https://github.com/zlab-pub/wifi-ptp/tree/2d452170
    title: Wi-PTP historical implementation
  - id: linux-timestamping
    resource: https://docs.kernel.org/networking/timestamping.html
    title: Linux network timestamping interfaces
  - id: linuxptp
    resource: https://linuxptp.nwtime.org/documentation/ptp4l/
    title: linuxptp ptp4l manual
---

# Situation and conclusions

The [modernization brief](/design/modernization/brief0.gpt6a.md) asks whether the original ath9k approach can become an honest modern Linux implementation, including ath11k, and what deployment is useful when only some equipment can change. This document owns the **protocol and historical-mechanism audit**, not the ath11k capability investigation or a kernel patch. It independently reads the original paper and code, not other new wave documents.

**The useful idea survives: use radio-event counter captures, map that counter into a disciplined clock, and reuse standard PTP. The published patch is not a safe implementation template.** Its timestamp ABI, TSF lifecycle, and experimental traffic modifications must not be inherited wholesale.

Direct answers:

- **AP and station both need it?** For an AP-hosted PTP server and a station-hosted PTP client to obtain fully hardware-timestamped, two-way PTP, both PTP endpoints need usable TX and RX hardware timestamping. They need not use identical drivers, and the PTP server need not be the AP. Ordinary software PTP is an alternative **only if actual software TX/RX timestamp delivery works**. On this target, a source search finds no normal software-TX timestamp helper in mac80211/wireless drivers despite generic capability advertisement; a socket smoke test is a prerequisite, not a formality. [P-method], [P-alt], [K-ts], [LP], [K-sw-advert]
- **Only one endpoint enhanced?** Potentially useful: it removes or reduces that endpoint's timestamp errors, not the remote endpoint's errors or a forwarding AP's residence-time errors. There is no automatic factor-of-two accuracy improvement, and losing an accidental cancellation can expose a bias. A peer still needs to speak PTP for ordinary PTP synchronization. The *modern standard-ABI design* can mix timestamping modes; the historical userspace hacks are not a general mixed-NIC solution. See the error equation and deployment table below.
- **Stock AP only forwarding?** It need not be modified for ordinary end-to-end PTP packet exchange, assuming it forwards the chosen transport. But it is **not a transparent clock merely because it bridges packets**: its unsignaled forwarding delays remain inside the measured path. The paper deliberately avoided that problem by using PTP boundary-clock APs. [P-method]
- **One-way PTP?** Sync plus optional Follow_Up is sufficient to observe **offset plus forward delay**. Absolute offset and unknown one-way delay cannot be separately identified from those observations alone. Known/bounded delay, a frequency-only objective, a shared observed radio event, or an externally anchored beacon clock make useful alternatives possible. None makes unknown delay disappear.
- **TSF is not UTC.** A shared radio counter can be valuable without civil time. UTC/TAI needs an anchor and an explicit mapping; AP restart, reassociation, channel-context changes, or TSF corrections can invalidate that mapping. A `/dev/ptpN` node does not prove correct timestamps, continuity, traceability, or precision. [P-hw], [P-tsf], [P-alt], [LP], [PHC]

Evidence labels used below: **code fact** means directly visible behavior; **paper result** is a measurement or statement scoped to the authors' experiment; **inference** follows from those sources or explicit equations; **proposal** requires implementation/measurement. No radio precision was measured in this audit.

# 1. Separate the roles and the clocks

| Axis | Terms | What it determines |
|---|---|---|
| WLAN role | AP, associated station/client, monitor receiver | Association, beacon/TSF behavior, medium access, power-save behavior. |
| PTP role | Grandmaster (GM), server/master port, client/slave port | Which clock is the reference and which port estimates/adjusts to it. A WLAN station can be PTP server; an AP can be PTP client. |
| PTP topology | Ordinary clock, boundary clock (BC), transparent clock (TC), unaware bridge | Whether timing terminates locally, is regenerated from a disciplined local clock, has forwarding residence time corrected, or is simply forwarded. |
| Timestamp source | Host software timestamp, descriptor/radio counter capture, host completion report | Which physical/software event was observed, in which clock domain. A later report of a previously captured radio event is hardware timestamping; timestamping the report's arrival is not. |
| Clock consumers | Radio TSF, mapped PHC, host system clock, application event clock | Which clock is actually synchronized. Aligning a PHC does not automatically align the host clock or a camera's exposure clock. |

The paper's normal setup happens to combine AP with PTP primary and station with PTP secondary. Its two-AP experiment instead gives **two AP-mode hosts opposite PTP roles**, proving the concepts are distinct within the authors' own experiment. That test used specially arranged broadcast communication; it is not a recipe for ordinary AP-to-AP IP connectivity. [P-method], [P-tsf]

**Two-step is not two-way.** In two-step PTP, a Sync travels from server to client, and a later Follow_Up carries its actual transmission timestamp. Both messages travel in the same direction. In an E2E two-way exchange, the client also sends Delay_Req, and the server returns Delay_Resp carrying the request's receive timestamp. One-step embeds/corrects timing as the Sync is sent and needs suitable transmit hardware; it does not eliminate the delay-measurement question. [P-method], [LP] (`twoStepFlag`)

For that ordinary E2E exchange:

| Observation | Endpoint operation needing a timestamp |
|---|---|
| `t1` | Server transmits Sync. |
| `t2` | Client receives that Sync. |
| `t3` | Client transmits Delay_Req. |
| `t4` | Server receives that Delay_Req. |

Follow_Up and Delay_Resp convey timestamp values; their own delivery instants are not two additional delay-equation measurements. Fully hardware-timestamped E2E therefore needs TX+RX at both terminations, but **a receive-only timing client using an assumed delay does not intrinsically need a TX hardware timestamp**. It still needs the server's meaningful `t1` and its own meaningful `t2`. [P-method]

# 2. What the historical implementation actually does

## 2.1 Paper, repository, and upstream are different baselines

- The paper's §3.1 explicitly says the authors did **not modify linuxptp or the PTP kernel interface**. Its hardware design is a counter-to-time mapping plus local and network clock servos. [P-method], [P-hw]
- This repository's README identifies Linux **4.19.37**, AR9300+ use, and linuxptp base `dd30b3a0d94d1c087066066e5df6bc84e3019b0b`; it explicitly calls its PHC implementation “relatively simple but improper.” The checked-in `linuxptp.patch` demonstrably modifies capability checks, timestamp interpretation, message handling, and burst machinery. [R]
- Consequently, **the 2021 measurements do not validate every hunk of the later published patch**. The paper even presents fixed-spacing burst interpolation as possible future improvement, whereas the tree contains experimental burst code. [P-results], [L-burst]

**Paper results, not a port specification:** §5.2 reports sub-µs mean error and standard deviation in its single-AP hardware test cases, and a long-term Jetson-client run with mean `−0.16 µs` and standard deviation around `0.5 µs`. Cross-AP errors accumulate; strong interference starves the servo of valid packets. Plain TSF synchronization in §6/Table 9 has approximately `−4 µs` bias in that testbed. These are scoped measurements on the described AR9388-based setup, not maximum-error bounds, evidence of raw nanosecond resolution, or promises for another NIC/topology. [P-hw], [P-results], [P-alt]

For historical packet-duration semantics, this audit also checked the matching `v4.19.37` source. For modern API/lifecycle comparisons, the local target is `/usr/local/src/linux` commit `66498c75b4f8017f62d720d9b59675bdf3abce91`, as recorded in the brief. Neither tree was patched or built during this audit.

## 2.2 Exact counter-to-clock conversion

**Code fact:** PCI initialization reads **the low 32 bits of TSF**, gives the cyclecounter a 32-bit mask, sets shift `21`, and sets `mult = clocksource_khz2mult(1000, 21) = 2,097,152,000`. Thus nominally:

```text
one raw tick = one microsecond
ns_delta = (cycle_delta × mult + fractional_accumulator) >> 21
         ≈ cycle_delta × 1000 ns
```

The `timecounter` supplies an extended epoch and fractional bookkeeping. Initialization anchors it to a sample of `ktime_get_real()`, **not to an independently established UTC/PTP reference**. The initial host sample and TSF read are not an atomic cross-timestamp. The PHC is registered at PCI probe and removed at PCI removal. [A-clock], [A-phc]

The clock operations modify the **mapping**, not the radio hardware:

| PHC operation | Actual patch behavior |
|---|---|
| `gettime64` | `timecounter_read()` reads TSF and advances mapped nanoseconds. |
| `settime64` | `timecounter_init(..., desired_ns)` assigns a new software epoch to the current counter value. |
| `adjtime` | Adds the offset to the timecounter's stored nanoseconds. |
| `adjfreq` | First advances time under the old conversion; then sets `cc.mult` to nominal multiplier ± a ppb-derived adjustment. |
| External timestamp/PPS/periodic output | No such capability: counts are zero and `enable` returns `-EOPNOTSUPP`. |

These are **virtual adjustments over a physical counter**, a legitimate architectural technique if continuity and the public ABI are correct. They do not retune the physical TSF oscillator, change the AP's transmitted beacon timestamps, or make another device's raw TSF represent PTP time. This is also not a claim that the patch implements Linux's later generic PHC virtual-clock facility. [A-phc], [LP] (`phc_index`)

## 2.3 Exact packet timestamp path and reference planes

The active path is more problematic than the existence of `ath9k_cyc2hwtstamp()` suggests:

| Stage | Exact active operation | Meaning and evidence |
|---|---|---|
| RX capture | Descriptor `rs_tstamp` supplies a 32-bit TSF value. | The paper describes capture when the last bit is decoded. Historical ath9k marks `mactime` with `RX_FLAG_MACTIME_END`; the modern mac80211 contract defines this as last MPDU symbol, including FCS. This is a reported end-of-frame reference, not host ISR entry. [P-sw], [K-old-rx], [K-mactime] |
| RX patch export | `skb_hwtstamps(skb)->hwtstamp = (u64)(rs.rs_tstamp - 2)` | Subtracts **two raw ticks / two microseconds**, then places the tick count in a field interpreted as nanoseconds. The proper `ath9k_cyc2hwtstamp()` call immediately above it is commented out. The patch supplies no calibration justification for `-2`. [A-rx] |
| TX capture/duration | `ts_tstamp` plus `duration` selected for `ts_rateindex`. | TX descriptor status is the source, not the newly added interrupt timestamp. `duration` comes from descriptor packet-duration fields. In historical legacy OFDM, the duration builder includes preamble, coded payload airtime, and SIFS. [K-old-tx], [K-old-duration], [K-desc] |
| TX patch export | `fns = (u64)(ts->ts_tstamp + ts->duration - 16); hwtstamp = ns_to_ktime(fns)` | The function first converts to PHC time and adds duration, **then overwrites that result** with raw arithmetic. Despite the name `fns`, the result is a microsecond tick count represented as nanoseconds. [A-tx] |
| Userspace socket receive | `timespec_to_tmv(ts[2])`, followed by `ns *= 1000` | Reinterprets every hardware timestamp as raw microsecond TSF, restoring a numerical nanosecond scale but not yet the PHC epoch or disciplined rate. [L-socket] |
| Userspace conversion request | `dirtyts = ((u64)cycle << 32) \| remainder` written to `.../phyN/ath9k/dirtyts` | Sends the integer raw TSF tick and nominal sub-tick nanosecond remainder to a debugfs binary request/reply interface. [L-conv] |
| Kernel debugfs conversion | `timecounter_cyc2time(raw_tsf)` plus `cyclecounter_cyc2ns(1) × remainder / 1000` | Finally produces time in the PHC mapping. The output is stored in shared per-device `ptp_dirtyts` and read back. With the checked-in burst sizes of one, remainder is zero. [A-dbg], [L-burst] |

**TX reference-plane inference, with a limit:** `ts_tstamp + duration - 16` is consistent with shifting a transmit-start capture to **end of transmitted frame** for the paper's ordinary 20 MHz legacy OFDM case, because the historical duration builder includes 16 µs SIFS. ath9k's dynamic-ACK code similarly subtracts PHY-dependent SIFS from legacy duration before comparing TX and ACK timing. But this is **not a verified silicon timing specification for all TX cases**. The patch and paper do not establish which retry attempt is captured, the exact antenna/PHY offset, or correct per-MPDU semantics for an aggregate. Treat the exact arithmetic as proven and its physical interpretation as requiring hardware confirmation. [K-old-duration], [K-old-dynack], [A-tx], [P-tsf]

Hard-coding `-16` is not a universal frame-end normalization: CCK, half/quarter-rate OFDM, and HT duration construction differ. `-2` is an unexplained hardware correction, not a nanosecond-resolution enhancement. A modern endpoint must document and normalize its reference plane. Mixing a Wi-Fi end-of-frame timestamp with an Ethernet or another Wi-Fi start-of-frame timestamp without accounting for serialization can create a directional bias. Identical PHY rates/frame formats were an assumption or compensated quantity in the paper, not a universal WLAN property. [K-old-duration], [K-old-tx], [P-method] (footnote 1)

**No ISR precision claim follows from the extra ISR code.** The patch samples `ktime_get_real()` at `ath_isr()` entry and passes a cached interrupt timestamp to tasklets, but the active added RX/TX timestamp assignments use descriptor values. One cached ISR time can also represent multiple serviced packets; it cannot stand in for individually captured radio events. Standard Linux TX-completion timestamps explicitly describe report arrival, potentially batched, rather than actual TX time. [A-isr], [A-rx], [A-tx], [K-ts] (§1.3.1)

## 2.4 Physical TSF behavior is a separate, hazardous edit

Apart from its virtual PHC operations, the patch comments out **both register writes inside `ath9k_hw_settsf64()`** and suppresses setting `PS_WAIT_FOR_BEACON | PS_BEACON_SYNC` on TSF-out-of-range handling. These are changes to WLAN behavior, not prerequisites of a virtual PHC. They suppress normal callers' ability to set/restore TSF, but do **not** establish that every hardware beacon correction or TSF-reset path has been disabled. The hardware reset-TSF function is a separate operation. [A-state], [A-isr], [K-tsf]

That distinction matters because the paper says disabling station TSF synchronization would disrupt functions such as scheduled transmission and power-save wakeup. Its evaluated normal design **tolerates** beacon-driven TSF updates, rather than claiming they do not exist. Its alternate free-running-counter experiment uses AP mode on both radios. [P-tsf]

The modern target still adjusts/restores TSF around resets, channel contexts, and beacon-slot changes. Globally turning `settsf64()` into a no-op would break those assumptions, and even AP-mode TSF must not be treated as an eternal uninterrupted clock. [K-tsf], [K-beacon]

# 3. Shortcuts and modern-port hazards

| Finding | Why it matters | Required modern direction |
|---|---|---|
| **Hardware timestamp ABI carries raw ticks as nanoseconds.** Userspace repairs the units and calls debugfs. | Stock consumers see false timestamps. The global ×1000 transformation also corrupts genuine Ethernet PHC timestamps if that userspace is used on an ordinary hardware-timestamped NIC. | Return valid nanoseconds in the advertised PHC's domain through standard socket timestamping. Raw-cycle diagnostics belong in an explicitly separate diagnostic interface. [A-rx], [A-tx], [L-socket], [K-ts] (§2.1) |
| **Capability failures are ignored.** Timestamping-mode rejection and `SIOCSHWTSTAMP` errors are bypassed; the interface PHC index is forced. | A device node or permissive daemon can mask unsupported timestamp requests and a wrong clock association. | Correct timestamp capability advertisement/configuration and PHC association; retain stock linuxptp checks. [L-api], [L-hwtstamp] |
| **No independent periodic wrap maintenance is established.** The initialized hrtimer is not started, and its callback is a disabled diagnostic, not a production overflow worker. | TSF32 wraps at `4294.967296 s` (~71.58 min). `timecounter_read()` must occur before a full wrap; packet conversion's nearest-epoch window is only ±`2147.483648 s` relative to the maintained anchor. Normal servo activity may happen to keep it fresh, but daemon inactivity is a real lifecycle case. | Prefer a suitably stable full-width counter where available; otherwise explicit maintenance, rollover tests, and stale-event rejection. [A-clock], [K-timecounter] |
| **Backward TSF corrections look like forward wrap to `timecounter_read()`.** No generation/reset handling is present. | An unsignaled backward step can become a huge positive elapsed interval. Reassociation, AP reboot, suspend, reset, or channel switching can invalidate both live time and queued captures. | Keep raw-counter generation and validity explicit; detect/rebase/reacquire or reject observations across discontinuities. Do not quietly identify a new AP epoch with the old one. [A-clock], [A-phc], [K-timecounter], [K-tsf] |
| **Debugfs conversion is a shared mutable request/reply channel.** I/O results are not checked in userspace. | Concurrent users can overwrite the per-device reply; a clock step between capture and conversion can reinterpret an old packet; short I/O can produce invalid results. Debugfs also ties userspace to ath9k/phy-number paths. | Eliminate it from the normal timestamp ABI. Diagnostic records should carry counter identity, epoch/generation, and capture metadata. [A-dbg], [L-conv] |
| **TX timestamps are emitted before checking `txok`.** Flush callers can pass zeroed status. | Failed/not-transmitted frames can acquire plausible timestamps. For zero status, unsigned `0 + 0 - 16` becomes `4294967280` ticks. Aggregates and retries need separate packet/attempt correlation rules. | Complete only defensible captures; preserve skb/correlation lifetime, distinguish failure/retry/aggregation, and test each path. [A-tx], [K-old-flush] |
| **Batch TX does not actually use its enabled timestamp IDs.** `SOF_TIMESTAMPING_OPT_ID` is enabled, but receive parsing ignores `ee_data`, and `transport_txts()` consumes the next error-queue item for the next message. | Reordered completions can attach the wrong timestamp to a Sync/Delay_Req. Sending in order does not prove radio transmission or completion order. | Match event timestamp to packet identity; use standard robust message handling before optimizing bursts. [L-order], [L-socket], [K-ts] (§1.3.3) |
| **Burst code is not the active sub-µs technique.** `S_BURST_SIZE = D_BURST_SIZE = 1`; `port_burst_interpolate()` returns into least-squares code before its alternate interpolation logic. Slope smoothing is commented out and the offset-window helper is unused. | Do not describe dormant experimental code as tested interpolation or evidence for a precision claim. Increasing constants enables unvalidated ordering, sequence-wrap, loss, and spacing assumptions. | Start with single events and stock servo; evaluate burst estimation separately against independent ground truth. [L-burst], [L-inactive], [P-results] |
| **Sync/Follow_Up handling is rewritten.** The upstream out-of-order FSM is removed; unmatched Follow_Up processing does not immediately synchronize when the matching Sync later arrives. | Reordering and missing packets can delay or lose samples; list ownership/lifetime behavior also needs review. | Keep upstream protocol machinery unless a separately tested feature requires a change. [L-fup] |
| **One-step dispatch is weakened.** Sync sending now always uses deferred-event batch transport instead of selecting the proper one-step transport event. | A mode flag is not proof that hardware inserts a timestamp correctly. | Advertise two-step only unless a real one-step implementation exists. [L-onestep] |
| **Unrelated radio/queue experiments are mixed in.** Rate indices forced to zero, VI queue subtype changed to 5, contention/AIFS changed, queue and burst depths raised, a PCIe control-bit definition changed, and extensive packet-path logging added. | This is not a timing-only patch. It can change throughput, fairness, power use, and behavior far beyond PTP; the debugfs CBR “gated” branch only logs with its control write commented out. | Do not port these edits by default. Isolate intentional experiment knobs and independently justify them. [A-queue], [A-debug-other] |
| **PCI-only integration and old clock APIs.** `ptp.o`/initialization are added for PCI while common RX/TX code accesses the new clock state; the target PHC API has `adjfine`, not the patch's `adjfreq`. | Non-PCI paths and modern build/configuration cannot be assumed safe. A mechanical API rename is far smaller than the lifecycle problem. | Explicit supported-device/bus/config gating, proper failure cleanup, locking, power-state-safe reads, and target-API review. [A-clock], [A-build], [K-phc] |

The most important reuse is therefore a **three-part contract**: a capture belongs to a specific packet/radio event; its counter belongs to a known continuous clock epoch; its exported timestamp is in the same time domain the PHC exposes. Merely finding a field named `tsf` or receiving a firmware completion satisfies none of those contracts by itself. For ath11k, apply these as evidence gates rather than presuming ath9k-equivalent access. [K-ts], [P-alt]

# 4. What can actually be identified?

Define `θ = client time − server time`, let `d_f` and `d_r` be forward and reverse delays **between the chosen timestamp reference planes**, and let `e1..e4` be timestamp errors. Over an interval short enough to neglect skew, or after rate-ratio correction:

```text
x = t2 − t1 =  θ + d_f + e2 − e1
y = t4 − t3 = −θ + d_r + e4 − e3

θ_hat = (x − y)/2
      = θ + (d_f − d_r)/2 + (e2 − e1 − e4 + e3)/2

d_hat = (x + y)/2
      = (d_f + d_r)/2 + (e2 − e1 + e4 − e3)/2
```

This is the paper's four-event model with an explicitly stated opposite offset sign convention. It exposes the assumptions rather than hiding them inside “PTP accuracy.” See [P-method] §2.2 and the local offset calculation in [`ptp/tsproc.c:218–219`](/ptp/tsproc.c#L218).

Implications:

1. **Two-way does not measure asymmetry independently.** It obtains offset under symmetry or externally calibrated asymmetry. Hardware timestamps reduce endpoint uncertainty but cannot identify unknown `d_f − d_r` by themselves.
2. **One improved endpoint is a partial improvement.** Improving server TX/RX attacks `e1,e4`; improving client RX/TX attacks `e2,e3`. The other terms remain. Fixed bias cancellation between old endpoints is not a robust guarantee.
3. **Direct on-air timestamps can exclude local medium-access waiting.** If the TX capture belongs to the successfully received transmission, AP buffering before that capture is not in `t2 − t1`. But a timestamp at a remote wired GM is **before** the transit AP's buffering, so the same buffering remains in the end-to-end path. Correct retry association is essential to the first statement. The paper's power-save discussion is about its AP-local send/receive capture setup, not arbitrary stock forwarding APs. [P-alt]
4. **A software receive/send path measures a different effective path.** Standard TX software timestamps, when implemented, occur before handing the packet to the NIC, while RX software timestamps occur when it reaches the kernel receive stack. Firmware/radio queues, contention, interrupt moderation, and host scheduling are then part of the uncertainty. The paper's tuned ISR software implementation is not equivalent to merely running stock `ptp4l -S`. [P-sw], [K-ts] (§1.3.1)

## 4.1 Strictly one-way observations

With no reverse timing information, `x = θ + d_f` even with perfect endpoint timestamps. For every feasible `a`, `θ' = θ + a` and `d_f' = d_f − a` produce the same `x`. Repetition estimates that sum more reliably; it does not identify its components. Two-step Follow_Up supplies `t1` more accurately but is not a second equation for unknown path delay.

| Extra information or changed objective | What becomes possible | What remains unproved |
|---|---|---|
| **Known forward delay** including timestamp-plane and hardware corrections | Estimate `θ = x − d_known` without client timing transmission. | Delay calibration remains valid under new channel, hardware, rate, forwarding path, and power-save conditions. |
| **Bounded forward delay** `d_min ≤ d_f ≤ d_max` | Report `x − d_max ≤ θ ≤ x − d_min`, enlarged by timestamp uncertainty. | A single exact offset. A defensible interval is better than labeling assumed zero delay as measured. |
| **Frequency-only alignment** with approximately constant/statistically controlled delay | Fit an affine relationship over many source/arrival samples; a constant delay shifts the intercept, not the rate estimate. | Absolute phase/UTC; a trending queue delay can masquerade as clock skew. |
| **Occasional two-way calibration, mostly one-way updates** | Reduce reverse traffic and use holdover/frequency tracking between delay measurements. | This is not an assumption-free permanently one-way method; detect when old calibration expires. |
| **Common-view observation** of the same physical broadcast by multiple receivers | Subtract receiver timestamps to cancel unknown transmit time; estimate relative receiver phase/rate after accounting for differential propagation/receive bias. | UTC without an anchored observer; identical receive pipelines; that two delivered packets really were the same radio transmission. |
| **Beacon TSF observations** from an unmodified AP | Track the AP's arbitrary radio time or compare receivers hearing its beacons; no PTP service on the AP is required. | AP TSF-to-UTC relation, per-model TSF offsets, host-clock correlation, continuity through AP reset/roaming. |

These are mathematical alternatives/proposals, not claims of working ath11k support. The original `fixed_delay` branch already stops sending Delay_Req when its nonzero value is configured and injects that value into the clock's delay filter. It **assumes** delay; it does not measure it. Modern linuxptp exposes `initial_delay`, `delay_mechanism NONE`, and `inhibit_delay_req`, but their documented startup/profile conditions need checking for any selected receive-only configuration. Do not port the old knob as scientific justification or present those options as a fully validated recipe. [L-fixed], [LP]

“Receive-only” also needs a layer qualifier: **no reverse PTP event packets is not necessarily radio silence**. An associated station may still send ACKs, association/maintenance traffic, and ordinary data. A truly passive monitor experiment has different access and reception constraints.

# 5. Deployment decision table

“Enhanced” below means a **correct standard-interface implementation**, not unmodified use of the historical patch. “HW” means usable event timestamps tied to an exposed/mapped clock, not just a readable timer.

| Deployment | Who must change or provide support? | Useful outcome | Main limit / choice |
|---|---|---|---|
| AP is PTP server; station is PTP client; both radio endpoints HW-enhanced | Both AP radio/driver and station radio/driver provide TX+RX HW captures; each runs compatible PTP. | Full two-step, two-way radio-hop PTP; mapped PHCs can be related to system clocks. | Calibrate reference planes; establish clock continuity and an independent error measurement. Closest to paper's normal topology. |
| Same topology, only station enhanced | Station provides HW; AP runs PTP using available software timestamps or some other valid timing implementation. | Reduces station-side timestamp uncertainty. | AP software errors remain. A stock AP with **no PTP service** is not a PTP server just because its beacons contain TSF. |
| Same topology, only AP enhanced | AP provides HW; station runs PTP with usable software timestamps. | Reduces AP-side timestamp uncertainty; could serve multiple commodity clients. | Client-side timestamp path remains limiting; its system/radio power behavior needs measurement. |
| Both endpoints stock | PTP daemons and **smoke-validated** software TX/RX timestamp paths. On this target, a software-TX plumbing change may be needed. | Candidate baseline conventional PTP over UDP/IP; deployment and packet-forwarding proof if actual timestamps arrive. | `ethtool -T` software capability bits do not establish TX delivery. Not the paper's tuned ISR implementation; no paper-level accuracy promise. |
| Wired Ethernet GM → **stock transit AP** → enhanced Wi-Fi station | GM Ethernet NIC can use ordinary HW PTP; station uses its Wi-Fi HW capability. AP only forwards selected traffic. | Mixed Ethernet/Wi-Fi E2E PTP is architecturally possible without changing AP. | AP queue/bridge/radio residence time remains uncorrected and possibly asymmetric; normalization between Ethernet and Wi-Fi timestamp planes matters. |
| Enhanced PTP-server station → stock AP → enhanced PTP-client station | Both station endpoints; AP need not run PTP. | End-to-end PTP through an unaware AP. | Two radio hops plus AP forwarding, not the paper's single radio-hop case; isolation/multicast policies may block it. |
| Wired GM → PTP-capable AP **boundary clock** → station | AP participates in Ethernet and Wi-Fi timing and relates their local clocks; station needs its chosen SW/HW mode. | Separates wired and wireless timing segments; avoids treating AP forwarding queues as an unknown end-to-end transit hop. | Multiple local clocks need synchronization and error accounting; configuring a BC does not synchronize unrelated PHCs automatically. [LP] (`boundary_clock_jbod`), [PHC] |
| Wired GM → AP **transparent clock** → station | AP must capture ingress/egress, relate clock domains, and apply correct residence-time corrections. | Preserves end-to-end GM timing while accounting for AP residence time. | More demanding than “forward PTP”; do not assume stock AP or generic Wi-Fi TC support. Paper chose BC instead. |
| Unmodified AP beacons → enhanced/passive receivers | Receiver access to suitable per-frame TSF metadata, plus local clock correlation if applications need host time. | Wireless **relative clock** or common-view sensor/event alignment with no AP PTP deployment. | Different product from full PTP/UTC. Common-view must match one physical beacon, not separate multicast-to-unicast copies. |
| One-way Sync/Follow_Up server → receive-only PTP client | Server has accurate TX timing; client has accurate RX timing. Client need not provide TX HW for this measurement. | One-way phase with calibrated delay, bounds, or frequency tracking. | Unknown delay/offset remain inseparable. Profile/configuration and anchoring must be explicit. |

Use **E2E** as the first unaware-transit-AP PTP topology to investigate. Peer-delay/P2P and 802.1AS have additional link-peer and transport requirements; link-local P2P multicast addresses are not a promise of traversal through a stock bridge. Check UDP 319/320 delivery, multicast/unicast behavior, client isolation, and whether the AP converts multicast into separately queued unicasts. Unicast can help delivery but does not convert an unaware AP into a TC. [LP] (delay mechanisms and destination addresses), [P-method]

# 6. Practical paths worth preserving

## A. Stock linuxptp baseline before hardware claims

**First gate: advertised software capability is not demonstrated delivery.** The parent identified, and this audit independently confirmed by source search, no matches for `skb_tx_timestamp`, `skb_tstamp_tx`, `skb_tx_software_timestamp`, or `SKBTX_SW_TSTAMP` in the target's `net/mac80211/` or `drivers/net/wireless/`. Generic ethtool defaults advertise `SOF_TIMESTAMPING_TX_SOFTWARE`; the examined `net/core/dev.c` call to `__skb_tstamp_tx` instead reports `SCM_TSTAMP_SCHED`. That scheduler event is not the normal TX-software event expected by PTP. This is a strong reason to investigate missing plumbing, not an exhaustive proof that no differently named fallback exists. Parent owns the broader core-API trace. [K-sw-advert], [K-sw-sched], [K-ts]

**Proposal:** first run an `SO_TIMESTAMPING` UDP smoke test requesting software TX/RX timestamps, read normal receive ancillary data and TX `MSG_ERRQUEUE`, and verify timestamp type, clock, packet identity, and timeout behavior. A positive `setsockopt()` or `ethtool -T` result is insufficient. If normal TX delivery is absent, a small generic **software-timestamp plumbing patch** may be a useful independent slice; do not relabel a scheduler/completion event as radio hardware time.

Only after that gate passes, attempt one PTP session with `time_stamping software` and capture observations without changing clocks initially (`free_running 1`). Retain stock capability checks. This establishes a software baseline if supported, not the paper's ISR modifications, CPU-state policy, or calibration. [LP], [K-ts], [P-sw]

Later clock-steering runs require a deliberate choice of the single process owning each sink clock. `ptp4l` in hardware mode normally disciplines the PHC; `phc2sys` can relate PHC and host time. Do not let two servos unknowingly steer the same clock. These are proposed test settings, **not commands executed on this host**. [LP], [PHC]

## B. Wireless relative time as a first-class result

**Proposal:** offer an application-visible affine conversion from a validated radio counter/event stream to a local monotonic timeline, with uncertainty, BSSID/radio identity, and epoch generation. If the consumer needs “compare camera observations within this BSS” rather than UTC, this can be useful before any PHC or PTP implementation.

For passive beacon work, read both the AP's transmitted TSF field and a **receiver-local** timestamp; do not subtract them blindly. A beacon field and a descriptor end-of-MPDU timestamp refer to different instants. The target mac80211 IBSS code provides a useful precedent: it converts RX timing to the location of the beacon timestamp field at MPDU offset 24. The conversion helper is rate/format-aware and contains explicit HE/EHT caveats; borrowing it is not a promise of exact PHY timing. [K-beacon-capture], [K-rx-convert]

A **common-view recorder** can instead pair the same beacon across receivers and compare their local capture times; the AP need not expose UTC or run extra software. An independently anchored receiver could later associate those events with absolute time, distributing mappings out-of-band rather than requiring precise timing of the mapping messages themselves. This removes transmit-time uncertainty for relative comparison, but not differential propagation, receiver biases, or anchor uncertainty. It also needs a way to timestamp the real application event—network time alone does not prove synchronized exposure or actuation.

## C. Mixed Ethernet/Wi-Fi timing appliance

**Proposal:** keep a conventional Ethernet PHC as the UTC/TAI-capable upstream reference, and treat the Wi-Fi radio as a downstream timing domain. The paper's BC topology is a good decomposition when the AP is modifiable. Explicitly measure Ethernet-PHC ↔ radio-clock correlation, then radio ↔ client, and finally client-radio ↔ application/host clock where needed. [P-hw], [P-method], [PHC]

For an unmodifiable AP, preserve the alternative direct wired-GM-to-client E2E path as a baseline with an honest forwarding-delay error budget. This can still be worthwhile; it simply answers a different performance question than an AP-local radio timestamping experiment.

## D. Mostly one-way service with occasional calibration

**Proposal:** collect frequent receive observations for rate tracking and use sparse two-way measurements or an external reference to refresh delay/phase calibration. Make calibration age and validity visible. This is a practical low-reverse-traffic path; keep it distinct from a “one-way PTP solved unknown delay” claim.

Burst averaging/interpolation can be explored only after packet correlation and generation handling are correct. A 1 µs counter can support an estimator whose average uncertainty is below one tick under favorable noise/dither assumptions; emitting a number with nanoseconds or fitting a line does not create hardware information. Fixed sample phase can make quantization errors correlated, and retransmission/scheduling breaks fixed-spacing assumptions. The paper labels this burst direction future work. [P-results]

## E. TM/FTM as a separate capability path

The paper discusses TM/FTM but reports serious interface/access limitations in its **2021** environment. Do not promote that historical availability statement into a claim about every modern device. Conversely, an advertised FTM ranging feature does not by itself supply arbitrary PTP-packet TX/RX captures, a usable absolute clock, or a host cross-timestamp. Investigate whether a target firmware exposes the raw timing events and correlation needed for synchronization, rather than only a computed distance/RTT. [P-alt]

# 7. Epoch, UTC, and measurement discipline

1. **Name the timescale and anchor.** A free-running TSF has an arbitrary epoch. An AP's beacon embeds radio time, not necessarily host time. The historical PHC's initial `ktime_get_real()` sample is only an approximate local initialization. An Ethernet GM, GNSS/reference input, or a measured mapping from a known host clock can supply an anchor—but those sources have their own error and trust budget. [P-hw], [P-alt], [A-clock]
2. **Do not confuse UTC and PTP timescale.** linuxptp hardware mode uses a PHC on PTP timescale; the system clock follows UTC and `phc2sys` maintains their offset. Software mode normally announces an arbitrary timescale effectively following UTC. Mixed SW/HW deployments must respect the announced timescale and UTC-offset validity. Do not hard-code an example UTC offset as permanent truth or advertise traceability the reference does not have. [LP], [PHC] (both: Time Scale Usage)
3. **Treat discontinuities as events, not outliers to smooth away.** A station can be updated by beacons; the AP can restart with the same BSSID; reassociation changes the reference; firmware/reset/suspend may restart or stop counters. A generation transition should invalidate affected queued packet mappings and initiate reacquisition. The paper's normally small beacon corrections at 100 TU are not evidence that large discontinuities are harmless. [P-tsf], [K-tsf]
4. **Bracket clock reads and preserve the bracket.** The paper chooses the shortest host-before / TSF-read / host-after sample and approximates the capture time by the host midpoint. That reduces random access/scheduling delay; it does not prove symmetric bus latency. The paper explicitly lacked a PCIe analyzer to quantify this. With a genuine capture inside the bracket, half the bracket is a useful conservative midpoint uncertainty component, plus counter quantization and known device effects. A delayed firmware response containing an old cached timestamp may not even satisfy that bracket assumption. [P-hw]
5. **Measure independent error, not only servo residuals.** Report bias, spread, tails/outliers, loss, acquisition/holdover, and discontinuity recovery against a separately justified reference. The paper uses Intel I210 Ethernet timing as its comparison chain; that setup and its assumptions belong with any cited result. Its AR9388/legacy-802.11a, four-exchanges-per-second results do not establish ath11k performance, modern aggregation/OFDMA behavior, or an arbitrary AP's accuracy. [P-method], [P-results]

# 8. Proposed next coherent slice

**Authorize a read-only timestamp-provenance and clock-continuity experiment before authorizing a PHC port.** Keep four artifacts conceptually separate: packet captures, radio-counter observations, host cross-clock samples, and the estimator's output.

Acceptance questions:

1. For each RX/TX candidate, can we name the counter, width, unit, sampling point, clock generation, packet identity, and successful transmit attempt? Can we distinguish a hardware event capture from a host completion time?
2. Can we correlate the radio counter to a local reference with observable uncertainty, without disabling normal WLAN TSF management?
3. What happens across 32-bit wrap, negative/positive TSF steps, AP reboot, association loss/roam, suspend/resume, firmware reset, power save, retries, and aggregation? Which observations must be rejected?
4. Do actual normal software TX timestamps arrive in a socket smoke test, not just advertised capability bits or scheduler/completion records? If not, is a small generic software-plumbing change needed before a stock linuxptp baseline? Can the measurements be collected with clocks left unsteered?

Then choose the smallest supported branch:

- **RX-only credible evidence:** beacon/common-view/relative-clock tooling; do not advertise TX hardware timestamping.
- **Readable clock but no trustworthy packet capture:** clock-correlation diagnostic only; a readable timer is not full PTP.
- **TX+RX capture plus coherent mapping/lifecycle:** implement standard PHC/socket timestamp semantics and try unmodified linuxptp, initially two-step E2E with a constrained tested PHY/aggregation profile.
- **Firmware blocks observation:** document that boundary and test the stock software or mixed-Ethernet topology; do not fill the hardware timestamp field with a software surrogate.

This preserves relative-time and partial-endpoint improvements without committing prematurely to a full ath11k PHC or silently downgrading what “hardware” means.

# Research checks and limitations

- Read the complete original `ath9k.diff` and `linuxptp.patch`, inspected the vendored socket/transport/config/servo paths, and checked historical ath9k duration, RX reference, dynamic-ACK, and flush paths against `v4.19.37` primary source.
- Checked `/home/rektide/archive` before obtaining external repository source. Existing `/home/rektide/archive/zlab-pub/wifi-ptp` was found; it has no `llms.txt`. No matching archived linuxptp or torvalds/gregkh kernel checkout was found in that search; four historical kernel source files were downloaded into ignored scratch, not installed.
- Downloaded and layout-extracted the official 15-page USENIX PDF, including its cover; citations use printed proceedings pages/sections, with PDF-page links below. SHA-256: `488fc265398a154c5ad9ffa3f4dfd383c01a0860020f48c568934fb0b7373255`. Scratch inputs and README live in ignored `.test-agent/legacy/`.
- Python assertions checked the nominal multiplier, microsecond/nanosecond conversion examples, TSF32 wrap/half-range values, unsigned zero-status TX underflow, one-way non-identifiability, two-way asymmetry term, active one-packet burst constants, immediate least-squares return, raw ×1000 socket conversion, absent `ee_data` handling, and the commented physical TSF writes. **Passed.** These are source/arithmetic checks, not packet-execution tests.
- Documentation checks passed: 46 defined source references; 28 local file/line targets; consistent Markdown table column counts; balanced code fences; no control characters. Pandoc parsed the frontmatter and document successfully. These checks do not validate external websites' availability or silicon behavior.
- Consulted the local target's timestamping, PHC/timecounter, mac80211 reference-plane, TSF lifecycle, and beacon-conversion code plus official current linuxptp manuals. Independently confirmed the parent's negative software-TX-helper search and read the generic ethtool advertisement and core scheduler-stamp call. No kernel edits, module builds/loads, interface changes, host-clock changes, RF tests, or tracker mutations were performed.
- Not independently resolved: exact silicon TX capture point/attempt semantics, the origin of the RX `-2` correction, all TSF correction behavior by device mode, and actual target-firmware access. No IEEE specification conformance certification is claimed; PTP behavior is grounded in the paper's model, implementation evidence, and linuxptp/kernel primary documentation.

# Cross-references and primary evidence

- [Modernization brief](/design/modernization/brief0.gpt6a.md): scope, target commit, no-live-mutation boundary, and why ath11k evidence gates matter.
- [Original README](/README.md): historical build target and explicit warning about improper PHC implementation; a provenance source, not a modern deployment guide.
- [Original driver diff](/ath9k.diff) and [userspace diff](/linuxptp.patch): mechanism and hazard evidence. Exact anchors below refer to this historical content; no claim that those hunks reproduce the 2021 measurement binary.

## Paper

[P]: https://www.usenix.org/system/files/atc21-chen.pdf
[P-method]: https://www.usenix.org/system/files/atc21-chen.pdf#page=4
[P-sw]: https://www.usenix.org/system/files/atc21-chen.pdf#page=6
[P-hw]: https://www.usenix.org/system/files/atc21-chen.pdf#page=9
[P-tsf]: https://www.usenix.org/system/files/atc21-chen.pdf#page=10
[P-results]: https://www.usenix.org/system/files/atc21-chen.pdf#page=11
[P-alt]: https://www.usenix.org/system/files/atc21-chen.pdf#page=12

- **P:** [Chen and Yang, USENIX ATC'21][P], *Understanding Precision Time Protocol in Today's Wi-Fi Networks: A Measurement Study*, pp. 597–610.
- **P-method:** [§2.2–3.3, pp. 599–601][P-method]: four timestamps, timestamp errors, same-PHY/compensated-airtime assumption, AR9388/I210 testbed, original software statement, BC rather than transit-TC topology, measurement chain.
- **P-sw:** [§4, pp. 601–603][P-sw]: last-bit RX capture description, ISR software implementation, interrupt moderation, C-states, per-host and per-NIC calibration.
- **P-hw:** [§5.1–5.2.1, p. 604][P-hw]: virtual TSF-time parameters, local/network/local synchronization chain, minimum-bracket method and unverified PCIe symmetry.
- **P-tsf:** [§5.2.1, p. 605][P-tsf]: beacon correction, two-AP free-running experiment, counter jump effects, hardware-specific timestamp biases.
- **P-results:** [§5.2.2–5.3, p. 606][P-results]: interference/loss, cross-AP accumulation, future burst-interpolation suggestion; Tables 4–6 span pp. 605–606.
- **P-alt:** [§5.3–6, p. 607; Table 9 p. 608][P-alt]: power-save/capture distinction, endpoint hardware requirements, raw TSF bias, TM/FTM limitations scoped to the study.

## Historical local implementation

[R]: https://github.com/zlab-pub/wifi-ptp/blob/2d45217058dbba429dcbc4517c83a601a39efac5/README.md#L14-L79
[A-build]: /ath9k.diff#L1
[A-clock]: /ath9k.diff#L441
[A-phc]: /ath9k.diff#L555
[A-rx]: /ath9k.diff#L708
[A-tx]: /ath9k.diff#L882
[A-dbg]: /ath9k.diff#L119
[A-state]: /ath9k.diff#L220
[A-isr]: /ath9k.diff#L338
[A-queue]: /ath9k.diff#L243
[A-debug-other]: /ath9k.diff#L725
[L-api]: /linuxptp.patch#L33
[L-hwtstamp]: /linuxptp.patch#L1558
[L-socket]: /ptp/sk.c#L330
[L-conv]: /linuxptp.patch#L1257
[L-burst]: /linuxptp.patch#L1344
[L-inactive]: /linuxptp.patch#L246
[L-order]: /ptp/transport.c#L90
[L-fixed]: /linuxptp.patch#L478
[L-fup]: /linuxptp.patch#L390
[L-onestep]: /linuxptp.patch#L609

- **R:** [`README.md:14–79`][R], baseline and caveat.
- **A-clock/A-phc:** [`ath9k.diff:441–534`][A-clock], TSF32/timecounter/probe/timer; [`555–669`][A-phc], mapped clock operations and registration.
- **A-rx/A-tx:** [`ath9k.diff:708–722`][A-rx] and [`882–897`][A-tx], active raw exports and TX-success ordering.
- **A-dbg:** [`ath9k.diff:119–173`][A-dbg], shared binary conversion state.
- **A-state/A-isr:** [`ath9k.diff:220–241`][A-state] and [`338–396`][A-isr], suppressed physical writes, TSF-out-of-range flag change, cached ISR timestamp.
- **A-build/A-queue/A-debug-other:** [`ath9k.diff:1–13`][A-build], PCI build wiring; [`243–325`][A-queue], queue experiments; [`725–869`][A-debug-other], PCIe bit, rates, bursts, logs, TX flags. CBR debug handler is at `175–202`; nonaggregate qdepth at `31–38`.
- **L-api/L-hwtstamp:** [`linuxptp.patch:33–54`][L-api], mode rejection disabled; [`1558–1603`][L-hwtstamp], ignored hardware-config error, units, ID option; forced PHC index at `1142`.
- **L-socket/L-order:** [`ptp/sk.c:330–412`][L-socket] and [`ptp/transport.c:90–99`][L-order], receive parser and next-item TX timestamp retrieval.
- **L-conv/L-burst:** [`linuxptp.patch:1257–1280`][L-conv], debugfs I/O; [`1344–1483`][L-burst], least-squares and unreachable alternate interpolation. Active constants: [`ptp/config.h:36–38`](/ptp/config.h#L36).
- **L-inactive:** [`linuxptp.patch:246–330`][L-inactive], commented slope-smoothing call; unused offset-window helper at `99–129`, confirmed against vendored call sites.
- **L-fixed/L-fup/L-onestep:** [`linuxptp.patch:478–491`][L-fixed], assumed delay; [`390–473`, `1003–1098`, `1233–1255`][L-fup], old/new pairing; [`609–738`][L-onestep], deferred TX selection.

## Linux and linuxptp

[K-old-duration]: https://github.com/gregkh/linux/blob/v4.19.37/drivers/net/wireless/ath/ath9k/hw.c#L167-L218
[K-old-tx]: https://github.com/gregkh/linux/blob/v4.19.37/drivers/net/wireless/ath/ath9k/xmit.c#L757-L758
[K-old-rx]: https://github.com/gregkh/linux/blob/v4.19.37/drivers/net/wireless/ath/ath9k/recv.c#L933
[K-old-dynack]: https://github.com/gregkh/linux/blob/v4.19.37/drivers/net/wireless/ath/ath9k/dynack.c#L219-L242
[K-old-flush]: https://github.com/gregkh/linux/blob/v4.19.37/drivers/net/wireless/ath/ath9k/xmit.c#L275-L304
[K-desc]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath9k/ar9003_mac.c#L368-L464
[K-mactime]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/net/mac80211.h#L1568-L1584
[K-tsf]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath9k/hw.c#L3011-L3047
[K-beacon]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath9k/beacon.c#L285-L300
[K-timecounter]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/linux/timecounter.h#L37-L46
[K-phc]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/linux/ptp_clock_kernel.h#L96-L145
[K-beacon-capture]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/mac80211/ibss.c#L1104-L1114
[K-rx-convert]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/mac80211/util.c#L3525-L3676
[K-ts]: https://docs.kernel.org/networking/timestamping.html
[K-sw-advert]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/ethtool/ioctl.c#L70-L80
[K-sw-sched]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/core/dev.c#L4825-L4834
[LP]: https://linuxptp.nwtime.org/documentation/ptp4l/
[PHC]: https://linuxptp.nwtime.org/documentation/phc2sys/

- **K-old sources:** [`gregkh/linux` v4.19.37 duration builder][K-old-duration], [TX duration retrieval][K-old-tx], [RX reference flag][K-old-rx], [PHY-aware dynamic-ACK subtraction][K-old-dynack], and [zero-status flush completion][K-old-flush]. TX rate-duration construction is also at `xmit.c:1323–1356` in that tag. These four downloaded source files establish historical rather than inferred modern semantics.
- **K-desc/K-mactime:** [target AR9003 descriptor decoding][K-desc] and [mac80211 receive timestamp definition][K-mactime]. Local source paths match the URL paths under `/usr/local/src/linux`; local sources were read, not the remote target URLs.
- **K-tsf/K-beacon:** [target TSF reads/writes/reset][K-tsf] and [beacon-slot TSF restoration][K-beacon]. Additional target reset/channel restoration calls are `ath9k/hw.c:1947,1971` and `ath9k/main.c:253`.
- **K-timecounter/K-phc:** [timecounter wrap responsibility][K-timecounter] and [PHC operation contract][K-phc]. `include/linux/timecounter.h:127–161` defines the half-range conversion and does not advance the live anchor; PHC callback fields are at `ptp_clock_kernel.h:205–214`.
- **K-beacon-capture/K-rx-convert:** [beacon-field-position timing precedent][K-beacon-capture] and [format-aware receive timestamp conversion][K-rx-convert], including explicit limits in current HE/EHT handling.
- **K-ts:** [Linux timestamping documentation][K-ts], especially §§1.3.1–1.3.3, 2.1, and 3. Local target documentation read at `Documentation/networking/timestamping.rst:88–203,421–452,536–585`.
- **K-sw-advert/K-sw-sched:** [generic ethtool software capability default][K-sw-advert] and [core `SCM_TSTAMP_SCHED` generation][K-sw-sched]. These explain why the observed advertisement alone does not establish normal TX-software timestamp delivery; the negative wireless/mac80211 helper search is recorded in §6A.
- **LP/PHC:** [Official `ptp4l` manual][LP] and [`phc2sys` manual][PHC], accessed 2026-09-06. Relevant named options are cited inline so changing page layouts do not obscure the evidence.
