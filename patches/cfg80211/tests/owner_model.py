#!/usr/bin/env python3
"""Source-linked registration truth table, NOT KUnit or live kernel execution.

Read the multicast-update predicate from a supplied mlme.c. Evaluate that small
C predicate in a Python model of the existing overlap loop. Request validation,
allocation, locks, callbacks, socket namespaces and lifecycle are not executed.
"""

import argparse
from dataclasses import dataclass, replace
from errno import EALREADY
from itertools import product
from pathlib import Path
import re


@dataclass
class Registration:
    owner: int
    frame_type: int
    match: bytes
    multicast_rx: bool


def read_guard(source: Path) -> list[tuple[str, str, str]]:
    text = source.read_text()
    start = text.index("int cfg80211_mlme_register_mgmt(")
    end = text.index("\nvoid cfg80211_mlme_unregister_socket(", start)
    function = text[start:end]
    matches = re.findall(
        r"if \((reg->[^{};]+)\) \{\s*update_multicast = true;", function
    )
    assert len(matches) == 1, "Expected one multicast-update predicate"
    guard = " ".join(matches[0].split())
    print(f"Source predicate: {guard}")
    comparisons = []
    for part in guard.split("&&"):
        comparison = re.fullmatch(
            r"\s*(reg->nlportid|reg->multicast_rx)\s*(==|!=)\s*"
            r"(snd_portid|multicast_rx)\s*", part
        )
        assert comparison, f"Unsupported predicate syntax: {part!r}"
        comparisons.append(comparison.groups())
    return comparisons


def register_model(registrations, owner, frame_type, match, multicast_rx, guard):
    for reg in registrations:
        length = min(len(match), len(reg.match))
        if frame_type != reg.frame_type or reg.match[:length] != match[:length]:
            continue
        values = {"reg->nlportid": reg.owner, "snd_portid": owner,
                  "reg->multicast_rx": reg.multicast_rx,
                  "multicast_rx": multicast_rx}
        can_update = all(
            (values[left] == values[right]) if op == "=="
            else (values[left] != values[right])
            for left, op, right in guard
        )
        if can_update:
            reg.multicast_rx = multicast_rx
            return 0
        return -EALREADY
    registrations.insert(0, Registration(owner, frame_type, match, multicast_rx))
    return 0


def cases():
    # Every flag/owner combination for equal, either-direction prefix, and
    # empty-prefix matches. Prefix replacement is deliberately NOT modeled.
    overlaps = [("equal", b"\x04", b"\x04"),
                ("existing-shorter", b"\x04", b"\x04\x09"),
                ("requested-shorter", b"\x04\x09", b"\x04"),
                ("empty-existing", b"", b"\x04"),
                ("empty-requested", b"\x04", b"")]
    for (name, existing, requested), same_owner, old_flag, new_flag in product(
        overlaps, (False, True), (False, True), (False, True)
    ):
        owner = 101 if same_owner else 202
        before = Registration(101, 0xD0, existing, old_flag)
        success = same_owner and old_flag != new_flag
        expected = replace(before, multicast_rx=new_flag if success else old_flag)
        yield (f"{name}/owner={'same' if same_owner else 'other'}/{old_flag}->{new_flag}",
               [before], (owner, 0xD0, requested, new_flag),
               0 if success else -EALREADY, [expected])

    for different_type, same_owner, old_flag, new_flag in product(
        (False, True), (False, True), (False, True), (False, True)
    ):
        before = Registration(101, 0xD0, b"\x04", old_flag)
        owner = 101 if same_owner else 202
        frame_type = 0x50 if different_type else 0xD0
        match = b"\x04" if different_type else b"\x05"
        new = Registration(owner, frame_type, match, new_flag)
        yield (f"nonoverlap/type-diff={different_type}/owner-same={same_owner}/{old_flag}->{new_flag}",
               [before], (owner, frame_type, match, new_flag), 0, [new, before])

    for flag in (False, True):
        new = Registration(202, 0xD0, b"\x04", flag)
        yield f"empty-list/{flag}", [], (202, 0xD0, b"\x04", flag), 0, [new]

    unrelated = Registration(303, 0x50, b"\x04", True)
    existing = Registration(0xFFFFFFFF, 0xD0, b"\x04", False)
    yield ("skip-unrelated/reject-other-owner-high-portid", [unrelated, existing],
           (202, 0xD0, b"\x04\x09", True), -EALREADY, [unrelated, existing])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="mlme.c to read; never modified")
    args = parser.parse_args()
    guard = read_guard(args.source)
    failed = 0
    total = 0
    for name, initial, request, expected_status, expected_regs in cases():
        total += 1
        regs = [replace(reg) for reg in initial]
        result = register_model(regs, *request, guard)
        if result != expected_status or regs != expected_regs:
            failed += 1
            print(f"FAIL {name}: result={result}, expected={expected_status}; "
                  f"registrations={regs!r}, expected={expected_regs!r}")
    print(f"MODEL_RESULT: {total - failed} passed, {failed} failed, {total} total")
    print("LIMIT: source-linked predicate/list model, not kernel function execution or integration.")
    return bool(failed)


if __name__ == "__main__":
    raise SystemExit(main())
