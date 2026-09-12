---
type: Research
title: "Toward Inferno over Wi-Fi: Intel's supported timing path, a full wireless driver survey, and clock-topology conjectures"
description: What Inferno (Dante) actually needs, which wireless drivers upstream have any timing machinery at all, how the iwlwifi PHC/TM/FTM dataflow works, and three conjectured architectures for carrying a PTP-domain clock across a Wi-Fi link.
status: draft
generated: { by: "model:gpt6 (parent session; exact model identity uncertain, harness is OpenCode)", at: "2026-09-12" }
tags: [wifi, ptp, iwlwifi, mt76, ath11k, tm-ftm, statime, inferno, dante, aes67]
sources:
  - id: linux-baseline
    resource: https://github.com/torvalds/linux/commit/66498c75b4f8017f62d720d9b59675bdf3abce91
    title: "/usr/local/src/linux at 66498c75b4f8 (Makefile 7.2.0, merged net-next 7.2/7.3-rc content)"
  - id: inferno
    resource: https://github.com/teodly/inferno
    title: "teodly/inferno — unofficial Rust implementation of the Dante protocol"
  - id: statime
    resource: https://github.com/pendulum-project/statime
    title: "pendulum-project/statime — Rust PTP v2.1 (IEEE 1588-2019) library and statime-linux daemon"
  - id: iwlwifi-mld-ptp-rx-ts
    resource: https://github.com/torvalds/linux/commit/f1699ad5857d
    title: "wifi: iwlwifi: mld: add debugfs for using ptp clock time for monitor interface"
  - id: iwlwifi-settime-stub
    resource: https://github.com/torvalds/linux/commit/81d90d93d22c
    title: "wifi: iwlwifi: Implement settime64 as stub for MVM/MLD PTP"
---

# Stage setting

This document records the first survey that turned "is any of this viable upstream?"
from a feeling into evidence. The ath11k course is parked at a hardware gate
([`wiptpn-modern-radio`](/design/modernization/index.md), RAX120 v2 absent from the
build host), and the user asked whether the effort has any actual win condition at
all, or whether another vendor's silicon carries the destination instead. The
destination is now stated concretely: **Inferno (Dante/AES67 audio) over Wi-Fi**,
which subsumes the earlier AES67 north star
([`aes67-paths1.gpt6a.md`](/design/modernization/aes67-paths1.gpt6a.md)) with a real
codebase attached.

Three results, each with its own section:

1. The destination's requirements are narrower and more standard than feared:
   Inferno is already a **PHC consumer** with an external PTP daemon doing clock
   discipline. The Wi-Fi problem reduces to *maintaining a PTP-domain clock across
   the radio link*, plus ordinary media delivery.
2. A full sweep of `drivers/net/wireless/` shows **Intel iwlwifi is the only
   vendor-invested timing path upstream** (PHC + host cross-timestamp + per-peer
   TM/FTM time transfer), and **mt76 is the only maintained driver with raw TSF
   control**. Nobody — no vendor — hardware-timestamps ordinary data packets over
   Wi-Fi.
3. Three clock topologies can carry PTP across the air, ordered from
   most-supported to most-portable. The first is buildable with ~$60 of Intel
   M.2 cards and one new userspace component, which is precisely the component
   this workspace's Rust nl80211 tooling has been accumulating toward.

# The destination: what Inferno actually needs

