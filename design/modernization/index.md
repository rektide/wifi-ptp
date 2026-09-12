# Modern Wi-Fi timing investigation

This workspace revisits the original ath9k Wi-PTP experiment with ath11k as a
first-class feasibility target and **PTP for AES67** as the ambitious destination.
The target environment is controlled Linux/OpenWrt equipment, including a Netgear
RAX120 v2 AP. We chase upstream trunk while retaining exact, reproducible build
baselines. Research, offline builds, and future radio validation are distinct
evidence levels. No ath11k PHC or precision result is claimed yet.

## Scope and Linux architecture

- **[Start here: where we are and the next tools](/design/modernization/overview2.gpt6a.md)**:
  usable wl APIs, the isolated timing workspace, raw management and PHC observation,
  and what still separates those instruments from a synchronization service.
- [Synthesized assessment and enduring courses](/design/modernization/assessment1.gpt6a.md):
  what is implemented, who needs endpoint changes, one-way limits, backend
  opportunities, the AES67 bench and the alternate courses worth preserving.
- [Raw management / PHC implementation brief](/design/modernization/observation2.gpt6a.md):
  current authorization, corrected RX/TX event routing, common clock vocabulary
  and conservative live-operation boundaries.
- [Current direction and opportunity map](/design/modernization/direction1.gpt6a.md):
  user clarification, immediate Rust netlink priority, all-Linux topology, AES67,
  trunk tracking, and preserved alternative courses.
- [Investigation brief](/design/modernization/brief0.gpt6a.md): requested directions,
  source baselines, safety boundaries, and cross-repository issue identity.
- [Modern Linux interface contract](/design/modernization/linux-interfaces0.gpt6a.md):
  why clock devices, ordinary socket timestamps, and Wi-Fi management timing are
  separate capabilities; upstream iwlwifi precedent and diagnostic-first design.

## Device and protocol evidence

- **[Toward Inferno over Wi-Fi: Intel path, full driver survey, clock topologies](/design/modernization/inferno-wifi0.gpt6.md)**:
  what the Inferno (Dante) consumer actually needs (`CLOCK_PATH`, external
  Statime/ptp4l discipline), an exhaustive who-has-what sweep of wireless timing
  machinery at trunk (only iwlwifi has a PHC + TM/FTM time transfer; only mt76
  has TSF control; nobody has socket HW timestamps), the precise iwlwifi
  PHC→TM/FTM dataflow, and three conjectured Wi-Fi clock topologies with a
  build order starting from two BE200 cards.
- [Current trunk, RAX120 v2, Intel and MediaTek](/design/modernization/trunk1.gpt6a.md):
  pinned Linux 7.3-rc2 comparison, source-owned IPQ8074/AHB board mapping,
  OpenWrt's separate backports/firmware composition, and distinct backend
  opportunities. The relevant ath11k paths and timestamp-control ABI are unchanged.
- [ath11k timing audit](/design/modernization/ath11k0.gpt6a.md): reachable RX/TX
  metadata, missing clock/packet contracts, chip differences, FTM responder
  control, and the smallest passive probe against the exact local baseline.
- [Original Wi-PTP and deployment audit](/design/modernization/protocol0.gpt6a.md):
  historical ABI/clock shortcuts, AP versus PTP roles, partial-endpoint benefits,
  one-way limits, and practical alternative synchronization modes.
- [Adjacent Rust peer-measurement course](/design/modernization/pmsr-next1.gpt6a.md):
  how typed PMSR/FTM can open another measurement route, and why result timestamps,
  extended-ACK cookies and same-socket event handling need distinct treatment.
- [AES67 paths and audio-clock experiments](/design/modernization/aes67-paths1.gpt6a.md):
  network clocks, RTP sample time, physical audio clocks and packet deadlines;
  reusable PipeWire/GStreamer machinery and a three-condition bench that separates
  Wi-Fi delivery from Wi-Fi timing.

## Tools and experiments

- [What wl-nl80211 is useful for](file:///home/rektide/src/wl-nl80211-timing/design/timing/buildout0.gpt6a.md):
  a library-wide API/example map, event-route correction, and useful non-PTP
  build-out options, pinned to the completed baseline.
- [Rust timing implementation report](file:///home/rektide/src/nan-rs/.design/timing/implementation0.gpt6a.md):
  generic nl80211 timestamp control, read-only capability inspector, pinned wire
  evidence and feature-matrix tests in `wl-nl80211-nan`.
- [Rust PMSR/FTM capability implementation](file:///home/rektide/src/nan-rs/.design/timing/capabilities1.gpt6a.md):
  completed typed discovery, nonrecursive nested schemas, header/emitter ABI
  reconciliation and the final 178-test checkpoint; active measurements remain
  outside this slice.
- [Passive ath11k RX timing patch](/patches/ath11k/README.md): two-file diagnostic
  patch, four targeted build configurations, trunk application check and explicit
  OpenWrt/runtime proof boundaries.
- [Read-only radio inventory](/tools/inventory/README.md): executable JSON
  inventory for hardware/firmware/PHC advertisements and optional kernel source
  identity; missing tools and unknown support remain explicit observations.

```sh
./tools/inventory/inventory.py --kernel-source /usr/local/src/linux
```

The new generic wireless build-out is in the **`/home/rektide/src/wl-nl80211-timing`**
jj workspace. `/home/rektide/src/wl-nl80211-nan` preserves the completed NAN/timing
checkpoint in the shared wl repository; `/home/rektide/src/nan-rs` remains the NAN
protocol/design neighbor. This repository should not grow a duplicate private
netlink stack; its independent PHC I/O belongs to the clock-observation domain.

## General practice

- [Rekon: Chase the future](file:///home/rektide/src/rekon/praxis/README.md):
  the user's direction generalized into praxis—current upstream bearings,
  opportunity-opening implementation, and durable alternate courses without
  turning unknown capabilities into promises.

## Historical implementation

- [Original README](/README.md): ath9k/Linux 4.19 experiment and paper reference;
  historical use instructions, not a modern deployment guide.
- [Original driver patch](/ath9k.diff): timestamp and TSF implementation to audit.
- [Original linuxptp patch](/linuxptp.patch): userspace deviations that a modern
  standard-interface implementation should not inherit unquestioningly.

## Tracking

The canonical Beads tracker is **this repository's `.beads/`**, project prefix
**`wiptpn`**, epic **`wiptpn-modern`**. The kernel source and `wee-now` do not have
new trackers from this investigation. If the same prefix is used in a second
repository, qualify issue references by repository and resolve collisions before
cross-store import/sync; **`wiptpn-modern-tracker`** records that open requirement.

Use `bd show wiptpn-modern` and `bd list --status open --limit 30` from this
repository. Do not treat a source-audit ticket's completion as hardware validation.
