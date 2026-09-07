---
type: OpportunityMap
title: AES67 over controlled Linux Wi-Fi — clocks, audio, and practical paths
description: Evidence-backed AES67 timing boundaries and measurement-enabling courses for an OpenWrt ath11k AP, Linux clients, and reusable Rust observation tools.
resource: /design/modernization/aes67-paths1.gpt6a.md
status: draft
generated: { by: "model:openai/gpt-6-astra", at: "2026-09-06" }
tags: [aes67, ptp, rtp, alsa, pipewire, wifi, openwrt, ath11k, rust, wiptpn]
sources:
  - id: aes67-scope
    resource: https://aes.org/standards-store/?id=140
    title: AES67-2023 public catalogue abstract
  - id: ravenna-guide
    resource: https://ravenna-network.com/wp-content/uploads/2020/02/AES67-Practical-Guide-1.pdf
    title: AES67 Practical Guide
    author: Andreas Hildebrand
  - id: rtp-clocks
    resource: https://www.rfc-editor.org/rfc/rfc7273.html
    title: RFC 7273 — RTP Clock Source Signalling
  - id: project-direction
    resource: /design/modernization/direction1.gpt6a.md
    title: Chase trunk, unlock Rust netlink timing, and keep AES67 in view
---

# Destination and the useful decomposition

**AES67/PTP is the S-tier destination; the next useful result should be an end-to-end measurement, not merely a `/dev/ptpN`.** We control the Linux endpoints and OpenWrt routers, including a **Netgear RAX120 v2 ath11k AP**. That makes AP-side timestamp instrumentation, a wired reference at the AP, and controlled multicast experiments realistic courses. The product name still does not establish the exact radio revision, firmware services, OpenWrt kernel/backports, Ethernet timestamp support, or client/audio hardware. [Direction]

The important architectural distinction is between:

1. **A network/reference clock** shared with the intended PTP grandmaster.
2. **An RTP media timeline** identifying which audio sample belongs to which reference time.
3. **The actual ADC/DAC sample oscillator and conversion pipeline**, which may not follow either clock above.
4. **Packet delivery and local execution**, which must supply the right samples before their deadlines.

Progress in any one is useful, but none proves the others. A timestamp-perfect packet can arrive too late; a PTP-locked host can feed a drifting USB DAC; a smoothly playing stream can be unsynchronized with every other receiver. The [previous protocol audit][Protocol] owns timestamp-plane, one-way, TSF-epoch, and legacy-patch limits. This follow-on connects them to audio rather than repeating that audit.

The immediate Rust work in `wl-nl80211-nan` completes typed peer timestamp control and capability observation. It is **transport plumbing**, not yet a TM/FTM synchronization engine, ordinary-packet PTP, or AES67 endpoint. `nan-rs` remains the protocol/design hub; generic timing does not become NAN-only because that hub hosts its exploration. Intel and MediaTek are **candidate comparison backends, not a mandate to replace Qualcomm**. [Direction], [Interfaces]

# What the accessible primary sources establish

## Interoperability expectations, without inventing a certification checklist

The AES catalogue identifies **AES67-2023** and describes interoperability across synchronization, media-clock identification, network transport, encoding/streaming, session description, and connection management. It describes the intended low-latency operating space as ordinarily available on wired LANs. Its public abstract is **not the complete normative standard**, and this audit has not acquired/read the paid full text. [AES]

The publicly downloadable **RAVENNA AES67 Practical Guide**, by Andreas Hildebrand, provides an implementer/operator's account. The statements below are attributed to that guide, not independently certified against every clause or revision of AES67:

