#!/usr/bin/env python3
"""Collect visible Linux Wi-Fi/PTP observations without configuring devices."""

import argparse
from datetime import datetime, timezone
import json
import math
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys


class CommandRunner:
    """Bounded, shell-free command observations; dependencies can be injected."""

    def __init__(self, timeout=5.0, which=shutil.which, execute=subprocess.run):
        if not math.isfinite(timeout) or timeout <= 0:
            raise ValueError("timeout must be a positive finite number")
        self.timeout = timeout
        self.which = which
        self.execute = execute
        self.tools = {}

    def tool(self, name):
        if name not in self.tools:
            executable = self.which(name)
            self.tools[name] = {
                "availability": "available" if executable else "unavailable",
                "executable": executable,
            }
        return dict(self.tools[name])

    def run(self, argv):
        result = {
            "argv": list(argv),
            **self.tool(argv[0]),
            "status": "unavailable",
            "exit_status": None,
            "stdout": "",
            "stderr": "",
            "error": None,
            "timeout_seconds": self.timeout,
        }
        if result["availability"] == "unavailable":
            result["error"] = "{} not found in PATH".format(argv[0])
            return result
        environment = {**os.environ, "LC_ALL": "C"}
        if argv[0] == "git":
            # Inspect the requested path, not an inherited repository override;
            # also avoid inherited GIT_TRACE destinations writing report side effects.
            environment = {key: value for key, value in environment.items()
                           if not key.startswith("GIT_")}
            environment["GIT_OPTIONAL_LOCKS"] = "0"
        try:
            completed = self.execute(
                [result["executable"], *argv[1:]],
                stdin=subprocess.DEVNULL,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=self.timeout,
                env=environment,
            )
        except subprocess.TimeoutExpired as error:
            result.update(
                status="timeout",
                stdout=output_text(error.stdout),
                stderr=output_text(error.stderr),
                error=str(error),
            )
        except OSError as error:
            result.update(status="error", error=str(error))
        else:
            result.update(
                status="ok" if completed.returncode == 0 else "failed",
                exit_status=completed.returncode,
                stdout=completed.stdout,
                stderr=completed.stderr,
            )
        return result


def output_text(value):
    """TimeoutExpired can contain bytes even when text mode was requested."""
    if isinstance(value, bytes):
        return value.decode("utf-8", errors="replace")
    return value or ""


def filesystem_error(path, error):
    return {
        "path": str(path),
        "status": "unavailable" if isinstance(error, FileNotFoundError) else "error",
        "error": str(error),
    }


def read_attribute(path):
    try:
        value = path.read_text(encoding="utf-8", errors="replace").strip()
    except OSError as error:
        return {**filesystem_error(path, error), "value": None}
    return {"path": str(path), "status": "ok", "value": value, "error": None}


def resolve_node(path):
    try:
        target = path.resolve(strict=True)
    except (OSError, RuntimeError) as error:
        return {**filesystem_error(path, error), "target": None, "name": None}
    return {
        "path": str(path), "status": "ok", "target": str(target),
        "name": target.name, "error": None,
    }


def list_nodes(path):
    try:
        nodes = sorted(path.iterdir(), key=lambda node: node.name)
    except OSError as error:
        return {**filesystem_error(path, error), "items": []}, []
    return {"path": str(path), "status": "ok", "items": [], "error": None}, nodes


def device_identity(node):
    device = resolve_node(node / "device")
    if device["status"] == "ok":
        path = Path(device["target"])
        device["driver"] = resolve_node(path / "driver")
        device["attributes"] = {
            name: read_attribute(path / name)
            for name in (
                "vendor", "device", "subsystem_vendor", "subsystem_device",
                "revision", "class", "idVendor", "idProduct", "bcdDevice",
                "modalias", "uevent",
            )
        }
    return device


def kernel_source_identity(path, runner):
    path = Path(path).expanduser().absolute()
    makefile = read_attribute(path / "Makefile")
    text = makefile.pop("value") or ""
    fields = dict(re.findall(
        r"^[ \t]*(VERSION|PATCHLEVEL|SUBLEVEL|EXTRAVERSION|NAME)[ \t]*=[ \t]*(.*?)[ \t]*$",
        text, flags=re.MULTILINE,
    ))
    numeric = [fields.get(name, "") for name in ("VERSION", "PATCHLEVEL", "SUBLEVEL")]
    extra = fields.get("EXTRAVERSION")
    literal_release = (
        all(re.fullmatch(r"[0-9]+", value) for value in numeric)
        and extra is not None and re.fullmatch(r"[-+._a-zA-Z0-9]*", extra) is not None
    )
    makefile.update(
        fields=fields,
        release_status="parsed" if literal_release else "unknown",
        reported_release=".".join(numeric) + extra if literal_release else None,
    )
    return {
        "status": "requested",
        "path": str(path),
        "makefile": makefile,
        "git": {
            "top_level": runner.run(["git", "-C", str(path), "rev-parse", "--show-toplevel"]),
            "revision": runner.run(["git", "-C", str(path), "rev-parse", "--verify", "HEAD"]),
        },
    }


