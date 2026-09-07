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
R_ext = the corresponding unwrapped RTP timestamp
reference time of that sample = reference epoch + (R_ext - O) / F_s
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

# Practical courses and how they fit

These are distinct courses, not a requirement to implement all of them. They can share an observation format and an audio test harness, not necessarily one protocol or one clock implementation. That shared harness is a proposed next experiment, not a deliverable of this research pass.

```mermaid
flowchart LR
    ethernetReference["Wired GM / measured Ethernet reference"]
    apReference["AP reference clock"]
    apRadio["AP radio-time mapping"]
    clientRadio["Client radio-time mapping"]
    clientReference["Client PHC / host / application clock"]
    mediaTimeline["RTP sample timeline and presentation policy"]
    sampleAdapter["Sample PLL or explicit ASRC"]
    converter["ADC/DAC + conversion latency"]

    ethernetReference --> apReference
    apReference -->|"local correlation required"| apRadio
    apRadio -->|"ordinary PTP or managed timing"| clientRadio
    clientRadio -->|"local correlation required"| clientReference
    apReference -. "ordinary software PTP alternative" .-> clientReference
    clientReference --> mediaTimeline
    mediaTimeline --> sampleAdapter
    sampleAdapter --> converter
```

The diagram is a **logical clock chain**, not a claim every node already exists or every arrow needs a separate servo. RTP packets have their own delivery path. A known mapping can sometimes be consumed directly without steering a host-wide clock. There should be one deliberate owner for each adjusted clock and explicit validity/holdover at every mapping boundary.

## Course A — wired reference at the controlled AP, then a measured radio hop

**How we'd do it:** establish the AP's reference from Ethernet PTP, using a verified Ethernet PHC where available. Do not assume the RAX120's integrated Ethernet interface supplies one; a nearby Linux host with a known-capable Ethernet NIC can anchor the lab and expose this dependency. Measure reference ↔ AP radio, radio ↔ client radio, and client radio ↔ host/application separately. Then connect the application/reference timeline to real audio using one of the declared sample-clock policies.

For ordinary PTP on both AP interfaces, this resembles the paper's **boundary-clock** decomposition: wired timing terminates at the AP and wireless timing is regenerated from its local reference, avoiding an unmeasured AP forwarding queue inside one end-to-end delay. Separate PHCs still need explicit local synchronization; linuxptp's `boundary_clock_jbod` does not do that for us. If the radio hop is a different management protocol, call the result a **timing gateway**, not automatically an IEEE 1588 boundary clock. [Protocol], [LP], [PHC]

**First evidence:** an AP capture manifest and paired reference/radio observations with known provenance and sampling bounds. **Enabler:** the AP is under our control. **Stop/revisit:** if no bounded reference-to-radio mapping exists, retain a smoke-validated ordinary software-PTP source where available and keep the raw radio work diagnostic; do not advertise a coherent radio PHC.

## Course B — ordinary PTP and RTP over Wi-Fi

This is the most direct interoperability target: standard PTP messages and usable clock state at ordinary endpoints, plus standard RTP/SDP media. Begin with UDPv4/E2E and a profile agreed with the reference endpoint; do not import every linuxptp default or switch to 802.1AS merely because both are called PTP.

- **Software route:** first verify actual socket RX and normal TX-software timestamps, as [Interfaces] requires. A successful `ethtool -T` or `setsockopt()` is insufficient. A minimal mac80211 software-TX plumbing fix can be useful independently of hardware timing.
- **Hardware route:** pursue standard clock/provider configuration and correlated ordinary-packet RX/TX timestamps only after the counter and packet semantics are demonstrated. The [ath11k audit][Ath11k] gives real WMI RX and HTT/WBM TX leads, not a finished PHC.
- **Topology comparison:** AP-local PTP server versus wired GM through a forwarding AP. The latter may work but contains AP residence-time asymmetry; fully enhanced endpoint timestamps do not remove that transit delay. Compare them rather than extrapolating one topology's result to the other. [Protocol]

**First evidence:** timestamp-request smoke results and paired PTP/packet-delivery logs, initially without clock steering. **Exit condition:** if missing or ambiguous hardware captures cannot be resolved for the exact firmware, continue the software/audio baseline and management/relative courses rather than inventing hardware timestamps.

