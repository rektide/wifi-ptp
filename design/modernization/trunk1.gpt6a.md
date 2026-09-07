---
type: Research
title: Current trunk timing contracts, RAX120 v2, and immediate Linux experiments
description: Pinned Linux 7.3-rc2 versus the local target, primary OpenWrt hardware mapping, and focused Intel/MediaTek timing opportunities.
resource: /design/modernization/trunk1.gpt6a.md
status: draft
generated: { by: "model:openai/gpt-6-astra", at: "2026-09-06" }
tags: [wiptpn, linux, trunk, openwrt, rax120v2, ath11k, iwlwifi, mt76, nl80211]
sources:
  - id: linux-trunk
    resource: https://github.com/torvalds/linux/commit/df2908090cda368b01ff43709f51890076c56157
    title: Linux 7.3-rc2, observed upstream master
  - id: linux-local
    resource: https://github.com/torvalds/linux/commit/66498c75b4f8017f62d720d9b59675bdf3abce91
    title: Preserved local Linux target, Makefile 7.2.0
  - id: openwrt-main
    resource: https://github.com/openwrt/openwrt/commit/fe4bb132561130e85cc87f27691e55ca9ac5cd20
    title: OpenWrt main observed during this investigation
  - id: user-direction
    resource: /design/modernization/direction1.gpt6a.md
    title: Chase trunk and unlock usable Rust netlink timing
---

# What changed and what to do next

All relevant endpoints are Linux, the user controls their OpenWrt routers, and the concrete ath11k router is a **Netgear RAX120 v2**. AP-side changes and hybrid wired/wireless experiments are consequently real options. The longer-term destination is AES67/PTP, but the immediate request is to unlock useful Rust netlink controls without waiting for an entire wireless PTP implementation. See the [new direction](/design/modernization/direction1.gpt6a.md).

**Outcome: chase trunk, but keep separate capability lanes.** The observed Linux trunk is genuinely **7.3-rc2**. Its management hardware-timestamp contract is unchanged from the local target, so the ongoing Rust `SET_HW_TIMESTAMP` work needs no trunk-driven redesign. Current Intel implementations offer a concrete first consumer. RAX120 v2 gives us an **IPQ8074/hw2.0 AHB ath11k target with host monitor support**, useful for diagnostics and potentially an FTM responder. MediaTek remains attractive for TSF/read/receive-time exploration, but the inspected mt76 drivers do not implement this management timestamp control.

The decisive distinction is still **API availability versus hardware behavior**. Nothing here proves precision, operational firmware support on the user's actual devices, correct ordinary UDP PTP timestamps, or AES67 sample-clock behavior.

## Baselines actually observed

| Baseline | Exact identity | Source version/date observed | Interpretation |
|---|---|---|---|
| Preserved local `/usr/local/src/linux` | `66498c75b4f8017f62d720d9b59675bdf3abce91` | Makefile `7.2.0`; commit `2026-08-24T12:21:15-07:00`; merge subject `dmaengine-7.3-rc1` | Local reproducible target during the next merge window, not a version ceiling |
| [`torvalds/linux` master][linux-commit] | `df2908090cda368b01ff43709f51890076c56157` | Commit `2026-09-06T22:07:20Z`, subject **Linux 7.3-rc2**; Makefile `VERSION=7`, `PATCHLEVEL=3`, `SUBLEVEL=0`, `EXTRAVERSION=-rc2` | Exact remote HEAD returned by `git ls-remote` and subsequently fetched by hash |
| [`openwrt/openwrt` main][openwrt-commit] | `fe4bb132561130e85cc87f27691e55ca9ac5cd20` | Commit `2026-09-06T19:31:30Z`, subject `dropbear: enable ECDSA by default for backward compatibility` | Separate upstream deployment source, not the user's installed build |
| Running host | `7.1.0-debplus.1` from prior inventory | No wireless interface/radio available locally | Neither of the source trees is hardware-tested here |

The version/date statements above are **returned source metadata**, not a chronology invented from the session date. The local Makefile can report 7.2 while its merge subject concerns 7.3-rc1; preserve both rather than “correcting” either. Remote trunk is later by the observed dates/version, but this focused study did not establish a Git ancestry proof. [Linux Makefile][linux-makefile] [Local commit][local-commit]

`~/archive/torvalds/linux` and `~/archive/openwrt/openwrt` were checked first; both were absent. Selected raw source files were fetched by commit into ignored `.test-agent/trunk/`, with a README, commit metadata and directory/tree listings. No full kernel/OpenWrt clone, source-tree modification, installed-kernel change, radio operation or clock operation was performed.

# 1. Local-to-trunk delta: no new ath11k time provider appeared

## Comparison scope and results

Byte comparisons against `/usr/local/src/linux` cover **59 downloaded Linux files**. **55 are identical**; four differ. This is a focused timing-path comparison, not a claim that the entire kernel trees are identical.

