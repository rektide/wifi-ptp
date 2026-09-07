---
type: Direction
title: Chase trunk, unlock Rust netlink timing, and keep AES67 in view
description: User clarification shifts the immediate priority to usable Rust netlink interfaces while preserving ath11k driver exploration and alternative timing courses.
status: draft
generated: { by: "model:openai/gpt-6-astra", at: "2026-09-06" }
tags: [wiptpn, rust, nl80211, openwrt, aes67, ptp, praxis]
---

# What changed

The user clarified that **all relevant devices are Linux**, all their Wi-Fi routers run **OpenWrt under their control**, and the concrete ath11k router is a **Netgear RAX120 v2**. AP modification is therefore a real option, not a hypothetical unavailable endpoint. Exact running OpenWrt build, radio/firmware identities, client chips, and configuration still need inventory; the product name is not a firmware capability proof.

**PTP for AES67 is the ambitious destination.** Shared relative time, host/UTC alignment, receive-only methods, and microsecond-class experiments all remain interesting. Intel and MediaTek should be preserved as candidates rather than restricting the architecture to Qualcomm.

The user explicitly asks to:

- Chase **current upstream trunk**, not limit the future to the installed/local version.
- Prioritize **immediate Rust implementations of usable netlink interfaces** in the context of `/home/rektide/src/nan-rs` and `/home/rektide/src/wl-nl80211-nan`.
- Sequence by **least cost versus most opportunity**, with somewhat bold steps that unlock measurement and exploration.
- Allow ambiguity; record alternate courses and how they could work, not only one selected navigation route.
- Have an **Astra agent** capture these general principles as “chase the future” praxis in `/home/rektide/src/rekon/praxis/`, connected to existing material.

# Immediate architectural checkpoint

The Rust transport already has `SetHwTimestamp`, `MaxHwTimestampPeers`, `TxHwTimestamp`, `RxHwTimestamp`, and typed management-frame events. Its attribute number for `HW_TIMESTAMP_ENABLED` is still commented out, and no timing request handle exists. This gives a **small, concrete, driver-independent implementation opportunity**: complete typed peer hardware-timestamp control, document the existing event semantics, and provide a capability/measurement entry point without waiting for ath11k PHC work.

The transport belongs in `wl-nl80211-nan`, not in a parallel private netlink stack here. `nan-rs` is the protocol/design coordination hub; generic timing controls must not be misrepresented as NAN-only or as an AES67/PTP engine. Preserve the existing complete message/event data and socket-ownership behavior.

This authorization is narrow: implement verified nl80211 control/observation primitives and examples/tests now. Do not invent an ath11k driver hook, claim hardware support, enable a radio remotely, change clocks, or build an entire FTM/PTP/AES67 stack under that authorization. Larger transports and protocol engines need their own evidence-backed checkpoint.

# Two kernel baselines, not an accidental version ceiling

- Reproducible local build target: `66498c75b4f8017f62d720d9b59675bdf3abce91`.
- Current `torvalds/linux` master observed through `git ls-remote` on 2026-09-06: `df2908090cda368b01ff43709f51890076c56157`.

Inspect the pinned current trunk for changed timing contracts before declaring a gap current. Keep the older build proof rather than relabeling it as trunk validation. OpenWrt uses its own kernel/backport/patch stack; router deployment will need that exact baseline too.

# Preserved courses

| Course | First useful move | Opportunity | What would gate more investment |
|---|---|---|---|
| Rust management timing | Complete typed timestamp control and consume existing event fields | Reusable Intel/other-driver experiments immediately | Driver/firmware capability and meaningful frame/ACK timestamps |
| ath11k radio observations | Passive WMI RX trace; later TX PPDU correlation | Expose already delivered but discarded metadata | Clock provenance, units, per-packet association and reset behavior |
| Software PTP baseline | Verify actual socket TX/RX timestamp delivery | Broad Linux baseline independent of hardware PHC | Missing software TX hooks may need a separate mac80211 patch |
| Receive-only/common-view | Pair beacon AP time with validated local RX time | Relative frequency/time across listeners without every node transmitting requests | Reference-plane bias, propagation uncertainty, host-clock mapping |
| Full Wi-Fi PTP | Continuous clock + correlated ordinary-packet timestamps + standard Linux interfaces | PTP-aware applications and a path toward AES67 timing | Firmware/driver evidence and mac80211 socket plumbing |
| Hybrid audio topology | Wired reference/AP anchor, wireless timing experiments and endpoint audio-clock mapping | Isolate wireless uncertainty without waiting for every feature | Independent validation of PTP offset, packet delivery and sample-clock behavior |

These are options, not promises or an implementation checklist to exhaust now. AES67 needs more than a PHC: packet-delivery deadlines and the audio sample clock remain separate proof obligations even after network clocks align.

# Tracking and cross-references

Canonical tracker remains `wifi-ptp-now/.beads`, prefix `wiptpn`, epic `wiptpn-modern`. Cross-repository commits and reports should qualify this ownership. No second `wiptpn` store is created merely because a library or praxis document is edited elsewhere; the explicit namespace-clash reconciliation requirement remains recorded.

- [Initial brief](/design/modernization/brief0.gpt6a.md): predecessor scope and unchanged live-system safety boundary.
- [ath11k audit](/design/modernization/ath11k0.gpt6a.md): concrete raw-observation hooks and source evidence.
- [Linux interface contract](/design/modernization/linux-interfaces0.gpt6a.md): why management timestamps, PHCs and socket PTP are distinct.
- [Original protocol audit](/design/modernization/protocol0.gpt6a.md): deployment and one-way limits, plus historical shortcuts to avoid.
