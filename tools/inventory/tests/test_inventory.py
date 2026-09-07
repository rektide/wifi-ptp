"""Read-only inventory tests; no wireless hardware or installed utilities needed."""

import importlib.util
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch


SPEC = importlib.util.spec_from_file_location(
    "inventory", Path(__file__).resolve().parents[1] / "inventory.py"
)
inventory = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(inventory)


class InventoryTests(unittest.TestCase):
    def setUp(self):
        scratch = Path(__file__).resolve().parents[3] / ".test-agent" / "inventory"
        scratch.mkdir(parents=True, exist_ok=True)
        self.temporary = tempfile.TemporaryDirectory(dir=scratch)
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.sysfs = self.root / "sys"
        for name in ("net", "ieee80211", "ptp"):
            (self.sysfs / "class" / name).mkdir(parents=True)
        self.execute = Mock(side_effect=lambda argv, **kwargs: subprocess.CompletedProcess(
            argv, 0, "fixture command output\n", ""
        ))
        self.runner = inventory.CommandRunner(
            which=lambda name: "/fixture/bin/" + name, execute=self.execute
        )

    def wireless_fixture(self):
        device = self.sysfs / "devices" / "pci0000:00" / "0000:01:00.0"
        interface = device / "net" / "wlan0"
        phy = device / "ieee80211" / "phy0"
        phc = device / "ptp" / "ptp3"
        driver = self.sysfs / "bus" / "pci" / "drivers" / "ath11k_pci"
        for directory in (interface / "wireless", phy, phc, driver):
            directory.mkdir(parents=True)
        for attribute, value in {
            "vendor": "0x17cb\n", "device": "0x1103\n",
            "subsystem_vendor": "0x1234\n", "subsystem_device": "0x5678\n",
            "modalias": "pci:v000017CBd00001103fixture\n",
        }.items():
            (device / attribute).write_text(value)
        (device / "driver").symlink_to(driver)
        for node in (interface, phy, phc):
            (node / "device").symlink_to(device)
        (interface / "phy80211").symlink_to(phy)
        (phy / "index").write_text("0\n")
        (phc / "clock_name").write_text("synthetic fixture clock\n")
        for class_name, node in (("net", interface), ("ieee80211", phy), ("ptp", phc)):
            (self.sysfs / "class" / class_name / node.name).symlink_to(node)
        return interface, phy, phc

    def test_no_visible_radio_does_not_probe_wired_interfaces(self):
        for name in ("lo", "eth0"):
            (self.sysfs / "class" / "net" / name).mkdir()

        report = inventory.collect_inventory(sysfs_root=self.sysfs, runner=self.runner)

        for collection in (report["wireless"]["interfaces"], report["wireless"]["phys"],
                           report["phcs"]):
            self.assertEqual(collection["status"], "ok")
            self.assertEqual(collection["items"], [])
            self.assertEqual(collection["visibility"], "none_visible")
        self.assertEqual(report["capability_assessment"]["status"], "unknown")
        self.assertEqual(self.execute.call_count, 1)
        self.assertEqual(self.execute.call_args.args[0], ["/fixture/bin/iw", "phy"])

    def test_absent_sysfs_is_unknown_instead_of_an_empty_successful_inventory(self):
        report = inventory.collect_inventory(sysfs_root=self.root / "absent", runner=self.runner)

        for collection in (report["wireless"]["interfaces"], report["wireless"]["phys"],
                           report["phcs"]):
            self.assertEqual(collection["status"], "unavailable")
            self.assertEqual(collection["visibility"], "unknown")
            self.assertIsNotNone(collection["error"])

    def test_phy_without_a_network_interface_is_still_observed(self):
        phy = self.sysfs / "class" / "ieee80211" / "phy7"
        phy.mkdir()
        (phy / "index").write_text("7\n")

        report = inventory.collect_inventory(sysfs_root=self.sysfs, runner=self.runner)

        self.assertEqual(report["wireless"]["interfaces"]["visibility"], "none_visible")
        self.assertEqual(report["wireless"]["phys"]["visibility"], "observed")
        self.assertEqual(report["wireless"]["phys"]["items"][0]["name"], "phy7")
        self.assertEqual(self.execute.call_count, 1)

    def test_uninspectable_wireless_markers_make_interface_visibility_unknown(self):
        (self.sysfs / "class" / "net" / "wlan0").mkdir()
        with patch.object(Path, "resolve", side_effect=PermissionError("fixture denied")):
            report = inventory.collect_inventory(sysfs_root=self.sysfs, runner=self.runner)

        interfaces = report["wireless"]["interfaces"]
        self.assertEqual(interfaces["status"], "partial")
        self.assertEqual(interfaces["visibility"], "unknown")
        self.assertEqual(interfaces["unclassified"][0]["name"], "wlan0")
        self.assertEqual(self.execute.call_count, 1)

    def test_missing_utilities_leave_sysfs_findings_and_unavailable_command_records(self):
        self.wireless_fixture()
        runner = inventory.CommandRunner(which=lambda name: None, execute=self.execute)

        report = inventory.collect_inventory(sysfs_root=self.sysfs, runner=runner)

        self.assertEqual(report["tools"]["ethtool"]["availability"], "unavailable")
        self.assertEqual(report["tools"]["iw"]["availability"], "unavailable")
        interface = report["wireless"]["interfaces"]["items"][0]
        for result in (*interface["commands"].values(), report["wireless"]["iw_phy"]):
            self.assertEqual(result["status"], "unavailable")
            self.assertIsNone(result["exit_status"])
        self.assertEqual(interface["device"]["driver"]["name"], "ath11k_pci")
        self.execute.assert_not_called()

    def test_unsupported_and_permission_denied_commands_do_not_become_driver_verdicts(self):
        self.wireless_fixture()

        def execute(argv, **kwargs):
            if argv[1] == "-T":
                return subprocess.CompletedProcess(argv, 95, "Timestamping parameters\n",
                                                   "Operation not supported\n")
            if argv[1] == "phy":
                return subprocess.CompletedProcess(argv, 1, "", "Permission denied\n")
            return subprocess.CompletedProcess(argv, 0, "driver: ath11k_pci\n", "")

        runner = inventory.CommandRunner(which=lambda name: name, execute=execute)
        report = inventory.collect_inventory(sysfs_root=self.sysfs, runner=runner)

        commands = report["wireless"]["interfaces"]["items"][0]["commands"]
        self.assertEqual(commands["ethtool_i"]["status"], "ok")
        self.assertEqual(commands["ethtool_T"]["status"], "failed")
        self.assertEqual(commands["ethtool_T"]["exit_status"], 95)
        self.assertEqual(commands["ethtool_T"]["stdout"], "Timestamping parameters\n")
        self.assertEqual(commands["ethtool_T"]["stderr"], "Operation not supported\n")
        self.assertEqual(report["wireless"]["iw_phy"]["exit_status"], 1)
        self.assertEqual(report["capability_assessment"]["status"], "unknown")

    def test_unreadable_attributes_remain_errors_while_collection_continues(self):
        self.wireless_fixture()
        with patch.object(Path, "read_text", side_effect=PermissionError("fixture denied")):
            report = inventory.collect_inventory(sysfs_root=self.sysfs, runner=self.runner)

        self.assertEqual(report["phcs"]["items"][0]["clock_name"]["status"], "error")
        self.assertIsNone(report["phcs"]["items"][0]["clock_name"]["value"])
        self.assertEqual(report["wireless"]["interfaces"]["visibility"], "observed")

    def test_wireless_driver_ids_phys_and_phc_are_observations_not_a_verdict(self):
        self.wireless_fixture()

        report = inventory.collect_inventory(sysfs_root=self.sysfs, runner=self.runner)

        interface = report["wireless"]["interfaces"]["items"][0]
        self.assertEqual(interface["name"], "wlan0")
        self.assertEqual(interface["phy"]["name"], "phy0")
        self.assertEqual(interface["device"]["driver"]["name"], "ath11k_pci")
        attributes = interface["device"]["attributes"]
        self.assertEqual(attributes["vendor"]["value"], "0x17cb")
        self.assertEqual(attributes["device"]["value"], "0x1103")
        self.assertEqual(attributes["revision"]["status"], "unavailable")
        self.assertEqual(report["wireless"]["phys"]["items"][0]["name"], "phy0")
        self.assertEqual(report["wireless"]["phys"]["items"][0]["index"]["value"], "0")
        phc = report["phcs"]["items"][0]
        self.assertEqual(phc["name"], "ptp3")
        self.assertEqual(phc["clock_name"]["value"], "synthetic fixture clock")
        self.assertEqual(report["running_kernel"]["release"], platform.release())
        self.assertEqual(report["capability_assessment"]["status"], "unknown")
        self.assertEqual(report["kernel_source"]["status"], "not_requested")
        self.assertEqual(
            [call.args[0] for call in self.execute.call_args_list],
            [["/fixture/bin/ethtool", "-i", "wlan0"],
             ["/fixture/bin/ethtool", "-T", "wlan0"], ["/fixture/bin/iw", "phy"]],
        )

    def test_optional_kernel_source_reads_makefile_and_git_identity_without_running_make(self):
        source = self.root / "kernel source"
        source.mkdir()
        (source / "Makefile").write_text(
            "VERSION = 7\nPATCHLEVEL = 2\nSUBLEVEL = 0\nEXTRAVERSION = -fixture\n"
            "NAME = Test kernel\nall:\n\tthis-must-not-run\n"
        )

        def execute(argv, **kwargs):
            output = ""
            if argv[-1] == "--show-toplevel":
                output = str(source) + "\n"
            elif argv[-1] == "HEAD":
                output = "0123456789abcdef0123456789abcdef01234567\n"
            return subprocess.CompletedProcess(argv, 0, output, "")

        self.execute.side_effect = execute
        report = inventory.collect_inventory(
            sysfs_root=self.sysfs, runner=self.runner, kernel_source=source
        )

        identity = report["kernel_source"]
        self.assertEqual(identity["status"], "requested")
        self.assertEqual(identity["makefile"]["fields"]["NAME"], "Test kernel")
        self.assertEqual(identity["makefile"]["reported_release"], "7.2.0-fixture")
        self.assertEqual(identity["git"]["revision"]["stdout"],
                         "0123456789abcdef0123456789abcdef01234567\n")
        self.assertEqual(identity["git"]["top_level"]["stdout"], str(source) + "\n")
        self.assertEqual(report["tools"]["git"]["availability"], "available")
        self.assertEqual(
            [call.args[0] for call in self.execute.call_args_list],
            [["/fixture/bin/iw", "phy"],
             ["/fixture/bin/git", "-C", str(source), "rev-parse", "--show-toplevel"],
             ["/fixture/bin/git", "-C", str(source), "rev-parse", "--verify", "HEAD"]],
        )

    def test_empty_makefile_extraversion_does_not_consume_the_next_line(self):
        (self.root / "Makefile").write_text(
            "VERSION = 7\nPATCHLEVEL = 2\nSUBLEVEL = 0\nEXTRAVERSION =\nNAME = Fixture\n"
        )

        report = inventory.collect_inventory(
            sysfs_root=self.sysfs, runner=self.runner, kernel_source=self.root
        )

        self.assertEqual(report["kernel_source"]["makefile"]["reported_release"], "7.2.0")
        self.assertEqual(report["kernel_source"]["makefile"]["fields"]["NAME"], "Fixture")

    def test_missing_or_nonliteral_source_identity_stays_unknown(self):
        runner = inventory.CommandRunner(which=lambda name: None, execute=self.execute)
        for text in (None, "VERSION = $(shell must-not-run)\nPATCHLEVEL = 2\n"
                           "SUBLEVEL = 0\nEXTRAVERSION =\n"):
            with self.subTest(text=text):
                if text is not None:
                    (self.root / "Makefile").write_text(text)
                report = inventory.collect_inventory(
                    sysfs_root=self.sysfs, runner=runner, kernel_source=self.root
                )
                identity = report["kernel_source"]
                self.assertEqual(identity["makefile"]["release_status"], "unknown")
                self.assertIsNone(identity["makefile"]["reported_release"])
                self.assertEqual(identity["git"]["revision"]["status"], "unavailable")
        self.execute.assert_not_called()


