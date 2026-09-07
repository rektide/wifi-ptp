---
type: StatusOverview
title: Where we are — usable Wi-Fi transport, observation tools next
description: Practical project overview and sequence for raw management recording, onboard PHC observation and later synchronization.
resource: /design/modernization/overview2.gpt6a.md
status: draft
generated: { by: "model:openai/gpt-6-astra", at: "2026-09-06" }
tags: [wiptpn, overview, rust, nl80211, phc, management, aes67]
---

# Bottom line

> **Latest coordination gate:** the user requested a short wrap-up and a fresh
> course/model-budget decision. Existing threads may finish; no new agents,
> reviews or implementation slices should start. The separate PHC Rust home is
> now [`~/src/ptp-rs`](file:///home/rektide/src/ptp-rs/README.md), with a committed
> transfer brief. Its completed code still awaits a gated import from this repo.
> **All existing threads have now returned committed author checkpoints.** Parent
> review, PHC import and any further implementation remain paused for the next
> course/budget decision.

**We are not nowhere. We have a useful Wi-Fi transport library and tested timing/discovery primitives. We do not yet have a measured Wi-Fi synchronization service.** The next work turns the primitives into usable observation tools rather than inventing another netlink stack or pretending that a PHC alone is the destination.

The user's current direction is raw management-frame work, use of existing onboard PTP clocks, an isolated wl workspace, and parent-selected sequencing. The [observation brief](/design/modernization/observation2.gpt6a.md) records the authorized boundaries. This overview is the current entry point; [assessment1](/design/modernization/assessment1.gpt6a.md) retains the deeper AP/station, one-way and AES67 opportunity analysis.

# What wl-nl80211 is already useful for

| Use | What exists | What remains outside it |
|---|---|---|
| Inventory and diagnostics | PHY/interface discovery, cached BSS/IE inspection, station counters/rates, channel surveys | Driver-specific availability; polished reset-aware recording/reporting |
| Management frames | RX registration, raw frame events, TX requests and status/cookies | Capture/replay product, complete observation of all RF traffic, protocol/session logic |
| Connection control | Connect/authenticate/associate, keys, EAPOL transport and events | A complete supplicant: credentials, SAE/EAP/handshakes, policy and recovery |
| NAN/Wi-Fi Aware | Substantial typed lifecycle, scheduling, frame and station/key transport | Complete discovery and NDP negotiation engine; generic Wi-Fi need not depend on NAN |
| Timing | Executable TM/FTM timestamp control and meaningful PMSR/FTM capability inspection | Active ranging sessions/results, cross-clock estimation, ordinary-packet PTP |

These are actual request wrappers and codecs, not just aspirational names. A working wrapper still requires a supporting kernel/driver/firmware and appropriate interface state. The [library-wide overview](file:///home/rektide/src/wl-nl80211-timing/design/timing/buildout0.gpt6a.md) gives exact API/example references, safe commands and warnings about state-changing examples.

The completed shared baseline is `f74804e5`, with **178 default tests, 171 no-default tests, 171 smol tests and 2 doctests**. Its known unrelated formatting/rustdoc issues are documented in the [capability report](file:///home/rektide/src/nan-rs/.design/timing/capabilities1.gpt6a.md). This is transport verification, not a radio accuracy result.

# Where the work lives

| Directory | Role |
|---|---|
| **`~/src/wl-nl80211-timing`** | New jj workspace for generic wireless observation/build-out, based on the completed timing/capability tip |
| `~/src/wl-nl80211-nan` | Preserved completed NAN/timing baseline; not the directory being changed by the new recorder work |
| **`~/src/wifi-ptp-now`** | Canonical `wiptpn` tracker, kernel patches and coordination; temporarily retains the completed PHC code pending transfer |
| **`~/src/ptp-rs`** | New canonical home for Rust PHC/PTP device work; README/effort handoff committed, code import gated |
| `~/src/nan-rs` | NAN protocol work and prior design/verification reports; not a mandatory dependency for generic Wi-Fi timing |
| `~/src/rekon/praxis` | General [Chase the future](file:///home/rektide/src/rekon/praxis/README.md) method, not a duplicate product tracker |

The two wl directories share repository history but have separate working copies. New timing bookmarks must not move the completed NAN bookmarks. There is still **one canonical Beads store**, so no duplicate `wiptpn` namespace has been created; the possible collision policy remains recorded.

# Selected sequence

## 1. Raw management observation

**Author checkpoint committed; parent review pending:** bounded JSONL capture and socket-free replay, keeping raw frame/netlink data, optional hardware timestamps and explicit host observation time. See the [recorder report and cold-start handoff](file:///home/rektide/src/wl-nl80211-timing/design/timing/management0.gpt6a.md), commits `eeb428a3`, `32b888f6`, `5eed4d5f`. No live capture or registration was run. Safe help: `cargo run --example management -- --help` in the timing workspace.

There are three distinct event routes:

- **MLME multicast:** includes kernel-reported management TX status for nonzero cookies. A listener can observe available notifications without registering an RX filter. It does not see every transmission.
- **Registered RX:** delivered to the registration socket. It needs an explicit filter and can conflict with the active Wi-Fi manager.
- **PMSR results/completion:** delivered to the requesting socket; this is a later active-measurement/session interface.

This makes **MLME-only observation** an attractive first live mode. Registered RX remains useful, but cannot be sold as an invisible passive tap. Parent source review found an overlapping-registration multicast-update ownership hazard; a separate small kernel fix is being prepared under `wiptpn-modern-mgmt-owner`. Offline recording/replay does not need to wait for that fix.

No active FTM requests, frame transmissions, timestamp enablement, AP reconfiguration or offset estimator are part of the recorder slice.

## 2. Existing PHC observation

**Author checkpoint committed; parent review and transfer pending:** enumerate existing `/dev/ptpN` devices, read capabilities/time, and retain supported system-device offset observations. The selected clock is opened read-only; no clock or PPS/pin setting is changed. See the [observer report](/design/modernization/phc-observer2.gpt6a.md) and the new [ptp-rs transfer brief](file:///home/rektide/src/ptp-rs/design/observation/effort0.gpt6a.md).

This can immediately exploit a real Ethernet or Intel Wi-Fi PHC when present. It does not create an ath11k PHC. The observer retains named clocks, raw values, method/error status and bracket information; “precise” in an ioctl name is not a numerical accuracy guarantee.

Both instruments use explicitly named host observation clocks, with **CLOCK_MONOTONIC_RAW** preferred. A matching host clock name still does not make firmware delivery time a PHC↔radio cross-timestamp.

## 3. Pairing, active measurements, and a synchronization product

Once records exist, choose the next useful slice from evidence:

- ACK-aware PMSR request/result handling and actual FTM sessions on a supporting pair.
- Raw FTM follow-up/TOD/TOA interpretation alongside local frame/ACK timestamps, without discarding information into RTT alone.
- ath11k WMI/monitor observations or a MediaTek TSF/RX adapter where those provide a better starting point.
- A measured PHC/radio/host mapping and only then an estimator or clock-steering policy.

These are different useful courses, not mandatory steps toward one identical backend. The committed ath11k raw-RX patch remains available; its targeted builds do not prove a deployed router or timing result. [Patch and limits](/patches/ath11k/README.md)

# What this means for AES67

Existing PipeWire/GStreamer machinery lets us investigate audio before full wireless clock discipline is solved. Keep reference synchronization, RTP sample identity, physical audio-clock behavior and delivery deadlines separate. The most informative comparison remains **wired media/wired reference → Wi-Fi media/wired reference → Wi-Fi media/wireless timing**, with an independent measuring reference that does not secretly steer the clock under test. [Audio routes and experiments](/design/modernization/aes67-paths1.gpt6a.md)

# Safe entry point now

The already-implemented inspector works from the new timing workspace:

```sh
cd ~/src/wl-nl80211-timing
cargo run --example timing -- --help
cargo run --example timing
```

The second command queries capabilities; it does not enable timestamps or launch ranging. This build host currently exposes no Wi-Fi radio or PHC, so useful hardware reports must come from a selected Linux client/router. Raw records can contain identifiers and management contents; review them before publication.

The author reports linked above contain the exact commands and verification. They are committed implementation checkpoints, not parent acceptance, deployed services or hardware precision results. The [compact cross-project handoff](file:///home/rektide/tmp-opencode/wiptpn-transfer.gpt6a.md) records the stop gate and fresh-session entry points.
