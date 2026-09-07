# Management-registration multicast updates belong to their owner

Bounded correctness work for `wifi-ptp-now` ticket
**`wiptpn-modern-mgmt-owner`**. The intended production change is one owner
condition in `cfg80211_mlme_register_mgmt()`, not a new registration API or a
general wireless-management refactor. No CVE or privilege-escalation claim is
made.

The reviewable, unsigned
[`0001-wifi-cfg80211-check-management-registration-owner.patch`](/patches/cfg80211/0001-wifi-cfg80211-check-management-registration-owner.patch)
implements only that condition in `net/wireless/mlme.c`. No human sign-off is
invented.

## Source checkpoint

- **Local compile baseline:**
  `66498c75b4f8017f62d720d9b59675bdf3abce91`, exported previously from
  `/usr/local/src/linux`; its Makefile reports 7.2.0.
- **Pinned upstream comparison:** Linux **7.3-rc2**,
  `df2908090cda368b01ff43709f51890076c56157`.
- `net/wireless/mlme.c` is **byte-identical** in those two baselines, SHA-256
  `c40f679d23650b1b092afdd5d810ebaa16ac778f49d12527d1865c75794c9a7e`.
  The missing owner check therefore remains present in the pinned trunk file.
  This is not a claim about later upstream commits.

