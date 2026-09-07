# Read-only Wi-Fi / PTP inventory

[`inventory.py`](/tools/inventory/inventory.py) collects **observations, not a
hardware-support verdict**, as structured JSON. It needs Python 3.8+ and the
standard library only. It is portable across Linux distributions; useful device
discovery requires the relevant Linux sysfs classes to be visible.

**Review and redact reports before publishing.** Interface names, device and
subsystem IDs, firmware versions, bus addresses, PHY addresses, kernel build
strings, and source/executable paths can identify a host or its hardware. Raw
utility output is retained, not scrubbed. The collector does not deliberately
collect the hostname or interface MAC addresses, but external output can contain
additional identifying details.

## Run

From the repository root, as an ordinary user:

```sh
./tools/inventory/inventory.py
./tools/inventory/inventory.py --kernel-source /usr/local/src/linux --timeout 5
```

To retain a local report in this repository's ignored scratch area:

```sh
mkdir -p .test-agent/inventory
./tools/inventory/inventory.py --kernel-source /usr/local/src/linux \
  > .test-agent/inventory/live.json
```

The script writes JSON to stdout; it does not create report files itself. A
successful JSON report exits 0 **even when observations are missing or commands
fail**. Invalid CLI arguments exit 2. Unexpected collector/output errors remain
ordinary Python errors rather than being disguised as successful inventories.

### OpenWrt without Python

Do not install Python merely to run this collector if the router does not already
have it. The Rust netlink instruments under development in
`/home/rektide/src/wl-nl80211-nan` are the preferred reusable capability path.
For a small manual read-only starting report on the controlled OpenWrt router:

```sh
ubus call system board
iw phy
```

Record missing commands and failures as such. `system board` helps identify the
actual image/kernel/model; `iw phy` reports advertisements, not timestamp accuracy.
Review identifying details before sharing. Do **not** substitute a full wireless
configuration dump, which may disclose credentials. These commands neither
enable FTM/timestamping nor prove that the local source tree matches OpenWrt's
kernel/backport/firmware stack. No router commands were executed in this session.

No `sudo`, installation, interface configuration, scanning, driver reload,
packet transmission experiment, PHC opening, or clock adjustment is performed.
The only external commands are:

| Command | When / purpose |
| --- | --- |
| `ethtool -i INTERFACE` | Each sysfs-confirmed wireless interface: driver, firmware, bus information. |
| `ethtool -T INTERFACE` | Each such interface: reported timestamping capabilities. |
| `iw phy` | Once, if installed: raw visible PHY information, even if sysfs found no radio. |
| `git -C PATH rev-parse --show-toplevel` | Only with `--kernel-source`: enclosing repository root. |
| `git -C PATH rev-parse --verify HEAD` | Only with `--kernel-source`: repository HEAD. |

Utilities are resolved from `PATH`, without a shell. Missing utilities are not
installed. Each invocation has a positive finite timeout (default 5 seconds),
closed stdin, and separately captured stdout/stderr. The timeout is **per
command**, not a total inventory deadline; subprocess creation and sysfs reads
are not covered by that timeout. Commands run sequentially. The child locale is
`C`; output is decoded as UTF-8 with replacement for invalid bytes. Git commands
ignore inherited `GIT_*` overrides (including trace destinations) and set
`GIT_OPTIONAL_LOCKS=0`, so an inherited `GIT_DIR` does not redirect source identity.

## Report structure and interpretation

`schema_version` is currently `1`. The important sections are:

- **`running_kernel`**: system, release, version, and machine from the running
  OS, not from the optionally supplied source tree.
- **`tools`**: each relevant utility's `availability` and resolved `executable`.
  Git is included only when source identity was requested. Availability means
  found in `PATH`, not that its invocation succeeded.
- **`wireless.interfaces`**: `/sys/class/net` entries with a readable `wireless`
  or `phy80211` node. Each item has name, observed PHY link, device identity, and
  separate `commands.ethtool_i` / `commands.ethtool_T` results. Wired/loopback
  interfaces are not probed with ethtool. `unclassified` preserves entries whose
  wireless markers could not be inspected due to an error.
