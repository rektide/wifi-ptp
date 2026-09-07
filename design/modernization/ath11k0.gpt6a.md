---
type: Research
title: ath11k radio-time evidence and a diagnostic-first modernization path
description: Source-level audit of ath11k timestamp provenance, reachable firmware paths, chip differences, and the minimum defensible clock diagnostic.
resource: /design/modernization/ath11k0.gpt6a.md
status: draft
generated: { by: "model:openai/gpt-6-astra", at: "2026-09-06" }
tags: [ath11k, wifi, ptp, tsf, firmware, timestamping, wiptpn]
sources:
  - id: target-linux
    resource: https://github.com/torvalds/linux/tree/66498c75b4f8017f62d720d9b59675bdf3abce91
    title: Exact local Linux target, inspected at /usr/local/src/linux
  - id: modernization-brief
    resource: /design/modernization/brief0.gpt6a.md
    title: Modern Wi-Fi PTP investigation brief
---

# Scope and verdict

The user wants to redo the historical [`zlab-pub/wifi-ptp`](https://github.com/zlab-pub/wifi-ptp) against modern Linux, with **ath11k treated as a real feasibility target rather than an ath9k substitution**. This independent research follows the [brief](/design/modernization/brief0.gpt6a.md). It does not read other investigation-wave documents, modify the kernel, implement a PHC, or claim radio validation.

**Recommendation: authorize passive timestamp diagnostics, not a full ath11k PHC yet.** The target has genuine, reachable sources of time-bearing metadata. It does **not** connect them into an independently readable, continuous clock plus correctly correlated RX/TX hardware timestamps for ordinary PTP packets.

The strongest findings are:

1. **Management RX is the smallest cross-chip probe.** WMI delivers `rx_tsf_l32`, `rx_tsf_u32`, and `tsf_delta`; the host parser discards the low/high TSF words and does not turn the delta into a timestamp. The existing raw WMI trace already sees them. A small scalar tracepoint after existing validation can expose them without sending any new firmware command. [R1][mgmt-layout] [R2][mgmt-parse] [R3][wmi-dispatch]
2. **Monitor RX already exports 64-bit TSFT**, reconstructed from an RXPCU PPDU-end TLV and assigned to mac80211 `mactime`. This is not ordinary socket hardware timestamping, not an on-demand clock read, and not supported as a monitor interface on all ath11k chips. [R4][monitor-tsft] [R5][monitor-deliver] [R6][chip-table]
3. **Ordinary RX descriptors contain an unused 32-bit PPDU-start timestamp.** Its comment says when the PPDU started on the medium, but does not establish units, counter domain, continuity, or a timestamp for each contained MPDU/MSDU. [R7][rx-layout] [R8][rx-semantics] [R9][normal-rx]
4. **TX has more leads than “no timestamps,” but fewer guarantees than “PTP capable.”** WBM completions contain an unused `rate_stats.tsf`. More importantly, default-requested HTT common PPDU statistics carry `ppdu_start_tstmp_us` and scheduler timestamps through a reachable parser. Neither path currently produces a hardware timestamp associated with a network skb. [R10][wbm-layout] [R11][tx-parse] [R12][ppdu-layout] [R13][ppdu-default] [R14][ppdu-parse]
5. **Do not misidentify `timestamp_us` as a management-TX completion field in this tree.** The management completion has only `desc_id/status/pdev_id/ppdu_id/ack_rssi`. `timestamp_us` belongs to the separate **CFR peer capture event**, whose implementation and hardware/firmware gates are real, but whose purpose is channel-response capture, not arbitrary PTP TX. [R1][mgmt-layout] [R15][cfr-layout] [R16][cfr-event] [R17][cfr-gates]
6. **TSF request/report constants do not constitute TSF access.** The named TSF command/event families are header-only in ath11k; there are no registered TSF read/adjust hooks, PHC registration, PMSR initiator hooks, or TM/FTM timestamp-control hook. There **is** a firmware-service-gated FTM responder toggle. [R18][tsf-enums] [R3][wmi-dispatch] [R19][ath11k-ops] [R20][ftm-toggle]

## Source baseline and evidence labels

- Target: `/usr/local/src/linux`, commit **`66498c75b4f8017f62d720d9b59675bdf3abce91`**; local `Makefile` reports **7.2.0**. This labels the exact source, not a claim that a version is released.
- Running kernel: **`7.1.0-debplus.1`**, not the target. `/sys/class/ieee80211` and `/sys/class/ptp` were empty during this investigation. No local radio experiment was possible.
- A scoped `git diff --stat HEAD` for ath11k and the core timestamp-interface files inspected here was empty. Source links below are pinned to that commit; local paths and line ranges are the authoritative inspection coordinates.
- `~/archive/torvalds/linux` was checked first and absent; the explicitly supplied source tree was used. `~/archive/zlab-pub/wifi-ptp` exists; no `llms.txt` was present there. No external repository was fetched.

Throughout:

- **Implemented** means a source path exists and is reached from its dispatcher/configuration path, not that every firmware populates the field correctly.
- **Declared** means a structure, constant, or service ID exists; no operational promise follows.
- **Unresolved** means the inspected host source does not establish a required semantic property.
- **Proposal** means future work requiring parent/user authorization.

# 1. Capability map: keep the clocks and delivery paths separate

| Path | Field and representation | What the target actually does | What it does not establish |
|---|---|---|---|
| Ordinary data RX | `rx_msdu_start_*.ppdu_start_timestamp`, `__le32` | Descriptor has the field; normal RX reads channel/rate/decapsulation metadata but never this field | Units, TSF vs another PHY timer, wrap epoch, per-MPDU position, socket timestamp |
| Monitor status RX | `ppdu_start_ts`, `__le32`, parsed into `ppdu_ts`; separate 64-bit `tsft` from PPDU-end | Parses both when corresponding TLVs arrive; monitor frame delivery exports **`tsft`**, not `ppdu_ts` | Equality of the two clocks, continuous availability, universal monitor support |
| WMI management RX | `rx_tsf_l32/u32`, two `u32`; `tsf_delta`, `u32` | Receives the layout; copies delta into a host structure but never uses it to timestamp; omits low/high words | Whether TSF is local free-running, vdev-adjusted, AP-synchronized, valid for every frame, or sampled at which frame position |
| TQM/WBM data TX completion | `hal_tx_rate_stats.tsf`, `u32` | Ring entry copied to software completion FIFO; parser uses `rate_stats.info0`, not `tsf` | That the word is valid on every completion or denotes actual TX rather than another execution point |
| Firmware-overlaid HTT TX completion | Four `u32` info words | Parses ACK state/RSSI, peer and descriptor association | A documented timestamp field or an ordinary hardware TX timestamp |
| HTT PPDU TX statistics | Header `timestamp`; common `ppdu_start_tstmp_us`, two scheduler times, FES duration, all `u32` | Default configuration requests common statistics; parser copies common TLV; consumers update peer statistics | Correlation to every original skb/retry, same clock as RX, wire position, bounded loss/delivery |
| WMI management TX completion | `desc_id/status/pdev_id/ppdu_id/ack_rssi` | Resolves `desc_id` to skb and reports ACK status; even `ppdu_id` is not copied by the event puller | A timestamp; there is **no** `timestamp_us` or TSF member in this target structure |
| WMI CFR capture | `timestamp_us`, `rx_start_ts`, counter, correlation data | Copies fields, correlates CFR DMA data with PPDU event, relays metadata including `timestamp_us` | General management/data TX timestamping or a PHC clock-read primitive |
| WMI scan event | `tsf_timestamp`, `u32` | Copies it, uses the event for scan state transitions | On-demand low-latency clock read or host/radio cross-timestamp |

Sources: [RX descriptors][rx-layout], [normal RX][normal-rx], [monitor start parser][monitor-start], [monitor TSFT parser][monitor-tsft], [WMI layouts][mgmt-layout], [TX descriptors][wbm-layout], [TX processing][tx-parse], [HTT layout][ppdu-layout], [HTT parsing][ppdu-parse], [CFR layout][cfr-layout], [CFR processing][cfr-event], [scan parsing][scan-parse]. The distinctions in the last column are the evidence limits, not findings that hardware can never support the feature.

The useful conceptual separation is:

```text
radio observation ── firmware/DMA transport ── host completion ── userspace
        │                       │                    │
 actual latch point       buffering/reordering   trace/IRQ time

raw radio clock ── epoch + conversion + adjustment ── exposed PHC
        │
   possibly vdev/BSS offsets, association corrections, reset boundaries
```

An event delivered late may carry a good hardware timestamp. Conversely, a host timestamp recorded in an event handler is not promoted to a radio timestamp by being inside the driver. A field name alone establishes neither proposition.

# 2. RX: what survives the source path

## 2.1 Ordinary data RX: a promising latch is discarded

`rx_desc.h:808–846` defines three MSDU-start layouts: IPQ8074, QCN9074, and WCN6855. All carry a 32-bit little-endian `ppdu_start_timestamp` and a 16-bit `phy_ppdu_id`. The documentation calls the ID a wrapping received-PPDU counter and the timestamp the time the containing PPDU “started on the medium.” It supplies **no unit or clock-domain definition** for that timestamp. [Descriptors][rx-layout] [Comments][rx-semantics]

The normal path is:

```text
ath11k_dp_process_rx()
  → ath11k_dp_rx_process_received_packets()
  → ath11k_dp_rx_process_msdu()
  → ath11k_dp_rx_h_ppdu() / ath11k_dp_rx_h_mpdu()
  → ath11k_dp_rx_deliver_msdu()
  → ieee80211_rx_napi()
```

`ath11k_dp_rx_h_ppdu()` (`dp_rx.c:2380–2425`) sets band/frequency/rate information, not a timestamp. The normal packet path starts with a zeroed RX status and sets `RX_FLAG_SKIP_MONITOR | RX_FLAG_DUP_VALIDATED`; delivery copies that status to the skb, possibly using the 802.3 offload path. It never reads `ppdu_start_timestamp`, sets `mactime` for ordinary data, or fills `skb_hwtstamps()`. [Normal RX][normal-rx]

**Implication:** a narrow accessor plus diagnostic trace is plausible. It should follow existing chip-specific descriptor operations in `hw.h:236–277` and `hw.c:903–1183`, not cast all radios to the IPQ8074 layout. It is premature to multiply this word by 1000 and advertise nanosecond hardware timestamps. [Descriptor operations][hw-ops]

Aggregation matters even if the latch is perfect: a PPDU can contain multiple MPDUs and MSDUs, which can share the same PPDU-start timestamp. Copying that number to every skb does not mean every network packet began at that instant. Retries, decapsulation, fragmentation/coalescing, receive reordering, and lifetime of the original descriptor all need deliberate treatment; the existing processing/coalescing branches demonstrate that this is not a one-skb/one-radio-event pipeline. [Normal RX][normal-rx]

## 2.2 Monitor RX: implemented TSFT, not a general timestamp provider

The monitor parser has **two different time values**:

- `HAL_RX_PPDU_START`: `hal_rx_ppdu_start.ppdu_start_ts` → `ppdu_info->ppdu_ts`, alongside PPDU ID/channel (`hal_rx.c:884–893`).
- `HAL_RXPCU_PPDU_END_INFO`: `rsvd0[0]` supplies low 32 bits and `rsvd0[1]` high 32 bits of `ppdu_info->tsft`; `info0` supplies RX duration (`hal_rx.c:1474–1483`). The carrier structure still calls these words `rsvd0`, so the parser is stronger evidence than the structure name. [Start parser][monitor-start] [End parser][monitor-tsft] [Carrier layout][monitor-layout]

`ath11k_update_radiotap()` then sets `RX_FLAG_MACTIME_START` and assigns `rxs->mactime = ppduinfo->tsft`. `ath11k_dp_rx_mon_deliver()` marks each delivered frame `RX_FLAG_ONLY_MONITOR`. mac80211 defines `mactime` as microseconds of the 64-bit TSF, and `MACTIME_START` as the first symbol of the **MPDU**, not the PPDU preamble. [Monitor delivery][monitor-deliver] [mac80211 contract][mactime-contract]

This establishes an **existing driver claim about monitor timestamps**. It does not independently validate the firmware/hardware latch point. In particular, PPDU-level storage, repeated use while delivering contained frames, and an MPDU-start flag warrant a controlled aggregation/position test. Do not blindly use that flag as proof that all aggregate subframes have individually corrected timestamps.

Monitor association is already nontrivial. The non-full-monitor path compares destination and status PPDU IDs and has a “stuck after 16 PPDU” workaround (`dp_rx.c:5137–5245`). QCN9074 can take a different full-monitor path. These are evidence that ID matching, dropped records, and stale metadata require scrutiny before using monitor status as a side channel for timestamping ordinary RX skbs. [Monitor matching][monitor-match] [Monitor dispatch][monitor-dispatch]

**Monitor status rings are not the same capability as a monitor netdev.** Normal startup configures a default monitor-status filter to obtain RSSI and duration, even without a user monitor interface. The default filter requests MPDU-start, PPDU-end and end-status-done; it does **not** explicitly request PPDU-start. Full monitor configuration requests a different TLV set. Therefore a passive status-ring probe may see useful time fields on a chip with monitor netdev disabled, but it must report which TLVs actually appeared and must not assume `ppdu_ts` was populated. [Default filter][mon-default-filter] [Startup][ppdu-default] [Full filter configuration][mon-filter-config]

## 2.3 Management RX: most economical diagnostic access

`wmi_mgmt_rx_hdr` has low/high TSF words at `wmi.h:4982–4983`, while the host `mgmt_rx_event_params` has no corresponding timestamp member. `ath11k_pull_mgmt_rx_params_tlv()` copies `tsf_delta` but not the TSF words. No later ath11k use of `tsf_delta` was found. [Layout][mgmt-layout] [Parser][mgmt-parse]

Reachability is concrete:

1. HTC assigns `ath11k_wmi_tlv_op_rx` as the WMI RX callback (`wmi.c:9079`).
2. The dispatcher traces the raw event and handles `WMI_MGMT_RX_EVENTID` (`8919–8972`).
3. The management parser validates TLVs, checks that fixed header/frame exist, and checks that the declared frame fits the skb.
4. `ath11k_mgmt_rx_event()` zeroes RX status, sets channel/rate/signal/security flags, and sends the skb to `ieee80211_rx_ni()` without `mactime` or hardware timestamp. It marks the WMI copy `SKIP_MONITOR` because firmware reports essential management frames through WMI and can send duplicate extras through HTT. [Dispatch][wmi-dispatch] [Validation][wmi-iter] [Management receive][mgmt-rx]

Beacons reach `ath11k_mac_handle_beacon()`, but its current helper merely cancels a connection-loss work item for the matching station BSSID; it does not discipline a host clock. [Beacon helper][beacon-helper]

**What we cannot infer:** the sign/meaning of `tsf_delta`; whether adding or subtracting it converts hardware TSF into vdev TSF; whether the 64-bit words are valid in every firmware/event; whether they measure PPDU, MPDU, or another point; whether they follow association-induced corrections. Keep raw delta and both words in the probe. Do not bake an unverified conversion into the patch.

# 3. TX: three distinct leads and a misleading field name

## 3.1 WBM/TQM: the unused TSF word is real, its semantics are not established

`hal_wbm_release_ring` embeds `hal_tx_rate_stats { u32 info0; u32 tsf; }` (`hal_desc.h:1560–1563,1668–1675`). `ath11k_dp_tx_completion_handler()` copies complete ring entries to a software FIFO; `ath11k_dp_tx_status_parse()` extracts release source/reason, transmit count, ACK RSSI, peer/TID and rate flags. It does **not** copy `desc->rate_stats.tsf`; `hal_tx_status` has no timestamp field. [Layout][wbm-layout] [Parse/completion][tx-parse] [Parsed status][tx-status-layout]

This is a credible **passive probe location**, not a verified TX clock. The local comment on `rate_stats` only says “Details for command execution tracking purposes.” It does not tell us whether TSF is first attempt, last attempt, completion, PPDU start, or which TSF domain. `HAL_TX_RATE_STATS_INFO0_VALID` is a useful raw validity observation but should not be reinterpreted as a proven “valid wire-time timestamp” bit. [Descriptor comments][wbm-comments]

Other similarly named fields are worse candidates:

- WBM `BUFFER_TIMESTAMP` occupies bits 31:13 and is documented in units of **1024 µs**, conditionally valid with software-release details.
- The transmit descriptor documentation calls buffer timestamp a **frame system entrance timestamp**, filled by the first module receiving the frame. That is not the over-air transmission instant. [Buffer timestamp comments][buffer-ts]

Also keep the firmware release path separate. Firmware-originated WBM releases overlay four words with `htt_tx_wbm_completion`; the driver interprets status/RSSI/peer validity there, not a TSF layout. Reading every completion as a TQM timestamp would conflate distinct ABIs. [HTT overlay][htt-completion-layout] [Completion split][tx-parse]

## 3.2 HTT PPDU statistics: the strongest existing TX timing lead

This path is not just an enum:

1. `ath11k_mac_op_start()` calls `ath11k_dp_tx_htt_h2t_ppdu_stats_req(ar, HTT_PPDU_STATS_TAG_DEFAULT)`.
2. The default bitmap explicitly includes `HTT_PPDU_STATS_TAG_COMMON`.
3. The request function sends `HTT_H2T_MSG_TYPE_PPDU_STATS_CFG` with the pdev mask and requested TLVs.
4. `HTT_T2H_MSG_TYPE_PPDU_STATS_IND` reaches `ath11k_htt_pull_ppdu_stats()`.
5. The common-TLV parser checks `len >= sizeof(struct htt_ppdu_stats_common)` and copies the whole structure. [Startup][ppdu-default] [Bitmap][ppdu-mask] [Command][ppdu-request] [Parser][ppdu-parse]

That structure includes:

```c
u32 ppdu_id;
u16 sched_cmdid;
u8 ring_id;
u8 num_users;
u32 flags;
u32 chain_mask;
u32 fes_duration_us;
u32 ppdu_sch_eval_start_tstmp_us;
u32 ppdu_sch_end_tstmp_us;
u32 ppdu_start_tstmp_us;
```

The message header separately has a `u32 timestamp`, documented as microseconds, plus its own PPDU ID. **Scheduler evaluation, scheduler end, PPDU start, message timestamp, and frame-exchange duration are not interchangeable.** `fes_duration_us` is consumed for peer TX-duration statistics, while the start/scheduler timestamps have no named consumer after the common structure is copied. [Layout][ppdu-layout] [Consumer][ppdu-consumer]

This enables a low-risk question: *does an already requested event provide repeatable TX-PPDU start values whose deltas and relation to other radio counters make sense?* It does not answer whether a value can timestamp a particular UDP PTP skb. The statistics path groups data by PPDU ID and retains a bounded list; it is not a pending-skb timestamp resolver. The completion path's `ppdu_id` comes from the TQM status-number field, whose descriptor comment describes a TQM command-correlation value. Verify its relationship to HTT PPDU IDs experimentally/documentarily rather than assuming similarly named host fields prove a join. [PPDU grouping][ppdu-parse] [TQM semantics][wbm-comments]

Additional subtleties for a diagnostic implementation:

- Put a common-TLV trace **inside its switch case after the existing size check**, not unconditionally after the entire iteration. The current HTT iterator only propagates callback `-ENOMEM`, not every parse error; a final `ret == 0` is not a reliable assertion that a common TLV was present and valid. [HTT iterator][htt-iter]
- Preserve raw pdev/message PPDU/common PPDU/scheduler/ring identities separately. The callback currently receives `ab` plus a `htt_ppdu_stats_info`; pdev context belongs to the outer puller, so carrying it into a new diagnostic event needs an explicit parser-context design or a separate header event. Do not silently change host structures to pretend it is already available.
- Existing `trace_ath11k_htt_ppdu_stats` is conditional on pktlog-lite mode, unlike the WMI event trace. Enabling pktlog can change firmware reporting, so a new passive common-TLV trace is a more controlled later experiment than assuming all raw tracing has zero configuration effects. [PPDU puller][ppdu-parse]

## 3.3 Management TX: skb correlation exists, a timestamp does not

`wmi_mgmt_tx_compl_event` contains **five** words: `desc_id`, `status`, `pdev_id`, `ppdu_id`, `ack_rssi`. The puller copies four of them, omitting PPDU ID. `wmi_process_mgmt_tx_comp()` finds/removes the skb by `desc_id`, unmaps it, reports ACK and optionally ACK RSSI, and calls `ieee80211_tx_status_irqsafe()`. It does not fill a hardware timestamp. [Layout][mgmt-layout] [Management TX implementation][mgmt-tx]

Thus management TX offers a useful existing packet association mechanism but lacks an implemented timestamp source in that completion. Do not read past the declared event looking for a guessed vendor extension or append `timestamp_us` without a verified ABI and length/service negotiation.

Beacon-offload and probe-response TX-status events likewise contain only vdev/status in this target, not their transmission timestamps. [Offload status layouts][offload-status]

## 3.4 `timestamp_us` exists in CFR, not the management completion

`ath11k_wmi_cfr_peer_tx_event_param` contains `timestamp_us`, `rx_start_ts`, `counter`, `correlation_info_1/2`, and capture metadata. `WMI_PEER_CFR_CAPTURE_EVENTID` has a real dispatcher and parser; it copies these time fields and passes them to `ath11k_process_cfr_capture_event()`. That code correlates a DMA buffer address and PPDU identity with a CFR lookup-table entry. It separately stores **host `jiffies`** in `lut->txrx_tstamp`; that is not the firmware `timestamp_us`. [CFR layout][cfr-layout] [WMI CFR parser][cfr-wmi] [CFR processor][cfr-event]

`ath11k_cfr_fill_hdr_info()` exports `params->timestamp_us` in the userspace CFR metadata. Its comment explains that capture is triggered by the **ACK of a QoS Null frame**, with legacy/duplicate-legacy ACK modes. The local source does not provide a sufficient clock-domain/latch-point definition for converting `timestamp_us` or `rx_start_ts` into general TX timestamps. `rx_start_ts` is parsed but not used by this metadata-filling function. [CFR metadata][cfr-event]

Reachability is conditional on all of:

- `CONFIG_ATH11K_CFR`, which depends on debugfs and relay;
- firmware `WMI_TLV_SERVICE_CFR_CAPTURE_SUPPORT`;
- the chip's `hw_params.cfr_support`;
- a usable direct-buffer-ring CFR capability/setup and capture configuration. [Kconfig][ath11k-kconfig] [Initialization][cfr-gates]

The current hardware table enables CFR for IPQ8074 hw2.0, WCN6855 hw2.1, and QCA6698AQ hw2.1, not for every ath11k chipset. Even there, firmware support is not guaranteed by the host table. CFR is a useful **separate active experiment** if hardware warrants it; it is not part of the minimum passive probe and must not be conflated with Fine Timing Measurement. [Hardware table][chip-table]

# 4. TSF access, domains, width and reset

## 4.1 Header-only command/event families

An exhaustive ath11k search finds the following TSF names in `wmi.h` but no corresponding command builder, event parser/case, or registered clock operation:

| Declaration | Exact target lines | Consequence |
|---|---|---|
| `WMI_VDEV_TSF_TSTAMP_ACTION_CMDID` / `WMI_VDEV_TSF_REPORT_EVENTID`; corresponding tags | 317 / 673; 1515–1516 | No implemented vdev TSF request/report path |
| `WMI_RTT_TSF_CMDID` / `WMI_TSF_MEASUREMENT_REPORT_EVENTID`; RTT TSF tag | 462 / 729; 1261 | No implemented RTT TSF read/report path |
| `WMI_OCB_GET_TSF_TIMER_CMDID` / response; timing advertisement commands | 590–592 / 814; 1492–1495 | No OCB clock access or timing-advertisement implementation from these constants |
| `WMI_PDEV_TBTT_OFFSET_SYNC_CMDID`, TBTT offset events/tags | 288, 705, 710, 1162, 1709–1710 | No exposed offset synchronization mechanism |
| `WMI_VDEV_PARAM_TSF_INCREMENT` | 1092 | A parameter ID, not an implemented adjustable clock |
| `WMI_TLV_SERVICE_TX_COMPL_TSF64` | 2125 | Service name exists; ath11k does not test it or parse a 64-bit TX completion extension |

These line references are within the [pinned WMI header][tsf-enums]. The complete event switch (`wmi.c:8919–9057`) has none of those report handlers and logs unsupported events in its default case. A service bitmap can report what firmware advertises, but absent host protocol handling still matters. [Dispatcher][wmi-dispatch]

There is no TSF register/read operation in ath11k `hw.c` or `hw.h`. “PCI BARs exist” is not evidence of a safely readable, documented TSF register or an atomic host/radio latch. Firmware ABI documentation, verified sibling/vendor code for the exact target, or a controlled hardware study would be needed before implementing such a read.

## 4.2 Scan events provide a rare explicit domain statement

`wmi_scan_event.tsf_timestamp` is `u32`; the source comment says:

- AP: TSF of the AP vdev;
- connected station: TSF of the AP;
- disconnected station: free-running hardware timer.

This comment is attached to a timestamp **when the scan event is completed**. The puller copies it; scan handlers use event type/reason/channel for state transitions. [Layout/domain comment][mgmt-layout] [Scan processing][scan-parse]

This is strong evidence **against assuming all time-bearing fields are one immutable clock**. It is not a license to transfer the scan field's semantics to WMI management RX, RX descriptor timestamps, CFR, or WBM. Nor should repeated scanning be used as a pretend PHC `gettime`: it is an intrusive operation and event transport contributes unknown delay to host observation.

## 4.3 Clock-domain contract still missing

For a future implementation, distinguish at least:

1. An underlying device/radio oscillator or free-running counter.
2. Physical MAC/pdev time, potentially different across radios in one ath11k device.
3. Vdev/BSS time, potentially offset/synchronized to an AP.
4. Time at a particular PPDU/MPDU/ACK event.
5. Host delivery time and an independently specified host clock.
6. An adjustable PHC epoch and its UTC/TAI interpretation.

This is a **proposed model to test**, not a claim that ath11k exposes all six. `single_pdev_only`, multiple RXDMA instances and vdev identities make a one-global-clock assumption particularly unsafe. Use device + firmware + hardware revision + pdev/MAC + vdev/BSSID + session generation in measurements; do not use a raw numeric pdev ID as globally unique. [Chip table][chip-table] [PPDU request's per-RXDMA loop][ppdu-request] [Scan domain comment][mgmt-layout]

Widths also differ:

- Monitor `tsft` and management-RX TSF-word pair can represent 64 bits. Only monitor's mac80211 export explicitly carries the 64-bit TSF/microsecond contract.
- RX descriptor PPDU start, WBM TSF, HTT common times, scan TSF and CFR `timestamp_us` are 32-bit representations.
- A **32-bit microsecond counter** wraps every `2^32 µs = 4294.967296 s` (about 71.58 minutes). This calculation applies only once microsecond units and a freely advancing modulo counter are established. Some candidates do not yet have that evidence.
- Observing only at packet arrival cannot distinguish an arbitrarily long idle interval, missed wrap, reset, or synchronization jump. Periodic wrap maintenance itself needs a readable counter; current event-only observations do not provide a robust PHC continuity contract.

There is no ath11k `cyclecounter`/`timecounter` clock-extension implementation or PHC lifecycle in the inspected source. Recovery tears down WMI/data structures, reinitializes firmware, resets the vdev map, and clears monitor/vdev state; host pending-management IDs are destroyed/reinitialized. That demonstrates required **epoch boundaries for correlation**, not an exact statement that a particular hardware TSF resets to zero. Suspend, power saving, association, roam, vdev restart, channel change and firmware recovery must be tested individually. [Recovery implementation][recovery]

**Do not implement PHC adjustment by blindly changing the station's BSS TSF.** It may be controlled by synchronization to the AP and used by firmware for Wi-Fi timing. An adjustable software transform over a verified stable device clock is a separate possible design; it needs identical transforms for clock reads and packet timestamps, rather than rebasing `CLOCK_REALTIME` while calling it a radio PHC.

# 5. FTM, TM and Linux interfaces: narrow but consequential distinctions

The entire `ath11k_ops` initializer (`mac.c:10068–10125`) lacks `get_tsf`, `set_tsf`, `offset_tsf`, `reset_tsf`, `start_pmsr`, `abort_pmsr` and `set_hw_timestamp`. There is no ath11k PHC registration, skb hardware-timestamp reporting, or generic hwtstamp configuration implementation. No `get_ts_info` member exists in this target's `ieee80211_ops`; mac80211's actual ethtool table also has no timestamp-info callback. These are different interfaces, not one missing ath11k function. [ath11k ops][ath11k-ops] [mac80211 ethtool][mac-ethtool]

mac80211 does have a `get_tsf` contract, documented primarily for IBSS/debugging, and a separate TM/FTM hardware-timestamp contract. For TM/FTM it expects frame timestamps in skb hwtstamps and corresponding ACK timestamps in RX/TX status. Its `set_hw_timestamp` is peer-oriented nl80211 control, **not** generic `SIOCSHWTSTAMP` for arbitrary UDP/Ethernet PTP traffic. The parent investigation owns the deeper core-interface and iwlwifi precedent analysis. [mac80211 TSF contract][mac-tsf] [TM/FTM contract][mac-hwts]

**Present and implemented:** if firmware advertises `WMI_TLV_SERVICE_RTT`, ath11k advertises `NL80211_EXT_FEATURE_ENABLE_FTM_RESPONDER`. On `BSS_CHANGED_FTM_RESPONDER`, for AP or mesh only, it sends `WMI_VDEV_PARAM_ENABLE_DISABLE_RTT_RESPONDER_ROLE`. This is a concrete control path, unlike the TSF enums. [Advertisement][ftm-advertise] [Toggle][ftm-toggle]

**Not implemented:** an ath11k PMSR initiator request/result pipeline, or delivery of the four TM/FTM action/ACK timestamps to the host through mac80211's timestamp API. `WMI_RTT_MEASREQ_CMDID`, measurement/error report IDs and TLV tags do not fill that gap. A responder can let a capable **other endpoint** perform ranging while the responder firmware owns the exchange; that does not expose a local ath11k PHC or solve clock offset. [Ops][ath11k-ops] [WMI RTT declarations][tsf-enums] [Dispatcher][wmi-dispatch]

**Naming trap:** the ath11k module's `ftm_mode` is explicitly described as **factory test mode** (`core.c:37–39`), and `ATH11K_FIRMWARE_MODE_FTM` / testmode paths concern that mode. They are not evidence of IEEE Fine Timing Measurement. CFR is another separate capability. [Factory-mode source][factory-mode] [CFR initialization][cfr-gates]

# 6. Chip-family differences: choose a target before promising an experiment

These values come from the exact target's `ath11k_hw_params[]`, not marketing descriptions or firmware service assumptions. “Monitor” means the host table enables a monitor interface; firmware still has to function correctly. “CFR” means the host hardware gate only. [Table source][chip-table]

| Hardware entry | RX descriptor layout | `single_pdev_only` | Monitor netdev | Full monitor mode | CFR host gate | Exact `core.c` block |
|---|---|---:|---:|---:|---:|---|
| IPQ8074 hw2.0 | IPQ8074 | no | yes | no | yes | 42–130 |
| IPQ6018 hw1.0 | IPQ8074 | no | yes | no | no | 132–217 |
| QCA6390 hw2.0 | IPQ8074 | yes | **no** | no | no | 218–309 |
| QCN9074 hw1.0 | QCN9074 | no | yes | **yes** | no | 310–395 |
| WCN6855 hw2.0 | WCN6855 | yes | **no** | no | no | 396–487 |
| WCN6855 hw2.1 | WCN6855 | yes | **no** | no (zero default) | **yes** | 488–577 |
| WCN6750 hw1.0 | QCN9074 | yes | **no** | no (zero default) | no | 578–662 |
| IPQ5018 hw1.0 | QCN9074 | no | **no** | no (zero default) | no | 664–747 |
| QCA2066 hw2.1 | WCN6855 | yes | **no** | no | no | 748–838 |
| QCA6698AQ hw2.1 | WCN6855 | yes | **no** | no (zero default) | **yes** | 839–928 |

`mac.c:10645–10651` explicitly removes monitor mode from `interface_modes` for chips with `supports_monitor == false`. Merely adding a monitor interface or flipping that boolean is **not** a safe generalized test plan. Management WMI and ordinary data descriptors are more promising first observation points for common client-oriented chips. [Monitor capability removal][ftm-advertise]

The table does not determine RTT/FTM availability: that path checks a runtime firmware service, not a per-chip allowlist here. It also does not establish which timers continue through power management. Record exact firmware build ID/version, board configuration and hardware revision with every trace; the firmware version is logged in `qmi.c:2280–2283`. [Firmware identity][firmware-identity]

# 7. Minimum honest probe and diagnostic patch

## 7.1 First option: no driver patch, raw WMI capture plus offline decoder

`trace_ath11k_wmi_event(ab, id, skb->data, skb->len)` runs **before** WMI header removal and dispatch (`wmi.c:8930`). Its trace schema contains device, driver, event ID, buffer length and the complete byte buffer. `CONFIG_ATH11K_TRACING` enables this facility; the target's existing `.config` currently has it disabled. Configuration changes/builds belong in a separately authorized scratch/workspace build, not in the user's source tree. [Raw WMI trace][wmi-trace] [Dispatcher][wmi-dispatch] [Kconfig][ath11k-kconfig]

An offline decoder can select management-RX events, validate WMI/TLV/frame lengths, and extract:

- raw TSF words and delta;
- pdev, channel/frequency, rate, receive status/flags;
- beacon/probe-response BSSID, source, sequence control, and advertised TSF where the frame is long enough;
- the trace event's host timestamp and explicitly named trace-clock selection.

The source corrects frame byte order with `ath11k_ce_byte_swap()` **after** the raw WMI trace. That helper is relevant on big-endian hosts. A decoder must know capture host byte order and the WMI/CE convention rather than apply little-endian decoding indiscriminately to both scalar metadata and raw frame bytes. [Management parser][mgmt-parse] [CE byte-swap][ce-swap]

Keep raw capture files privileged: this event contains management-frame contents, potentially including privacy-sensitive identifiers and protocol data. Prefer an allowlisted decoder output and bounded captures. No hardware test or tracing enablement was performed here.

## 7.2 Recommended first kernel change: scalar management-RX observation

**Proposed files:** ath11k `trace.h` and `wmi.c` only. Suggested event name: `ath11k_mgmt_rx_time_raw`. The suffix is important: this is observation, not a validated hardware-timestamp interface.

**Exact hook:** in `ath11k_pull_mgmt_rx_params_tlv()`, after the existing frame-fit check at `wmi.c:5998–6001` and **before** the skb reshaping at `6003–6007`.

At that point:

- `ath11k_wmi_tlv_iter()` has enforced the `WMI_TAG_MGMT_RX_HDR` minimum structure size; fixed header and frame pointer are non-null.
- The declared frame length has passed the existing check.
- The original fixed header remains directly available as `ev`.
- No new allocation, skb ownership change, RX-status change or firmware request is necessary. [TLV validation][wmi-iter] [Safe hook][mgmt-parse]

Record only the existing scalar members:

| Record field | Source / reason |
|---|---|
| `device`, `driver`, optionally `hw_rev` | Existing trace identity convention; identify hardware/session using the external capture manifest |
| `pdev_id` as `u32` | Preserve the original WMI width; the current host params narrow it to `u8` |
| `channel`, `chan_freq`, `rate`, `phy_mode` | Distinguish channel and reception mode without decoding frame contents |
| `rx_status`, `rx_flags`, `frame_len` | Preserve firmware validity/error/context evidence; do not reinterpret flags speculatively |
| `rx_tsf_l32`, `rx_tsf_u32` | Exact raw words, including zero, which is not automatically invalid |
| `tsf_delta` | Raw `u32`; do not guess signedness or add/subtract it |
| trace record host time | Event observation/delivery time only, under a recorded trace clock; not a radio cross-timestamp |

A combined `u64` can be displayed offline as `(u64)hi << 32 | lo`; storing both words preserves the ABI evidence. Follow the existing WMI scalar endianness convention rather than changing parser interpretation as part of tracing. Avoid passing `ev` itself into a trace definition that creates include dependencies; scalar arguments are straightforward. Use a normal `TRACE_EVENT` so the existing tracing-disabled stubs work. No expensive frame parsing or timestamp calculation should occur when disabled. [Existing trace conventions][wmi-trace] [Disabled stubs][trace-stubs]

**What this first patch answers:** whether management TSF words are populated and how they change with observed traffic/state on a particular chip/firmware. **What it intentionally cannot answer:** whether a specific record is a beacon without another observation, the TSF's actual reference point, absolute accuracy, TX timestamping, or clock continuity in silence.

For beacon association, use the existing raw WMI event capture in the same controlled session. If privacy/volume makes that unsuitable, authorize a follow-up bounded beacon/probe trace **after frame byte-order correction**, with explicit frame-length/type validation and fixed identity fields. Do not casually add frame-header dereferences to the pre-swap scalar hook.

### Review and acceptance criteria for this diagnostic-only change

1. Compile ath11k with tracing enabled and disabled in an isolated build tree. This review has **not** performed those builds because no patch was authorized or produced.
2. Inspect the patch to confirm it makes no WMI request, register write, clock adjustment, PHY feature advertisement, RX-status change, or skb lifetime change.
3. Test synthetic raw-event decoding independently: short WMI header, truncated TLV, absent fixed header/frame, oversized frame length, high-bit TSF words, zero timestamp, unsupported event and both recorded byte-order conventions.
4. On authorized hardware, verify only that events appear and fields correspond to the original WMI event; retain firmware identity, trace clock, lost-event statistics and interface state.
5. Name the output **raw firmware metadata**, not “hardware PTP timestamps.” Passing compile/decoder tests is not passing timestamp-semantics tests.

## 7.3 Next observational hooks, only after the first checkpoint

| Observation | Safe source location | Essential record fields / cautions |
|---|---|---|
| Ordinary RX PPDU timestamp | `ath11k_dp_rx_h_ppdu()`, with chip-specific accessor, before descriptor lifetime ends | Raw 32-bit timestamp, descriptor layout, pdev/MAC, PPDU ID, peer/TID/sequence context, first/last MSDU/fragment state. No `mactime` or skb hwtstamp yet |
| WBM TX candidate | `ath11k_dp_tx_completion_handler()` after copying ring entry, with TQM release-source check; parse helper is another scalar-only option | Raw TSF, `rate_stats.info0`, release reason, raw status number, transmit count, cookie/ring/MAC. Never decode FW-overlaid releases as TQM |
| HTT common PPDU TX time | Inside `HTT_PPDU_STATS_TAG_COMMON` after `len` validation and copy (`dp_rx.c:1253–1260`) | Message/common PPDU IDs separately, pdev context, scheduler/ring/user count, all raw times, FES duration. Carry missing parser context explicitly; absence of TLV is not zero time |
| Monitor clock comparison | `HAL_RX_PPDU_START` and `HAL_RXPCU_PPDU_END_INFO` cases plus delivery association | Raw words, actual TLV presence, PPDU ID, MAC identity, start/end/delivery provenance. Preserve IDs and lost/mismatched status evidence |
| Management TX correlation only | Puller before raw event is discarded, and descriptor-ID skb lookup | Preserve omitted PPDU ID with descriptor ID/pdev/status; do not synthesize time from handler arrival |

These hooks are proposals, not a combined patch authorization. The first two RX/TX descriptor accessors have different chip/ABI considerations; do not make the initial management-only patch depend on them.

# 8. Receive-only beacon-relative synchronization is independently useful

An enhanced receiver can observe an unmodified AP's beacons. If the receiver obtains both the advertised AP TSF `B_i` and a validated local receive time `L_i`, it can estimate a relationship such as:

```text
L_i = a × B_i + b + propagation_i + reference_position_i + measurement_error_i
```

This is a **proposed receive-only estimator**, not a claim that current ath11k firmware provides a proven pair. The current monitor path can carry a local TSFT with frame bytes on supported chips; the management-WMI raw trace can expose candidate pairs without monitor mode on others. [Monitor delivery][monitor-deliver] [WMI management receive][mgmt-rx]

Useful outcomes can be kept separate:

- Relative frequency and beacon-relative phase estimates for a receiver's radio-time observations.
- Multiple listeners comparing a common AP's advertised timeline, with path/reference-point biases stated.
- A diagnostic for association/roam-induced counter changes.
- Eventually, host-clock synchronization **if** a valid radio-to-host mapping is separately obtained.

Important limits:

- One-way observations conflate clock offset with propagation and timestamp-position/calibration bias. They do not measure symmetric path delay as two-way PTP does.
- AP TSF is not inherently UTC/TAI. Absolute synchronization needs an AP/reference relationship or another trusted time anchor.
- Host WMI delivery time includes firmware/transport/CPU delay. Fitting it to a radio timestamp does not yield a hardware cross-timestamp; filtering might improve an estimator, but its uncertainty must be measured.
- A station's candidate TSF may already follow its AP. In that case a near-zero difference can reflect firmware synchronization, not a demonstrated independent oscillator/PHC model.
- Beacon TSF and local receive metadata must refer to compatible frame positions. mac80211's own timestamp helper distinguishes PLCP/MPDU start/end and applies rate/offset corrections; a bare subtraction can retain systematic offsets. [Timestamp-position contract][mactime-contract] [Position correction helper][rx-time-helper]
- BSSID/channel/session changes and AP reboot can invalidate the fit. Reordered/duplicate/lost records must not masquerade as wraps or oscillator drift.

This capability should have its own success criteria and name—**beacon-relative receive timing**—rather than being marketed as completed bidirectional PTP or a PHC. It is useful even if the TX investigation fails, and it does not require modifying the AP merely to observe its relative timeline.

# 9. What a full ath11k PHC plus packet timestamping would require

The missing pieces are not just registration boilerplate:

1. **A supported clock-read primitive.** A documented register latch or implemented firmware request/event with verified units, width, clock domain, atomicity and availability in idle/power states. Existing packet/scan events are not sufficient to service arbitrary continuous clock reads honestly.
2. **Clock lifecycle.** Extended epoch for narrow counters; reset/suspend/roam/vdev semantics; generation changes; removal/recovery safety. Do not convert backward jumps into wraps by default.
3. **A common time transform.** Clock reads, RX, TX and any TM/FTM action/ACK times must use the same declared domain/epoch and adjustment model. Prefer preserving BSS timing while exploring a software-adjusted PHC mapping over a stable raw clock; use a transform history if late events can precede an adjustment.
4. **Actual per-packet association.** Hold/request timestamps only for requested skbs; join the correct TX event through descriptor/PPDU/ring/generation identities; define retries, multicast, aggregation, cancellation, timeout and errors. An ACKed completion or PPDU statistic alone does not solve that mapping.
5. **RX/TX reference points and calibration.** Determine whether latches denote preamble, MPDU, PPDU start, last attempt, ACK reception, or some firmware milestone. Make any conversion explicit and characterize its limits.
6. **Host correlation with an uncertainty contract.** An actual host/device simultaneous latch is strongest. A synchronous read bracket can supply measured bounds if its device sample lies inside them; merely placing two host reads around processing of an already-arrived asynchronous event cannot bracket the radio event.
7. **Correct Linux exposure for the chosen capability.** PHC operations and lifetime are separate from ordinary socket RX/TX timestamp delivery, ethtool capability/PHC discovery and hwtstamp configuration. TM/FTM nl80211 timestamping is another path, not a substitute for UDP PTP. Advertise only the implemented transport/filter modes.
8. **Firmware-specific capability policy and hardware evidence.** Detect supported firmware/services/ABI versions; do not assume `TX_COMPL_TSF64` or `RTT` means a particular event layout. Test representative chips separately.

The source does **not** prove these are impossible in hardware. It proves that a mechanical ath9k port cannot currently obtain them through ath11k's implemented host interfaces. Firmware work may be necessary, but claiming it definitely is—or promising access to a firmware change—would go beyond the available evidence.

# 10. Architectural checkpoint

## What became possible

- A very small, passive **management-RX metadata trace** has a precise safe hook, a concrete field schema, existing validation and no firmware dependency beyond the events the driver already receives.
- A zero-driver-patch raw WMI capture/decoder can precede that trace when tracing-enabled hardware is available.
- A second TX study can inspect **already requested HTT PPDU-start statistics**, rather than start by inventing a firmware command. The unused WBM TSF is an independent cross-check.
- Receive-only beacon-relative observations remain a useful separate direction even if arbitrary TX timestamping is unavailable.

## What is not possible with the presently implemented interfaces

- Running an honest full ath11k PHC-backed UDP/Ethernet hardware PTP implementation by merely porting the historical PHC wrapper.
- Treating monitor TSFT as ordinary RX socket hardware timestamps or a continuous clock reader.
- Assuming a QCA6390/WCN6855 client card can use monitor mode because the driver contains monitor code.
- Obtaining management-TX `timestamp_us` from the current management completion, or treating CFR metadata as that event.
- Invoking header-only TSF/RTT commands through a nonexistent upstream ath11k request/result implementation.

## Unresolved tensions

- The hardware seems to expose useful timing metadata, but host source does not fully specify the clocks. Diagnostic access is easy; claiming precision is hard.
- AP/vdev synchronization may be valuable for receive-only relative timing while being unsuitable as an independently adjustable PHC base.
- A PPDU timestamp may be a true radio event yet still be insufficient to timestamp a particular aggregated/retried PTP packet.
- Monitor interfaces are disabled on several attractive client chips, but status-ring and WMI metadata may still permit valuable probes.
- The probe must be useful enough to resolve semantics without evolving into a premature UAPI or changing the firmware workload it is measuring.

## Next coherent slice for parent authorization

**Build a management-RX raw-time diagnostic, not clock control:** a source-pinned two-file trace patch (or start with only an offline WMI decoder), synthetic malformed/valid event fixtures, and a capture manifest/runbook for an operator's actual ath11k radio. Keep output in domain-grouped project locations such as `patches/ath11k/` and `tools/ath11k/`, with an isolated build directory. Do not modify `/usr/local/src/linux` or the running system during that implementation slice without explicit authorization.

Before authorizing the next dependent capability, obtain one actual chip/revision + firmware identity and decide which experiment matters first: beacon-relative RX, normal RX latches, or HTT/WBM TX correlation. No full PHC promise should precede that gate.

## Verification performed

- Read the supplied instructions and brief; checked archive-first locations and original project README.
- Verified exact target commit/Makefile, scoped unchanged-source diff, running kernel, empty wireless/PTP sysfs inventories, and tracing-disabled target configuration.
- Performed full-directory source searches for TSF/timestamp fields, PHC/timecounter/hwtstamp/PMSR/TSF hooks and TSF WMI names; inspected complete ath11k ops and WMI event switch rather than infer absence from a header search alone.
- Traced ordinary RX, both monitor concepts, WMI management RX/TX, TQM and firmware TX completions, default HTT PPDU statistics configuration/parsing/consumption, CFR gates and relay flow, and FTM responder advertisement/control.
- Read relevant mac80211 contracts and briefly checked sibling drivers for orientation; no sibling capability is treated as ath11k support. Parent owns the broader core/iwlwifi analysis.
- **No kernel patch, compile, module load, interface change, clock adjustment, firmware command, tracing enablement or radio-precision test was performed.** Findings are source-level only.

## Cross-references

- [Investigation brief](/design/modernization/brief0.gpt6a.md): owns scope, source baseline, deployment questions, safety boundaries and tracker identity.
- [Original project README](/README.md): historical ath9k/4.19.37 premise and explicit warning about the modified linuxptp PHC approach; useful contrast, not an ath11k installation procedure.
- The primary-source links below supply the reviewable interfaces and exact evidence for a future implementation. No independent-wave research was read or linked as supporting evidence.

# Primary-source reference index

All Linux links are pinned to `66498c75b4f8017f62d720d9b59675bdf3abce91`; corresponding local files are beneath `/usr/local/src/linux`. The numbered labels in the opening verdict are convenient entry points; descriptive links elsewhere reference the same source definitions.

[mgmt-layout]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/wmi.h#L4954-L5016
[mgmt-parse]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/wmi.c#L5939-L6012
[wmi-dispatch]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/wmi.c#L8919-L9080
[monitor-tsft]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/hal_rx.c#L1474-L1534
[monitor-deliver]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp_rx.c#L5039-L5124
[chip-table]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/core.c#L42-L928
[rx-layout]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/rx_desc.h#L808-L862
[rx-semantics]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/rx_desc.h#L999-L1019
[normal-rx]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp_rx.c#L2380-L2654
[wbm-layout]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/hal_desc.h#L1528-L1684
[tx-parse]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp_tx.c#L315-L764
[ppdu-layout]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp.h#L1133-L1225
[ppdu-default]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/mac.c#L6678-L6708
[ppdu-parse]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp_rx.c#L1241-L1602
[cfr-layout]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/wmi.h#L4228-L4308
[cfr-event]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/cfr.c#L255-L407
[cfr-gates]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/cfr.c#L883-L1006
[tsf-enums]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/wmi.h#L288-L2125
[ath11k-ops]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/mac.c#L10068-L10125
[ftm-toggle]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/mac.c#L3832-L3844
[monitor-start]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/hal_rx.c#L874-L894
[monitor-layout]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/hal_rx.h#L445-L450
[scan-parse]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/wmi.c#L6099-L6276
[hw-ops]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/hw.c#L903-L1183
[mactime-contract]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/net/mac80211.h#L1568-L1785
[monitor-match]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp_rx.c#L5137-L5245
[monitor-dispatch]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp_rx.c#L5695-L5708
[mon-default-filter]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/mac.c#L229-L238
[mon-filter-config]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp_tx.c#L1187-L1264
[wmi-iter]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/wmi.c#L118-L228
[mgmt-rx]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/wmi.c#L7621-L7734
[beacon-helper]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/mac.c#L1741-L1763
[tx-status-layout]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/hal_tx.h#L42-L64
[wbm-comments]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/hal_desc.h#L1730-L1772
[buffer-ts]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/hal_desc.h#L1097-L1103
[htt-completion-layout]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp.h#L304-L322
[ppdu-mask]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp.h#L561-L596
[ppdu-request]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp_tx.c#L1036-L1069
[ppdu-consumer]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp_rx.c#L1362-L1518
[htt-iter]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/dp_rx.c#L1325-L1360
[mgmt-tx]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/wmi.c#L6014-L6097
[offload-status]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/wmi.h#L4620-L4687
[cfr-wmi]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/wmi.c#L8832-L8917
[ath11k-kconfig]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/Kconfig#L38-L70
[recovery]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/core.c#L2331-L2466
[mac-ethtool]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/mac80211/ethtool.c#L244-L254
[mac-tsf]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/net/mac80211.h#L4377-L4397
[mac-hwts]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/net/mac80211.h#L130-L145
[ftm-advertise]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/mac.c#L10620-L10651
[factory-mode]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/core.c#L37-L39
[firmware-identity]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/qmi.c#L2280-L2283
[wmi-trace]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/trace.h#L190-L218
[ce-swap]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/ce.c#L1053-L1070
[trace-stubs]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/drivers/net/wireless/ath/ath11k/trace.h#L14-L29
[rx-time-helper]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/mac80211/util.c#L3525-L3676
