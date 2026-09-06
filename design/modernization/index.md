# Modern Wi-Fi timing investigation

This workspace revisits the original ath9k Wi-PTP experiment against the exact
local Linux baseline `66498c75b4f8017f62d720d9b59675bdf3abce91`, with ath11k as a
first-class feasibility target. Research, offline builds, and future radio
validation are distinct evidence levels. No ath11k PHC or precision result is
claimed yet.

## Scope and Linux architecture

- [Investigation brief](/design/modernization/brief0.gpt6a.md): requested directions,
  source baselines, safety boundaries, and cross-repository issue identity.
- [Modern Linux interface contract](/design/modernization/linux-interfaces0.gpt6a.md):
  why clock devices, ordinary socket timestamps, and Wi-Fi management timing are
  separate capabilities; upstream iwlwifi precedent and diagnostic-first design.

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
