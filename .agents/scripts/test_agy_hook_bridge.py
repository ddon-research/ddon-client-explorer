"""Unit tests for agy_hook_bridge.py and agy_telemetry.py guards and relaxations."""

from __future__ import annotations

import importlib.util
import io
import json
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

SCRIPTS_DIR = Path(__file__).resolve().parent


def _load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


bridge = _load_module("agy_hook_bridge", SCRIPTS_DIR / "agy_hook_bridge.py")
telemetry = _load_module("agy_telemetry", SCRIPTS_DIR / "agy_telemetry.py")


def _call_handler(handler, payload: dict) -> dict:
    buf = io.StringIO()
    with redirect_stdout(buf):
        handler(payload)
    raw = buf.getvalue().strip()
    return json.loads(raw) if raw else {}


def _cmd_payload(cmd: str, cwd: str | None = None) -> dict:
    data: dict = {"toolCall": {"args": {"CommandLine": cmd}}}
    if cwd:
        data["cwd"] = cwd
    return data


class TelemetryRegexTests(unittest.TestCase):
    def test_bare_spec_re_matches_024_through_099(self) -> None:
        for code in ("024", "037", "049", "050", "051", "099"):
            m = telemetry.BARE_SPEC_RE.search(f"review {code} wave")
            self.assertIsNotNone(m, f"expected match for {code}")
            assert m is not None
            self.assertEqual(m.group(1), code)

    def test_bare_spec_re_rejects_out_of_range_and_hex(self) -> None:
        for sample in ("spec 019 done", "spec 023 done", "0x050", "0X050", "1234", "0501"):
            self.assertIsNone(telemetry.BARE_SPEC_RE.search(sample), sample)


class ValidRolesTests(unittest.TestCase):
    def test_unused_ida_duplicates_removed(self) -> None:
        for removed in (
            "ddon-editor-ida",
            "ddon-implementer-ida",
            "ddon-planner-ida",
            "ddon-reviewer-ida",
        ):
            self.assertNotIn(removed, bridge.VALID_ROLES)

    def test_kept_roles_present(self) -> None:
        for kept in (
            "ddon-implementer",
            "ddon-researcher",
            "ddon-researcher-ida",
            "ddon-planner",
            "ddon-reviewer",
            "ddon-editor",
            "browser",
            "image-generator",
        ):
            self.assertIn(kept, bridge.VALID_ROLES)