## Course C — managed TM/FTM timing channel, mapped into an audio endpoint

The selected Rust peer-control implementation is a low-cost entry: inventory peer limits, then—on separately authorized hardware—enable timing for one chosen peer and retain the complete existing management-frame events. **The control operation does not create a measurement session or supply a protocol engine by itself.** Preserve frame/ACK timestamps, cookie/dialog token, peer, local clock generation, payload, validity and host receipt time. [Direction], [Interfaces], [NL-timestamps]

The nl80211 contract is precise: on TX status, TX timestamp means **frame TX** and RX timestamp means **ACK RX**; on RX notification, RX means **frame RX** and TX means **ACK TX**. These are device-clock nanoseconds, potentially reset by device/firmware restart. They are not automatically in the Ethernet GM's domain. [NL-timestamps]

**FTM RTT is not clock offset.** For an illustrative frame/ACK exchange with `t1A` transmit, `t2B` receive, `t3B` ACK transmit and `t4A` ACK receive, after rate/unit and reference-plane corrections:

```text
round_trip_path_delay = (t4A - t1A) - (t3B - t2B)
```

Each difference is measured within one endpoint clock; their unknown epoch offset cancels. A result containing only distance or RTT cannot recover that cancelled offset. Linux PMSR FTM results expressly include RTT/distance aggregates; picosecond units are not a picosecond accuracy guarantee. A synchronization experiment needs correctly matched cross-endpoint event information, clock-rate treatment, and delay/asymmetry assumptions—not only the ranging result. [NL-ranging], [Protocol] §4

**How we'd bridge to useful audio:** implement the management session/correlation and an estimator in the protocol layer, initially outputting an application-readable mapping plus uncertainty/epoch. Compare it to a wired reference. Then either:

1. let a controlled media application/graph consume that mapping;
2. discipline a proven PHC or host clock through its proper interface; or
3. build an explicit gateway that regenerates ordinary PTP toward conventional endpoints, with honest source identity, quality, ancestry and failure behavior.

None is achieved by setting an SDP PTP flag or running stock `ptp4l` against an unrelated device. **A private management-timed endpoint can be audio-useful before it provides AES67's expected PTP behavior.** Treat standard-facing interoperability as an additional gate; do not spoof GM identity or label a private transport as a transparent/boundary clock without implementing the relevant protocol behavior.

The inspected iwlwifi implementation is a concrete precedent with firmware gates and a one-peer restriction. ath11k's implemented FTM responder toggle is not equivalent to this complete host timestamp/session path. Intel/MediaTek investigations should compare exact API/firmware behavior when hardware is available, not substitute a brand recommendation for evidence. [Interfaces], [Ath11k]

## Course D — relative/common-view timing as a durable alternate outcome

Validated beacon or common-view observations can give useful relative phase/frequency and expose resets/roam behavior even without arbitrary TX captures. A receiver with an independently known reference can anchor common radio events, and distribute the resulting mapping out-of-band; the mapping message itself need not arrive at a precise instant if its epoch and validity are explicit. But differential propagation/receiver bias and radio-to-audio mapping remain. [Protocol], [Ath11k]

**Use it for:** relative multi-recorder alignment, rate estimation, measured holdover, and evidence for a later full timing path. **Do not call it:** AES67 interoperability merely because two receivers' fitted TSF values agree. If multi-speaker relative phase is the immediate goal, this remains a worthwhile product with its own latency/phase specification and honest nonstandard status.

# Reuse that can make the next experiment smaller

These are source-verified **candidates**, not newly installed or radio-validated components. Archive snapshots are pinned below; their presence does not mean these versions are installed on the router or clients.