| Group | Compared files | Result |
|---|---|---|
| ath11k | `Kconfig`, `ahb.c`, `core.c`, `cfr.c`, `cfr.h`, `dp.h`, `dp_rx.c`, `dp_tx.c`, `hal_desc.h`, `hal_rx.c`, `hal_tx.h`, `hw.c`, `hw.h`, `mac.c`, `rx_desc.h`, `trace.h`, `wmi.c`, `wmi.h` | **All 18 byte-identical** |
| Public/core wireless timing | `include/uapi/linux/nl80211.h`, `include/net/{cfg80211,mac80211}.h`, `net/mac80211/{cfg,ethtool,rx,status}.c`, `net/wireless/pmsr.c` | **All byte-identical** |
| nl80211 implementation | `net/wireless/nl80211.c` | Three allocator replacements in **NAN scheduling**, no timestamping changes |
| Intel MVM timing | `mvm/{mac80211,mld-mac80211,ops,fw,ptp,time-sync,ftm-initiator,ftm-responder}.c`, `time-sync.h`, `mvm.h` | **All byte-identical** |
| Intel new MLD driver | `mld/{mac80211,mld,fw,notif,ptp,time_sync,ftm-initiator}.c` | **All byte-identical** |
| Intel new MLD regulatory | `mld/regulatory.c` | One allocator replacement, no timing change |
| MediaTek selected drivers | `mt76/{mac80211.c,mt76.h,mt792x_core.c}`, `mt7615/main.c`, `mt7915/{main,mac}.c`, `mt7921/{main,mac}.c`, `mt7996/{main,mac}.c`, `mt7925/mac.c` | **All byte-identical** |
| MediaTek MT7925 ops/control | `mt7925/main.c` | One allocation replaced with `kzalloc_obj()`, no timing change |
| Base IPQ8074 device tree | `arch/arm64/boot/dts/qcom/ipq8074.dtsi` | **Byte-identical**; OpenWrt adds its WLAN node through a downstream patch |
| Kernel Makefile | `Makefile` | Version/release/build-related changes; actual version above |

The nl80211 diff replaces two `kcalloc()` calls and one flexible `kzalloc()` call with typed allocation helpers in NAN schedule parsing. It shifts later line numbers by three but leaves `nl80211_set_hw_timestamp()` and timestamp event formatting unchanged. [Trunk NAN allocation region][nl-nan-delta] The MediaTek difference is `mlink = kzalloc_obj(*mlink)` at `mt7925/main.c:1108`; the Intel regulatory difference is a similarly typed allocation at `mld/regulatory.c:517`. [MT7925 changed site][mt7925-delta] [Intel changed site][iwl-reg-delta]

An additional GitHub directory-blob comparison for Intel's new `mld/` found **65 production/build files with identical blob IDs**, one changed `regulatory.c`, and a `tests/` directory. The changed regulatory function was fetched and inspected. This helps distinguish present operations from absent capability advertisement without downloading an entire backend.

## ath11k findings that remain current

The previous [ath11k audit](/design/modernization/ath11k0.gpt6a.md) is not merely historical now: its inspected time paths are byte-identical on this trunk. Current pinned entry points are:

| Capability | Current trunk evidence | Result |
|---|---|---|
| Ordinary RX PPDU time | `rx_desc.h:808–846,1012–1014`; normal RX in `dp_rx.c:2380–2650` | 32-bit descriptor field exists; no ordinary RX hardware timestamp exported |
| Monitor RX | `hal_rx.c:1474–1483`; `dp_rx.c:5039–5124` | Reconstructs 64-bit TSFT and exports monitor `mactime`; not an ordinary socket timestamp or clock reader |
| Management RX | `wmi.h:4971–4986`; `wmi.c:5959–6012` | Low/high TSF words present but not copied into host RX params; raw passive trace remains straightforward |
| TQM/WBM TX | `hal_desc.h:1560–1563`; `dp_tx.c:656–685` | `rate_stats.tsf` still discarded |
| HTT PPDU TX time | `dp.h:1209–1225`; `mac.c:6678–6683`; `dp_rx.c:1253–1260` | Common PPDU statistics requested by default and copied, including PPDU-start/scheduler times; no completed skb timestamp association |
| Management TX | `wmi.h:4995–5001`; `wmi.c:6014–6097` | Completion has descriptor/status/pdev/PPDU/ACK RSSI, **no `timestamp_us`** |
| CFR time | `wmi.h:4252–4270`; `cfr.c:255–407,951–1006` | Separate gated capture path; not management completion or general PTP |
| Linux time/measurement hooks | Complete `mac.c:10068–10125` ops | No `get_tsf`, PHC, `set_hw_timestamp`, or PMSR initiator hooks; FTM responder toggle remains separately implemented |

Sources: [RX layout][ath-rx-layout], [normal RX][ath-normal-rx], [monitor parser][ath-monitor-parser], [monitor delivery][ath-monitor-delivery], [management layout][ath-wmi-layout], [management parser][ath-wmi-parse], [TX layout][ath-tx-layout], [TX parser][ath-tx-parser], [PPDU layout][ath-ppdu-layout], [PPDU startup][ath-ppdu-startup], [PPDU parser][ath-ppdu-parser], [CFR][ath-cfr], [ops][ath-ops].

