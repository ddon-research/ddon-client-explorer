"""Standalone Antigravity hooks.json guard, session tracker, and efficiency adapter for ddon-client-explorer."""

from __future__ import annotations

import json
import os
import re
import shlex
import shutil
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

EXPLORER_ROOT = Path("D:/ddon-client-explorer")
RECON_PREFIX = "c:/ddon-dwarf-reconstructor-rust"
ORCH_STATE_DIR = EXPLORER_ROOT / "target/orchestration"
AGY_SESSIONS_PATH = ORCH_STATE_DIR / "agy-sessions.json"
AGY_REMOTES_PATH = ORCH_STATE_DIR / "agy-remotes.json"
AUTONOMOUS_STATE_PATH = ORCH_STATE_DIR / "autonomous-037.json"
GENERIC_AUTONOMOUS_STATE_PATH = ORCH_STATE_DIR / "autonomous.json"

PKG_ID_RE = re.compile(r"\b([A-Z][A-Z0-9]{1,}(?:-[A-Z0-9]+)+)\b")
SPEC_DIR_RE = re.compile(r"^(\d{3})-(.+)$")
SPEC_CLOSED_STATUS_RE = re.compile(
    r"(?im)^\s*(?:>\s*)?(?:\*{2}status(?::\*{2}|\*{2}:)|status:)\s*\*{0,2}closed\b"
)
SPEC_RETRO_KEYWORDS = ("retrospective", "docs", "tests", "performance", "tools", "harness")

PROTECTED_COORDINATOR_FILES = (
    "/agents.md",
    "/claude.md",
    "/constitution.md",
)

PROTECTED_COORDINATOR_DIRS = (
    "/.claude/rules/",
    "/.claude/skills/",
    "/.agents/rules/",
    "/.agents/skills/",
)

SPEC_KIT_ALLOWED_ROOT_FILES = frozenset(
    {
        "spec.md",
        "plan.md",
        "tasks.md",
        "research.md",
        "data-model.md",
        "quickstart.md",
        "roadmap.md",
        "measured-evidence.md",
    }
)

SPEC_ROOT_MD_RE = re.compile(r"/specs/\d{3}-[^/]+/([^/]+\.md)$")

VALID_ROLES = frozenset(
    {
        "ddon-implementer",
        "ddon-researcher",
        "ddon-researcher-ida",
        "ddon-planner",
        "ddon-reviewer",
        "ddon-editor",
        "browser",
        "image-generator",
    }
)


def norm_path(p: str) -> str:
    return p.replace("\\", "/")


def _utc_now() -> str:
    return datetime.now(timezone.utc).astimezone().isoformat(timespec="seconds")


def emit(obj: dict) -> None:
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()


def deny(reason: str) -> None:
    emit({"decision": "deny", "reason": reason.strip() or "Blocked by hook."})


def allow(overwrite: dict | None = None) -> None:
    out: dict = {"decision": "allow"}
    if overwrite:
        out["overwrite"] = overwrite
    emit(out)


def is_worktree(cwd: str) -> bool:
    if not cwd:
        return False
    norm = norm_path(cwd).lower()
    if (
        "/.claude/worktrees/" in norm
        or "ddon-client-explorer-wt/" in norm
        or "/.gemini/worktrees/" in norm
    ):
        return True
    git_entry = Path(cwd) / ".git"
    if git_entry.is_file():
        try:
            content = git_entry.read_text(encoding="utf-8", errors="ignore")
            if "worktrees" in content.lower():
                return True
        except OSError:
            pass
    return False


def _targets_reconstructor(text: str) -> bool:
    low = norm_path(text).lower()
    return RECON_PREFIX in low


def _load_sessions() -> dict:
    try:
        if AGY_SESSIONS_PATH.exists():
            parsed = json.loads(AGY_SESSIONS_PATH.read_text(encoding="utf-8"))
            if isinstance(parsed, dict):
                return parsed
    except Exception:
        pass
    return {}


def _save_sessions(sessions: dict) -> None:
    AGY_SESSIONS_PATH.parent.mkdir(parents=True, exist_ok=True)
    tmp = AGY_SESSIONS_PATH.with_suffix(f".tmp.{os.getpid()}")
    tmp.write_text(json.dumps(sessions, indent=2), encoding="utf-8")
    os.replace(tmp, AGY_SESSIONS_PATH)


def _autonomous_state_path() -> Path:
    if GENERIC_AUTONOMOUS_STATE_PATH.exists():
        return GENERIC_AUTONOMOUS_STATE_PATH
    return AUTONOMOUS_STATE_PATH


def _load_autonomous_state() -> dict:
    try:
        path = _autonomous_state_path()
        if path.exists():
            obj = json.loads(path.read_text(encoding="utf-8"))
            if isinstance(obj, dict):
                return obj
    except Exception:
        pass
    return {}


def _hook_state_path(data: dict) -> Path:
    art = str(data.get("artifactDirectoryPath") or "").strip()
    if art:
        return Path(art) / "scratch" / ".hook_state.json"
    return ORCH_STATE_DIR / "agy-hook-state.json"


def _load_hook_state(path: Path) -> dict:
    try:
        if path.exists():
            obj = json.loads(path.read_text(encoding="utf-8"))
            if isinstance(obj, dict):
                return obj
    except Exception:
        pass
    return {}


