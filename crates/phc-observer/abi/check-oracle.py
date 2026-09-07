#!/usr/bin/env python3
"""Compile pinned Linux C definitions for both supported ABIs, never run a PHC.

Requires clang, llvm-objcopy, and Linux UAPI headers for each target.
The supplied ptp_clock.h itself must have the exact pinned upstream hash.
Default operation verifies abi/linux-ptp.json; --write regenerates that fixture.
"""

import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess

HEADER_SHA256 = "972019a826a8bec0f726eee9c421f483c9c517840756229904e953a13a763acf"
COMMIT = "df2908090cda368b01ff43709f51890076c56157"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--header", type=Path, required=True)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    header = args.header.resolve()
    digest = hashlib.sha256(header.read_bytes()).hexdigest()
    if digest != HEADER_SHA256:
        raise SystemExit(f"wrong PTP header SHA256: {digest}")
    here = Path(__file__).resolve().parent
    scratch = here.parents[2] / ".test-agent/phc-observer/oracle"
    scratch.mkdir(parents=True, exist_ok=True)
    targets = {}
    for target in ("x86_64-linux-gnu", "aarch64-linux-gnu"):
        obj = scratch / f"{target}.o"
        blob = scratch / f"{target}.bin"
        subprocess.run([
            "clang", f"--target={target}", "-std=gnu11", "-Wall", "-Wextra",
            "-Werror", "-isystem", f"/usr/{target}/include", "-isystem",
            f"/usr/include/{target}", f'-DPTP_HEADER="{header}"',
            "-c", str(here / "oracle.c"), "-o", str(obj),
        ], check=True)
        subprocess.run([
            "llvm-objcopy", f"--dump-section=.ptp_abi={blob}", str(obj),
        ], check=True)
        targets[target] = {
            name.split(b"\0", 1)[0].decode(): value
            for name, value in struct.iter_unpack("<64sQ", blob.read_bytes())
        }
    fixture = {
        "source": f"https://github.com/torvalds/linux/blob/{COMMIT}/include/uapi/linux/ptp_clock.h",
        "header_sha256": digest,
        "targets": targets,
    }
    destination = here / "linux-ptp.json"
    if args.write:
        destination.write_text(json.dumps(fixture, indent=2, sort_keys=True) + "\n")
    elif fixture != json.loads(destination.read_text()):
        raise SystemExit("C oracle differs from committed fixture")
    print("C ABI oracle agrees for x86_64-linux-gnu and aarch64-linux-gnu")


if __name__ == "__main__":
    main()