| Topic | Accessible evidence | Consequence for our experiments |
|---|---|---|
| Common reference | §1.1 specifies IEEE 1588-2008/PTPv2, not incompatible PTPv1, with grandmaster selection by BMCA. | Inspect the actual domain, GM identity, profile and timescale. “PTP supported” without those parameters is incomplete. |
| PTP profile | §2.1.5.1 says devices support the PTP Default profile; the Media profile is an optional common choice when all devices support it. It recommends domain 0 absent a reason otherwise and E2E delay measurement. | Start from the interoperability partner's supported profile. Faster Sync rates, P2P/802.1AS, or private timing exchanges are not automatic drop-in replacements. |
| Media common denominator | §2.4.1 gives 48 kHz, L16/L24, 1–8 channels, and 1 ms packets; the guide's worked example is stereo L24. | Use **stereo L24/48 kHz/1 ms as a chosen first test format**, not an exhaustive claim about supported AES67 formats. |
| Distribution | §§1.2–1.4 cover multicast, IGMP, DiffServ and SDP. The guide separates required session information from any single mandated discovery mechanism. | Test PTP multicast, audio multicast, group membership, and SDP interpretation separately. A successful unicast test is valuable but does not demonstrate multicast interoperability. |
| Priority | §1.3 distinguishes recommended DSCP classes: PTP EF/46, RTP AF41/34, best effort 0. §2.1.4 discusses different product defaults. | Log actual DSCP and its Wi-Fi queue mapping; do not assume a tag reserves airtime or that every product shares the same defaults. |
| Playout | §2.4's receive setup, p. 21, requires enough playout delay for packetization and packet-delay variation; its example starting point is not a WLAN guarantee. | Measure deadline misses at a selected buffer budget. Increasing buffering changes latency, not clock accuracy. |

See [Guide] pp. 2–4, 8–9, 14–15, and 21. The guide's discussion of single-digit-microsecond clock accuracy is operational guidance, **not a maximum-error certification threshold assigned to this project**. Before claiming AES67 conformance, check the selected standard edition and target devices' actual mandatory/optional behavior, then perform interoperability testing.

**AMWA adds useful observability vocabulary, not an alternative synchronization protocol.** The release-pinned IS-04 PTP-clock schema records `version`, `gmid`, `locked`, and `traceable` separately. Its `traceable` means related to TAI, while `locked` reports relationship to the external reference. An NMOS resource, SAP announcement, or SDP line does not cause a clock to synchronize. [AMWA-clock]

Keep absolute civil-time traceability separate from sharing a working audio reference: a common GM can supply a consistent media timeline without being GNSS/UTC-traceable. Never advertise traceability merely because local wall-clock values look plausible. RFC 7273 defines traceability and source equivalence, and recommends checking both PTP GM identity and domain for clock equivalence. [RFC7273] §§3–4

## Reference clock, media clock, physical audio clock

| Object | What advances it | What we must observe | What does **not** establish it |
|---|---|---|---|
| Ethernet PHC / mapped radio clock | A counter plus any disciplined transform | Units, epoch, rate, reference plane, GM relationship, reset/holdover state | A registered device node or firmware field named TSF |
| Host time (`CLOCK_TAI`, realtime, monotonic/raw) | Kernel clock model with clock-specific adjustment semantics | Which clock the consumer reads and its measured relation to the reference | Synchronizing some other PHC |
| RTP timestamp | Media sample timeline, represented modulo 2³² | Clock rate, stream/SSRC, sample count, offset-to-reference, wrap/discontinuity | Packet arrival time or packet send callback time |
| ADC/DAC sample index | Physical converter/interface oscillator or a virtual device's clock | Actual rate/phase against reference, hardware-position provenance, conversion latency | Configuring nominal `48000` or synchronizing `CLOCK_REALTIME` |
| Queue/graph schedule | Buffer policy, host scheduler and audio/graph driver | Fill level, wakeup lateness, missing/late samples, xruns, resampling ratio | A small PTP servo residual |

RFC 7273 §5 explicitly distinguishes asynchronous, direct-reference, and stream-reference media clocks. For a direct-reference clock with rate `F_s` and signaled offset `O`, an illustrative relationship is:

```text
RTP sample timestamp = (sample count on the reference timeline + O) mod 2^32
reference time of sample n = reference epoch + (n - O) / F_s
```

This relationship labels the sample's media instant, **not when its packet happened to reach userspace**. The receiver also needs the correct epoch/wrap interpretation. `a=ts-refclk` identifies the reference; `a=mediaclk:direct=...` gives its relation to media time. An SDP declaration must describe reality. At 48 kHz the 32-bit RTP timestamp wraps after about **24.855 hours**; extending it is a different problem from achieving accurate playout phase. [RFC7273] §§4.3, 5.2

linuxptp likewise distinguishes clocks: hardware-mode `ptp4l` uses a PHC on the PTP timescale; `phc2sys` can synchronize the host clock and maintain the UTC/PTP offset. This does not turn an independent audio oscillator into a disciplined oscillator. Avoid simultaneous, competing writers to one sink clock, and do not assume a current linuxptp default configuration matches every older AES67 peer. [LP], [PHC]

