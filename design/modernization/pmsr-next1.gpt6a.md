---
type: Opportunity
title: Rust peer measurement is the next adjacent timing instrument
description: Concrete extension path from timestamp control to nl80211 PMSR/FTM, with clock and request-lifecycle boundaries preserved.
status: draft
generated: { by: "model:openai/gpt-6-astra", at: "2026-09-06" }
tags: [rust, nl80211, ftm, pmsr, measurement, nan]
sources:
  - id: local-kernel
    resource: https://github.com/torvalds/linux/tree/66498c75b4f8017f62d720d9b59675bdf3abce91
    title: Exact local kernel source, distinct from the current-trunk follow-up
---

# Why preserve this course

The [current direction](/design/modernization/direction1.gpt6a.md) prioritizes usable Rust netlink interfaces. After typed `SET_HW_TIMESTAMP` control, **peer measurement (PMSR), especially Fine Timing Measurement (FTM), is a strong adjacent instrument**: it can expose real radio-ranging experiments without first creating an ath11k PHC or a new PTP implementation.

The inspected Rust transport already has peer-measurement command variants, but `src/attr.rs` leaves `PEER_MEASUREMENTS` (273), `FTM_RESPONDER` (270), and `FTM_RESPONDER_STATS` (271) untyped. Its generic event fallback preserves unknown messages. There is no reason to create a separate private netlink stack for this family.

This is a **next-slice opportunity, not a claim that PMSR is implemented by our new timing-control work**. The latter controls management-frame timestamping; ranging request/results are another protocol surface.

# First useful topology

