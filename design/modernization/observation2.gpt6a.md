---
type: ImplementationBrief
title: Raw management and onboard PHC observations, before a synchronization engine
description: Authorized next slices, workspace ownership, recording contracts and the usable-now overview request.
resource: /design/modernization/observation2.gpt6a.md
status: draft
generated: { by: "model:openai/gpt-6-astra", at: "2026-09-06" }
tags: [wiptpn, rust, nl80211, management, phc, observation]
---

# User direction and selected sequence

The user explicitly requests raw management-frame work, asks whether `wl-nl80211` is useful today, permits a new jj workspace for its build-out, delegates the sequence between PTP and wireless work, and asks for an overview.

**Selected:** turn existing transport and clock interfaces into observation tools. Raw management recording and PHC read-only sampling are independent useful slices; do them in parallel, then review the data contracts before implementing clock estimators or active FTM sessions. The existing [assessment](/design/modernization/assessment1.gpt6a.md) remains the preceding checkpoint, not a statement that an operational Wi-Fi PTP link exists.

# Workspace and ownership

- New **`/home/rektide/src/wl-nl80211-timing`** jj workspace, based on completed timing/capability commit `f74804e5`. This shares the underlying wl repository but does not move or modify the `wl-nl80211-nan` working copy or its bookmarks. Use a separate timing bookmark for this line.
- Generic management transport and recorder examples belong in that wl workspace. Reuse its existing registration, raw connection receiver and typed frame events; do not create another netlink stack or force this under NAN.
- Generic onboard-PHC observation belongs in a domain-grouped Rust crate under this repository, independent of nl80211. It reads existing PHCs; it does not manufacture one for ath11k.
- This session remains in `wifi-ptp-now` for coordination, overview and its canonical **`wiptpn` Beads tracker**. No second tracker is created. The shared-prefix collision requirement remains preserved in `wiptpn-modern-tracker`.

# Raw management recorder contract

1. Preserve raw management frame bytes **and** the originating netlink payload/identity metadata where practical. Preserve optional RX/TX hardware timestamp values, cookie, WDEV/ifindex and interpretation errors without replacing missing values with zero.
2. Record host observation time under explicitly named **CLOCK_MONOTONIC_RAW**, separately from device-clock timestamps and from the clock used for capture-duration control. Include session identity and boot identity when readable, with absence/errors and privacy implications explicit. Full-width times must survive JSON round trips (decimal strings or split seconds-as-string/nanoseconds). No automatic clock-domain join, offset estimate or TOD/TOA unit guess.
3. Keep the requesting socket and its unsolicited receiver alive together; drain events concurrently with registration responses. Error/timeout/cancellation/end records should distinguish registration failure, transport error, malformed data and simply seeing no frames.
4. Require explicit live interface and filter/preset selection, finite capture limits, and clear privacy warnings. Provide a socket-free replay/fixture path and help mode. Never default to broad promiscuous capture, transmitter operation, hardware-timestamp enablement, AP configuration or interface changes.
5. **nl80211 registration is not a monitor/radiotap sniffer or a raw ath11k WMI tap.** Registered RX is unicast to the registration socket. Management TX status is instead **MLME multicast**, with zero-cookie status suppressed; a listener may observe another application's reported TX status, but not every radio transmission or a complete exchange. Offer a separately identified MLME-only observation mode that needs no frame registration. Surface unsupported/conflicting registered-RX operations rather than bypassing the running Wi-Fi control software.
6. CLI recording may register the explicitly selected receive filter when invoked by an operator. During development here, run only offline tests/replay/help; this host has no visible radio. No remote router operation is authorized by this implementation task.

# PHC observer contract

1. Enumerate visible PHCs and device/driver identity; explicitly selected `/dev/ptpN` is opened **read-only**. Query capabilities and current time without steering it.
2. Collect supported precise/extended system-device offset observations using verified Linux UAPI. Keep returned raw clock fields and operation status; use capability probing/fallback only for genuinely unsupported operations, not to hide permission, device or transport errors.
3. Extended samples retain `[system-before, PHC, system-after]` and the chosen system-clock identity. Preserve bracket width and reject/flag invalid/backward brackets; a kernel API named “precise” supplies no numerical accuracy guarantee by itself. No PHC↔radio relationship is inferred.
4. Bound requested samples and capture count. Unsupported, unavailable, invalid and successful observations remain distinct. No setting time/frequency/phase, PPS/pin configuration, external-event enablement, driver loading or clock service changes.
5. Verify ioctl numbers, struct sizes/offsets and field widths against source-owned C definitions rather than hand-waving the FFI. Prefer existing suitable Rust definitions if verified; otherwise keep a small Linux ABI module with an independent C oracle. Test without a PHC through a scripted backend, and report that hardware behavior is untested.

# Source corrections and live-operation constraints

The first wording of this brief incorrectly assigned management TX-status notifications exclusively to the transmitting socket. The [independent wl overview](file:///home/rektide/src/wl-nl80211-timing/design/timing/buildout0.gpt6a.md#a-useful-correction-three-event-routes-not-one) and parent review of [the pinned emitter](https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/net/wireless/nl80211.c#L22036-L22115) establish MLME multicast. Registered RX and PMSR owner-unicast remain separate routes. This correction creates a useful **MLME-only receive path without REGISTER_FRAME**; it does not create all-frame monitoring.

Parent source review also found an ownership hazard in local `net/wireless/mlme.c:758–768`: an overlapping match with a different multicast flag updates the existing registration without comparing socket owner IDs. An ACK can consequently mean accepted modification of an existing registration, not creation of one owned by the recorder. `wiptpn-modern-mgmt-owner` tracks a separate narrow kernel guard and current-trunk verification. Until target behavior is established, registered RX requires an explicit operator-owned/disposable test-interface assumption. Never retry a conflict by toggling multicast flags or claim noninterference with wpad/supplicant.

The recorder must distinguish request acknowledgment, connection loss, timeout and registration ownership. An operation-specific raw ACK-aware request on its own configured connection is permitted; changing shared library forwarding defaults or treating EOF as proof of a kernel ACK is not required or encouraged. PHC sampling retains the actual clock identities returned by its ioctls; the additional host RAW observation time does not manufacture a precise cross-latch.

# Overview and decision boundary

Produce a concise map of **usable library APIs**, **working examples/instruments**, **missing protocol/session pieces**, and **hardware-dependent evidence**. Include interfaces, scans/stations/surveys, management frames, NAN, timing controls and PMSR capabilities; API presence must not be described as a complete supplicant, Wi-Fi Aware engine, PTP stack or AES67 endpoint.

At the checkpoint, explain what these tools can actually record, what they cannot see, how to run safe offline paths, and which hardware observation most cheaply opens the next course. Stop before an active FTM/PTP engine, clock steering or a new audio framework.

## Cross-references

- [PMSR next course](/design/modernization/pmsr-next1.gpt6a.md): successful-ACK cookies and raw FTM frames are distinct next interfaces; aggregate RTT is not clock offset.
- [Linux clock/transport contract](/design/modernization/linux-interfaces0.gpt6a.md): PHC devices, management timestamps and ordinary packet timestamping must not be conflated.
- [Current trunk and router evidence](/design/modernization/trunk1.gpt6a.md): current pinned kernel, RAX120 hardware mapping and OpenWrt composition.
- [AES67 paths](/design/modernization/aes67-paths1.gpt6a.md): why reusable clock/radio observations matter before physical audio-clock claims.