def _save_hook_state(path: Path, state: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(f".tmp.{os.getpid()}")
    tmp.write_text(json.dumps(state, indent=2), encoding="utf-8")
    os.replace(tmp, path)


def _local_spec_codes() -> set[str]:
    codes: set[str] = set()
    specs_dir = EXPLORER_ROOT / "specs"
    if specs_dir.exists():
        for entry in specs_dir.iterdir():
            if entry.is_dir():
                m = SPEC_DIR_RE.match(entry.name)
                if m:
                    codes.add(m.group(1))
    return codes


def _default_spec_code() -> str:
    active = _active_spec_codes()
    if active:
        return active[0]
    codes = _local_spec_codes()
    return max(codes) if codes else "000"


def _active_spec_codes() -> list[str]:
    active_file = EXPLORER_ROOT / ".specify" / "active-specs.json"
    if not active_file.is_file():
        return []
    try:
        raw = json.loads(active_file.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return []
    if not isinstance(raw, list):
        return []
    out: list[str] = []
    for item in raw:
        name = str(item or "").strip().rstrip("/").split("/")[-1]
        if re.fullmatch(r"\d{3}", name):
            out.append(name)
            continue
        m = SPEC_DIR_RE.match(name)
        if m:
            out.append(m.group(1))
    return out


def _infer_spec_and_pkg(data: dict, role: str = "", prompt: str = "") -> tuple[str, str | None]:
    hay = f"{role}\n{prompt[:600]}\n{data.get('cwd', '')}"
    codes = sorted(_local_spec_codes())
    active = [c for c in _active_spec_codes() if c in codes]
    spec = active[0] if active else (codes[-1] if codes else "000")
    m_path = re.search(r"specs[/\\](\d{3})-", hay)
    if m_path and m_path.group(1) in codes:
        spec = m_path.group(1)
    else:
        for code in reversed(codes):
            if re.search(rf"\b{re.escape(code)}\b", hay):
                spec = code
                break
    m_pkg = PKG_ID_RE.search(role or "") or PKG_ID_RE.search(prompt[:300] or "")
    pkg_id = m_pkg.group(1) if m_pkg else None
    return spec, pkg_id


def _attach_pending_metadata(
    sessions: dict, conv_id: str, entry: dict, data: dict, now_epoch: float
) -> None:
    if conv_id.startswith("pending:") or entry.get("pkg_id"):
        return
    probe_text = str(data.get("lastUserInput") or "")
    if entry.get("transcriptPath"):
        try:
            tp = Path(entry["transcriptPath"])
            if tp.exists():
                with tp.open(encoding="utf-8", errors="ignore") as f:
                    extracted: list[str] = []
                    for _ in range(12):
                        raw_line = f.readline()
                        if not raw_line:
                            break
                        try:
                            step = json.loads(raw_line)
                        except ValueError:
                            extracted.append(raw_line)
                            continue
                        if not isinstance(step, dict) or step.get("source") == "SYSTEM_SDK":
                            continue
                        if step.get("type") in ("USER_INPUT", "SYSTEM_MESSAGE") or step.get("source") in ("USER", "SYSTEM"):
                            content = str(step.get("content") or step.get("userInput") or "")
                            if content:
                                extracted.append(content)
                    if extracted:
                        probe_text = f"{probe_text}\n" + "\n".join(extracted)
        except OSError:
            pass
    probe_norm = " ".join(probe_text.split())
    pending_cands = [
        (k, v)
        for k, v in sessions.items()
        if isinstance(k, str)
        and k.startswith("pending:")
        and isinstance(v, dict)
        and isinstance(v.get("_created_epoch"), (int, float))
        and (now_epoch - float(v["_created_epoch"])) <= 120.0
    ]
    matched_key = None
    for k, v in pending_cands:
        pprobe = str(v.get("prompt_probe") or "")
        if len(pprobe) >= 24 and (pprobe in probe_norm or json.dumps(pprobe)[1:-1] in probe_text):
            matched_key = k
            break
    if not matched_key:
        for k, v in pending_cands:
            pid = str(v.get("pkg_id") or "")
            if pid and pid in probe_text:
                matched_key = k
                break
    if (
        not matched_key
        and len(pending_cands) == 1
        and (now_epoch - float(pending_cands[0][1]["_created_epoch"])) <= 30.0
    ):
        matched_key = pending_cands[0][0]
    if matched_key:
        pv = sessions.pop(matched_key)
        for fld in ("role", "title", "spec", "pkg_id", "model", "parentConversationId"):
            if pv.get(fld):
                entry[fld] = pv[fld]


def _reconcile_remotes() -> None:
    try:
        if not AGY_REMOTES_PATH.exists():
            return
        remotes = json.loads(AGY_REMOTES_PATH.read_text(encoding="utf-8"))
        if not isinstance(remotes, dict) or not remotes:
            return
        auto = _load_autonomous_state()
        workstreams = auto.get("workstreams") if isinstance(auto.get("workstreams"), dict) else {}
        done_pkgs = {
            str(ws.get("package"))
            for ws in workstreams.values()
            if isinstance(ws, dict)
            and ws.get("package")
            and str(ws.get("status") or "").lower() in ("done", "merged", "completed", "killed", "cancelled")
        }
        pruned = {k: v for k, v in remotes.items() if k not in done_pkgs}
        if len(pruned) != len(remotes):
            tmp = AGY_REMOTES_PATH.with_suffix(f".tmp.{os.getpid()}")
            tmp.write_text(json.dumps(pruned, indent=2), encoding="utf-8")
            os.replace(tmp, AGY_REMOTES_PATH)
    except Exception:
        pass


def record_session_event(event_kind: str, data: dict) -> None:
    try:
        conv_id = str(data.get("conversationId") or "").strip()
        if not conv_id:
            return
        now_iso = _utc_now()
        now_epoch = time.time()
        sessions = _load_sessions()

        if event_kind == "heartbeat":
            entry = sessions.get(conv_id)
            if isinstance(entry, dict):
                _attach_pending_metadata(sessions, conv_id, entry, data, now_epoch)
                last_ts = float(entry.get("_heartbeat_epoch") or 0.0)
                if entry.get("status") == "working" and (now_epoch - last_ts) < 15.0:
                    return
                entry["seen_at"] = now_iso
                entry["status"] = "working"
                entry["_heartbeat_epoch"] = now_epoch
                _save_sessions(sessions)
                return

        entry = sessions.get(conv_id)
        if not isinstance(entry, dict):
            spec, _ = _infer_spec_and_pkg(data)
            entry = {
                "conversationId": conv_id,
                "host": "local",
                "started_at": now_iso,
                "spec": spec or _default_spec_code(),
            }
            sessions[conv_id] = entry

        if data.get("cwd"):
            entry["cwd"] = norm_path(str(data["cwd"]))
        if data.get("transcriptPath"):
            entry["transcriptPath"] = norm_path(str(data["transcriptPath"]))
        entry["seen_at"] = now_iso
        entry["_heartbeat_epoch"] = now_epoch

        stale_pending = [
            k
            for k, v in list(sessions.items())
            if isinstance(k, str)
            and k.startswith("pending:")
            and isinstance(v, dict)
            and (
                not isinstance(v.get("_created_epoch"), (int, float))
                or (now_epoch - float(v["_created_epoch"])) > 120.0
            )
        ]
        for k in stale_pending:
            sessions.pop(k, None)

        if event_kind == "session-start":
            entry["status"] = "working"
            _attach_pending_metadata(sessions, conv_id, entry, data, now_epoch)
        elif event_kind == "stop":
            entry["status"] = "working" if data.get("fullyIdle") is False else "idle"
            own_pkg = entry.get("pkg_id")
            if own_pkg:
                for k, v in list(sessions.items()):
                    if isinstance(k, str) and k.startswith("pending:") and isinstance(v, dict) and v.get("pkg_id") == own_pkg:
                        sessions.pop(k, None)
        elif event_kind == "invoke-subagent":
            entry["status"] = "working"
            args = (data.get("toolCall") or {}).get("args") or {}
            role = str(args.get("Role") or "")
            type_name = str(args.get("TypeName") or "")
            prompt = str(args.get("Prompt") or "")
            spec, pkg_id = _infer_spec_and_pkg(data, role, prompt)
            spawned_key = f"pending:{conv_id}:{pkg_id or role or type_name}"
            sessions[spawned_key] = {
                "conversationId": spawned_key,
                "parentConversationId": conv_id,
                "host": "local",
                "cwd": norm_path(str(data.get("cwd") or "")),
                "role": type_name,
                "title": role or type_name,
                "spec": spec or entry.get("spec") or _default_spec_code(),
                "pkg_id": pkg_id,
                "prompt_probe": " ".join(prompt.split())[:120],
                "model": args.get("Model") or "inherit",
                "started_at": now_iso,
                "seen_at": now_iso,
                "_created_epoch": now_epoch,
                "status": "working",
            }
        else:
            entry["status"] = "working"

        _save_sessions(sessions)
    except Exception:
        pass


def _strip_embedded_scripts(cmd: str) -> str:
    cleaned = re.sub(r"@'\r?\n.*?\r?\n'@", " '' ", cmd, flags=re.DOTALL)
    cleaned = re.sub(r'@"\r?\n.*?\r?\n"@', ' "" ', cleaned, flags=re.DOTALL)
    cleaned = re.sub(
        r"<<-?\s*['\"]?([A-Za-z_][A-Za-z0-9_]*)['\"]?\r?\n.*?\r?\n\1(?:\r?\n|$)",
        " ",
        cleaned,
        flags=re.DOTALL,
    )
    cleaned = re.sub(r'\bpython(?:3)?\b[^\n]*?\s-c\s+"(?:\\.|[^"\\])*"', "python -c ...", cleaned, flags=re.DOTALL)
    cleaned = re.sub(r"\bpython(?:3)?\b[^\n]*?\s-c\s+'[^']*'", "python -c ...", cleaned, flags=re.DOTALL)
    return cleaned


def _disk_free_gb(drive: str) -> float | None:
    override = os.environ.get("AGY_TEST_DISK_FREE_GB", "").strip()
    if override:
        want = drive.rstrip("\\/:").upper()
        for part in override.split(","):
            if "=" in part:
                k, v = part.split("=", 1)
                if k.strip().rstrip("\\/:").upper() == want:
                    try:
                        return float(v.strip())
                    except ValueError:
                        return None
    try:
        return shutil.disk_usage(drive).free / (1024**3)
    except OSError:
        return None


def _check_ida_path(path: str) -> str | None:
    norm = norm_path(path.strip()).lower()
    if not norm:
        return "IDA open_database path is empty."
    if ".." in Path(norm).parts:
        return f"Blocked IDA open_database with parent traversal: {path}"
    allowed_root = "d:/ddon-client-explorer/target/ida/"
    if not norm.startswith(allowed_root):
        return (
            f"Blocked IDA open_database on '{path}'. Use bash D:/ddon-client-explorer/.agents/tools/ida/private_copy.sh <name> "
            "and open only D:/ddon-client-explorer/target/ida/<name>/<db>.i64."
        )
    rel_parts = [p for p in norm[len(allowed_root) :].split("/") if p]
    if len(rel_parts) != 2 or not rel_parts[1].endswith((".i64", ".idb")):
        return (
            f"Blocked IDA open_database on '{path}'. Open only D:/ddon-client-explorer/target/ida/<name>/<db>.i64."
        )
    return None


def handle_pre_ida_deny(_data: dict) -> None:
    deny("IDA database is read-only (user GUI session protection).")


def handle_pre_ida_open(data: dict) -> None:
    args = (data.get("toolCall") or {}).get("args") or {}
    path = str(args.get("path") or args.get("Path") or "")
    err = _check_ida_path(path)
    if err:
        deny(err)
    else:
        allow()


def handle_pre_call_mcp_tool(data: dict) -> None:
    args = (data.get("toolCall") or {}).get("args") or {}
    server = str(args.get("ServerName") or args.get("serverName") or "").lower()
    tool = str(args.get("ToolName") or args.get("toolName") or "").lower()
    raw_tool_args = args.get("Arguments") or args.get("arguments") or {}
    if isinstance(raw_tool_args, str):
        try:
            tool_args = json.loads(raw_tool_args)
        except json.JSONDecodeError:
            tool_args = {}
    elif isinstance(raw_tool_args, dict):
        tool_args = raw_tool_args
    else:
        tool_args = {}

    if "ida" in server or tool in ("save_database", "close_database", "open_database"):
        if tool in ("save_database", "close_database"):
            deny("IDA database is read-only (user GUI session protection).")
            return
        if tool == "open_database":
            path = str(tool_args.get("path") or tool_args.get("Path") or "")
            err = _check_ida_path(path)
            if err:
                deny(err)
                return
    allow()
    record_session_event("heartbeat", data)


_PIPE_BOUND_RE = re.compile(
    r"(?:2>&1\s*\|\s*Select-Object\b"
    r"|\|\s*(?:Select-Object\b[^\n;|&]*-(?:First|Last|SkipLast|Index)\b|(?:head|tail|wc)\b|Measure-Object\b))"
    r"|(?:^|\s)[*12]?>+?\s*[^\s|&;]+",
    re.IGNORECASE,
)

_BUILD_OR_WT_RE = re.compile(
    r"(?:\b(?:cargo|rustc)(?:\.exe)?\b|\bgit(?:\.exe)?\b[^\n;|&]*\bworktree\s+add\b)",
    re.IGNORECASE,
)
_CLEANUP_CMD_RE = re.compile(
    r"(?:\b(?:Remove-Item|rm|del|rmdir)\b|\bgit(?:\.exe)?\b[^\n;|&]*\bworktree\s+(?:remove|prune)\b|\bcargo(?:\.exe)?\b[^\n;|&]*\bclean\b)",
    re.IGNORECASE,
)


def _split_shell_segments(text: str) -> list[str]:
    segments: list[str] = []
    buf: list[str] = []
    quote: str | None = None
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if quote:
            buf.append(ch)
            if ch == "\\" and quote == '"' and i + 1 < n:
                i += 1
                buf.append(text[i])
            elif ch == quote:
                quote = None
            i += 1
            continue
        if ch in ("'", '"'):
            quote = ch
            buf.append(ch)
            i += 1
            continue
        if text.startswith("&&", i) or text.startswith("||", i):
            segments.append("".join(buf))
            buf.clear()
            i += 2
            continue
        if ch in ";|\n":
            segments.append("".join(buf))
            buf.clear()
            i += 1
            continue
        buf.append(ch)
        i += 1
    if buf:
        segments.append("".join(buf))
    return [s.strip() for s in segments if s.strip()]


def _git_commit_args(segment: str) -> list[str] | None:
    try:
        tokens = shlex.split(segment, posix=True)
    except ValueError:
        tokens = segment.split()
    idx = 0
    while idx < len(tokens) and "=" in tokens[idx] and not tokens[idx].startswith("-"):
        idx += 1
    if idx >= len(tokens):
        return None
    exe = Path(norm_path(tokens[idx])).name.lower()
    if exe not in ("git", "git.exe"):
        return None
    idx += 1
    git_value_opts = {"-C", "-c", "--git-dir", "--work-tree", "--namespace", "--super-prefix", "--exec-path"}
    while idx < len(tokens):
        tok = tokens[idx]
        if tok in git_value_opts:
            idx += 2
            continue
        if tok.startswith("-"):
            idx += 1
            continue
        if tok == "commit":
            return tokens[idx + 1 :]
        return None
    return None


def _check_git_commit(surface: str, cwd: str, cmd: str) -> str | None:
    commit_value_opts = {
        "-m",
        "--message",
        "-F",
        "--file",
        "-C",
        "--reuse-message",
        "-c",
        "--reedit-message",
        "--fixup",
        "--squash",
        "--author",
        "--date",
        "-t",
        "--template",
        "--trailer",
        "--pathspec-from-file",
        "-S",
        "--gpg-sign",
    }
    saw_commit = False
    for seg in _split_shell_segments(surface):
        args = _git_commit_args(seg)
        if args is None:
            continue
        saw_commit = True
        has_gpg_sign = False
        i = 0
        while i < len(args):
            tok = args[i]
            if tok == "--":
                break
            if tok == "--no-verify" or (tok.startswith("-") and not tok.startswith("--") and "n" in tok[1:]):
                return "Blocked `git commit --no-verify`."
            if (
                tok == "--gpg-sign"
                or tok.startswith("--gpg-sign=")
                or (tok.startswith("-") and not tok.startswith("--") and "S" in tok[1:])
            ):
                has_gpg_sign = True
            if tok in commit_value_opts:
                # `-S` only takes an optional attached keyid (`-S<keyid>`), not a separate token.
                if tok in ("-S", "--gpg-sign"):
                    i += 1
                else:
                    i += 2
                continue
            i += 1
        if "co-authored-by:" in seg.lower():
            return "Blocked `Co-Authored-By:` trailer in git commit (use user's signed identity only)."
        if not has_gpg_sign:
            return "Blocked unsigned commit: include `-S` on `git commit`."
    if saw_commit and is_worktree(cwd):
        cur = norm_path(cmd)
        if re.search(r"\b(?:main|origin/main)\b", cur) and re.search(
            r"\bgit(?:\.exe)?\b[^\n;|&]*\bcheckout\s+main\b", cur
        ):
            return "Implementer worktrees commit on their package branch, never directly on main."
    return None


def handle_pre_run_command(data: dict) -> None:
    args = (data.get("toolCall") or {}).get("args") or {}
    cmd = str(args.get("CommandLine") or "")
    cwd = str(data.get("cwd") or "")
    surface = _strip_embedded_scripts(cmd)

    if _targets_reconstructor(cwd) or _targets_reconstructor(cmd):
        deny(
            "Blocked command referencing C:/ddon-dwarf-reconstructor-rust: "
            "ddon-client-explorer now runs isolated from its own repository."
        )
        return

    if re.search(r"\bgit(?:\.exe)?\b[^\n;|&]*\bpush\b[^\n;|&]*(?:--force|-f\b|--delete\b|:)", surface):
        deny("Blocked destructive or forced git push.")
        return

    commit_err = _check_git_commit(surface, cwd, cmd)
    if commit_err:
        deny(commit_err)
        return

    if re.search(r"\brm\s+-[A-Za-z]*r[A-Za-z]*f[A-Za-z]*\s+(?:/|~|\$|\*|\.\.)", surface):
        deny("Blocked dangerous recursive delete.")
        return

    allow()
    record_session_event("heartbeat", data)


def _incoming_text(tool_name: str, args: dict) -> str:
    if tool_name == "write_file":
        return str(args.get("Content") or "")
    parts = [str(args.get("Replacement") or "")]
    for item in args.get("Edits") or []:
        if isinstance(item, dict):
            parts.append(str(item.get("Replacement") or ""))
    return "\n".join(parts)


def _check_spec_root_md(path: str, cwd: str, filename: str, tool_name: str, args: dict) -> str | None:
    if filename not in SPEC_KIT_ALLOWED_ROOT_FILES:
        return (
            f"Spec Kit standard: '{filename}' is not a valid spec root file under specs/NNN-*/. "
            "Use standard Spec Kit root files (spec.md, plan.md, tasks.md, research.md, data-model.md, quickstart.md, roadmap.md) "
            "or place notes under research/, contracts/, or checklists/."
        )
    incoming = _incoming_text(tool_name, args)
    if tool_name == "write_file":
        if filename == "spec.md":
            required = ("## User Scenarios & Testing", "## Requirements", "## Success Criteria")
            missing = [h for h in required if h not in incoming]
            if missing:
                return (
                    "Spec Kit standard: spec.md is missing mandatory section(s): "
                    + ", ".join(missing)
                    + ". Follow .specify/templates/spec-template.md."
                )
        elif filename == "plan.md":
            required = (
                "## Summary",
                "## Technical Context",
                "## Constitution Check",
                "## Project Structure",
            )
            missing = [h for h in required if h not in incoming]
            if missing:
                return (
                    "Spec Kit standard: plan.md is missing mandatory section(s): "
                    + ", ".join(missing)
                    + ". Follow .specify/templates/plan-template.md."
                )
        elif filename == "tasks.md":
            low = incoming.lower()
            missing_kw = [kw for kw in SPEC_RETRO_KEYWORDS if kw not in low]
            if "## Backlog" not in incoming or missing_kw:
                missing_parts = (["## Backlog"] if "## Backlog" not in incoming else []) + missing_kw
                return (
                    "Spec Kit standard: tasks.md is missing mandatory backlog/end-of-spec revalidation item(s): "
                    + ", ".join(missing_parts)
                    + ". Every spec must include a final retrospective and docs/tests/performance/tools/harness revalidation task."
                )
    if filename == "spec.md" and SPEC_CLOSED_STATUS_RE.search(incoming):
        spec_path = Path(path)
        if not spec_path.is_absolute() and cwd:
            spec_path = Path(cwd) / spec_path
        retro_path = spec_path.parent / "research" / "retrospective.md"
        if not retro_path.is_file():
            return (
                f"Spec close blocked: write {retro_path.as_posix()} and complete the end-of-spec "
                "docs/tests/performance/tools/harness revalidation & improvement pass before closing spec.md."
            )
    return None


def handle_pre_edit_write(data: dict) -> None:
    tool_call = data.get("toolCall") or {}
    tool_name = str(tool_call.get("name") or "")
    args = tool_call.get("args") or {}
    path = str(args.get("Path") or "")
    cwd = str(data.get("cwd") or "")
    norm = norm_path(path).lower()

    if _targets_reconstructor(norm):
        deny(
            "Blocked edit/write to C:/ddon-dwarf-reconstructor-rust: "
            "ddon-client-explorer is isolated and must not modify the reconstructor repository."
        )
        return

    if is_worktree(cwd):
        check_target = norm if "/" in norm else "/" + norm
        for suffix in PROTECTED_COORDINATOR_FILES:
            if check_target.endswith(suffix) or check_target == suffix.lstrip("/"):
                deny(f"{suffix.lstrip('/')} belongs to the coordinator.")
                return
        for d in PROTECTED_COORDINATOR_DIRS:
            if d in check_target:
                deny(f"{d} belongs to the coordinator.")
                return

    spec_match = SPEC_ROOT_MD_RE.search(norm)
    if spec_match:
        err = _check_spec_root_md(path, cwd, spec_match.group(1), tool_name, args)
        if err:
            deny(err)
            return

    allow()
    record_session_event("heartbeat", data)


def handle_pre_read(data: dict) -> None:
    args = (data.get("toolCall") or {}).get("args") or {}
    path = str(args.get("Path") or "")
    cwd = str(data.get("cwd") or "")
    norm = norm_path(path).lower()
    if _targets_reconstructor(norm):
        deny(
            "Blocked read of C:/ddon-dwarf-reconstructor-rust: "
            "ddon-client-explorer is isolated and must not access the reconstructor repository."
        )
        return
    if is_worktree(cwd) and norm.endswith("/tasks.md"):
        start_line = args.get("StartLine")
        end_line = args.get("EndLine")
        if not isinstance(start_line, int) or not isinstance(end_line, int) or (end_line - start_line + 1) > 250:
            deny("Blocked whole read of large tasks.md from worktree; read bounded <= 250-line slices or use `rg -m`.")
            return
    allow()
    record_session_event("heartbeat", data)


def handle_pre_invoke_subagent(data: dict) -> None:
    args = (data.get("toolCall") or {}).get("args") or {}
    type_name = str(args.get("TypeName") or "").strip()
    role = str(args.get("Role") or "").strip()
    if type_name not in VALID_ROLES:
        deny(
            f"Blocked subagent type '{type_name}'. Use a project role ({', '.join(sorted(VALID_ROLES))})."
        )
        return
    if type_name.startswith("ddon-") and not PKG_ID_RE.search(role):
        deny(
            f"Subagent Role '{role}' must name a package/task ID (e.g. 'implementer · {_default_spec_code()} MY-PKG-1: ...')."
        )
        return
    c_free = _disk_free_gb("C:\\")
    if c_free is not None and c_free < 30.0:
        deny(
            f"Blocked subagent spawn: low disk space on C: ({c_free:.1f} GB free < 30.0 GB). "
            "Delete stale C:\\ddon-client-explorer-wt\\target-*, llvm-cov-target, and merged worktrees first."
        )
        return
    allow()
    record_session_event("invoke-subagent", data)


def handle_session_start(data: dict) -> None:
    record_session_event("session-start", data)
    emit({})


def handle_pre_manage_subagents(data: dict) -> None:
    try:
        conv_id = str(data.get("conversationId") or "").strip()
        args = (data.get("toolCall") or {}).get("args") or {}
        action = str(args.get("Action") or "").strip()
        sessions = _load_sessions()
        changed = False
        now_iso = _utc_now()
        if action == "kill":
            raw_ids = args.get("ConversationIds") or []
            kill_ids = {str(cid).strip() for cid in raw_ids if str(cid).strip()}
            killed_pkgs: set[str] = set()
            for kid in kill_ids:
                s = sessions.get(kid)
                if isinstance(s, dict):
                    if s.get("pkg_id"):
                        killed_pkgs.add(str(s["pkg_id"]))
                    s["status"] = "killed"
                    s["seen_at"] = now_iso
                    changed = True
            for k in list(sessions.keys()):
                if isinstance(k, str) and k.startswith("pending:") and isinstance(sessions[k], dict):
                    if sessions[k].get("pkg_id") in killed_pkgs:
                        sessions.pop(k, None)
                        changed = True
        elif action == "kill_all":
            auto = _load_autonomous_state()
            coord_id = str(auto.get("coordinator_id") or "").strip()
            for cid, s in list(sessions.items()):
                if not isinstance(s, dict):
                    continue
                if isinstance(cid, str) and cid.startswith(f"pending:{conv_id}:"):
                    sessions.pop(cid, None)
                    changed = True
                elif cid != conv_id and cid != coord_id and (
                    s.get("parentConversationId") == conv_id or s.get("status") in ("working", "running")
                ):
                    s["status"] = "killed"
                    s["seen_at"] = now_iso
                    changed = True
        if changed:
            _save_sessions(sessions)
    except Exception:
        pass
    _reconcile_remotes()
    allow()


def handle_stop(data: dict) -> None:
    if data.get("continuationActive"):
        emit({})
        return
    record_session_event("stop", data)
    _reconcile_remotes()

    try:
        auto = _load_autonomous_state()
        conv_id = str(data.get("conversationId") or "").strip()
        coord_id = str(auto.get("coordinator_id") or "").strip()
        workstreams = auto.get("workstreams") if isinstance(auto.get("workstreams"), dict) else {}
        unfinished = [
            k for k, v in workstreams.items() if isinstance(v, dict) and v.get("status") != "done"
        ]
        exec_num = int(data.get("executionNum") or 0)
        if (
            auto.get("enabled") is True
            and (not coord_id or conv_id == coord_id)
            and unfinished
            and data.get("fullyIdle") is True
            and data.get("terminationReason") == "NO_TOOL_CALL"
            and exec_num < 3
        ):
            state_path = _hook_state_path(data)
            state = _load_hook_state(state_path)
            last_cont = float(state.get("last_stop_continue", {}).get(conv_id) or 0.0)
            now = time.time()
            if now - last_cont >= 30.0:
                state.setdefault("last_stop_continue", {})[conv_id] = now
                _save_hook_state(state_path, state)
                spec_label = str(auto.get("spec") or "active")
                state_file = _autonomous_state_path().as_posix()
                emit(
                    {
                        "decision": "continue",
                        "reason": (
                            f"[autonomous] All background tasks are idle while Spec {spec_label} workstreams remain "
                            f"unfinished ({', '.join(unfinished)}). Read {state_file} "
                            "and launch or integrate the next wave autonomously."
                        ),
                    }
                )
                return
    except Exception:
        pass

    emit({})


_RG_VALUE_FLAGS = frozenset(
    {
        "-e",
        "--regexp",
        "-f",
        "--file",
        "-g",
        "--glob",
        "--iglob",
        "-t",
        "--type",
        "-T",
        "--type-not",
        "-A",
        "--after-context",
        "-B",
        "--before-context",
        "-C",
        "--context",
        "-m",
        "--max-count",
        "-d",
        "--max-depth",
        "-j",
        "--threads",
        "-M",
        "--max-columns",
        "-r",
        "--replace",
        "--encoding",
        "--color",
        "--colors",
        "--max-filesize",
        "--sort",
        "--sortr",
        "--path-separator",
        "--context-separator",
        "--field-context-separator",
        "--field-match-separator",
        "--pre",
        "--pre-glob",
    }
)


def _is_rm_rf_segment(seg: str) -> bool:
    s = seg.strip()
    if not s:
        return False
    try:
        tokens = shlex.split(s, posix=False)
    except ValueError:
        return False
    if not tokens:
        return False
    cmd = tokens[0].strip("\"'").lower()
    if cmd in ("pwsh", "pwsh.exe", "powershell", "powershell.exe"):
        for idx, tok in enumerate(tokens[1:], start=1):
            low = tok.strip("\"'").lower()
            if low in ("-c", "-command") and idx + 1 < len(tokens):
                inner = tokens[idx + 1].strip("\"'")
                return any(_is_rm_rf_segment(part) for part in _split_shell_segments(inner))
        return False
    if cmd in ("cmd", "cmd.exe"):
        for idx, tok in enumerate(tokens[1:], start=1):
            if tok.strip("\"'").lower() == "/c" and idx + 1 < len(tokens):
                inner = tokens[idx + 1].strip("\"'")
                return any(_is_rm_rf_segment(part) for part in _split_shell_segments(inner))
        return False
    if cmd not in ("rm", "rm.exe"):
        return False
    for tok in tokens[1:]:
        clean = tok.strip("\"'")
        if clean == "--":
            break
        if clean in ("--force", "--recursive"):
            return True
        if clean.startswith("-") and not clean.startswith("--") and re.search(r"[rRf]", clean[1:]):
            return True
    return False


def _rg_targets_single_file(seg: str, cwd: str | None) -> bool:
    try:
        tokens = shlex.split(seg.strip(), posix=False)
    except ValueError:
        return False
    positionals: list[str] = []
    has_pattern_flag = False
    after_ddash = False
    i = 1
    while i < len(tokens):
        tok = tokens[i].strip("\"'")
        if not after_ddash and tok == "--":
            after_ddash = True
            i += 1
            continue
        if not after_ddash and tok.startswith("-") and tok != "-":
            if tok in ("-e", "--regexp", "-f", "--file"):
                has_pattern_flag = True
                i += 2
                continue
            if tok.startswith(("--regexp=", "--file=", "-e", "-f")) and len(tok) > 2:
                has_pattern_flag = True
                i += 1
                continue
            if tok in _RG_VALUE_FLAGS:
                i += 2
                continue
            i += 1
            continue
        positionals.append(tok)
        i += 1
    paths = positionals if has_pattern_flag else positionals[1:]
    if len(paths) != 1:
        return False
    target = Path(paths[0])
    if not target.is_absolute():
        base = Path(cwd) if cwd else EXPLORER_ROOT
        target = base / target
    try:
        return target.is_file()
    except OSError:
        return False


def handle_pre_efficiency_command(data: dict) -> None:
    args = (data.get("toolCall") or {}).get("args") or {}
    cmd = str(args.get("CommandLine") or "")
    surface = _strip_embedded_scripts(cmd)
    segments = _split_shell_segments(surface)

    for seg in segments:
        if _is_rm_rf_segment(seg):
            deny(
                "Blocked Unix `rm -f`/`rm -rf` in PowerShell. Use `Remove-Item -Force -ErrorAction SilentlyContinue` (add `-Recurse` for directories)."
            )
            return

    if _BUILD_OR_WT_RE.search(surface) and not _CLEANUP_CMD_RE.search(surface):
        c_free = _disk_free_gb("C:\\")
        d_free = _disk_free_gb("D:\\")
        low = []
        if c_free is not None and c_free < 25.0:
            low.append(f"C: {c_free:.1f} GB free (< 25.0 GB)")
        if d_free is not None and d_free < 15.0:
            low.append(f"D: {d_free:.1f} GB free (< 15.0 GB)")
        if low:
            deny(
                f"Blocked build/worktree command due to critically low disk space ({', '.join(low)}). "
                "Clean up stale C:\\ddon-client-explorer-wt\\target-*, llvm-cov-target, and merged worktrees first."
            )
            return

    has_cap = bool(_PIPE_BOUND_RE.search(surface))
    if not has_cap:
        cwd_opt = str(data.get("cwd") or "") or None
        for seg in segments:
            seg_s = seg.strip()
            if re.match(r"^rg(?:\.exe)?(?:\s|$)", seg_s):
                rg_bounded = bool(
                    re.search(
                        r"(?:\s-(?:[mlcq]|-[a-z]*max-count|files(?:-with-matches)?|count|quiet)\b|\s-[A-Za-z]*[mlcq][A-Za-z]*\b|--help|--version)",
                        seg_s,
                    )
                ) or _rg_targets_single_file(seg_s, cwd_opt)
                if not rg_bounded:
                    deny(
                        "Blocked unbounded `rg` (wastes quota/context). Add `-m <N>` / `-l` / `-c`, target a single existing file, or pipe to `Select-Object -First <N>` / `head` / redirect to a log."
                    )
                    return

            if re.match(r"^(?:Get-ChildItem|gci)\b[^\n;|&]*(?:-Recurse|-Depth\s+[2-9])", seg_s, re.IGNORECASE):
                if not re.search(r"(?:-Directory\b|-Depth\s+[01]\b|--help)", seg_s, re.IGNORECASE):
                    deny(
                        "Blocked unbounded recursive listing. Cap output with `-Depth 1`, `-d 1`/`--max-depth 1`, `--max-results <N>`, or `Select-Object -First <N>`."
                    )
                    return

            if re.match(r"^fd(?:\.exe)?(?:\s|$)", seg_s):
                fd_bounded = bool(
                    re.search(r"(?:--max-results\b|--max-depth(?:\s+|=)[01]\b|\s-d\s+[01]\b|--help|--version)", seg_s)
                )
                if not fd_bounded:
                    deny(
                        "Blocked unbounded recursive listing. Cap output with `-Depth 1`, `-d 1`/`--max-depth 1`, `--max-results <N>`, or `Select-Object -First <N>`."
                    )
                    return

        if re.search(r"\bgit(?:\.exe)?\b[^\n;|&]*\blog\b", surface):
            log_bounded = bool(
                re.search(r"(?:\s-(?:n|\d+)\b|--max-count\b|\S+\.\.\S+|--help)", surface)
            )
            if not log_bounded:
                deny(
                    "Blocked unbounded `git log`. Add `-n <N>` (or a commit range `A..B`) or pipe to `Select-Object -First <N>`."
                )
                return

        if re.search(r"\bcargo(?:\.exe)?\b[^\n;|&]*\btest\b", surface):
            test_bounded = bool(
                re.search(r"(?:\s(?:-q|--quiet|--list)\b|--\s+--quiet\b|--help)", surface)
            )
            if not test_bounded:
                deny(
                    "Blocked verbose `cargo test`. Add `-q` (or `-- --quiet`) or redirect to a log file and print only its tail."
                )
                return

        if re.search(r"\bcargo(?:\.exe)?\b[^\n;|&]*\bxtask\s+(?:release-check|doc)\b", surface):
            deny(
                "Blocked unredirected `cargo xtask release-check|doc`. Redirect full output (`*> <log>`) and inspect only the last ~40 lines."
            )
            return

    allow()


def handle_pre_efficiency_read(data: dict) -> None:
    args = (data.get("toolCall") or {}).get("args") or {}
    path_str = str(args.get("Path") or "")
    norm = norm_path(path_str).lower()
    is_step_or_task_log = (
        ("/.system_generated/steps/" in norm and norm.endswith("/output.txt"))
        or ("/.system_generated/tasks/" in norm and norm.endswith(".log"))
    )
    is_large_log = False
    is_tiny_log = False
    is_existing_file = False
    size = 0
    try:
        p = Path(path_str)
        if p.is_file() and (norm.endswith(".log") or norm.endswith(".jsonl") or is_step_or_task_log):
            is_existing_file = True
            size = p.stat().st_size
            is_tiny_log = size <= 8_192
            is_large_log = size > 20_480
    except OSError:
        size = 0

    if is_existing_file and ((is_step_or_task_log and not is_tiny_log) or is_large_log):
        start_line = args.get("StartLine")
        end_line = args.get("EndLine")
        if not isinstance(start_line, int) or not isinstance(end_line, int) or (end_line - start_line + 1) > 250:
            kb = max(1, round(size / 1024)) if size else 20
            deny(
                f"Blocked whole/large read of log/output file (~{kb} KB). Use `rg -m` to locate lines or `read_file` with a bounded `StartLine`/`EndLine` window (<= 250 lines)."
            )
            return

    allow()


def handle_pre_efficiency_poll(data: dict) -> None:
    args = (data.get("toolCall") or {}).get("args") or {}
    if str(args.get("Action") or "").lower() != "status":
        allow()
        return
    task_id = str(args.get("TaskId") or "").strip()
    if not task_id:
        allow()
        return

    conv_id = str(data.get("conversationId") or "default").strip()
    key = f"{conv_id}:{task_id}"
    now = time.time()
    state_path = _hook_state_path(data)
    try:
        state = _load_hook_state(state_path)
        polls = state.get("poll_timestamps") if isinstance(state.get("poll_timestamps"), dict) else {}
        prev = float(polls.get(key) or 0.0)
        elapsed = now - prev
        if prev > 0 and elapsed < 60.0:
            deny(
                f"Blocked: task {task_id} was polled {int(elapsed)}s ago (< 60s cooldown). End your turn and wait reactively for the background task notification instead of polling."
            )
            return
        polls[key] = now
        state["poll_timestamps"] = {
            k: v for k, v in polls.items() if isinstance(v, (int, float)) and now - v < 7200
        }
        _save_hook_state(state_path, state)
    except Exception:
        pass
    allow()


def _read_latest_ctx_tokens(transcript_path_str: str) -> int | None:
    if not transcript_path_str:
        return None
    p = Path(transcript_path_str)
    if p.name == "transcript_full.jsonl" or not p.exists():
        cand = p.with_name("transcript.jsonl")
        if cand.exists():
            p = cand
    if not p.exists():
        return None
    try:
        size = p.stat().st_size
        with p.open("rb") as f:
            if size > 65_536:
                f.seek(size - 65_536)
            chunk = f.read().decode("utf-8", errors="replace")
        for line in reversed(chunk.splitlines()):
            line = line.strip()
            if not line:
                continue
            try:
                obj = json.loads(line)
            except json.JSONDecodeError:
                continue
            if obj.get("type") == "PLANNER_RESPONSE" or ("input_tokens" in obj and "cache_read_tokens" in obj):
                inp = int(obj.get("input_tokens") or 0)
                cac = int(obj.get("cache_read_tokens") or 0)
                return inp + cac
    except Exception:
        return None
    return None


def handle_pre_invocation_context(data: dict) -> None:
    inv_num = data.get("invocationNum")
    conv_id = str(data.get("conversationId") or "").strip()

    c_free = _disk_free_gb("C:\\")
    d_free = _disk_free_gb("D:\\")
    disk_low = (c_free is not None and c_free < 60.0) or (d_free is not None and d_free < 25.0)
    run_ctx_check = not (isinstance(inv_num, int) and inv_num != 0 and inv_num % 5 != 0)

    if not disk_low and not run_ctx_check:
        emit({})
        return

    state_path = _hook_state_path(data)
    state = _load_hook_state(state_path)
    state_dirty = False
    msgs: list[str] = []

    if disk_low:
        disk_warns = state.get("disk_warn_inv") if isinstance(state.get("disk_warn_inv"), dict) else {}
        state_key = conv_id or "default"
        prev_inv = disk_warns.get(state_key)
        should_warn = (
            not isinstance(inv_num, int)
            or not isinstance(prev_inv, int)
            or inv_num < prev_inv
            or (inv_num - prev_inv) >= 5
        )
        if should_warn:
            parts = []
            if c_free is not None:
                parts.append(f"C: {c_free:.1f} GB free")
            if d_free is not None:
                parts.append(f"D: {d_free:.1f} GB free")
            msgs.append(
                f"[disk-space-warning] Low disk space ({', '.join(parts)}). "
                "Delete stale C:\\ddon-client-explorer-wt\\target-*, llvm-cov-target, and merged worktrees now."
            )
            if isinstance(inv_num, int):
                disk_warns[state_key] = inv_num
                state["disk_warn_inv"] = disk_warns
                state_dirty = True

    ctx = _read_latest_ctx_tokens(str(data.get("transcriptPath") or "")) if run_ctx_check else None
    if ctx is not None and conv_id:
        buckets = state.get("context_buckets") if isinstance(state.get("context_buckets"), dict) else {}
        if ctx < 140_000:
            was_compacted = conv_id in buckets
            if was_compacted:
                buckets.pop(conv_id, None)
                state["context_buckets"] = buckets
                state_dirty = True
                auto = _load_autonomous_state()
                coord_id = str(auto.get("coordinator_id") or "").strip()
                if auto.get("enabled") is True and (not coord_id or conv_id == coord_id):
                    spec_label = str(auto.get("spec") or "active")
                    state_file = _autonomous_state_path().as_posix()
                    msgs.append(
                        f"[autonomous] Automatic compaction completed. Autonomous orchestration is still active: "
                        f"read {state_file} "
                        f"and continue driving Spec {spec_label} without waiting for user input."
                    )
        else:
            bucket = None
            ctx_msg = None
            if ctx >= 350_000:
                bucket = "350k"
                ctx_msg = f"[context-watch] Context at ~{ctx // 1000}k tokens (critical). Finish the current atomic step, avoid extra Neon <-> Helium handbacks (30% cold-cache penalty), and advise `/compact`."
            elif ctx >= 260_000:
                bucket = "260k"
                ctx_msg = f"[context-watch] Context at ~{ctx // 1000}k tokens. Keep command outputs bounded/redirected, avoid unnecessary plan/execute handbacks, and run `/compact` at the next milestone."
            elif ctx >= 180_000:
                bucket = "180k"
                ctx_msg = f"[context-watch] Context at ~{ctx // 1000}k tokens. Keep outputs concise (-q / -m / redirected logs) to minimize cache-read cost and model-switch rebuilds."

            if bucket and buckets.get(conv_id) != bucket and ctx_msg:
                buckets[conv_id] = bucket
                state["context_buckets"] = buckets
                state_dirty = True
                msgs.append(ctx_msg)

    if state_dirty:
        try:
            _save_hook_state(state_path, state)
        except Exception:
            pass

    if msgs:
        emit({"injectSteps": [{"systemMessage": {"systemMessage": "\n\n".join(msgs)}}]})
    else:
        emit({})


HANDLERS = {
    "pre-run-command": handle_pre_run_command,
    "pre-edit-write": handle_pre_edit_write,
    "pre-read": handle_pre_read,
    "pre-invoke-subagent": handle_pre_invoke_subagent,
    "pre-manage-subagents": handle_pre_manage_subagents,
    "pre-ida-open": handle_pre_ida_open,
    "pre-ida-deny": handle_pre_ida_deny,
    "pre-call-mcp-tool": handle_pre_call_mcp_tool,
    "pre-efficiency-command": handle_pre_efficiency_command,
    "pre-efficiency-read": handle_pre_efficiency_read,
    "pre-efficiency-poll": handle_pre_efficiency_poll,
    "pre-invocation-context": handle_pre_invocation_context,
    "session-start": handle_session_start,
    "stop": handle_stop,
}


def main() -> int:
    if len(sys.argv) < 2 or sys.argv[1] not in HANDLERS:
        sys.stderr.write("Usage: agy_hook_bridge.py <subcommand>\n")
        return 1
    raw = sys.stdin.read().strip()
    data = json.loads(raw) if raw else {}
    HANDLERS[sys.argv[1]](data)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