| Existing component | Concrete reuse | Boundary to retain |
|---|---|---|
| `wl-nl80211-nan` + `nan-rs` | Typed peer-control/capability observation, existing frame/ACK event data, protocol-layer session/correlation experiments | Do not add a private netlink stack here or call the control API an AES67 engine. [Direction] |
| PipeWire AES67 configuration / graph driver | Existing `clock.interface`, `clock.device`, or `clock.id = tai` reference selection; network stream/SDP/latency integration | The clock must already be correct. The sample config's `ptp=traceable` fallback is **not permission to advertise an untraceable lab clock as traceable**. [PW-config], [PW-driver] |
| PipeWire direct-timestamp receive mode | Retrieves samples against a synchronized graph position, rather than merely following queue fill | Requires a genuinely synchronized graph and compatible timestamp interpretation; physical sinks still need rate/phase adaptation. Default fill-level mode explicitly does not promise inter-device alignment. [PW-receive] |
| PipeWire separate PTP sender | Decouples the main graph from the reference-timed sender; existing DLL/ASRC controls buffer filling and generates media-timeline RTP timestamps | Sender-only facility in this snapshot, with added buffering/complexity and resynchronization behavior. Not a transparent bit-perfect conversion of an unrelated capture clock. [PW-send], [PW-asrc] |
| GStreamer `GstPtpClock` and RTP reference metadata | An application-local ordinary PTP client and `GstReferenceTimestampMeta`; reuse for a recorder/oracle before host-wide clock discipline | The inspected Rust PTP helper timestamps userspace send/receive, not wire time. It is a distinct userspace-timestamp baseline, not proof of kernel TX-software delivery or accurate DAC playout. [GST-clock], [GST-helper], [GST-meta] |
| Rust `centricular/aes67-relay-chunker` | Already demonstrates SDP-driven reference-timestamp reconstruction and timestamped audio/checksums; useful recorder pattern without writing a complete receiver | Proof-of-concept, selected format assumptions, and archival/chunking goals—not an AES67 conformance suite or synchronized output driver. Exact reconstructed sender timestamps do not imply accurate receiver playback time. [Rust-relay] |
| `bondagit/aes67-linux-daemon` / RAVENNA ALSA module | Independent Linux AES67 sender/receiver and virtual PTP-clocked ALSA device; a possible isolated interoperability peer | Its module owns its own PTP slave/audio loop. It does not automatically consume our PHC or tune a physical DAC. Installation/test scripts change kernel/audio services, so do not run them as a harmless probe. [Daemon] |

**A useful alternative if the stock linuxptp software gate fails:** GStreamer's inspected Rust helper records host time just before `send_to()` and after reception. An application-local PTP comparison can therefore be explored without pretending the missing socket-TX path works. It retains host/firmware/medium-access uncertainty and is not a replacement for the requested standard Linux timestamp plumbing. Use separate controlled endpoints/process ownership rather than accidentally competing for PTP ports with another daemon. [GST-helper]

# Least-cost / most-opportunity sequence

This is a sequence of short evidence-producing experiments, not a giant delivery roadmap. The early audio work and Rust/radio work can proceed independently; neither should wait for a full ath11k PHC. **All hardware actions below are proposed, not executed by this audit.**

| Next experiment | Minimal action and retained artifact | What it unlocks / completion gate |
|---|---|---|
| **1. One exact capability manifest** | On the RAX120 v2 and one client, record OpenWrt build, kernel/backports, radio/firmware/board identity, PHY/netdev relationships, timestamp capabilities, and audio device/clock facilities. Run only the new Rust read-only capabilities example initially. | A reproducible target, including explicit unsupported/absent fields. Do not infer a firmware feature from model name. |
| **2. Offline audio/reference oracle** | Using an acquired SDP + RTP capture or synthetic fixtures, report SSRC, sequence/timestamp unwrapping, sample counts, reference mapping, gaps and discontinuities. Exercise wrap, reorder, missing packet, mismatched GM/domain and changed offset cases. Reuse the GStreamer/Rust recorder pattern where appropriate. | Something useful for every timing course: distinguish correct media identity from host arrival time. No radio or audio-service changes needed. |
| **3. Read-only clock/audio observations on a bench** | Instrument the test application's already-open PCM while an authorized stream runs; collect named reference/host/radio clock samples, ALSA audio/status timestamps, fallback type, `avail`/`delay`, xruns and nominal versus measured sample rate. Do not take over an active production PCM. | Identifies whether audio drift or timestamp provenance is already limiting before modifying timing. If actual link timestamps are unavailable, label the weaker observation rather than declaring phase precision. |
| **4. Separate media delivery from wireless time** | Compare the three wiring/clock conditions below with one chosen stereo format. Log arrival/deadline/loss and clock state. Test unicast first if simpler, then required multicast/group behavior as a separate condition. | Identifies which bottleneck changes with RF delivery, and which changes only when the clock reference crosses RF. A failed clock route must not erase useful packet-delivery results. |
| **5. Add one radio-timing lever** | Choose one supported peer TM/FTM event experiment **or** the ath11k passive WMI RX trace/decoder; follow with existing HTT/WBM TX evidence if RX semantics warrant it. Keep raw data and epoch events. | A validated observation/clock mapping, or a concrete firmware/interface blocker. No PHC advertising on the strength of nonzero numbers alone. |
| **6. Couple the selected clock to one real audio policy** | Compare direct/clock-following audio with explicit ASRC adaptation and a declared playout budget; measure output/capture alignment against a common physical reference as well as software counters. | Decide whether the next investment should be a standard PTP backend, better delivery, better sample-clock hardware, or an intentionally relaxed mode. Stop calling the result AES67-ready until real partner/profile tests pass. |