class CommandRunnerTests(unittest.TestCase):
    def test_api_rejects_nonpositive_or_unbounded_timeouts(self):
        for timeout in (0, -1, float("nan"), float("inf")):
            with self.subTest(timeout=timeout):
                with self.assertRaises(ValueError):
                    inventory.CommandRunner(timeout=timeout)

    def test_git_identity_ignores_inherited_repository_and_trace_overrides(self):
        execute = Mock(return_value=subprocess.CompletedProcess([], 0, "hash\n", ""))
        runner = inventory.CommandRunner(which=lambda name: "/fixture/bin/" + name,
                                         execute=execute)
        with patch.dict(os.environ, {"GIT_DIR": "/wrong/repo", "GIT_TRACE": "/do-not-write"},
                        clear=True):
            runner.run(["git", "-C", "/source", "rev-parse", "--verify", "HEAD"])

        environment = execute.call_args.kwargs["env"]
        self.assertNotIn("GIT_DIR", environment)
        self.assertNotIn("GIT_TRACE", environment)
        self.assertEqual(environment["GIT_OPTIONAL_LOCKS"], "0")

    def test_exec_error_is_not_a_missing_tool_or_exit_code(self):
        runner = inventory.CommandRunner(
            which=lambda name: "/fixture/bin/" + name,
            execute=Mock(side_effect=PermissionError("execution denied")),
        )

        result = runner.run(["iw", "phy"])

        self.assertEqual(result["availability"], "available")
        self.assertEqual(result["status"], "error")
        self.assertIsNone(result["exit_status"])
        self.assertIn("execution denied", result["error"])

    def test_timeout_keeps_partial_output_without_inventing_an_exit_status(self):
        execute = Mock(side_effect=subprocess.TimeoutExpired(
            ["iw", "phy"], 0.1, output=b"partial\xff", stderr=b"busy\n"
        ))
        runner = inventory.CommandRunner(
            timeout=0.1, which=lambda name: "/fixture/bin/" + name, execute=execute
        )

        result = runner.run(["iw", "phy"])

        self.assertEqual(result["availability"], "available")
        self.assertEqual(result["status"], "timeout")
        self.assertIsNone(result["exit_status"])
        self.assertEqual(result["stdout"], "partial\ufffd")
        self.assertEqual(result["stderr"], "busy\n")
        self.assertEqual(execute.call_args.kwargs["timeout"], 0.1)
        self.assertNotIn("shell", execute.call_args.kwargs)

    def test_nonzero_exit_keeps_stdout_stderr_and_exit_status_separate(self):
        runner = inventory.CommandRunner(which=lambda name: sys.executable)

        result = runner.run([
            "python3", "-c",
            "import sys; print('observation'); print('unsupported', file=sys.stderr); sys.exit(95)",
        ])

        self.assertEqual(result["availability"], "available")
        self.assertEqual(result["status"], "failed")
        self.assertEqual(result["exit_status"], 95)
        self.assertEqual(result["stdout"], "observation\n")
        self.assertEqual(result["stderr"], "unsupported\n")
        self.assertIsNone(result["error"])

    def test_missing_tool_is_distinct_from_command_failure(self):
        execute = Mock()
        runner = inventory.CommandRunner(which=lambda name: None, execute=execute)

        result = runner.run(["ethtool", "-T", "wlan0"])

        self.assertEqual(result["availability"], "unavailable")
        self.assertEqual(result["status"], "unavailable")
        self.assertIsNone(result["exit_status"])
        self.assertEqual(result["stdout"], "")
        self.assertEqual(result["stderr"], "")
        self.assertIn("PATH", result["error"])
        execute.assert_not_called()


class CliTests(unittest.TestCase):
    def test_cli_documents_optional_source_and_rejects_unbounded_timeouts(self):
        script = Path(__file__).resolve().parents[1] / "inventory.py"
        help_result = subprocess.run([sys.executable, "-B", str(script), "--help"],
                                     capture_output=True, text=True, timeout=5)
        self.assertEqual(help_result.returncode, 0)
        self.assertIn("--kernel-source", help_result.stdout)
        for value in ("0", "-1", "nan", "inf"):
            with self.subTest(value=value):
                result = subprocess.run(
                    [sys.executable, "-B", str(script), "--timeout", value],
                    capture_output=True, text=True, timeout=5,
                )
                self.assertEqual(result.returncode, 2)
                self.assertEqual(result.stdout, "")
                self.assertIn("positive finite", result.stderr)


if __name__ == "__main__":
    unittest.main()