def collect_inventory(sysfs_root=Path("/sys"), runner=None, kernel_source=None):
    """Return observations; inject both root and runner for radio-free fixtures."""
    sysfs_root = Path(sysfs_root)
    runner = runner if runner is not None else CommandRunner()
    interfaces, net_nodes = list_nodes(sysfs_root / "class" / "net")
    interfaces["unclassified"] = []
    for node in net_nodes:
        wireless_marker = resolve_node(node / "wireless")
        phy = resolve_node(node / "phy80211")
        if wireless_marker["status"] == "ok" or phy["status"] == "ok":
            interfaces["items"].append({
                "name": node.name,
                "wireless_marker": wireless_marker,
                "phy": phy,
                "device": device_identity(node),
                "commands": {
                    "ethtool_i": runner.run(["ethtool", "-i", node.name]),
                    "ethtool_T": runner.run(["ethtool", "-T", node.name]),
                },
            })
        elif "error" in (wireless_marker["status"], phy["status"]):
            interfaces["status"] = "partial"
            interfaces["unclassified"].append({
                "name": node.name, "wireless_marker": wireless_marker, "phy": phy,
            })

    phys, phy_nodes = list_nodes(sysfs_root / "class" / "ieee80211")
    phys["items"] = [
        {"name": node.name, "index": read_attribute(node / "index"),
         "device": device_identity(node)}
        for node in phy_nodes
    ]
    phcs, ptp_nodes = list_nodes(sysfs_root / "class" / "ptp")
    phcs["items"] = [
        {"name": node.name, "clock_name": read_attribute(node / "clock_name"),
         "device": device_identity(node)}
        for node in ptp_nodes
    ]
    for collection in (interfaces, phys, phcs):
        collection["visibility"] = (
            "observed" if collection["items"] else
            "none_visible" if collection["status"] == "ok" else "unknown"
        )
    kernel = platform.uname()
    report = {
        "schema_version": 1,
        "collected_at": datetime.now(timezone.utc).isoformat(),
        "sysfs_root": str(sysfs_root),
        "running_kernel": {
            "system": kernel.system, "release": kernel.release,
            "version": kernel.version, "machine": kernel.machine,
        },
        "tools": {name: runner.tool(name) for name in ("ethtool", "iw")},
        "wireless": {"interfaces": interfaces, "phys": phys,
                     "iw_phy": runner.run(["iw", "phy"])},
        "phcs": phcs,
        "kernel_source": {"status": "not_requested"},
        "capability_assessment": {
            "status": "unknown",
            "reason": "Inventory only; no hardware timestamping, clock semantics, "
                      "synchronization accuracy, or driver support is validated.",
        },
    }
    if kernel_source is not None:
        report["kernel_source"] = kernel_source_identity(kernel_source, runner)
        report["tools"]["git"] = runner.tool("git")
    return report


def positive_timeout(value):
    try:
        timeout = float(value)
    except ValueError as error:
        raise argparse.ArgumentTypeError("timeout must be a positive finite number") from error
    if not math.isfinite(timeout) or timeout <= 0:
        raise argparse.ArgumentTypeError("timeout must be a positive finite number")
    return timeout


def main(argv=None):
    parser = argparse.ArgumentParser(
        description="Read-only JSON inventory of visible Linux wireless devices and PHCs. "
                    "Review identifying information before publishing the report."
    )
    parser.add_argument("--kernel-source", type=Path, metavar="PATH",
                        help="also read a source Makefile and Git HEAD identity; never run make")
    parser.add_argument("--timeout", type=positive_timeout, default=5.0, metavar="SECONDS",
                        help="positive finite timeout per external command (default: 5)")
    args = parser.parse_args(argv)
    report = collect_inventory(runner=CommandRunner(timeout=args.timeout),
                               kernel_source=args.kernel_source)
    json.dump(report, sys.stdout, indent=2, sort_keys=True)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