The **three-condition bench** is especially valuable:

| Condition | Media path | Endpoint reference | Question isolated |
|---|---|---|---|
| Wired reference run | Ethernet | Verified wired PTP/reference | Do the audio engine, SDP/media mapping and physical audio path work at all? |
| RF delivery run | Wi-Fi | Retain an independent wired timing path where bench hardware allows | Can the WLAN meet media deadlines without adding radio-clock uncertainty? |
| RF timing run | Wi-Fi | Selected wireless timing course; wired path used only as an independent measurement reference | What additional phase/rate/holdover error does radio timing introduce? |

The comparison reference must **not secretly discipline the clock under test** in the third condition. Record clock-writer ownership and routing so that an Ethernet cable does not accidentally turn a wireless-timing experiment back into wired synchronization.

Keep a compact, domain-grouped capture bundle: `manifest.json`, `clock/observations.jsonl`, `radio/events.jsonl`, `media/rtp.jsonl`, and `audio/status.jsonl`. Preserve raw clocks and generation IDs; store derived fits separately with assumptions. Until a valid cross-clock mapping exists, report interarrival variation and sequence loss—not falsely precise one-way latency. Keep generic Linux transport in `wl-nl80211-nan` and NAN-specific protocol/session integration in `nan-rs`. Timing/audio observation consumers need their own appropriate domain owner; they are not automatically NAN code. This repository can coordinate radio/PTP evidence, patches and experiment tools while reusing existing audio engines instead of absorbing or rewriting them.

# Bolder forks worth preserving

| Fork | Enabler and first decisive experiment | Uncertainty / revisit trigger | Exit or alternative course |
|---|---|---|---|
| **Management timing beside ordinary RTP** | A supported peer pair plus full frame/ACK event correlation; map its radio clocks to an Ethernet reference, then consume the mapping in a controlled media graph | Does the firmware provide the needed events/rate continuity and enough peer capacity? Revisit when a client/radio/firmware with verified support is available. | Retain an application-relative/private timing mode if standard PTP exposure is blocked; do not fabricate interoperability claims. |
| **Real ath11k standard timestamp backend** | Controlled OpenWrt AP plus raw RX and already-delivered TX statistics; prove capture identity, continuous clock read and consistent conversion before a narrow socket/PHC patch | PPDU-to-skb joins, retry reference planes, PHY modes and firmware ABI remain hard. Revisit on semantic evidence or newly implemented trunk/vendor interfaces. | Keep the diagnostics and audio benchmark useful even if this firmware cannot support ordinary HW PTP. |
| **A separate timing radio/link** | A second already-available, verified timing-capable endpoint pair can compare dedicated timing with shared media airtime | Additional hardware, local cross-clock mapping, coexistence and common failures. Intel/MediaTek are candidates to investigate, not prescribed purchases or replacements. | Use it as a lab reference/sidecar, or remove it if local correlation error/cost outweighs the benefit; keep RAX120 media work intact. |
| **Physical sample-clock discipline** | Audio hardware with an accessible PLL/word-clock/reference path; measure frame progress and analog phase while applying a properly designed frequency servo | Availability and clock-quality behavior are device-specific; a PHC pin alone is not an audio word clock. Revisit when the actual ADC/DAC inventory supplies a controllable path. | Explicit high-quality ASRC and a measured presentation policy, or timestamped recording without synchronized analog output. |
| **Redundant / more tolerant media carriage** | Two genuinely different delivery paths or a controlled gateway; compare correlated loss and resulting deadlines, not average throughput | A larger buffer raises latency. Duplicating packets over the same AP/channel may share the same failure and use more airtime. | Preserve a higher-latency/private contribution link or gateway as a distinct product; do not relabel it low-latency AES67 endpoint interoperability. |