[Inferno](https://github.com/teodly/inferno) is an entirely user-space Rust
implementation of the (undocumented) Dante audio-networking protocol: ALSA virtual
soundcard (`alsa_pcm_inferno`), media flows (`inferno_aoip/src/device_server/`),
mDNS discovery (`searchfire`), and Dante Controller interop (`arc_server`). It is
alpha-but-used-in-production, FOSS/copyleft, ~12 MB RAM.

Its clock architecture — read directly from
[`inferno_aoip/src/media_clock.rs`](https://github.com/teodly/inferno/blob/master/inferno_aoip/src/media_clock.rs)
and `device_server/settings.rs` — is the decisive fact for us:

- **`CLOCK_PATH` accepts either a usrvclock socket or a PTP clock device path**
  (`/dev/ptpN`). The `MediaClock` type wraps a `usrvclock::ClockOverlay` and
  queries the clock very frequently (the README warns about the CPU load).
- **Inferno never adjusts the clock.** It is a pure consumer. Frequency-offset
  display in Dante Controller additionally wants write permission on the PHC
  (the read-frequency ioctl path), but steering belongs to the daemon.
- Clock discipline is external by design: **PTPv2 via upstream
  [Statime](https://github.com/pendulum-project/statime)** (or linuxptp — the
  README ships a working `ptp4l -p /dev/ptp0` invocation), **PTPv1 (pure Dante)
  via the author's Statime fork** (`teodly/statime`, branch `inferno-dev`), because
  no other open-source PTPv1 daemon exists. The README thanks Project
  Pendulum/Trifecta Tech explicitly for Statime and "collaboration on features
  needed for audiovisual networks".
- Media timing parameters are forgiving by default: `RX_LATENCY_NS` / 
  `TX_LATENCY_NS` default to **10 ms**, i.e. the media plane runs with generous
  playout buffering relative to the PTP media clock. The clock, not the packet
  path, is the precision-critical piece.

Two Statime gaps the README asks for appear **already implemented in current
Statime** (checked locally at `~/a/pendulum-project/statime`,
`statime-linux/src/config/mod.rs`): `hardware_clock: Auto | Required | Specific |
None` (touch PHCs only — README issue
[#517](https://github.com/pendulum-project/statime/issues/517)) and
`virtual_system_clock: bool` (CLOCK_MONOTONIC-based virtual clock — issue
[#389](https://github.com/pendulum-project/statime/issues/389)). The README
predates these; behavior still needs bench verification, but the blockers the
README describes are config-surface-present upstream.

**Consequence:** the whole Wi-Fi problem decomposes into exactly two
independent workstreams:

1. **Clock:** get a good PTP-domain clock into `CLOCK_PATH` on a Wi-Fi-attached
   machine (a kernel PHC, or a usrvclock socket fed by anything).
2. **Media:** deliver RTP/multicast audio across the air acceptably at 10 ms
   latency. Hard Wi-Fi engineering (multicast is unacknowledged, basic-rate,
   DTIM-buffered), but *not* clock engineering — and Inferno's TX multicast
   configuration is already user-controllable per the README comparison table.

# Full wireless driver survey (Linux `66498c75b4f8`)

Method: exhaustive greps over `drivers/net/wireless/` for `ptp_clock_register`,
`getcrosststamp`, `\.set_hw_timestamp`, `\.start_pmsr`, `\.get_tsf/.set_tsf/
.offset_tsf`, `RX_FLAG_MACTIME` (who reports over-air RX times at all),
`get_ts_info`, and `skb_tstamp_tx/skb_tx_timestamp`; plus `git log` momentum
analysis. Every cell below was grepped, not remembered.

| Driver(s) | PHC | crosststamp | get/set/offset_tsf | `set_hw_timestamp` (TM/FTM) | `start_pmsr` (FTM responder) | RX mactime |
|---|---|---|---|---|---|---|
| **iwlwifi mld + mvm** (Intel, Wi-Fi 7 BE200-class + prior) | ✅ both generations | ✅ FW-accelerated | — | ✅ (1 peer) | ✅ | ✅ |
| **mt76** mt7615/7915/7921/7925/7996 (MediaTek; AP chips + cheap M.2 clients) | ❌ | ❌ | ✅ **all five** | ❌ | ❌ | ✅ |
| mac80211_hwsim (virtual) | ❌ | ❌ | get+set | ❌ (gap) | ✅ | ✅ |
| ath9k/htc, carl9170, ath5k (legacy Atheros) | ❌ | ❌ | ✅ | ❌ | ❌ | ✅ |
| ath10k | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ |
| **ath11k / ath12k** (Qualcomm, RAX120 v2 is ath11k) | ❌ | ❌ | ❌ **none** | ❌ | ❌ **not wired** | ✅ (monitor/DP paths) |
| rtw88 / rtw89 / rtlwifi / rtl8xxxu (Realtek) | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ |
| rt2x00, b43/brcmsmac, wlcore/wl1251, zd1211rw, adm8211, rtl818x (older) | ❌ | ❌ | some get_tsf | ❌ | ❌ | ✅ |
| brcmfmac (Broadcom fullmac) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |

Unconditional negatives, all grepped:

- **No wireless driver or mac80211 layer implements `get_ts_info` or
  `ndo_hwtstamp_set/get`.** Socket hardware timestamping of ordinary packets does
  not exist over Wi-Fi at any vendor. "PTP over Wi-Fi like Ethernet" is
  greenfield everywhere, not an ath11k-specific failure.
- **No `skb_tx_timestamp`/`skb_tstamp_tx` anywhere in wireless or mac80211** —
  re-confirmed at this baseline; the software-TX-timestamp baseline question
  ([`wiptpn-modern-software`](/design/modernization/index.md)) still stands
  driver-agnostically.
- **No nl80211 userspace API for TSF.** The only TSF in `nl80211.h` is
  `NL80211_ATTR_SCAN_START_TIME_TSF` (scan reporting). mt76's `get/set/offset_tsf`
  are kernel-internal mac80211 ops; userspace cannot reach them without a new
  driver/debugfs/netlink surface.
- TM/FTM management-frame hardware timestamps reach userspace **only** via
  `NL80211_ATTR_RX_HW_TIMESTAMP` / `NL80211_ATTR_TX_HW_TIMESTAMP` on
  `NL80211_CMD_FRAME` RX notifications and `NL80211_CMD_FRAME_TX_STATUS`, and
  only from drivers implementing `set_hw_timestamp` — i.e. **iwlwifi only**.
  `NL80211_ATTR_MAX_HW_TIMESTAMP_PEERS` (u16) in the wiphy dump advertises the
  capability (currently always 1).

Momentum, from the local full git history: the only *recent* wireless timing
commits are iwlwifi's — PTP removal race fixes (7.0), the community `settime64`
stub ([81d90d93](https://github.com/torvalds/linux/commit/81d90d93d22c), Dec 2025),
PTP core crosstimestamp API adoption (7.2), 64-bit radiotap timestamps (mvm), and
the monitor-mode `rx_ts_ptp` debugfs
([f1699ad5857d](https://github.com/torvalds/linux/commit/f1699ad5857d), May 2025,
"useful for e.g. synchronizing multiple NICs"). mt76's adjacent commits are MLO
beacon plumbing, not timing. Qualcomm commits are stats/debug only. **Intel is
the only vendor investing in Wi-Fi timing upstream, and it is doing so in
current-generation code (mld), not legacy maintenance.**

# The Intel dataflow, precisely (all read from source)

- **Clock domain.** `mld/ptp.c` builds `iwlwifi-PTP` on the firmware **GP2
  counter** (µs, 32-bit, ~71 min wrap; driver-owned wrap detection via a 5 s
  threshold + delayed work; raw read fails on `0x5a5a5a5a` when the device
  sleeps). Not TSF. `gettime64` applies a driver-side affine mapping
  (`scale_update_adj_time_ns + delta + scaled_diff`); `adjtime` shifts `delta`;
  `adjfine` re-anchors and rescales; `settime64` is `-EOPNOTSUPP` (stub satisfies
  new PTP-core requirements); `max_adj = 0x7fffffff`. This is exactly the
  "leave the radio counter alone, discipline a logical domain" formula preserved
  in [`linux-interfaces0.gpt6a.md`](/design/modernization/linux-interfaces0.gpt6a.md#proposed-architectural-contract).
- **Host correlation.** `getcrosststamp` vs `CLOCK_REALTIME`, firmware-latched
  via `WNM_PLATFORM_PTM_REQUEST` when `IWL_UCODE_TLV_CAPA_SYNCED_TIME` is
  advertised (sampling loop fallback in mvm). This is the hardware-simultaneous
  host↔device latch the design docs flagged as a separate capability axis.
- **Over-air time transfer.** `set_hw_timestamp` (nl80211, per-peer, 1 peer,
  firmware-capability-gated) makes the firmware timestamp the TM/FTM action-frame
  exchange. The driver converts the firmware's 10 ns-unit t1..t4 values through
  the **same affine mapping into the PHC domain** (`iwl_mvm_ptp_get_adj_time`) and
  re-injects them: t2/t3 into `skb_hwtstamps()`/`rx_status->ack_tx_hwtstamp` on
  the RX event, t1/t4 into `skb_hwtstamps()`/`tx_status.ack_hwtstamp` on the TX
  confirm. mac80211/cfg80211 then deliver them as the nl80211 attributes above.

```
STA (iwlwifi, PHC steered by adjtime/adjfine)
  TX TM/FTM frame ─ t1 ─► FRAME_TX_STATUS {TX_HW_TIMESTAMP}   ┐ all four values
  peer ACK        ─ t4 ─► FRAME_TX_STATUS {ACK → RX_HW_TS}    │ already in the
  peer frame      ─ t2 ─► CMD_FRAME RX {RX_HW_TIMESTAMP}      │ iwlwifi-PTP
  my ACK          ─ t3 ─► CMD_FRAME RX {ACK_TS}               ┘ clock domain
```

A userspace daemon therefore sees, for each exchange, four device-clock-domain
timestamps it can independently verify by reading `/dev/ptpN` (this workspace's
[`ptp-phc-observe`](/home/rektide/src/ptp-rs/README.md) does exactly that), can
compute 802.1AS-style offset/ delay from, and can close the loop on via
`adjtime`/`adjfine`. TM alone yields local t1/t4 (RTT, no offset); FTM carries the
responder's t1/t4 in-band, which is what makes offset computation possible — so
the **peer must run an FTM responder** (hostapd ftm_responder over
`start_pmsr`; iwlwifi and hwsim implement it upstream).
- **Monitor mode** is genuinely a side surface: `rx_ts_ptp` debugfs (mld) just
  rewrites monitor-RX radiotap mactime into the PTP domain. Useful as a passive
  diagnostic; not the sync mechanism.
- **What stock daemons can't do:** `ptp4l`/Statime expect socket timestamps on
  PTP packets. The TM/FTM events arrive via a different channel entirely. The
  missing piece is a **transport shim**, which is new work — and it is precisely
  the kind of shim Statime's platform-abstracted design (network + clock traits,
  per its README structure section) anticipates.

# The mt76 course, stated honestly

mt76 is the only maintained silicon with raw TSF control — and it spans both
roles: AP-class chips (MT7915/MT7986/MT7996, OpenWrt-native) *and* cheap M.2
client cards (MT7921/MT7925, Wi-Fi 6/7, ~$15–25), all five subdrivers implementing
`get_tsf`/`set_tsf`/`offset_tsf` plus RX mactime. That is the same raw material
the original ath9k Wi-PTP paper used, on current hardware in both link roles.

But the userspace gap is real: those ops are kernel-internal (no nl80211 TSF
API), so every mt76 route requires driver patches:

1. **PHC-from-TSF** (the Wi-PTP recipe port): wrap TSF in a `ptp_clock_info` —
   small, upstreamable, zero precedent in-tree.
2. **PTP-steered TSF**: a daemon-side path into `offset_tsf` (debugfs or a new
   netlink op) so the AP's beacons/TSF carry PTP-aligned time.
3. **FTM responder**: `start_pmsr` is not implemented in mt76, so hostapd's FTM
   responder cannot function on it upstream today.

No in-tree momentum exists for any of these; upstream appetite is unknown. This
course buys OpenWrt-native deployment at the cost of owning driver work
indefinitely. Preserve it; don't lead with it.

# Conjectures: three clock topologies for Inferno over Wi-Fi

The media plane (multicast RTP over WMM, 10 ms buffers, DC interop) is common to
all three and is its own workstream. The topologies differ only in **how the
PTP-domain clock crosses the air**.

## A. Intel↔Intel: the supported-parts bench (recommended)

```mermaid
flowchart LR
  GM[wired PTP grandmaster] -->|wired NIC| AP
  subgraph AP[x86 AP host]
    APN[wired NIC PHC] -->|statime hardware-clock mode| APS[statime PTPv2]
    BE1[BE200 AP mode + hostapd FTM responder] -.own iwlwifi-PTP.- APS
  end
  BE1 ==>|TM/FTM exchange, t1..t4 in PHC domain over nl80211| BE2[BE200 STA]
  subgraph STA[x86/SBC endpoint]
    SHIM[Rust nl80211 shim: set_hw_timestamp + TM/FTM parse + offset servo]
    BE2 --> SHIM -->|adjtime/adjfine| P2[/dev/ptpN iwlwifi-PTP/]
    P2 -->|CLOCK_PATH| INF[Inferno CLOCK_PATH=/dev/ptpN]
  end
```

- Everything except the **shim** exists and is maintained: iwlwifi-PTP ×2,
  crosststamp, `set_hw_timestamp`, FTM responder via hostapd, Statime
  `hardware-clock` mode, Inferno `CLOCK_PATH`. The shim is: enable
  `set_hw_timestamp` per peer, consume `CMD_FRAME`/`FRAME_TX_STATUS` timestamp
  attributes, estimate offset/delay, servo the local PHC — or feed usrvclock and
  skip kernel steering entirely. Each piece is a small typed extension of the
  existing wl-nl80211 tooling (see "Build order").
- Two BE200 cards are ~$60 total and exercise every capability iwlwifi actually
  ships. This converts the parked "can we even observe a radio clock" question
  into "how good is TM/FTM under load" — an experiment with a supported ceiling,
  not a firmware archaeology dig.
- Unknowns to treat as experiment outputs, not assumptions: TM/FTM accuracy and
  stability under Wi-Fi load/PowerSave/MLO; whether hostapd's FTM responder
  path is complete on BE200 firmware; Dante Controller tolerance of a Wi-Fi
  endpoint; whether the AP's second PHC (wired uplink vs radio) disciplines
  cleanly in one statime instance.

## B. mt76 AP with PTP-steered TSF (OpenWrt-native follow-on)

AP (MT7996/MT7986 board) runs Statime on its wired NIC and steers radio TSF via a
new `offset_tsf` control path (patch #2 above); clients read PTP-aligned TSF from
beacons via monitor radiotap (passive, driver-free) or a client-side PHC-from-TSF
patch (#1) on an MT7921. Lower fidelity, wholly owned driver surface, no vendor
backing — but the deployment story that fits controlled OpenWrt equipment. Worth
preserving as the *deployment* course once A proves the clock economics.

## C. usrvclock software route (works today-ish, including ath11k)

No driver requirements at all: a userspace synchronizer feeds a
[usrvclock](https://gitlab.com/lumifaza/usrvclock) socket, and Inferno points
`CLOCK_PATH` at it. Two candidate synchronizers, both buildable with existing
tooling: unicast software-timestamped PTP (Statime's `virtual_system_clock`
mode adjacent), or — notably — **RTT-only time signals in the Intel style**: TM
action frames are ACKed by *any* AP including the RAX120 v2, so an Intel STA can
measure over-air RTT (t1/t4, PHC-domain) without peer cooperation, and a Wi-Fi
RTT series could condition a software clock. Lowest accuracy of the three, but it
is the only route that keeps the existing ath11k AP hardware in the story, and it
gives the parked ath11k course an honest, cheap residual role: **RTT peer, not
clock source**.

## Build order (each stage independently valuable)

1. **nl80211 shim pieces** in the wl-nl80211-timing workspace, one slice each:
   (a) `NL80211_CMD_SET_HW_TIMESTAMP` control + `MAX_HW_TIMESTAMP_PEERS` wiphy
   read; (b) capture `RX/TX_HW_TIMESTAMP` attributes in the existing raw
   management recorder — recorder + `ptp-phc-observe` then become one instrument
   over one clock domain on any iwlwifi box; (c) TM/FTM frame TX + t1/t4 parsing
   + offset estimator; (d) output: usrvclock feed and/or PHC servo via netlink
   `PTP_CLOCK_ADJFREQ`-equivalent ioctls (the ptp-rs crate grows a bounded
   steering capability — explicitly *beyond* its current read-only contract, so
   it wants its own ticket and review).
2. **hwsim `set_hw_timestamp` emulation** — small upstreamable patch making the
   whole shim testable driverless; fills a real test gap (hwsim already has
   `start_pmsr` and `get/set_tsf`).
3. **Bench A** (2 × BE200): validate FTM responder on hostapd, TM/FTM event
   quality, shim servo stability, then inferno end-to-end against a wired
   grandmaster.
4. Only then decide whether B (mt76 deployment) earns its driver work.

# Cross-references

- [`linux-interfaces0.gpt6a.md`](/design/modernization/linux-interfaces0.gpt6a.md):
  the capability-vs-interface contract this survey confirms; iwlwifi as precedent;
  the virtual-clock caution that iwlwifi's affine design vindicates.
- [`aes67-paths1.gpt6a.md`](/design/modernization/aes67-paths1.gpt6a.md): the
  earlier AES67 bench conditions; Inferno replaces the abstract "AES67 bench"
  with a concrete consumer of the same clocks.
- [`ath11k0.gpt6a.md`](/design/modernization/ath11k0.gpt6a.md) and
  [`trunk1.gpt6a.md`](/design/modernization/trunk1.gpt6a.md): why the Qualcomm
  course is probe-only; this survey's ath11k/ath12k row is its upstream-momentum
  confirmation.
- [`assessment1.gpt6a.md`](/design/modernization/assessment1.gpt6a.md): the
  preserved alternate courses; topology C is the "receive-only relative timing"
  product finally attached to a named consumer.
- `~/src/ptp-rs` ([README](/home/rektide/src/ptp-rs/README.md)): the observation
  instrument gains a real device class (iwlwifi-PTP) and, deliberately later, a
  steering sibling.
- Beads: this doc informs **`wiptpn-modern-contract`** (course selection; add the
  Intel/shim course), re-targets **`wiptpn-modern-radio`** (BE200 bench as the
  concrete radio), and leaves **`wiptpn-modern-software`** standing unchanged.
- Statime issues referenced by Inferno's README:
  [#517](https://github.com/pendulum-project/statime/issues/517) (PHC-only) and
  [#389](https://github.com/pendulum-project/statime/issues/389) (virtual clock) —
  both appear config-surface-present in current Statime; verify on bench.