**Patch consequence:** retain the management-only passive hook after `wmi.c:5998–6001` and before skb reshaping. It is unchanged on trunk. Keep TSF domain/position/reset questions and TX PPDU/skb correlation as gates; a newer version number did not silently solve them.

# 2. Rust contract checkpoint: `SET_HW_TIMESTAMP` is unchanged

The ongoing `wl-nl80211-nan` work can proceed against the verified contract. This is generic nl80211 timing functionality, not NAN-specific and not a UDP PTP engine.

## Control and discovery

- `NL80211_CMD_SET_HW_TIMESTAMP` controls **Timing Measurement / Fine Timing Measurement frames**.
- `NL80211_ATTR_HW_TIMESTAMP_ENABLED` is an **`NLA_FLAG`**. Include it to enable; omit it to disable. A byte/boolean payload is not the documented flag encoding.
- A peer MAC selects that peer. Omission means all peers **only if the driver advertises the all-peers capability**.
- `MAX_HW_TIMESTAMP_PEERS` is a wiphy **u16**; `0xffff` means all-peers selection is supported. Absent/zero capability is not permission to attempt a fabricated control path.
- The kernel rejects zero capability with `-EOPNOTSUPP`, and rejects omitted MAC unless the advertised value equals `CFG80211_HW_TIMESTAMP_ALL_PEERS`. [UAPI command][nl-command] [Attribute types][nl-attrs] [Policy][nl-policy] [Handler][nl-handler]

Current handler location is `net/wireless/nl80211.c:19227–19248` (three lines earlier than local solely due to the unrelated NAN allocation edits). The operation is registered with administrative permission and `NEED_NETDEV_UP`; use the existing transport's interface targeting and ACK/error handling rather than inventing another socket. [Operation registration][nl-registration]

## Observation

| Notification | `TX_HW_TIMESTAMP` | `RX_HW_TIMESTAMP` |
|---|---|---|
| `NL80211_CMD_FRAME` RX event | ACK transmission time | Incoming frame reception time |
| `NL80211_CMD_FRAME_TX_STATUS` | Frame transmission time | ACK reception time |

The fields are optional **u64 nanoseconds of device-clock time**; the UAPI warns that device stop or firmware reset can reset that time. Preserve optionality, complete raw events, cookie/frame identity and clock-session identity. Netlink command ACK means the control request succeeded, not that measurement frames were exchanged or accurate timestamps were received. [Timestamp attribute contract][nl-attrs] [Event emission][nl-events]

**No trunk-driven blocker or encoding change was found.** The parent was notified during research. A useful first example is a capability inventory plus explicit one-peer enable/disable and observation of already supported management events, not a claim that every radio accepts the request. Generating valid TM/FTM exchanges is a separate authorized experiment.

# 3. RAX120 v2: primary-source identity, not a guessed PCI chipset

## Board → target → driver → firmware family

The following chain is supported by current OpenWrt source:

1. `target/linux/qualcommax/dts/ipq8074-rax120v2.dts` names **“Netgear RAX120v2”**, sets compatible `"netgear,rax120v2", "qcom,ipq8074"`, and includes `ipq8074.dtsi` / `ipq8074-hk-cpu.dtsi`. Its enabled Wi-Fi node uses calibration variant **`Netgear-RAX120v2`**. [Board DTS][rax-dts]
2. `target/linux/qualcommax/image/ipq807x.mk:269–295` defines `Device/netgear_rax120v2`, `SOC := ipq8074`, `DEVICE_DTS_CONFIG := config@hk01`, and the board-specific `ipq-wifi-netgear_rax120v2` package. Its Netgear hardware image ID ends `4x4+8x8`; this is packaging metadata, not a timing-capability bitmap. [Image definition][rax-image]
3. The parent target is **`qualcommax`**, subtarget **`ipq807x`**, architecture **aarch64**. Target defaults include `kmod-ath11k-ahb`; the subtarget adds `ath11k-firmware-ipq8074`. [Target][ow-target] [Subtarget][ow-subtarget]
4. OpenWrt's `0121-arm64-dts-ipq8074-Add-WLAN-node.patch` supplies an AHB built-in WLAN node, compatible **`qcom,ipq8074-wifi`**, which ath11k's AHB match table maps to **`ATH11K_HW_IPQ8074`**. This downstream DTS patch matters: the selected Linux-trunk base DTS alone did not contain that WLAN node. [WLAN DTS patch][ow-wlan-node] [ath11k AHB match][ath-ahb]
5. The corresponding ath11k hardware entry is named **`ipq8074 hw2.0`**, with `supports_monitor=true`, `full_monitor_mode=false`, `single_pdev_only=false`, IPQ8074 descriptor layout, and `cfr_support=true`. These are host gates, not proof the user's firmware supplies validated timestamps or CFR. [Hardware entry][ath-ipq8074]
6. OpenWrt calibration hotplug handles `ath11k/IPQ8074/hw2.0/cal-ahb-c000000.wifi.bin` and has a specific `netgear,rax120v2` branch. This independently supports the **IPQ8074/hw2.0 software/firmware family** assignment. [Calibration hotplug][rax-calibration]