These alternatives have concrete revisit triggers; they are not parked simply because today's ath11k host API is incomplete. Conversely, “chase trunk” means **rechecking pinned interface changes**, not guessing new capability: the prior build baseline is `66498c75…`, and [Direction] records separately observed current trunk `df290809…`. An OpenWrt deployment must be checked against its own exact kernel/backport/firmware combination. This audit does not relabel older source checks as validation of either newer trunk or the router.

# Architectural checkpoint and verification

**What became possible:** a useful first audio experiment does not need a completed radio PHC. Existing PipeWire reference-clock/ASRC machinery, GStreamer media metadata, a Rust recorder precedent, the new netlink control surface, and precise ath11k diagnostic hooks let us measure independent parts now. A managed timing channel can feed a controlled endpoint before ordinary data-packet hardware timestamping exists, while retaining an explicit interoperability gate.

**What remains unresolved:** the RAX120's exact running stack and reference interfaces, client radios, true management-event availability, radio/host cross-clock uncertainty, actual audio oscillator controls, and a user's acceptable combination of latency, physical phase alignment, sample transformation and failure behavior. A full AES67 normative/profile and partner test is still required before claiming conformance; neither a reassuring PTP residual nor a clean audio demo supplies it.

**Recommended next authorization:** preserve the parent’s narrow Rust implementation; add a replayable SDP/RTP/clock observation experiment and one exact AP/client/audio manifest. On the bench, run the wired/RF-delivery/RF-timing comparison with independent reference and audio telemetry. Choose the next kernel/management/audio-control slice from the measured dominant error, not from the attractiveness of a PHC abstraction.

Research checks performed:

