---
type: ResearchBrief
title: Modern Wi-Fi PTP, with ath11k as a first-class feasibility target
description: Scope, source baselines, constraints, and decision gates for a modern Linux Wi-PTP investigation.
status: draft
generated: { by: "model:openai/gpt-6-astra", at: "2026-09-06" }
tags: [wifi, ptp, ath11k, ath9k, linux, wiptpn]
---

# Situation and requested direction

The user wants to revisit [`zlab-pub/wifi-ptp`](https://github.com/zlab-pub/wifi-ptp), ideally as patches against `/usr/local/src/linux`, and explicitly wants ath11k considered. Explore what is genuinely implementable rather than assuming the ath9k technique transfers to firmware-heavy hardware. Explain AP versus station roles, whether modifying one endpoint helps, and what one-way synchronization can and cannot establish. Spitball useful alternatives, but distinguish evidence, design proposals, and hardware-validated capability.

Working repository: `/home/rektide/src/wifi-ptp-now`, a colocated jj/Git clone of the existing archive checkout. The original code and vendored linuxptp are retained as historical source, not an endorsed installation recipe.

## Verified starting points

- Original Wi-PTP baseline: commit `2d452170` (2024-07-01); [`README.md`](/README.md) describes ath9k on Linux 4.19.37 and warns that its linuxptp PHC implementation is improper.
- Target source: `/usr/local/src/linux`, Git commit `66498c75b4f8017f62d720d9b59675bdf3abce91`; its Makefile reports 7.2.0. This is the exact local target, not a claim about released upstream versions.
- Running kernel: `7.1.0-debplus.1`. Existing kernel configuration, outputs, and untracked build scripts belong to the user and must not be overwritten.
- No wireless interface or ath11k PCI device was visible in initial local inventory. Source-level/build verification is possible; radio behavior and precision need target hardware elsewhere.

## Research questions

1. Which original mechanisms are reusable, which are experimental shortcuts, and what breaks against the target kernel?
2. Does upstream ath11k expose a readable clock, per-packet RX/TX timestamps, correlation identifiers, and host cross-timestamps with adequate semantics? Which features are only firmware enums/structures rather than implemented paths?
3. What can standard Linux timestamping, mac80211, PHCs, linuxptp, TSF/beacons, FTM/TM, or hybrid Ethernet/Wi-Fi topologies provide?
4. What deployment matrix follows from two-endpoint PTP, one enhanced endpoint, an unmodified transit AP, and receive-only synchronization?
5. What is the smallest honest patch or experiment that resolves the highest-risk assumption without falsely advertising hardware timestamping?

Research prompt: Follow the source-owned evidence for Wi-Fi timestamp provenance, packet association, clock continuity, and correction. Separate wire-time observations from firmware/host completion times, shared radio time from UTC/TAI, and one-way assumptions from measured path delay.

## Boundaries and checkpoint

- Research and safe offline experiments are authorized; do not install/reload drivers, change host clocks, or modify the live kernel tree during this investigation.
- Favor a domain-grouped structure: `design/modernization/`, `tools/<domain>/`, `patches/<domain>/`, and ignored `.test-agent/<domain>/` where needed.
- Do not mechanically port the original PHC or disable capability checks in modern linuxptp.
- Establish timestamp/clock semantics before committing to a full ath11k PHC implementation. Diagnostic patches can precede capability claims.

## Issue identity and cross-repository clash

The requested Beads project prefix is **`wiptpn`**. The canonical tracker for this investigation is this repository's `.beads/` (embedded Dolt, auto-export enabled). Do not create duplicate tickets in `wee-now` or the kernel tree by default.

The user permits the **same prefix in both repositories** if work later spans them. This is an explicit **namespace clash to reconcile**, not a globally unique identity: independently created `wiptpn-*` IDs may collide, and matching IDs must not imply identical issues. Until ownership/import/renaming is agreed, qualify references with the repository and allocate distinct human-readable suffixes. Track reconciliation before any cross-store merge or sync. No second tracker has been created at this checkpoint.

## Cross-references

- [`README.md`](/README.md): original implementation and experiment claims.
- [`ath9k.diff`](/ath9k.diff): historical driver mechanisms to audit, not an approved modern patch.
- [`linuxptp.patch`](/linuxptp.patch): historical userspace deviations to review rather than inherit blindly.