The archive-first location was absent, and the pinned trunk file was not cached;
it was fetched by its [primary raw URL](https://raw.githubusercontent.com/torvalds/linux/df2908090cda368b01ff43709f51890076c56157/net/wireless/mlme.c).
The local source export is preserved unmodified. Candidate source and build
products live only in ignored `.test-agent/mgmt-owner/`.

## Existing call path and ownership problem

1. `NL80211_CMD_REGISTER_FRAME` reaches `nl80211_register_mgmt()`. Existing
   request/type/capability checks remain in force; multicast reception requests
   require the advertised multicast-registration feature.
2. The handler passes **`info->snd_portid`**, the selected wdev, frame type,
   match bytes and `RECEIVE_MULTICAST` flag to `cfg80211_mlme_register_mgmt()`.
3. Under `mgmt_registrations_lock`, the function compares registrations of the
   same frame type using `min(request_match_len, existing_match_len)`. Equal
   prefixes overlap, including an empty prefix. This is not exact-match-only
   or longest-prefix matching.
4. For an overlap, the existing code updates `reg->multicast_rx` whenever the
   flag differs, **without checking `reg->nlportid == snd_portid`**. It returns
   success after discarding the new allocation. A different socket can therefore
   change the existing consumer's flag and receive success **without obtaining
   its own registration**.
5. Equal flags already take `-EALREADY` with extack `Match already configured`.
   New non-overlapping registrations store `snd_portid` in `nreg->nlportid`.
   Socket-release cleanup removes registrations matching their stored port ID.

The fix requires both ownership equality and a changed flag before entering
the existing update branch. A conflicting other-owner request then follows the
existing `-EALREADY` path: free the unused allocation, release the lock, do not
mutate the registration, and do not request a driver registration update.
Ownership is the existing port ID within the selected wdev's registration
context, not a new process-ID or global socket-identity mechanism.

### Required behavior once existing validation/allocation have succeeded

| Existing owner/flag → requester/flag, overlapping prefix | Result | Existing state |
|---|---|---|
| A/false → B/true | `-EALREADY` | A/false retained; no new registration |
| A/true → B/false | `-EALREADY` | A/true retained; no new registration |
| A/false → A/true | success | Same registration updated to true |
| A/true → A/false | success | Same registration updated to false |
| Either owner relation, identical flag | `-EALREADY` | Unchanged, as before |
| Non-overlapping match or different frame type | Existing create behavior | New registration belongs to requester |

Same-owner updates retain the original match bytes/length, owner and frame
type—even when the request overlaps by a shorter or longer prefix. Existing
validation errors and allocation failure still occur before these cases.
No lock ordering, list ordering, callback, cleanup, routing, attribute encoding,
or netlink command numbering is changed.

## Verification checkpoint

Before changing the guard:

- Isolated minimal x86-64 cfg80211 `modules_prepare` and `net/wireless/mlme.o`
  compile: **PASS**, GCC 15.2.0, GNU make 4.4.1, binutils 2.47, at most eight jobs.
- Source-linked truth table: **48 pass, 11 expected failures out of 59**.
  Failures are changed-flag requests by another owner across equal/prefix/empty
  matches, plus a case that skips an unrelated registration first.

The baseline/model checkpoint is preserved in commit **`0ff7735e`**. The guard
and final checks are a separate coherent stage:

| Final check | Result |
|---|---|
| Patched local `modules_prepare` and `net/wireless/mlme.o` | PASS; same resolved configuration as baseline |
| Compiler/build diagnostics | None in either compile log |
| Source-linked truth-table model | **59/59 PASS** after the guard |
| Local forward and candidate reverse dry-runs | PASS, fuzz 0, no offsets |
| Pinned-trunk file forward dry-run | PASS, fuzz 0, no offsets; **not compiled** |
| Real apply/reverse round-trip in an owned one-file copy | PASS; recovers the pristine source |
| Strict checkpatch via stdin with `--no-signoff` | 0 errors, 0 warnings, 0 checks |
| Static source/patch equivalence | PASS; only the owner condition differs, exported patch matches compiled source |
| Original checkout selected source/config/output fingerprints | Identical before/after |

Each build directory occupies about 13 MiB; the source candidate uses independent
copy-on-write files. About 58 GiB remained free. No `.ko`, `vmlinux`, or
`Module.symvers` was produced. Author source review confirms the guard remains
inside the existing registration lock and preserves the error/cleanup path;
independent/human review remains required.

Ignored local evidence (not distributed with the patch):

- [`upstream-source.log`](/.test-agent/mgmt-owner/logs/upstream-source.log):
  pinned raw URL, before-source checksum and unchanged trunk behavior.
- [`model-baseline.log`](/.test-agent/mgmt-owner/logs/model-baseline.log):
  the 11 expected pre-fix model failures.
- [`guard-checks.log`](/.test-agent/mgmt-owner/logs/guard-checks.log):
  59 passing patched-model cases, strict checkpatch and three dry-runs.
- [`build-baseline.log`](/.test-agent/mgmt-owner/logs/build-baseline.log) and
  [`build-owner0.log`](/.test-agent/mgmt-owner/logs/build-owner0.log):
  complete preparation/compiler commands and object hashes.
- [`source-and-roundtrip.log`](/.test-agent/mgmt-owner/logs/source-and-roundtrip.log)
  and [`final-checks.log`](/.test-agent/mgmt-owner/logs/final-checks.log):
  exact guard-only change, patch round-trip, diagnostic scan, configuration
  identity and source safety checks.

### Regression model: what it does and does not establish

[`tests/owner_model.py`](/patches/cfg80211/tests/owner_model.py) reads the update
predicate from the supplied `mlme.c`, parses only its equality/inequality and
logical-AND comparisons, and evaluates them in a small Python registration-list
model. It covers both flag directions, both owner relations, identical flags,
either-direction prefix overlap, empty prefixes, non-overlapping prefixes,
different frame types, an empty list, and a high-valued owner port ID.

**This is not KUnit, live socket testing, or kernel-function integration.** The
surrounding list behavior is modeled; actual request validation, allocations,
locks, driver callbacks, namespaces and lifecycle are not executed. Reading the
production predicate ties the cases to the changed condition, but does not turn
the model into an execution of the kernel function.

```bash
# On the pristine baseline, expect exit 1 and 11 regression failures.
patches/cfg80211/tests/owner_model.py \
  .test-agent/kernel-probe/source-archive-66498c75/net/wireless/mlme.c

# On the compiled candidate, expect exit 0 and all 59 cases passing.
patches/cfg80211/tests/owner_model.py \
  .test-agent/mgmt-owner/source-owner0/net/wireless/mlme.c
```

Existing KUnit support was inspected: `net/wireless/tests/util.{h,c}` provides
`T_WIPHY`, but the separate `cfg80211-tests` module has no registration suite.
The registration layout is private to `mlme.c`, and the register/purge functions
are not exported to that module. A real fixture-based test would need additional
test visibility or build integration plus wdev/lifecycle setup and an executable
test kernel. Those changes and a full test-kernel build are not included merely
to support this bounded guard. No KUnit execution is claimed.

## Reproduce the isolated object build

This Bash recipe, from the project root, uses an **unused** owned scratch path.
It requires the available GCC 15/binutils/make and kernel host-build prerequisites
(including flex, bison, bc and objtool development libraries). It installs
nothing. Never run a cleaning target or build with `-C /usr/local/src/linux`.
If archive/copy/build fails, stop and preserve the attempt rather than reset or
clean the original source.

```bash
set -euo pipefail
repo=$PWD
work="$repo/.test-agent/mgmt-owner/reproduce-new"
patchfile="$repo/patches/cfg80211/0001-wifi-cfg80211-check-management-registration-owner.patch"
config="$repo/patches/cfg80211/configs/x86_64-minimal.fragment"
export GIT_OPTIONAL_LOCKS=0 GIT_NO_LAZY_FETCH=1
df -h "$repo"
test ! -e "$work"
mkdir -p "$work/pristine" "$work/logs" "$work/tmp"
git -C /usr/local/src/linux archive 66498c75b4f8017f62d720d9b59675bdf3abce91 |
  tar -x --no-same-owner -C "$work/pristine"
# Independent copy-on-write files where supported; never use hardlinks.
cp --reflink=auto -a "$work/pristine" "$work/patched"
patch -d "$work/pristine" --dry-run --batch --fuzz=0 -p1 < "$patchfile"
patch -d "$work/patched" --batch --fuzz=0 -p1 < "$patchfile"
patch -d "$work/patched" --dry-run --reverse --batch --fuzz=0 -p1 < "$patchfile"
"$work/pristine/scripts/checkpatch.pl" --no-tree --strict --no-signoff - < "$patchfile"

run_make() {
  env -i PATH=/usr/bin:/bin HOME="$HOME" TMPDIR="$work/tmp" LC_ALL=C \
    GIT_OPTIONAL_LOCKS=0 GIT_NO_LAZY_FETCH=1 \
    KBUILD_BUILD_USER=mgmt-owner KBUILD_BUILD_HOST=offline \
    KBUILD_BUILD_TIMESTAMP='2026-09-06 00:00:00 +0000' KBUILD_BUILD_VERSION=1 \
    make -C "$src" O="$out" ARCH=x86_64 \
    CC=/usr/bin/gcc-15 HOSTCC=/usr/bin/gcc-15 LOCALVERSION= -j8 "$@"
}
for variant in pristine patched; do
  src="$work/$variant"
  out="$work/build-$variant"
  mkdir "$out"
  run_make KCONFIG_ALLCONFIG="$config" allnoconfig > "$work/logs/$variant-config.log" 2>&1
  while IFS= read -r setting; do
    grep -Fx -- "$setting" "$out/.config"
  done < <(grep '^CONFIG_' "$config")
  run_make V=1 modules_prepare > "$work/logs/$variant-prepare.log" 2>&1
  run_make V=1 net/wireless/mlme.o > "$work/logs/$variant-mlme.log" 2>&1
done
"$repo/patches/cfg80211/tests/owner_model.py" "$work/patched/net/wireless/mlme.c"
```

Use **stdin** for checkpatch: this version can otherwise treat a Git-tracked
`.patch` argument as source text rather than the patch it contains.
`--no-signoff` is intentional for this unsigned AI-authored review artifact;
a human's eventual DCO review is separate. The minimal config enables cfg80211
as a module without a hardware driver, so no radio is needed for these builds.

## Safety and deployment boundary

No registration command, live socket operation, radio reconfiguration, module
installation/reload, host-clock change, or original kernel-tree write is part of
this work. The earlier ath11k patch is independent and is not modified.

Do not test conflicting registrations on a production interface merely to
observe an error: the unpatched changed-flag path can mutate the existing
consumer. The independent recorder's MLME-only observation is not such a test;
optional RX registration belongs on an explicitly exclusive test interface.
This patch does not alter MLME multicast TX-status delivery.

Local object compilation is **not** a trunk build, a module link/modpost, a
router build, or a deployment result. OpenWrt requires the actual installed
kernel/backports/downstream stack and a separately authorized port/test plan.

## Source references

- [Pinned trunk `mlme.c`: registration layout, lock and overlap/update path](https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/net/wireless/mlme.c#L635-L802):
  exact shared code containing the defect and the bounded fix site.
- [Pinned trunk `mlme.c`: owner cleanup](https://github.com/torvalds/linux/blob/df2908090cda368b01ff43709f51890076c56157/net/wireless/mlme.c#L804-L848):
  existing port-ID ownership/lifetime behavior to preserve.
- [Local `nl80211.c`: request handler](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/net/wireless/nl80211.c#L14706-L14762):
  validation, feature gate and real requester port ID passed to cfg80211.
- [Local `nl80211.h`: registration contract](https://github.com/torvalds/linux/blob/66498c75b4f8017f62d720d9b59675bdf3abce91/include/uapi/linux/nl80211.h#L751-L762):
  socket-bound registration lifetime and optional multicast reception.
- [Trunk/OpenWrt audit](/design/modernization/trunk1.gpt6a.md): distinct pinned
  source and deployment baselines; not evidence of an installed-router fix.