## What ALSA can tell us—and what it may only estimate

The Linux ALSA timestamping documentation explicitly distinguishes **analog**, **link**, **DMA**, and **application** time. DMA transfers can be bursty; application writes precede actual conversion. The API can expose paired system/audio timestamps, `avail`/`delay`, driver timestamp, the actual audio timestamp type, and accuracy information where supported. **Requesting a better timestamp type is not proof of receiving it:** unsupported types can fall back to DMA/hardware-pointer time. [ALSA]

Therefore an audio measurement record should include:

- device/driver and physical versus virtual ALSA PCM identity;
- stream direction, rate/format/channels, buffer/period sizes;
- selected system clock and actual returned audio timestamp type/validity/accuracy;
- system/audio/driver timestamps, sample position or frame progress, `avail`, `delay`, state/xruns;
- the reference-clock mapping and generation used to interpret that record.

Capture and playback are different boundaries. A playback timestamp may precede codec/DSP/transducer output; an input timestamp may follow the analog sample. Physical multi-device phase needs a measured capture/output latency path, preferably common-input or simultaneous multi-channel output measurement, not only ALSA's nominal trigger time. [ALSA] §§trigger timestamps, audio timestamps and delay-to-analog

# Three distinct error budgets

## Clock phase/rate, not just offset today

For **relative** sample-rate error `ε` ppm, the uncompensated sample-count divergence is:

```text
delta_samples(t) = F_s × ε × 10^-6 × t
```

At 48 kHz and 50 ppm relative error, that is **2.4 samples per second**, or one sample of divergence in about **0.417 seconds**. This is arithmetic, not a measured property of the user's DAC. A finite buffer postpones underflow/overflow; it does not eliminate an indefinitely growing mismatch. Repeating/dropping samples can create discontinuities; a rate-control or resampling strategy is needed for indefinite operation. [RFC7273] §1 explains why shared media clocks reduce buffering/rate-conversion needs; [ALSA] describes estimating audio/system drift.

One audio frame at 48 kHz is about **20.833 µs**. That helps reason about an application's phase budget, but it is not permission to equate “PTP offset below one sample” with bit-perfect synchronized conversion. Network clock noise, sample PLL filtering, sample-edge jitter, timestamp-plane bias, and analog path delay have different effects.

## Delivery deadlines, loss, and multicast

A 1 ms stereo L24/48 kHz stream has **48 samples per channel and 288 PCM bytes per RTP packet**, at 1000 packets/s. Eight channels give 1152 PCM bytes/packet. These exclude RTP/UDP/IP, Wi-Fi framing, encryption, acknowledgments, contention and retry airtime. Link throughput alone is consequently a poor test for timely audio.

For sample `n`, the receiving audio pipeline must have usable data by its chosen presentation time minus its own queued/hardware delay. Packetization already consumes part of that budget. Count separately:

- sequence gaps, duplicates, reorder depth, and packets arriving after their playout deadline;
- kernel/socket drops versus over-air delivery failures where observable;
- AP queue delay, retransmissions and burst loss under competing traffic;
- group join/leave persistence, multicast rate, DTIM/power-save buffering, and multicast-to-unicast behavior;
- host wakeup/graph lateness and actual audio xruns.

The AP is controllable, so these are experimentally selectable policies—not guaranteed QoS. DSCP-to-WMM mapping and scheduler configuration can help prioritize traffic but do not reserve a quiet RF channel. Multicast-to-unicast may improve delivery for a small receiver set while consuming additional per-station airtime; it also means receivers do not necessarily observe one identical physical transmission. [Guide] §§1.2–1.3; [Protocol] §§4–6

## Audio-clock adaptation is a real design choice

| Course | Advantage | Explicit price / proof obligation |
|---|---|---|
| Discipline the actual sample oscillator/PLL, or use a suitable external word-clock/reference input | Preserve sample identity and potentially common physical sample edges | Hardware-specific adjustability, stable servo/clock quality, startup phase and conversion latency must be established; not a generic ALSA/PHC operation. |
| ASRC between reference-timed media and a free-running audio device | Can make commodity audio hardware usable without tuning its oscillator | Samples are transformed; filtering/latency/CPU and phase policy are part of the design. This does not repair the network clock or missing packets. |
| Fill-level-based adaptive playback | Can keep a stream playing and contain frequency mismatch | A stable queue does not guarantee absolute inter-receiver playout alignment. Preserve this as a useful relaxed mode, not the AES67 timing proof. |
| Timestamped capture/recording without real-time physical output | Establish sample identity, continuity and media/reference mapping cheaply | Does not demonstrate a DAC schedule or live low-latency interoperability. |