- **`wireless.phys`**: `/sys/class/ieee80211` entries, their index, and device
  identity. A PHY can be visible without a corresponding net interface.
  **`wireless.iw_phy`** is an independent raw command result, not a parsed or
  reconciled sysfs list.
- **`phcs`**: `/sys/class/ptp` entries, their `clock_name`, and device identity.
  This lists all visible PHCs, **not just wireless clocks**, and does not infer
  which clock an interface uses. No `/dev/ptp*` file is opened.
- **Device identity**: resolved `device` / `driver` links and direct device-node
  PCI/USB IDs, revision, class, modalias, and uevent attributes. Each attempted
  attribute retains its path and read status. Parent-bus traversal and chip-name
  databases are deliberately omitted; for example, some USB IDs may exist only
  on a parent and therefore not appear as direct attributes. Firmware details,
  where exposed, remain in the raw ethtool output.
- **`kernel_source`**: `not_requested`, or `requested` with independently reported
  Makefile and Git observations. Makefile parsing reads literal assignments for
  `VERSION`, `PATCHLEVEL`, `SUBLEVEL`, `EXTRAVERSION`, and `NAME`; it does not run
  make, expand variables, or compute the configured kernel release. A missing or
  nonliteral version yields `release_status: "unknown"` and
  `reported_release: null`. Git's enclosing root is retained so a parent repo is
  not silently presented as the source directory's own repository. HEAD is not
  a dirty-tree check or a hash of local modifications, and does not establish
  that this source produced the running kernel.
- **`capability_assessment`**: always `unknown`. Collection does not validate
  timestamp provenance, clock continuity, packet association, or precision.

Filesystem observations use `status: "ok"`, `"unavailable"` (missing), or
`"error"` (for example permission denied), with an explanatory `error` when
needed. Collections also have `items` and a `visibility` of `observed`,
`none_visible`, or `unknown`. A readable empty class is `none_visible`, not
"this machine has no such hardware". A missing/unreadable class is `unknown`.
Interface listing can be `partial` when a net entry could not be classified.
Listing success does not imply that every attribute read succeeded.

Every attempted command has these distinct fields:

| Field | Meaning |
| --- | --- |
| `argv`, `executable`, `timeout_seconds` | Requested arguments, resolved utility, and time limit. |
| `availability` | `available` / `unavailable`, independent of command success. |
| `status` | `ok`, `failed` (nonzero exit), `unavailable`, `timeout`, or `error` (execution error). |
| `exit_status` | Actual return code, or `null` if none was obtained; negative values indicate signals. |
| `stdout`, `stderr` | Separate, unparsed decoded streams; timeout records preserve captured partial output. |
| `error` | Collector/launch/timeout explanation, not a replacement for command stderr; otherwise `null`. |

Containers, namespaces, permissions, absent drivers, changing devices, and
missing utilities can all limit visibility. Sysfs and utility results are a
non-atomic snapshot and may disagree. Neither an absent radio/PHC nor an
`Operation not supported` response is converted into an "ath11k unsupported"
verdict. Likewise, a present PHC or advertised timestamping capability is not
proof of usable Wi-Fi PTP.

## Tests and extension seam

```sh
python3 -B -m unittest discover -s tools/inventory/tests -v
```

[`tests/test_inventory.py`](/tools/inventory/tests/test_inventory.py) builds
temporary sysfs fixtures under ignored `.test-agent/inventory/`. The public
`collect_inventory(sysfs_root=..., runner=..., kernel_source=...)` function accepts
injected roots and a runner; inject **both** root and runner for offline fixtures
so fixture interface names are never queried on the live host. `CommandRunner`
accepts `which` and `execute` callables for utility absence, failed operations,
timeouts, and execution errors. One small subprocess test uses Python itself,
not ethtool/iw or a radio. The synthetic fixture that combines an ath11k driver
name and a PHC is a schema exercise, **not evidence that ath11k exposes a PHC**.

## Cross-references

- [`Modernization brief`](/design/modernization/brief0.gpt6a.md): why this
  inventory keeps source identity, visible hardware, and capability claims
  separate, and why modifying the live kernel is out of scope.
- [`Project README`](/README.md): historical Wi-PTP context; its original
  installation and driver modification recipe is not run by this tool.