A supporting Linux initiator (Intel is a concrete upstream candidate) can request measurements from a firmware-capable ath11k AP with its FTM responder enabled. The [ath11k audit](/design/modernization/ath11k0.gpt6a.md#5-ftm-tm-and-linux-interfaces-narrow-but-consequential-distinctions) verifies a firmware-service-gated AP/mesh responder control path, not an ath11k initiator or raw four-timestamp delivery path. Our RAX120 v2's actual firmware must advertise and execute that feature; its product name is insufficient.

This can help investigate path-delay variation and hardware capabilities while full radio-clock work proceeds. It does **not** establish clock offset, UTC alignment, ordinary PTP packet timestamping, or AES67 interoperability.

# What the existing API actually provides

The following findings are pinned to the local kernel source, pending the separate current-trunk comparison:

- [PMSR capability nesting](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/uapi/linux/nl80211.h#L8101-L8295) distinguishes maximum peers, AP-TSF reporting, MAC randomization, FTM preambles/bandwidths, and newer initiator/responder-role capabilities. Capabilities are conditional observations, not a universal backend promise.
- [FTM request types](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/uapi/linux/nl80211.h#L8047-L8098) include infrastructure and a newer proximity-detection/ranging type. Preserve that adjacency to future peer/NAN exploration without relabeling PMSR as a NAN service engine.
- [Result host time](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/uapi/linux/nl80211.h#L8008-L8045) is `CLOCK_BOOTTIME` in nanoseconds and explicitly is **not expected to be accurate to more than 20 ms**. Its numeric nanosecond unit is not microsecond accuracy.
- The same result can contain the **associated AP's TSF** in microseconds, if supported/requested. That is not necessarily the ranging peer's TSF, not UTC, and not a proven precise host/AP cross-timestamp merely because both fields occur in one response.
- [Request validation](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/wireless/pmsr.c#L10-L411) checks peer channel definitions, preambles, measurement modes, optional limits and role/type combinations. Do not flatten these distinctions into a generic “timestamp enabled” bool.
- [Result construction](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/wireless/pmsr.c#L605-L775) emits status-dependent and validity-dependent data, including aggregate RTT/distance statistics. Optional, failed, and zero-valued observations must remain distinguishable. The nested result containers use `nla_nest_start_noflag`; derive fixture bytes from the emitter, not from a guessed universal nested-bit convention.

# The nontrivial seam: request ownership and correlation

The [start operation](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/wireless/pmsr.c#L414-L549) assigns a cookie and originating netlink port ID, registers the request before calling the driver, and returns the cookie through **extended acknowledgment data**. A result or completion can race the start call. The [completion event](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/wireless/pmsr.c#L552-L603) carries wiphy/WDEV/cookie and is unicast to the requesting socket.

Therefore:

1. Keep the request socket alive and drain its unsolicited receiver concurrently; merely joining a multicast group is insufficient.
2. Verify whether the Rust transport/dependencies preserve successful ACK extension cookies. An API that returns only ordinary generic-netlink payload messages may need an explicit extension before it can report this identity correctly.
3. Preserve early events until the request/cookie relationship is known, or expose enough raw identity for callers to do so deliberately.
4. Treat per-peer final results separately from whole-request completion, loss, cancellation and transport closure. Do not infer “all done” from one measurement value.

These are source-derived implementation requirements, not a reason to postpone everything: **typed read-only capabilities and lossless result decoding can be a useful first commit**, followed by the smallest correct start/correlation path.

# Proposed sequence and checkpoint

1. Complete and review the current Rust management timestamp-control slice.
2. Add domain-grouped PMSR capability/result types, pinned wire fixtures, lossless unknown preservation, and useful output in the timing inspector.
3. Verify successful extended-ACK handling, then add a bounded, explicitly active FTM request/capture example with documented peer configuration prerequisites.
4. Run on a known supporting initiator and the controlled OpenWrt AP. Report raw/aggregate results and uncertainty; do not turn ranges into clock offsets by assertion.

Choose this route next if capability inventory reveals a supporting initiator/responder pair or the codec work itself materially improves our ability to discover one. Keep passive ath11k TSF observations and socket timestamp tests available when ranging is firmware-blocked.

# Cross-references

- [Linux interface contract](/design/modernization/linux-interfaces0.gpt6a.md): management timestamp control, PHCs and ordinary PTP are independent capabilities.
- [Protocol audit](/design/modernization/protocol0.gpt6a.md#e-tmftm-as-a-separate-capability-path): ranging and synchronization must not be conflated.
- [Current direction](/design/modernization/direction1.gpt6a.md): why this instrument is valuable even before committing to one full synchronization architecture.

# Addendum: the existing Rust dependencies preserve the needed ACK path

Follow-up inspection of the exact locally installed dependencies found a concrete route, not a need to replace the transport:

- [`netlink-proto` 0.13.0 `Connection::set_forward_ack`](https://docs.rs/netlink-proto/0.13.0/netlink_proto/struct.Connection.html#method.set_forward_ack) exists; successful ACK forwarding defaults to **false**. `wl-nl80211-nan` already returns that connection object to callers before it is spawned.
- [`netlink-sys` 0.9.0 `Socket::set_ext_ack`](https://docs.rs/netlink-sys/0.9.0/netlink_sys/struct.Socket.html#method.set_ext_ack) enables extended-ACK reporting. This is a netlink socket option, not a firmware feature.
- [`netlink-packet-core` 0.9.0 `ErrorMessage`](https://docs.rs/netlink-packet-core/0.9.0/netlink_packet_core/struct.ErrorMessage.html) retains the entire post-error-code byte payload in its `header` vector, despite that field's narrow name. Thus echoed-request material and any ACK TLVs are not inherently discarded by decoding. `genetlink` 0.3.0 preserves the outer error/ACK message when mapping generic payloads.
- The current wl convenience `try_nl80211!` path, however, treats **every** outer `Error` variant as an error, including `code == None` successful ACKs. Turning on forwarding globally would therefore change the behavior of existing convenience requests.

**Proposed fit:** a deliberately ACK-aware request path on an appropriately configured connection can parse and preserve successful extension data while continuing to surface real kernel errors. Keep default forwarding behavior unchanged for existing callers. Correct parsing must respect the outer ACK flags, echoed-request length/alignment, and TLV bounds; it must not assume cookie bytes start at a fixed offset in every error payload. Validate early-event correlation and missing-cookie behavior before treating PMSR start as usable.

The source packages were read from the Cargo registry after checking the primary archive paths for `rust-netlink/netlink-proto` and `rust-netlink/genetlink` (absent). This is source evidence; no socket setting was changed and no active measurement was executed.

# Addendum: keep raw FTM frames, not only range summaries

An important alternative may need **less new AP-host code** than a full ath11k PHC. The local kernel's [FTM frame layout](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/linux/ieee80211.h#L1136-L1144) contains `dialog_token`, `follow_up`, six-byte `tod`/`toa` fields and error fields. The existing Rust management events retain the complete frame alongside optional local frame/ACK timestamps.

**Hypothesis worth a bounded experiment:** if the AP's existing FTM-responder firmware supplies meaningful remote event times in those frames, a timestamp-capable client could combine them with its local receive/ACK-transmit observations. That may expose the cross-endpoint information which an aggregate RTT result intentionally eliminates, without first adding an AP-side host PHC. This is a private/management synchronization course, not proof of ordinary PTP compatibility.

The structure proves field layout only. Before computing an offset, verify the protocol's units, follow-up pairing, reference points, validity/error semantics, counter domain/epoch and rate treatment on the actual pair. Also verify that frame registration/delivery coexists with the running Wi-Fi control software. Do not invent units from field width or call any resulting radio-domain offset UTC. Keep the complete frames so this option is not lost when a ranging API reduces an exchange to distance/RTT statistics.

# Addendum: capability discovery is implemented; active measurement remains next

The bounded capability-only portion is now implemented and reviewed in `wl-nl80211-nan` at `f74804e5`. The [implementation/evidence report](file:///home/rektide/src/nan-rs/.design/timing/capabilities1.gpt6a.md) records exact emitter-derived fixtures, independent enum extraction and the final feature-matrix checks.

Two upstream disagreements became explicit model choices rather than silent decoder errors: the emitter puts role-limit IDs 6/7 inside ISTA/RSTA nests despite the header's outer-family description, and emits antenna counts as u8 despite u32 documentation. Dedicated role schemas prevent numeric namespace collisions; the antenna-count type preserves either exact width without narrowing. Unknown families/attributes and raw PEERS request/result content remain available, while known-nest flags emit in the source's canonical noflag form.

`cargo run --example timing` now gives meaningful read-only capability output. This completes `wifi-ptp-now:wiptpn-modern-pmsr-caps`, not the broader `wiptpn-modern-pmsr` feature. No active start/result/session API, ACK-cookie parser, AP responder configuration, raw FTM frame codec or clock estimator was added. Those are the remaining concrete courses; none was silently started after this checkpoint.