**Revision caution:** router board “v2,” driver hardware label “hw2.0,” and a chip marketing/silicon suffix such as “A” are not interchangeable. The cited source proves IPQ8074/hw2.0 family and board v2 support; it does not substitute for chip/firmware identification on the actual unit or prove a die stepping beyond that interface label. No QCN9074 PCI device should be inferred just because other IPQ807x router image definitions install that package.

## Actual current OpenWrt software stack

At `fe4bb132…`, qualcommax uses **`KERNEL_PATCHVER := 6.18`**. Its wireless package uses **backports 7.2, release 2**, from the `openwrt/backports` release archive, followed by OpenWrt patches. A “current OpenWrt router” therefore does **not** automatically run Linux 7.3-rc2 wireless code or the unmodified local 7.2 tree. [Kernel target][ow-target] [Backports package][ow-backports]

Firmware packaging has another important source split:

- `ath11k-firmware-ipq8074` is currently defined in **`package/firmware/linux-firmware/qca_ath11k.mk`**, copying `ath11k/IPQ8074/hw2.0/*` from the `linux-firmware` source package. It is not provided by the separate `package/firmware/ath11k-firmware/Makefile` simply because that file's name looks relevant. [IPQ8074 package][ow-linuxfw-ath]
- The `linux-firmware` package version is **`20260810`**, with its source archive hash recorded in the Makefile. [Firmware source version][ow-linuxfw]
- Board-data overrides come from `ipq-wifi`, source date **2026-08-23**, source commit **`0c67bbcca45f7fc00255dbb078754cac89d3f40e`**, with a RAX120v2 package definition and IPQ8074/hw2.0 installation mapping. [Board-data packaging][ow-boardfw]

Those package versions are not the runtime firmware's `WLAN.HK...` build string. Obtain the device's logs and installed package/source provenance; do not infer service bits from an archive date. This study did not download firmware blobs or the complete backports archive, build an OpenWrt image, or claim that its patched wireless source is byte-identical to Linux trunk.

## Downstream monitor behavior must be part of the experiment

All **22 patches** in current `package/kernel/mac80211/patches/ath11k/` were downloaded and searched for timestamp/TSF/PHC/PMSR hooks. No added clock/timestamp interface was found in that patch directory; the only timestamp-name match was an unrelated firmware-build timestamp constant in context. This is a scoped patch-directory statement, not a complete audit of all OpenWrt/backports code.

One patch is immediately relevant: **`949-wifi-ath11k-fix-monitor-rx-pktlen.patch`**. It describes an IPQ60xx/IPQ807x monitor eight-byte tail problem, removes earlier tail/FCS manipulations, trims eight bytes in monitor delivery, and adds an `ath11k_warn()` per trimmed frame. It also changes RX-flag clearing. [Downstream monitor patch][ow-monitor-patch]

Consequences for measurements:

- Retain kernel, backports, patch-stack and firmware provenance alongside pcap/trace data.
- Validate actual frame length/FCS interpretation before trusting beacon parsing or comparing captures from different kernels.
- Per-frame warning output can change load and host-delivery timing. It does not necessarily change a true radio latch, but it can change queues/loss and any host-side estimator.
- Do not carry the patch blindly into trunk or remove it from the user's router without review. It is evidence of downstream behavior to account for, not a verified universal eight-byte rule.

OpenWrt exposes `ATH11K_TRACING` through `CONFIG_PACKAGE_MAC80211_TRACING` and debugfs through `CONFIG_PACKAGE_MAC80211_DEBUGFS`. Whether the installed router was built with either option still needs inventory. [OpenWrt tracing configuration][ow-ath-config]

## What router control now unlocks

- **Passive AHB/WMI observation** on a concrete supported board, rather than waiting for an unknown client chipset.
- **Supported monitor capture** as a second view for beacon-relative/common-view experiments, subject to the downstream caveats above.
- **FTM responder trials:** current ath11k advertises/responds to responder configuration only when firmware advertises `WMI_TLV_SERVICE_RTT`, and sends the responder vdev parameter for AP/mesh. The user can control the AP configuration, but firmware service availability and userspace configuration support must first be checked. [Responder gate][ath-ftm]
- **Hybrid anchor experiments:** a controlled AP plus Linux endpoints makes a wired reference/control channel plausible. It does not prove that the AP's wired ports offer a PHC or that wired reference time is transferred into its Wi-Fi TSF.

The first remote action should be **read-only inventory**—OpenWrt release/build, `uname`, installed wireless/firmware packages, wiphy capability dump, driver/firmware logs, enabled tracing options and firmware/board-data hashes where practical. No such remote action was executed here.