High-quality ASRC is not inherently an unacceptable compromise; it is an **explicit endpoint adaptation policy**. For tightly aligned loudspeakers, use a common presentation timeline plus measured output latency, not only a buffer-fill controller. For ADC streams, either clock conversion coherently or resample the captured material onto the advertised reference timeline; merely replacing packet timestamps does not make a drifting capture oscillator synchronous.

# Source and scope checkpoint

The fundamental clock/media/audio separation and the accessible interoperability evidence are now recorded. The next document slice adds concrete experiments and preserved courses using these boundaries. This is not authorization to install modules, steer clocks, reconfigure a radio, replace audio services, or purchase hardware.

# Primary sources and cross-references

[Direction]: /design/modernization/direction1.gpt6a.md
[Protocol]: /design/modernization/protocol0.gpt6a.md
[Interfaces]: /design/modernization/linux-interfaces0.gpt6a.md
[Ath11k]: /design/modernization/ath11k0.gpt6a.md
[AES]: https://aes.org/standards-store/?id=140
[Guide]: https://ravenna-network.com/wp-content/uploads/2020/02/AES67-Practical-Guide-1.pdf
[RFC7273]: https://www.rfc-editor.org/rfc/rfc7273.html
[AMWA-clock]: https://specs.amwa.tv/is-04/releases/v1.3.3/APIs/schemas/clock_ptp.json
[LP]: https://linuxptp.nwtime.org/documentation/ptp4l/
[PHC]: https://linuxptp.nwtime.org/documentation/phc2sys/
[ALSA]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/Documentation/sound/designs/timestamping.rst

- [User direction][Direction]: controlled OpenWrt/RAX120 v2 context, Rust ownership, and least-cost/high-opportunity priority. Product/firmware inventory is still pending.
- [Earlier protocol audit][Protocol]: original implementation hazards, role separation, transit APs, one-way identifiability and TSF epoch/UTC concerns; these remain constraints rather than reasons to abandon useful partial results.
- [Linux interface audit][Interfaces]: PHC, ordinary socket timestamps and nl80211 management timestamps are separate contracts; its software-TX addendum prevents assuming stock `ptp4l -S` works from capability bits alone.
- [ath11k audit][Ath11k]: source-backed WMI RX and HTT/WBM TX observation opportunities, chip-specific gates, and absent host interfaces at its pinned baseline—not a final claim about every future trunk or OpenWrt build.
- [AES67-2023 public abstract][AES]: authoritative scope and edition; full normative text was not inspected.
- [RAVENNA Practical Guide][Guide]: §§1.1–1.4 pp. 2–4, §2.1.5 pp. 8–9, §2.4.1 pp. 14–15, and receive latency p. 21. Its [publisher landing page](https://ravenna-network.com/resources/aes-practical-guide-pdf/) identifies the public download. PDF SHA-256: `33442738c4a2c34b4fb9e0358cec304eda61fadda05e143f1c15d12d4dfe34d9`; PDF metadata dates this downloaded 28-page copy to 2023-02-07 despite the older URL directory.
- [RFC 7273][RFC7273]: §§3–4 on reference identity/traceability; §5 on asynchronous/direct/stream-referenced media clocks, offsets and RTP wrap. It is an RTP signaling standard, not proof that every signaling alternative conforms to AES67.
- [AMWA IS-04 v1.3.3 PTP-clock schema][AMWA-clock]: explicit GM, lock and traceability state; release pinned. NMOS control/discovery is not the timing mechanism.
- [linuxptp manuals][LP] and [`phc2sys`][PHC]: E2E/P2P and timescale/PHC/host-clock separation; configuration should match the actual interoperability partner.
- [Linux ALSA timestamping][ALSA]: target-pinned explanation of audio/system timestamps, measurement planes, fallback and reported accuracy; especially lines 5–38, 41–108, and 127–144.