- Read [Direction], completed [Ath11k]/[Interfaces] audits, and this author's [Protocol] predecessor; no older document was changed.
- Checked archive locations before external repository-source access. Used existing `pipewire/pipewire`, `gstreamer/gstreamer`, `centricular/aes67-relay-chunker`, and `bondagit/aes67-linux-daemon` checkouts; checked for their `llms.txt` files (absent). No matching `AMWA-TV/is-04` checkout was present; read its release-pinned official specification/schema. No repository was cloned, built or installed.
- Read the official AES public abstract, RAVENNA guide and AMWA schema; did not access or claim to have checked the paid full AES67 text. The guide PDF and layout extraction are ignored research inputs under `.test-agent/aes67/` with a README.
- Inspected actual PipeWire clock-driver/direct-receive/separate-sender code and GStreamer Rust helper/reference-metadata behavior. Pinned paths inspected in the PipeWire/GStreamer checkouts had no working-tree changes. Tool candidates are not treated as certified implementations or already deployed components.
- Python checks passed for the 23 source-reference definitions, local links, table column counts, balanced fences, and absence of control characters. Sample/packet sizing, relative-drift, RTP-wrap and RTT offset-cancellation arithmetic checks passed. Pandoc parsed the frontmatter/document. These are document/source/math checks, not hardware performance or conformance tests.
- No radio control, clock adjustment, kernel/audio-service changes, tracker mutation, hardware measurement, or praxis work was performed. All runnable experiments above require their own operator authorization.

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
[NL-timestamps]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/uapi/linux/nl80211.h#L2928-L2953
[NL-ranging]: https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/uapi/linux/nl80211.h#L8491-L8527
[PW-config]: https://gitlab.freedesktop.org/pipewire/pipewire/-/blob/f03a55d7f57af10eae34bf47dcebfdfbeb66d31f/src/daemon/pipewire-aes67.conf.in#L25-48
[PW-driver]: https://gitlab.freedesktop.org/pipewire/pipewire/-/blob/f03a55d7f57af10eae34bf47dcebfdfbeb66d31f/spa/plugins/support/node-driver.c#L430-506
[PW-receive]: https://gitlab.freedesktop.org/pipewire/pipewire/-/blob/f03a55d7f57af10eae34bf47dcebfdfbeb66d31f/src/modules/module-rtp-source.c#L115-156
[PW-send]: https://gitlab.freedesktop.org/pipewire/pipewire/-/blob/f03a55d7f57af10eae34bf47dcebfdfbeb66d31f/src/modules/module-rtp-sink.c#L211-253
[PW-asrc]: https://gitlab.freedesktop.org/pipewire/pipewire/-/blob/f03a55d7f57af10eae34bf47dcebfdfbeb66d31f/src/modules/module-rtp/audio.c#L780-874
[GST-clock]: https://gitlab.freedesktop.org/gstreamer/gstreamer/-/blob/85d8205283ed34ff08f212aed4894b6291ae4276/subprojects/gstreamer/libs/gst/net/gstptpclock.c#L20-47
[GST-helper]: https://gitlab.freedesktop.org/gstreamer/gstreamer/-/blob/85d8205283ed34ff08f212aed4894b6291ae4276/subprojects/gstreamer/libs/gst/helpers/ptp/main.rs#L187-277
[GST-meta]: https://gitlab.freedesktop.org/gstreamer/gstreamer/-/blob/85d8205283ed34ff08f212aed4894b6291ae4276/subprojects/gst-plugins-good/gst/rtpmanager/gstrtpjitterbuffer.c#L970-1075
[Rust-relay]: https://github.com/centricular/aes67-relay-chunker/blob/3794719548ad6789c1b3a061cab373056b0c4279/README.md#L17-L99
[Daemon]: https://github.com/bondagit/aes67-linux-daemon/blob/73c9fc67f5632937ab96b649524b0447b7a9a7d0/README.md#L12-L29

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
- [nl80211 frame/ACK timestamp contract][NL-timestamps] versus [PMSR FTM RTT/distance results][NL-ranging]: different units, information and consumers; a ranging result does not preserve arbitrary clock offset.
- [`pipewire/pipewire` AES67 config][PW-config] and [reference-clock driver][PW-driver]: existing PHC/TAI consumption, not clock synchronization by configuration alone. Config lines 113–164 also show format, timing, graph grouping and the traceability fallback requiring care.
- [PipeWire receive buffer modes][PW-receive], [separate sender contract][PW-send], and [sender DLL/resync code][PW-asrc]: concrete distinctions between fill-level adaptation, reference-timed playout and ASRC. Supporting internal explanation is `doc/dox/internals/rtp-module-internals.dox:292–327` at the same commit. Archive snapshot: `f03a55d7f57af10eae34bf47dcebfdfbeb66d31f` (commit dated 2026-08-21); no installed-version claim.
- [`gstreamer/gstreamer` PTP clock][GST-clock], [Rust helper RX timing][GST-helper] and [reference timestamp metadata][GST-meta]: application-local timing and recovered sender metadata are distinct from actual output phase. The same helper's `main.rs:352–394` records host `send_time` before `send_to()`; `clock.rs:75–108` supplies Linux `CLOCK_MONOTONIC`. Snapshot: `85d8205283ed34ff08f212aed4894b6291ae4276`.
- [`centricular/aes67-relay-chunker`][Rust-relay]: Rust/GStreamer recorder precedent, explicitly a proof-of-concept with format assumptions. Its `src/bin/aes67-relay.rs:69–82` enables RFC 7273 synchronization and reference metadata; not a recommendation to build its cloud encoder for this experiment.
- [`bondagit/aes67-linux-daemon`][Daemon]: PTP-clocked virtual ALSA design and an independent interoperability candidate; README lines 315–349 show that its convenience tests perform live module/service changes, which are outside this audit.