# 4. Intel: a present netlink experiment, with two driver generations

Do not collapse Intel's `mvm/mld-mac80211.c` and its separate newer **`iwlwifi/mld/`** driver into one file or one hardware promise. Both have relevant current source; the exact active driver generation and firmware remain inventory facts.

## MVM: management timestamp control + PHC + gated PMSR

Current MVM has:

- `hw_timestamp_max_peers = 1` **only when firmware advertises `IWL_UCODE_TLV_CAPA_TIME_SYNC_BOTH_FTM_TM`** (`mvm/mac80211.c:506–508`).
- `set_hw_timestamp` wired in both MVM ops tables; its implementation requires a specific peer MAC and enables TM and FTM protocol bits (`6332–6348`).
- `iwl_mvm_time_sync_config()` sends `WNM_80211V_TIMING_MEASUREMENT_CONFIG_CMD`; it rejects a different peer while one is active with `-ENOBUFS`.
- A real matching/notification path: frame queues select TM/FTM for the configured peer, correlate by peer/dialog token, and report RX frame/ACK TX or TX frame/ACK RX times. Firmware times are assembled from high/low words in **10 ns units**, then converted through `iwl_mvm_ptp_get_adj_time()` before filling skb/mac80211 timestamps.
- PHC registration with read/adjust/cross-timestamp operations in `mvm/ptp.c`, initialized during firmware bring-up.

Sources: [MVM advertisements][iwl-mvm-caps], [MVM control/ops][iwl-mvm-control], [time-sync command and event flow][iwl-mvm-timesync], [frame selection][iwl-mvm-selection], [PHC][iwl-mvm-ptp], [bring-up][iwl-mvm-fw].

**First useful management experiment:** on a device advertising the capability, enable timestamping for one explicit peer through the new Rust handle, arrange a valid TM/FTM exchange, and observe the existing typed `FRAME`/`FRAME_TX_STATUS` fields. Start with one exchange at a time: the MVM queue-matching code expects a single outstanding skb and discards obsolete non-matches. Disable the **same peer** before selecting another; omission of MAC is not supported for this driver. This is a proposed active experiment, not something run here. [Matching behavior][iwl-mvm-timesync]

**Separate existing ranging experiment:** MVM advertises FTM responder support and `pmsr_capa` when firmware has **`IWL_UCODE_TLV_CAPA_FTM_CALIBRATED`**. It implements `start_pmsr`/`abort_pmsr` and reports measurement results. Thus an appropriately capable Intel MVM client plus the user-controlled RAX120v2 **if it advertises RTT responder support** is a plausible standard nl80211 ranging pair. FTM ranging reports are not the same interface as timestamped management-frame events and do not alone deliver host clock synchronization. [PMSR gate][iwl-mvm-caps] [PMSR callbacks][iwl-mvm-control] [MVM measurement results][iwl-mvm-ftm]

## New MLD driver: management timing is concrete; PMSR needs an advertisement gate

The separate `iwlwifi/mld/` implementation sets `wiphy->hw_timestamp_max_peers = 1` in its wiphy setup, registers `set_hw_timestamp`, sends the same timing-configuration command, and handles frame/ACK timing notifications through its PHC adjustment mapping. It also registers a PHC from `iwl_op_mode_mld_start()` in `mld/mld.c:486`. [MLD capability advertisement][iwl-mld-caps] [MLD control][iwl-mld-control] [MLD time-sync implementation][iwl-mld-timesync] [MLD PHC][iwl-mld-ptp] [MLD startup][iwl-mld-start]

There is a useful **reachable-versus-declared warning even in this more capable sibling**: the new MLD driver has `start_pmsr`/`abort_pmsr` ops and a real FTM request/result implementation, but this study found **no `pmsr_capa` advertisement in its production source**. `nl80211_pmsr_start()` returns `-EOPNOTSUPP` when the wiphy capability pointer is absent. Consequently, do **not** declare MLD standard PMSR ready based only on the callbacks; inspect `GET_WIPHY` and treat this as a specific follow-up gap. [MLD callbacks][iwl-mld-control] [MLD FTM implementation][iwl-mld-ftm] [nl80211 PMSR gate][pmsr-gate]

The source-level absence check used the complete local Intel source plus pinned GitHub blob equivalence for the current MLD production directory; its only differing production file was the inspected allocator-only regulatory change. Management timestamp capability is independently present and does not depend on the missing PMSR advertisement.

**Limits for both:** a PHC and TM/FTM timestamp pipeline do not demonstrate ordinary UDP/Ethernet PTP socket timestamp support, universal firmware support, calibrated RF accuracy, or AES67 readiness. The new Rust control is still useful before any of those broader claims are resolved.

# 5. MediaTek: retain a different opportunity, not a false common capability

The focused current-trunk check covered MT7615, MT7915, MT7921, MT7925 and MT7996 ops, shared mt76 status translation, and selected RX/TSF implementations. It found no `set_hw_timestamp`, `hw_timestamp_max_peers`, PHC registration, PMSR initiation or FTM-responder control in those inspected paths. This is **not** a statement about every downstream MediaTek firmware/driver or every mt76 chip.