class EfficiencyCommandTests(unittest.TestCase):
    def test_single_file_rg_allowed_without_max_count(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            f = Path(tmp) / "sample.rs"
            f.write_text("fn main() {}\n", encoding="utf-8")
            for cmd in (
                f'rg -n "main" "{f}"',
                f'rg -n "foo|bar" "{f}"',
                f'rg -e=main "{f}"',
                f'rg -emain "{f}"',
            ):
                out = _call_handler(bridge.handle_pre_efficiency_command, _cmd_payload(cmd))
                self.assertEqual(out.get("decision"), "allow", cmd)

    def test_chained_unbounded_rg_and_uppercase_fd_denied(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            f = Path(tmp) / "sample.rs"
            f.write_text("fn main() {}\n", encoding="utf-8")
            for cmd in (
                f'rg -m 5 "main" "{tmp}" && rg "bar" "{tmp}"',
                f'fd -d 1 . "{tmp}"; fd . "{tmp}"',
                f'fd -D 1 . "{tmp}"',
            ):
                out = _call_handler(bridge.handle_pre_efficiency_command, _cmd_payload(cmd))
                self.assertEqual(out.get("decision"), "deny", cmd)

    def test_directory_rg_without_max_count_denied(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = _call_handler(
                bridge.handle_pre_efficiency_command,
                _cmd_payload(f'rg -n "main" "{tmp}"'),
            )
            self.assertEqual(out.get("decision"), "deny")

    def test_directory_rg_with_max_count_allowed(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = _call_handler(
                bridge.handle_pre_efficiency_command,
                _cmd_payload(f'rg -n -m 10 "main" "{tmp}"'),
            )
            self.assertEqual(out.get("decision"), "allow")

    def test_fd_depth_1_and_max_results_allowed(self) -> None:
        for cmd in (
            "fd -d 1 . crates",
            "fd --max-depth 1 . crates",
            "fd --max-depth=1 . crates",
            "fd --max-results 50 . crates",
        ):
            out = _call_handler(bridge.handle_pre_efficiency_command, _cmd_payload(cmd))
            self.assertEqual(out.get("decision"), "allow", cmd)

    def test_unbounded_fd_denied(self) -> None:
        out = _call_handler(bridge.handle_pre_efficiency_command, _cmd_payload("fd . crates"))
        self.assertEqual(out.get("decision"), "deny")

    def test_unix_rm_f_denied_in_powershell(self) -> None:
        for cmd in (
            "rm -f target/foo.log",
            "rm -rf target/tmp",
            "rm -v -f target/foo.log",
            "rm --force target/foo.log",
            "rm --recursive target/tmp",
            "rm target/foo.log -f",
            'pwsh -c "rm -rf target/tmp"',
            'cmd /c "rm -rf target/tmp"',
            "echo ok; rm -f a.txt",
        ):
            out = _call_handler(bridge.handle_pre_efficiency_command, _cmd_payload(cmd))
            self.assertEqual(out.get("decision"), "deny", cmd)
            self.assertIn("Remove-Item", out.get("reason", ""))

    def test_remove_item_and_git_rm_allowed(self) -> None:
        for cmd in (
            "Remove-Item -Force -ErrorAction SilentlyContinue target/foo.log",
            "git rm -f obsolete.txt",
            'echo "a; rm -f b"',
            'git commit -S -m "fix: rm -f blocked"',
            'bash -c "rm -rf target/tmp"',
        ):
            out = _call_handler(bridge.handle_pre_efficiency_command, _cmd_payload(cmd))
            self.assertEqual(out.get("decision"), "allow", cmd)


class EfficiencyReadTests(unittest.TestCase):
    def test_tiny_log_allowed_whole(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "small.log"
            p.write_text("ok\n" * 10, encoding="utf-8")
            out = _call_handler(
                bridge.handle_pre_efficiency_read,
                {"toolCall": {"args": {"Path": str(p)}}},
            )
            self.assertEqual(out.get("decision"), "allow")

    def test_tiny_task_log_allowed_whole(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tasks_dir = Path(tmp) / ".system_generated" / "tasks"
            tasks_dir.mkdir(parents=True)
            p = tasks_dir / "task-1.log"
            p.write_text("done\n" * 5, encoding="utf-8")
            out = _call_handler(
                bridge.handle_pre_efficiency_read,
                {"toolCall": {"args": {"Path": str(p)}}},
            )
            self.assertEqual(out.get("decision"), "allow")

    def test_missing_task_log_not_denied(self) -> None:
        out = _call_handler(
            bridge.handle_pre_efficiency_read,
            {"toolCall": {"args": {"Path": "C:/nonexistent/.system_generated/tasks/task-999.log"}}},
        )
        self.assertEqual(out.get("decision"), "allow")

    def test_active_spec_codes_accepts_bare_numeric_entries(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            spec_dir = root / "specs" / "050-demo"
            spec_dir.mkdir(parents=True)
            active = root / ".specify" / "active-specs.json"
            active.parent.mkdir(parents=True)
            active.write_text('["050"]', encoding="utf-8")
            with mock.patch.object(bridge, "EXPLORER_ROOT", root):
                self.assertEqual(bridge._active_spec_codes(), ["050"])
                self.assertEqual(bridge._default_spec_code(), "050")
                spec, _ = bridge._infer_spec_and_pkg({})
                self.assertEqual(spec, "050")

    def test_spec_closed_status_variants_detected(self) -> None:
        for line in (
            "**Status**: Closed",
            "**Status:** Closed",
            "**Status**: **Closed**",
            "> Status: Closed",
            "Status: Closed",
        ):
            self.assertIsNotNone(bridge.SPEC_CLOSED_STATUS_RE.search(line), line)
        for line in ("**Status**: Active", "Status closed without colon"):
            self.assertIsNone(bridge.SPEC_CLOSED_STATUS_RE.search(line), line)

    def test_large_log_requires_window(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "big.log"
            p.write_text("x" * 25_000, encoding="utf-8")
            denied = _call_handler(
                bridge.handle_pre_efficiency_read,
                {"toolCall": {"args": {"Path": str(p)}}},
            )
            self.assertEqual(denied.get("decision"), "deny")
            allowed = _call_handler(
                bridge.handle_pre_efficiency_read,
                {"toolCall": {"args": {"Path": str(p), "StartLine": 1, "EndLine": 50}}},
            )
            self.assertEqual(allowed.get("decision"), "allow")


class SafetyGuardTests(unittest.TestCase):
    def test_git_commit_signing_and_coauthor_guards(self) -> None:
        for bad in (
            'git commit --no-verify -S -m "msg"',
            'git commit -S -m "msg\n\nCo-Authored-By: AI <ai@example.com>"',
            'git commit -m "unsigned"',
        ):
            out = _call_handler(bridge.handle_pre_run_command, _cmd_payload(bad))
            self.assertEqual(out.get("decision"), "deny", bad)

        good = _call_handler(
            bridge.handle_pre_run_command,
            _cmd_payload('git commit -S -m "chore: clean update"'),
        )
        self.assertEqual(good.get("decision"), "allow")

    def test_spec_closed_requires_retrospective(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            spec_dir = root / "specs" / "099-demo"
            spec_dir.mkdir(parents=True)
            spec_md = spec_dir / "spec.md"
            spec_md.write_text("**Status**: Active\n", encoding="utf-8")
            with mock.patch.object(bridge, "EXPLORER_ROOT", root):
                denied = _call_handler(
                    bridge.handle_pre_edit_write,
                    {
                        "toolCall": {
                            "args": {
                                "Path": str(spec_md),
                                "Target": "**Status**: Active",
                                "Replacement": "**Status**: Closed",
                            }
                        }
                    },
                )
                self.assertEqual(denied.get("decision"), "deny")

                retro = spec_dir / "research" / "retrospective.md"
                retro.parent.mkdir(parents=True)
                retro.write_text("# Retrospective\n", encoding="utf-8")
                allowed = _call_handler(
                    bridge.handle_pre_edit_write,
                    {
                        "toolCall": {
                            "args": {
                                "Path": str(spec_md),
                                "Target": "**Status**: Active",
                                "Replacement": "**Status**: Closed",
                            }
                        }
                    },
                )
                self.assertEqual(allowed.get("decision"), "allow")

    def test_cross_repo_access_denied(self) -> None:
        out = _call_handler(
            bridge.handle_pre_read,
            {"toolCall": {"args": {"Path": "C:/ddon-dwarf-reconstructor-rust/README.md"}}},
        )
        self.assertEqual(out.get("decision"), "deny")


if __name__ == "__main__":
    unittest.main()