What is genuinely implemented is different and potentially useful:

- MT7921 and MT7925 register `get_tsf = mt792x_get_tsf`. The shared function selects a BSS/OMAC context, triggers a software TSF read/latch through `MT_LPON_TCR`, and reads low/high words from `MT_LPON_UTTR0/1`. There is also an explicit TSF setter; do **not** invoke it for a passive experiment. [MT792x clock operations][mt792x-tsf] [MT7921 ops][mt7921-ops] [MT7925 ops][mt7925-ops]
- MT7915 and MT7996 have their own TSF read/set/offset operations connected to their ops tables. These give a source-visible clock-read starting point that current ath11k lacks, without proving continuity or safe independence from BSS timing. [MT7915 TSF][mt7915-tsf] [MT7996 TSF][mt7996-tsf]
- Selected RX implementations read a **32-bit receive timestamp**, set `RX_FLAG_MACTIME_START`, and explicitly comment that all subframes of an A-MPDU share the timestamp. Shared mt76 code copies that into `device_timestamp` and `mactime`. This is actual receive metadata, not TM/FTM frame/ACK timestamps or ordinary socket hwtstamps. [MT7921 RX][mt7921-rx] [MT7925 RX][mt7925-rx] [MT7996 RX][mt7996-rx] [Shared status translation][mt76-status]

**Immediate standard-netlink role:** include MediaTek in the same capability inventory and preserve an honest unsupported result for `SET_HW_TIMESTAMP`. Do not infer positive management timing support from TSF access. **Next distinct experiment:** read-only clock/receive-time diagnostics or monitor/radiotap beacon-relative observation on a supported actual chip. Radiotap/AF_PACKET observations and debugfs/driver TSF access are not this new nl80211 timestamp API; keep separate adapters and capability labels rather than forcing them through one misleading abstraction.

# 6. Opportunity order and unresolved proof obligations

| Course | Smallest useful next move | Evidence now available | Still needs proof |
|---|---|---|---|
| Generic Rust timing interface | Complete flag/control, retain typed events, add capability-first example | Trunk API unchanged; Intel MVM and new MLD have actual control/event paths | Actual device/firmware acceptance and timestamped exchanges |
| RAX120v2 RX diagnostics | Read-only inventory, then operator-authorized tracing build/capture | Concrete IPQ8074/hw2.0 AHB target; unchanged WMI hook; host monitor support | Installed OpenWrt/backports/firmware identity, valid TSF semantics |
| Intel ↔ controlled OpenWrt ranging | Discover MVM PMSR and ath11k RTT-responder advertisements | Both sides have relevant gated source paths | Firmware compatibility, AP userspace support, results/calibration; new MLD PMSR advertisement gap |
| Common-view/beacon-relative | Validate beacon payload and local RX-time pairing | ath11k monitor/WMI candidates; mt76 RX metadata and TSF readers | Frame position, propagation bias, reset epochs, host correlation |
| ath11k TX observation | Trace already requested HTT PPDU times and WBM candidate | Same implemented metadata on 7.3-rc2 | Correct packet/retry correlation, domains and timestamp position |
| Full Wi-Fi PTP/AES67 | Preserve modular clock/packet/audio timing responsibilities | Controlled Linux topology and alternative hardware lanes | Continuous clock, ordinary-packet timestamps, host/audio-clock mapping, accuracy and delivery deadlines |

We can now authorize **less speculative implementation**, not a broader capability promise. Completing a verified netlink primitive has high reuse even when a particular radio rejects it. Owning the AP improves what can be configured and instrumented; it does not replace firmware semantics or RF validation.

## Architectural checkpoint

- **Possible now:** finish the Rust control unchanged; choose an Intel management-timing experiment; target RAX120v2 with an exact ath11k hardware family; keep MediaTek as a clock/read-RX alternative.
- **Not newly solved by trunk:** ath11k PHC/ordinary packet timestamping, per-packet TX correlation, TSF domain/reset semantics, or universal FTM support.
- **New tension found:** OpenWrt is its own kernel/backports/patch/firmware composition, including behavior-changing monitor patches. “Port to upstream Linux” and “deploy to the router” need separate proofs.
- **Focused next gate:** inventory the actual RAX120v2 and available Intel/MediaTek clients, choose a **capability-advertised** experiment, and keep trace/control work observational until its measurement semantics are established.

## Verification and boundaries

- Re-ran `git ls-remote` for Linux `HEAD/master` and OpenWrt `HEAD/main`; fetched commit metadata and Makefiles by those hashes.
- Downloaded focused pinned files, compared 59 Linux files byte-for-byte, inspected each of the four diffs, and checked current Intel MLD directory blob identity. Scratch includes a reproducible file-comparison manifest.
- Used OpenWrt's non-truncated recursive tree to locate the actual board DTS, image, target, calibration, firmware and ath11k patch sources; did not infer hardware identity from a third-party product table.
- Inspected control policy/handler, optional timestamp event construction, ath11k reachable data paths, Intel notification/PHC/PMSR gates, and selected MediaTek TSF/RX implementations.
- No kernel or tracker modification, driver patch application, compile, image installation, firmware command, live netlink control, radio capture, clock change or timing-performance test was performed. Rust implementation/test results belong to the implementing agent, not this research.

## Cross-references

- [Direction update](/design/modernization/direction1.gpt6a.md): owns all-Linux/OpenWrt control, RAX120v2, AES67 ambition, immediate Rust scope, and preserved alternative courses.
- [ath11k source audit](/design/modernization/ath11k0.gpt6a.md): detailed timestamp provenance and passive patch specification; this document establishes that the relevant code remains unchanged on pinned current trunk.
- [Linux interface analysis](/design/modernization/linux-interfaces0.gpt6a.md): complementary PHC versus ordinary socket versus management timestamping contract; do not collapse these because a device supports one.
- [Protocol/deployment audit](/design/modernization/protocol0.gpt6a.md): one-way/two-way and path-delay limits remain applicable even with both endpoints and AP under control.
- [PMSR next seam](/design/modernization/pmsr-next1.gpt6a.md): owns capability/result typing, the coarse `CLOCK_BOOTTIME` result-time caveat, successful extended-ACK cookies, and request-socket/early-event correlation. Its inspected `nl80211.h` and `net/wireless/pmsr.c` are byte-identical on this pinned trunk; the separate Rust dependency audit is not duplicated here.

# Primary-source references

Linux links below are pinned to `df2908090cda368b01ff43709f51890076c56157`; OpenWrt links to `fe4bb132561130e85cc87f27691e55ca9ac5cd20`. Scratch copies mirror their source paths beneath `.test-agent/trunk/linux/` and `.test-agent/trunk/openwrt/`.

[linux-commit]: https://github.com/torvalds/linux/commit/df2908090cda368b01ff43709f51890076c56157
[linux-makefile]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/Makefile#L1-L6
[local-commit]: https://github.com/torvalds/linux/commit/66498c75b4f8017f62d720d9b59675bdf3abce91
[openwrt-commit]: https://github.com/openwrt/openwrt/commit/fe4bb132561130e85cc87f27691e55ca9ac5cd20
[nl-nan-delta]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/net/wireless/nl80211.c#L17325-L17700
[mt7925-delta]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/mediatek/mt76/mt7925/main.c#L1100-L1117
[iwl-reg-delta]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mld/regulatory.c#L510-L525
[ath-rx-layout]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/rx_desc.h#L808-L1019
[ath-normal-rx]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/dp_rx.c#L2380-L2650
[ath-monitor-parser]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/hal_rx.c#L1474-L1483
[ath-monitor-delivery]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/dp_rx.c#L5039-L5124
[ath-wmi-layout]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/wmi.h#L4971-L5001
[ath-wmi-parse]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/wmi.c#L5959-L6097
[ath-tx-layout]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/hal_desc.h#L1560-L1675
[ath-tx-parser]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/dp_tx.c#L656-L764
[ath-ppdu-layout]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/dp.h#L1209-L1225
[ath-ppdu-startup]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/mac.c#L6678-L6683
[ath-ppdu-parser]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/dp_rx.c#L1241-L1261
[ath-cfr]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/cfr.c#L255-L407
[ath-ops]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/mac.c#L10068-L10125
[nl-command]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/include/uapi/linux/nl80211.h#L1324-L1332
[nl-attrs]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/include/uapi/linux/nl80211.h#L2928-L2953
[nl-policy]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/net/wireless/nl80211.c#L1052-L1053
[nl-handler]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/net/wireless/nl80211.c#L19227-L19248
[nl-registration]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/net/wireless/nl80211.c#L20568-L20579
[nl-events]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/net/wireless/nl80211.c#L22005-L22085
[rax-dts]: https://github.com/openwrt/openwrt/blob/fe4bb132561130e85cc87f27691e55ca9ac5cd20/target/linux/qualcommax/dts/ipq8074-rax120v2.dts#L1-L532
[rax-image]: https://github.com/openwrt/openwrt/blob/fe4bb132561130e85cc87f27691e55ca9ac5cd20/target/linux/qualcommax/image/ipq807x.mk#L269-L295
[ow-target]: https://github.com/openwrt/openwrt/blob/fe4bb132561130e85cc87f27691e55ca9ac5cd20/target/linux/qualcommax/Makefile#L1-L21
[ow-subtarget]: https://github.com/openwrt/openwrt/blob/fe4bb132561130e85cc87f27691e55ca9ac5cd20/target/linux/qualcommax/ipq807x/target.mk#L1-L7
[ow-wlan-node]: https://github.com/openwrt/openwrt/blob/fe4bb132561130e85cc87f27691e55ca9ac5cd20/target/linux/qualcommax/patches-6.18/0121-arm64-dts-ipq8074-Add-WLAN-node.patch#L4-L25
[ath-ahb]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/ahb.c#L27-L42
[ath-ipq8074]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/core.c#L42-L130
[rax-calibration]: https://github.com/openwrt/openwrt/blob/fe4bb132561130e85cc87f27691e55ca9ac5cd20/target/linux/qualcommax/ipq807x/base-files/etc/hotplug.d/firmware/11-ath11k-caldata#L10-L70
[ow-backports]: https://github.com/openwrt/openwrt/blob/fe4bb132561130e85cc87f27691e55ca9ac5cd20/package/kernel/mac80211/Makefile#L11-L23
[ow-linuxfw-ath]: https://github.com/openwrt/openwrt/blob/fe4bb132561130e85cc87f27691e55ca9ac5cd20/package/firmware/linux-firmware/qca_ath11k.mk#L9-L15
[ow-linuxfw]: https://github.com/openwrt/openwrt/blob/fe4bb132561130e85cc87f27691e55ca9ac5cd20/package/firmware/linux-firmware/Makefile#L10-L16
[ow-boardfw]: https://github.com/openwrt/openwrt/blob/fe4bb132561130e85cc87f27691e55ca9ac5cd20/package/firmware/ipq-wifi/Makefile#L7-L273
[ow-monitor-patch]: https://github.com/openwrt/openwrt/blob/fe4bb132561130e85cc87f27691e55ca9ac5cd20/package/kernel/mac80211/patches/ath11k/949-wifi-ath11k-fix-monitor-rx-pktlen.patch#L1-L89
[ow-ath-config]: https://github.com/openwrt/openwrt/blob/fe4bb132561130e85cc87f27691e55ca9ac5cd20/package/kernel/mac80211/ath.mk#L19-L41
[ath-ftm]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/ath/ath11k/mac.c#L3832-L3844
[iwl-mvm-caps]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mvm/mac80211.c#L484-L508
[iwl-mvm-control]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mvm/mac80211.c#L6288-L6440
[iwl-mvm-timesync]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mvm/time-sync.c#L15-L173
[iwl-mvm-selection]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mvm/time-sync.h#L20-L33
[iwl-mvm-ptp]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mvm/ptp.c#L209-L317
[iwl-mvm-fw]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mvm/fw.c#L1908-L1918
[iwl-mvm-ftm]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mvm/ftm-initiator.c#L1330-L1432
[iwl-mld-caps]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mld/mac80211.c#L353-L369
[iwl-mld-control]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mld/mac80211.c#L2830-L2987
[iwl-mld-timesync]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mld/time_sync.c#L28-L239
[iwl-mld-ptp]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mld/ptp.c#L279-L316
[iwl-mld-start]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mld/mld.c#L469-L489
[iwl-mld-ftm]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/intel/iwlwifi/mld/ftm-initiator.c#L231-L431
[pmsr-gate]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/net/wireless/pmsr.c#L416-L430
[mt792x-tsf]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/mediatek/mt76/mt792x_core.c#L332-L379
[mt7921-ops]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/mediatek/mt76/mt7921/main.c#L1549-L1611
[mt7925-ops]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/mediatek/mt76/mt7925/main.c#L2715-L2783
[mt7915-tsf]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/mediatek/mt76/mt7915/main.c#L1018-L1125
[mt7996-tsf]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/mediatek/mt76/mt7996/main.c#L1706-L1815
[mt7921-rx]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/mediatek/mt76/mt7921/mac.c#L300-L323
[mt7925-rx]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/mediatek/mt76/mt7925/mac.c#L499-L522
[mt7996-rx]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/mediatek/mt76/mt7996/mac.c#L557-L580
[mt76-status]: https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/drivers/net/wireless/mediatek/mt76/mac80211.c#L1274-L1297

# Addendum: master is the checkpoint, not a permanent ceiling

The user's follow-up clarifies that **`torvalds/master` is the requested trunk checkpoint**, not the furthest acceptable source of a consequential timing/FTM/NAN capability. This bounded report inspected the master and OpenWrt pins above; **it did not inspect or pin canonical `wireless-next`** and therefore makes no claim about capabilities pending there.

If a focused follow-up finds a material opportunity only on canonical `wireless-next`—for example, a missing capability advertisement becoming reachable—preserve it as a **distinct candidate baseline** with the verified canonical repository URL, exact branch/ref, commit hash, observed date/version, changed source paths, and capability delta. Do not relabel that candidate as present in master, silently substitute it for the router's backports, or describe a master-only absence as a permanent hardware/backend limitation.

No additional tree survey is undertaken under this clarification. The immediate recommendation remains the verified Rust management-timestamp control, followed by capability-led experiments. For PMSR, use the [parent's next-seam analysis](/design/modernization/pmsr-next1.gpt6a.md) rather than repeating its ACK/dependency investigation; this report contributes the current-master source-equivalence check and the separate Intel MLD advertisement warning.
