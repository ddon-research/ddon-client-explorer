"""Antigravity session, remote runner, and theoretical API billing telemetry for DDON specs."""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import tomllib
from typing import Any

EXPLORER_ROOT = Path("D:/ddon-client-explorer")
ORCH_STATE_DIR = EXPLORER_ROOT / "target/orchestration"
SPECS_ROOT = EXPLORER_ROOT / "specs"
ROUTE_PRICES_PATH = EXPLORER_ROOT / ".agents/config/route_prices.toml"
CLAUDE_PRICES_PATH = EXPLORER_ROOT / ".agents/config/prices.toml"

AGY_SESSIONS_PATH = ORCH_STATE_DIR / "agy-sessions.json"
AGY_REMOTES_PATH = ORCH_STATE_DIR / "agy-remotes.json"
AUTONOMOUS_037_PATH = ORCH_STATE_DIR / "autonomous-037.json"
BACKLOG_ID_RE = re.compile(r"\b(B\d+)\b")
AGY_USAGE_CACHE_PATH = ORCH_STATE_DIR / "agy-usage-cache.json"
AGY_REMOTE_USAGE_PATH = ORCH_STATE_DIR / "agy-remote-usage.json"
CACHE_VERSION = 6
REMOTE_STALE_SECONDS = 600
SPEC_DIR_RE = re.compile(r"^(\d{3})-(.+)$")

LOCAL_BRAIN_ROOTS = (
    Path.home() / ".gemini/antigravity/brain",
    Path.home() / ".gemini/antigravity-cli/brain",
)

REMOTE_HOSTS = (
    ("nanopi", "sehkah@nanopi", "python3"),
    ("MorphoServer", "morph@MorphoServer", "python"),
)

DDON_MARKERS = (
    "ddon-client-explorer",
    "ddon_02030004",
    "037-client-explorer",
    "038-docs-overhaul",
    "041-shader-enrichment-docs",
    "042-enrichment-shader-depth",
    "gui-edit-",
    "shader2-edit-",
    "efl-edit-",
)

SPEC_CODE_RE = re.compile(
    r"(?:specs[/\\]|plan-|worktrees[/\\]|\bspec\s+)(\d{3})(?:[-_/\s\"'.,;:)\]]|$)"
)
BARE_SPEC_RE = re.compile(
    r"(?<![:\da-fA-Fx.])(0(?:2[4-9]|3[0-9]|4[0-9]))(?=[-_\s/\\\"'.,;:)\]]|$)"
)

PKG_ID_RE = re.compile(r"\b([A-Z][A-Z0-9]{1,}(?:-[A-Z0-9]+)+)\b")


def discover_local_specs() -> list[tuple[str, str, Path]]:
    """Return sorted (code, dir_name, tasks_path) for specs created in D:/ddon-client-explorer/specs/."""
    found: list[tuple[str, str, Path]] = []
    if SPECS_ROOT.exists():
        for entry in sorted(SPECS_ROOT.iterdir(), key=lambda p: p.name):
            if not entry.is_dir():
                continue
            m = SPEC_DIR_RE.match(entry.name)
            if not m:
                continue
            tasks = entry / "tasks.md"
            spec_md = entry / "spec.md"
            if tasks.exists() or spec_md.exists():
                found.append((m.group(1), entry.name, tasks))
    if not found:
        found.append(("037", "037-client-explorer", SPECS_ROOT / "037-client-explorer/tasks.md"))
    return found


def local_spec_codes() -> set[str]:
    return {code for code, _, _ in discover_local_specs()}


def local_spec_patterns() -> tuple[tuple[str, tuple[str, ...]], ...]:
    patterns: list[tuple[str, tuple[str, ...]]] = []
    for code, slug, _ in discover_local_specs():
        needles: list[str] = [slug.lower(), f"specs/{code}", f"specs\\{code}"]
        if code == "037":
            needles.extend(["ddon-client-explorer", "ddon_02030004", "gui-edit-", "shader2-edit-", "efl-edit-"])
        patterns.append((code, tuple(needles)))
    return tuple(patterns)


def atomic_write_json(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(f"{path.suffix}.tmp.{os.getpid()}")
    tmp.write_text(json.dumps(data, indent=2, sort_keys=False), encoding="utf-8")
    os.replace(tmp, path)


def read_json_safe(path: Path, default: Any) -> Any:
    try:
        if path.exists():
            return json.loads(path.read_text(encoding="utf-8"))
    except Exception:
        pass
    return default


def load_prices() -> dict[str, Any]:
    """Load exact theoretical list rates from route_prices.toml and prices.toml."""
    agy_models: dict[str, dict[str, Any]] = {}
    claude_models: dict[str, dict[str, Any]] = {}
    route_read_on = None
    claude_read_on = None

    if ROUTE_PRICES_PATH.exists():
        raw = tomllib.loads(ROUTE_PRICES_PATH.read_text(encoding="utf-8"))
        agy_tbl = ((raw.get("routes") or {}).get("agy") or {})
        ro = agy_tbl.get("read_on")
        route_read_on = str(ro) if ro is not None else None
        for name, cfg in (agy_tbl.get("models") or {}).items():
            agy_models[name] = {
                "family": name,
                "input": float(cfg["input"]),
                "cached_input": float(cfg["cached_input"]),
                "output": float(cfg["output"]),
                "priced_from": "agy",
            }

    if CLAUDE_PRICES_PATH.exists():
        raw_c = tomllib.loads(CLAUDE_PRICES_PATH.read_text(encoding="utf-8"))
        ro = raw_c.get("read_on")
        claude_read_on = str(ro) if ro is not None else None
        for name, cfg in (raw_c.get("models") or {}).items():
            cards = cfg.get("cards") or []
            if cards:
                card0 = cards[0]
                claude_models[name] = {
                    "family": name,
                    "input": float(card0["input"]),
                    "cached_input": float(card0["cache_read"]),
                    "output": float(card0["output"]),
                    "priced_from": "claude",
                }

    return {
        "agy_models": agy_models,
        "claude_models": claude_models,
        "route_prices_read_on": route_read_on,
        "claude_prices_read_on": claude_read_on,
    }


def resolve_model_rate(model_id: str, prices: dict[str, Any]) -> dict[str, Any] | None:
    """Resolve an AGY or Claude model identifier to a pricing card, or None if unpriced."""
    if not model_id:
        return None
    m = model_id.strip().lower()
    agy = prices.get("agy_models") or {}
    claude = prices.get("claude_models") or {}

    if m in agy:
        return agy[m]
    if m.startswith("gemini-pro-orchestrator-neon") or m.startswith("gemini-4-neon"):
        return agy.get("gemini-4-neon")
    if m.startswith("gemini-helium"):
        return agy.get("gemini-helium")
    if m.startswith("gemini-4-hydrogen"):
        return agy.get("gemini-4-hydrogen")
    if m.startswith("gemini-4-argon"):
        return agy.get("gemini-4-argon")
    if m.startswith("gemini-3.8-flash"):
        return agy.get("gemini-3.8-flash")

    if m in claude:
        return claude[m]
    for prefix, entry in claude.items():
        if m.startswith(prefix):
            return entry

    # Any unlisted model (e.g. gemini-4-carbon*) MUST remain unpriced.
    return None


def compute_turn_usd(
    rate: dict[str, Any] | None,
    input_tokens: int,
    cache_read_tokens: int,
    output_tokens: int,
) -> float | None:
    """Apply route_prices.toml math: cache_read outside input, thinking inside output."""
    if rate is None:
        return None
    return (
        (input_tokens * rate["input"])
        + (cache_read_tokens * rate["cached_input"])
        + (output_tokens * rate["output"])
    ) / 1_000_000.0


def infer_explicit_spec_from_text(text_lower: str) -> str | None:
    """Return an explicit local spec code mentioned in `text_lower`, never falling back to 037."""
    return _strong_spec_from_text(text_lower)


def _strong_spec_from_text(text_lower: str) -> str | None:
    """Return a spec code only on unambiguous path/slug/tagged mentions (safe for active_spec switching)."""
    allowed = local_spec_codes()
    for code, slug, _ in discover_local_specs():
        if slug.lower() in text_lower or f"specs/{code}" in text_lower or f"specs\\{code}" in text_lower:
            return code
    m = SPEC_CODE_RE.search(text_lower)
    if m and m.group(1) in allowed:
        return m.group(1)
    return None


def infer_spec_from_text(text_lower: str) -> str:
    explicit = infer_explicit_spec_from_text(text_lower)
    if explicit is not None:
        return explicit
    for spec, needles in local_spec_patterns():
        if any(n in text_lower for n in needles):
            return spec
    if "ddon-client-explorer" in text_lower:
        return "037"
    return "unattributed"


def _load_037_conv_ids() -> set[str]:
    cids: set[str] = set()
    if not AUTONOMOUS_037_PATH.exists():
        return cids
    try:
        data = json.loads(AUTONOMOUS_037_PATH.read_text(encoding="utf-8"))
        if isinstance(data, dict):
            coord = str(data.get("coordinator_id") or "").strip()
            if coord:
                cids.add(coord)
            wss = data.get("workstreams")
            if isinstance(wss, dict):
                for ws in wss.values():
                    if not isinstance(ws, dict):
                        continue
                    for key in ("conv_id", "implementer_id", "researcher_id", "planner_id"):
                        v = str(ws.get(key) or "").strip()
                        if v:
                            cids.add(v)
    except Exception:
        pass
    return cids


def summarize_transcript_file(path: Path) -> dict[str, Any]:
    """Parse one AGY transcript.jsonl into compact per-model & per-spec token counts and DDON markers."""
    by_model: dict[str, dict[str, int]] = {}
    by_spec_model: dict[str, dict[str, dict[str, int]]] = {}
    turns = 0
    started_at: str | None = None
    last_at: str | None = None
    last_model: str | None = None
    active_spec: str | None = None
    marker_hits: list[str] = []
    spec_counts: dict[str, int] = {}
    seen_hits: set[str] = set()

    with path.open("r", encoding="utf-8", errors="replace") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            low = line.lower()
            for marker in DDON_MARKERS:
                if marker not in seen_hits and marker in low:
                    seen_hits.add(marker)
                    marker_hits.append(marker)
            explicit_spec = infer_explicit_spec_from_text(low)
            if explicit_spec is not None:
                spec_counts[explicit_spec] = spec_counts.get(explicit_spec, 0) + 1
            strong_spec = _strong_spec_from_text(low)
            if strong_spec is not None and (active_spec is None or int(strong_spec) > int(active_spec)):
                active_spec = strong_spec

            try:
                obj = json.loads(line)
            except json.JSONDecodeError:
                continue

            ts = obj.get("created_at") or obj.get("timestamp")
            if isinstance(ts, str):
                if started_at is None or ts < started_at:
                    started_at = ts
                if last_at is None or ts > last_at:
                    last_at = ts

            has_usage = (
                obj.get("type") == "PLANNER_RESPONSE"
                or "input_tokens" in obj
                or "output_tokens" in obj
            )
            if not has_usage:
                continue

            model_raw = str(obj.get("model") or "").strip()
            if model_raw:
                last_model = model_raw
                model = model_raw
            elif last_model:
                model = last_model
            else:
                model = "unknown"

            inp = int(obj.get("input_tokens") or 0)
            cached = int(obj.get("cache_read_tokens") or 0)
            out = int(obj.get("output_tokens") or 0)
            thinking = int(obj.get("thinking_tokens") or 0)
            if inp == 0 and cached == 0 and out == 0:
                continue

            turns += 1
            for container in (
                by_model,
                by_spec_model.setdefault(active_spec or "default", {}),
            ):
                bucket = container.setdefault(
                    model,
                    {
                        "turns": 0,
                        "input_tokens": 0,
                        "cache_read_tokens": 0,
                        "output_tokens": 0,
                        "thinking_tokens": 0,
                    },
                )
                bucket["turns"] += 1
                bucket["input_tokens"] += inp
                bucket["cache_read_tokens"] += cached
                bucket["output_tokens"] += out
                bucket["thinking_tokens"] += thinking

    if spec_counts:
        inferred_spec = max(spec_counts.items(), key=lambda kv: kv[1])[0]
    else:
        inferred_spec = infer_spec_from_text(" ".join(marker_hits))
    return {
        "is_ddon": bool(marker_hits),
        "markers": marker_hits,
        "inferred_spec": inferred_spec,
        "started_at": started_at,
        "last_at": last_at,
        "turns": turns,
        "by_model": by_model,
        "by_spec_model": by_spec_model,
    }


def scan_local_transcripts(sessions: dict[str, Any]) -> list[dict[str, Any]]:
    cache_doc = read_json_safe(AGY_USAGE_CACHE_PATH, {"version": 0, "files": {}})
    cache_valid = isinstance(cache_doc, dict) and cache_doc.get("version") == CACHE_VERSION
    cache_files: dict[str, Any] = cache_doc.get("files") if cache_valid else {}
    if not isinstance(cache_files, dict):
        cache_files = {}

    known_037 = _load_037_conv_ids()
    dirty = not cache_valid
    results: list[dict[str, Any]] = []
    seen_conv_ids: set[str] = set()

    for root in LOCAL_BRAIN_ROOTS:
        if not root.exists():
            continue
        for transcript_path in root.glob("*/.system_generated/logs/transcript.jsonl"):
            conv_id = transcript_path.parent.parent.parent.name
            if conv_id in seen_conv_ids:
                continue
            try:
                st = transcript_path.stat()
            except OSError:
                continue
            key = str(transcript_path).replace("\\", "/")
            cached = cache_files.get(key)
            if (
                isinstance(cached, dict)
                and cached.get("size") == st.st_size
                and cached.get("mtime_ns") == st.st_mtime_ns
                and isinstance(cached.get("summary"), dict)
            ):
                summary = cached["summary"]
            else:
                try:
                    summary = summarize_transcript_file(transcript_path)
                except OSError:
                    continue
                cache_files[key] = {
                    "size": st.st_size,
                    "mtime_ns": st.st_mtime_ns,
                    "summary": summary,
                }
                dirty = True

            sess = sessions.get(conv_id) if isinstance(sessions, dict) else None
            is_ddon = bool(summary.get("is_ddon")) or isinstance(sess, dict) or (conv_id in known_037)
            if not is_ddon or summary.get("turns", 0) == 0:
                continue

            seen_conv_ids.add(conv_id)
            by_spec_model = summary.get("by_spec_model") or {}
            spec = (
                (sess.get("spec") if isinstance(sess, dict) else None)
                or ("037" if conv_id in known_037 else None)
                or summary.get("inferred_spec")
                or "unattributed"
            )
            results.append(
                {
                    "conv_id": conv_id,
                    "host": "local",
                    "spec": str(spec),
                    "role": sess.get("role") if isinstance(sess, dict) else None,
                    "pkg_id": sess.get("pkg_id") if isinstance(sess, dict) else None,
                    "started_at": summary.get("started_at"),
                    "last_at": summary.get("last_at"),
                    "turns": summary.get("turns", 0),
                    "by_model": summary.get("by_model") or {},
                    "by_spec_model": by_spec_model,
                }
            )

    if dirty:
        try:
            atomic_write_json(AGY_USAGE_CACHE_PATH, {"version": CACHE_VERSION, "files": cache_files})
        except Exception:
            pass

    return results


REMOTE_SCAN_SCRIPT = r"""
import json, pathlib, re
MARKERS = (
    "ddon-client-explorer", "ddon_02030004",
    "037-client-explorer", "038-docs-overhaul", "041-shader-enrichment-docs",
    "gui-edit-", "shader2-edit-", "efl-edit-"
)
SPEC_PATTERNS = (
    ("041", ("041-shader-enrichment-docs", "specs/041", "specs\\041")),
    ("038", ("038-docs-overhaul", "specs/038", "specs\\038")),
    ("037", ("037-client-explorer", "ddon-client-explorer", "ddon_02030004", "gui-edit-", "shader2-edit-", "efl-edit-", "specs/037", "specs\\037")),
)
SPEC_CODE_RE = re.compile(
    r"(?:specs[/\\]|plan-|worktrees[/\\]|\bspec\s+)(037|038|041)(?:[-_/\s\"'.,;:)\]]|$)"
)
out = []
seen = set()
for sub in (".gemini/antigravity-cli/brain", ".gemini/antigravity/brain"):
    root = pathlib.Path.home() / sub
    if not root.exists():
        continue
    for tp in root.glob("*/.system_generated/logs/transcript.jsonl"):
        cid = tp.parent.parent.parent.name
        if cid in seen:
            continue
        by_model = {}
        turns = 0
        started = None
        last = None
        last_model = None
        hits = set()
        spec_counts = {}
        with tp.open("r", encoding="utf-8", errors="replace") as f:
            for line in f:
                s = line.strip()
                if not s:
                    continue
                low = s.lower()
                for m in MARKERS:
                    if m not in hits and m in low:
                        hits.add(m)
                ms = SPEC_CODE_RE.search(low)
                if ms:
                    sp = ms.group(1)
                    spec_counts[sp] = spec_counts.get(sp, 0) + 1
                else:
                    for sp, nds in SPEC_PATTERNS:
                        if any(n in low for n in nds):
                            spec_counts[sp] = spec_counts.get(sp, 0) + 1
                            break
                try:
                    obj = json.loads(s)
                except Exception:
                    continue
                ts = obj.get("created_at") or obj.get("timestamp")
                if isinstance(ts, str):
                    if started is None or ts < started:
                        started = ts
                    if last is None or ts > last:
                        last = ts
                if obj.get("type") == "PLANNER_RESPONSE" or "input_tokens" in obj or "output_tokens" in obj:
                    inp = int(obj.get("input_tokens") or 0)
                    cac = int(obj.get("cache_read_tokens") or 0)
                    outp = int(obj.get("output_tokens") or 0)
                    thk = int(obj.get("thinking_tokens") or 0)
                    mdl_raw = str(obj.get("model") or "").strip()
                    if mdl_raw:
                        last_model = mdl_raw
                        mdl = mdl_raw
                    elif obj.get("type") == "CHECKPOINT" and last_model:
                        mdl = last_model
                    else:
                        mdl = "unknown"
                    if inp == 0 and cac == 0 and outp == 0:
                        continue
                    turns += 1
                    b = by_model.setdefault(mdl, {"turns": 0, "input_tokens": 0, "cache_read_tokens": 0, "output_tokens": 0, "thinking_tokens": 0})
                    b["turns"] += 1
                    b["input_tokens"] += inp
                    b["cache_read_tokens"] += cac
                    b["output_tokens"] += outp
                    b["thinking_tokens"] += thk
        if hits and turns > 0:
            seen.add(cid)
            if spec_counts:
                spec = max(spec_counts.items(), key=lambda kv: kv[1])[0]
            else:
                joined = " ".join(hits)
                spec = "unattributed"
                for sp, nds in SPEC_PATTERNS:
                    if any(n in joined for n in nds):
                        spec = sp
                        break
            out.append({
                "conv_id": cid,
                "spec": spec,
                "started_at": started,
                "last_at": last,
                "turns": turns,
                "by_model": by_model,
            })
print(json.dumps(out))
"""


def _fetch_one_remote(host: str, target: str, py_exe: str) -> dict[str, Any]:
    try:
        res = subprocess.run(
            ["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=5", target, py_exe, "-"],
            input=REMOTE_SCAN_SCRIPT,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=25,
        )
        if res.returncode != 0:
            return {
                "host": host,
                "ok": False,
                "error": (res.stderr or res.stdout or f"exit {res.returncode}").strip()[:300],
                "conversations": [],
            }
        convs = json.loads((res.stdout or "[]").strip() or "[]")
        for c in convs:
            c["host"] = host
        return {"host": host, "ok": True, "error": None, "conversations": convs}
    except Exception as exc:
        return {"host": host, "ok": False, "error": str(exc)[:300], "conversations": []}


def sync_remote_usage() -> dict[str, Any]:
    now_iso = datetime.now(timezone.utc).astimezone().isoformat(timespec="seconds")
    prev_doc = read_json_safe(AGY_REMOTE_USAGE_PATH, {"hosts": {}, "conversations": []})
    prev_hosts = (prev_doc.get("hosts") or {}) if isinstance(prev_doc, dict) else {}
    prev_by_host: dict[str, list[dict[str, Any]]] = {}
    if isinstance(prev_doc, dict):
        for rc in prev_doc.get("conversations") or []:
            if isinstance(rc, dict):
                h = str(rc.get("host") or "")
                prev_by_host.setdefault(h, []).append(rc)

    hosts: dict[str, Any] = {}
    conversations: list[dict[str, Any]] = []
    with ThreadPoolExecutor(max_workers=len(REMOTE_HOSTS)) as pool:
        futs = [pool.submit(_fetch_one_remote, h, t, py) for h, t, py in REMOTE_HOSTS]
        for fut in futs:
            r = fut.result()
            if r["ok"]:
                convs_for_host = r["conversations"]
                fetched_at = now_iso
            else:
                convs_for_host = prev_by_host.get(r["host"], [])
                fetched_at = (prev_hosts.get(r["host"]) or {}).get("fetched_at")
            hosts[r["host"]] = {
                "ok": r["ok"],
                "error": r["error"],
                "fetched_at": fetched_at,
                "sessions": len(convs_for_host),
            }
            conversations.extend(convs_for_host)

    # Enrich remote conv spec/pkg_id from agy-remotes.json and autonomous-037.json if tracked.
    remotes = read_json_safe(AGY_REMOTES_PATH, {})
    known_037 = _load_037_conv_ids()
    by_conv: dict[str, dict[str, Any]] = {}
    if isinstance(remotes, dict):
        for pkg_id, info in remotes.items():
            if isinstance(info, dict) and info.get("conv_id"):
                by_conv[str(info["conv_id"])] = {"pkg_id": pkg_id, **info}
    for conv in conversations:
        cid = str(conv.get("conv_id") or "")
        match = by_conv.get(cid)
        if match:
            conv["spec"] = match.get("spec") or conv.get("spec") or "037"
            conv["pkg_id"] = match.get("pkg_id")
        elif cid in known_037:
            conv["spec"] = "037"

    doc = {
        "fetched_at": now_iso,
        "hosts": hosts,
        "conversations": conversations,
    }
    try:
        atomic_write_json(AGY_REMOTE_USAGE_PATH, doc)
    except Exception:
        pass
    return doc


def load_sessions_and_remotes() -> tuple[dict[str, Any], dict[str, Any]]:
    sessions = read_json_safe(AGY_SESSIONS_PATH, {})
    remotes = read_json_safe(AGY_REMOTES_PATH, {})
    if not isinstance(sessions, dict):
        sessions = {}
    if not isinstance(remotes, dict):
        remotes = {}
    return sessions, remotes


def _remote_doc_is_stale(remote_doc: dict[str, Any]) -> bool:
    fetched = str(remote_doc.get("fetched_at") or "").strip()
    if not fetched:
        return True
    try:
        dt = datetime.fromisoformat(fetched)
        if dt.tzinfo is None:
            dt = dt.replace(tzinfo=timezone.utc)
        return (time.time() - dt.timestamp()) > REMOTE_STALE_SECONDS
    except Exception:
        return True


def compute_agy_spend(
    sync_remotes: bool = False,
    auto_sync_if_stale: bool = False,
) -> tuple[dict[str, Any], dict[str, float]]:
    prices = load_prices()
    sessions, _ = load_sessions_and_remotes()
    local_convs = scan_local_transcripts(sessions)

    cached_remote = read_json_safe(
        AGY_REMOTE_USAGE_PATH,
        {"fetched_at": None, "hosts": {}, "conversations": []},
    )
    if not isinstance(cached_remote, dict):
        cached_remote = {"fetched_at": None, "hosts": {}, "conversations": []}

    if sync_remotes or (auto_sync_if_stale and _remote_doc_is_stale(cached_remote)):
        remote_doc = sync_remote_usage()
    else:
        remote_doc = cached_remote

    allowed_specs = local_spec_codes()
    all_convs: list[dict[str, Any]] = [
        c for c in local_convs if str(c.get("spec") or "") in allowed_specs
    ]
    for rc in remote_doc.get("conversations") or []:
        if isinstance(rc, dict) and str(rc.get("spec") or "") in allowed_specs:
            all_convs.append(rc)

    by_spec_acc: dict[str, dict[str, Any]] = {}
    by_model_acc: dict[tuple[str, str], dict[str, Any]] = {}
    by_host_acc: dict[str, dict[str, Any]] = {}
    unpriced_models: set[str] = set()
    conv_usd: dict[str, float] = {}

    total_usd = 0.0
    total_turns = 0
    total_inp = 0
    total_cached = 0
    total_out = 0
    total_unpriced_tokens = 0
    total_unpriced_turns = 0

    for conv in all_convs:
        cid = str(conv.get("conv_id") or "")
        host = str(conv.get("host") or "local")
        default_spec = str(conv.get("spec") or "unattributed")
        c_usd = 0.0

        hb = by_host_acc.setdefault(
            host,
            {
                "host": host,
                "sessions": set(),
                "turns": 0,
                "usd": 0.0,
                "unpriced_tokens": 0,
            },
        )
        hb["sessions"].add(cid)

        raw_bsm = conv.get("by_spec_model")
        explicit_specs_in_conv = (
            {k for k in raw_bsm.keys() if k in allowed_specs}
            if isinstance(raw_bsm, dict)
            else set()
        )
        if len(explicit_specs_in_conv) >= 2 and isinstance(raw_bsm, dict):
            spec_model_pairs = [
                (default_spec if sp_k == "default" else sp_k, m_map)
                for sp_k, m_map in raw_bsm.items()
                if isinstance(m_map, dict) and (sp_k == "default" or sp_k in allowed_specs)
            ]
        else:
            spec_model_pairs = [(default_spec, conv.get("by_model") or {})]

        for spec, models_map in spec_model_pairs:
            sp = by_spec_acc.setdefault(
                spec,
                {
                    "spec": spec,
                    "usd": 0.0,
                    "sessions": set(),
                    "turns": 0,
                    "input_tokens": 0,
                    "cache_read_tokens": 0,
                    "output_tokens": 0,
                    "unpriced_tokens": 0,
                    "unpriced_turns": 0,
                },
            )
            sp["sessions"].add(f"{host}:{cid}")

            for model_id, stats in models_map.items():
                turns = int(stats.get("turns") or 0)
                inp = int(stats.get("input_tokens") or 0)
                cached = int(stats.get("cache_read_tokens") or 0)
                out = int(stats.get("output_tokens") or 0)
                rate = resolve_model_rate(model_id, prices)
                cost = compute_turn_usd(rate, inp, cached, out)

                total_turns += turns
                total_inp += inp
                total_cached += cached
                total_out += out

                sp["turns"] += turns
                sp["input_tokens"] += inp
                sp["cache_read_tokens"] += cached
                sp["output_tokens"] += out

                hb["turns"] += turns

                mk = (model_id, host)
                mb = by_model_acc.setdefault(
                    mk,
                    {
                        "model": model_id,
                        "family": rate["family"] if rate else "unpriced",
                        "host": host,
                        "rates": (
                            {
                                "input": rate["input"],
                                "cached_input": rate["cached_input"],
                                "output": rate["output"],
                                "priced_from": rate["priced_from"],
                            }
                            if rate
                            else None
                        ),
                        "turns": 0,
                        "input_tokens": 0,
                        "cache_read_tokens": 0,
                        "output_tokens": 0,
                        "usd": 0.0 if rate else None,
                        "unpriced": rate is None,
                    },
                )
                mb["turns"] += turns
                mb["input_tokens"] += inp
                mb["cache_read_tokens"] += cached
                mb["output_tokens"] += out

                if cost is None:
                    toks = inp + cached + out
                    unpriced_models.add(model_id)
                    total_unpriced_tokens += toks
                    total_unpriced_turns += turns
                    sp["unpriced_tokens"] += toks
                    sp["unpriced_turns"] += turns
                    hb["unpriced_tokens"] += toks
                else:
                    total_usd += cost
                    c_usd += cost
                    sp["usd"] += cost
                    hb["usd"] += cost
                    if mb["usd"] is not None:
                        mb["usd"] += cost

        if cid:
            conv_usd[cid] = c_usd

    def pct_cached(inp: int, cached: int) -> float:
        denom = inp + cached
        return round((cached * 100.0 / denom), 1) if denom > 0 else 0.0

    by_spec_rows = []
    for k in sorted(by_spec_acc.keys()):
        r = by_spec_acc[k]
        by_spec_rows.append(
            {
                "spec": r["spec"],
                "usd": round(r["usd"], 6),
                "sessions": len(r["sessions"]),
                "turns": r["turns"],
                "input_tokens": r["input_tokens"],
                "cache_read_tokens": r["cache_read_tokens"],
                "output_tokens": r["output_tokens"],
                "cached_percent": pct_cached(r["input_tokens"], r["cache_read_tokens"]),
                "unpriced_tokens": r["unpriced_tokens"],
                "unpriced_turns": r["unpriced_turns"],
            }
        )
    by_spec_rows.append(
        {
            "spec": "all",
            "usd": round(total_usd, 6),
            "sessions": len(all_convs),
            "turns": total_turns,
            "input_tokens": total_inp,
            "cache_read_tokens": total_cached,
            "output_tokens": total_out,
            "cached_percent": pct_cached(total_inp, total_cached),
            "unpriced_tokens": total_unpriced_tokens,
            "unpriced_turns": total_unpriced_turns,
        }
    )

    by_model_rows = []
    for _, mb in sorted(by_model_acc.items(), key=lambda kv: (kv[0][1], kv[0][0])):
        row = dict(mb)
        if row["usd"] is not None:
            row["usd"] = round(row["usd"], 6)
        row["cached_percent"] = pct_cached(row["input_tokens"], row["cache_read_tokens"])
        by_model_rows.append(row)

    remote_hosts_meta = remote_doc.get("hosts") or {}
    by_host_rows = []
    for host in sorted(set(["local", *[h for h, _, _ in REMOTE_HOSTS], *by_host_acc.keys()])):
        hb = by_host_acc.get(host)
        hmeta = remote_hosts_meta.get(host) if host != "local" else {"ok": True, "error": None, "fetched_at": None}
        if not hmeta:
            hmeta = {"ok": None, "error": "not synced yet", "fetched_at": None}
        by_host_rows.append(
            {
                "host": host,
                "sessions": len(hb["sessions"]) if hb else 0,
                "turns": hb["turns"] if hb else 0,
                "usd": round(hb["usd"], 6) if hb else 0.0,
                "unpriced_tokens": hb["unpriced_tokens"] if hb else 0,
                "ok": hmeta.get("ok"),
                "error": hmeta.get("error"),
                "fetched_at": hmeta.get("fetched_at"),
            }
        )

    agy = {
        "total_usd": round(total_usd, 6),
        "total_turns": total_turns,
        "total_sessions": len(all_convs),
        "input_tokens": total_inp,
        "cache_read_tokens": total_cached,
        "output_tokens": total_out,
        "cached_percent": pct_cached(total_inp, total_cached),
        "unpriced_tokens": total_unpriced_tokens,
        "unpriced_turns": total_unpriced_turns,
        "unpriced_models": sorted(unpriced_models),
        "by_spec": by_spec_rows,
        "by_model": by_model_rows,
        "by_host": by_host_rows,
        "remotes_synced_at": remote_doc.get("fetched_at"),
        "pricing_source": {
            "route_prices_read_on": prices.get("route_prices_read_on"),
            "claude_prices_read_on": prices.get("claude_prices_read_on"),
        },
    }
    return agy, conv_usd


def _is_spec_closed(spec_dir: Path) -> bool:
    spec_md = spec_dir / "spec.md"
    if not spec_md.exists():
        return False
    try:
        txt = spec_md.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return False
    return bool(re.search(r"(?im)^\s*\*{0,2}status\*{0,2}\s*:\s*closed\b", txt))


def _parse_local_spec_tasks(spec_code: str, spec_name: str, tasks_path: Path) -> dict[str, Any]:
    """Parse one spec's tasks.md directly with zero external harness binary."""
    closed = _is_spec_closed(tasks_path.parent)
    open_items: list[dict[str, str]] = []
    done_cards: list[dict[str, Any]] = []
    task_total = 0
    task_done = 0
    backlog_total = 0
    backlog_done = 0
    current_section = "Backlog"
    if tasks_path.exists():
        for raw_line in tasks_path.read_text(encoding="utf-8", errors="replace").splitlines():
            line = raw_line.strip()
            if line.startswith("#"):
                current_section = line.lstrip("#").strip()
                continue
            m_task = re.match(r"^- \[([ xX])\] (T\d+)\s+(.*)$", line)
            if m_task:
                task_total += 1
                if m_task.group(1).lower() == "x":
                    task_done += 1
                continue
            m_bg = re.match(r"^- \[([ xX])\] (B\d+)\s+(.*)$", line)
            if m_bg:
                backlog_total += 1
                is_done = m_bg.group(1).lower() == "x"
                bid = m_bg.group(2)
                rest = re.sub(r"^\*\*\[[^\]]+\]\*\*\s*|\[[^\]]+\]\s*", "", m_bg.group(3)).strip()
                title = rest[:110]
                if is_done:
                    backlog_done += 1
                    m_pkg = PKG_ID_RE.search(rest)
                    done_cards.append(
                        {
                            "spec": spec_code,
                            "id": m_pkg.group(1) if m_pkg else bid,
                            "item": bid,
                            "title": title,
                            "host": "local",
                            "runtime": "agy",
                        }
                    )
                else:
                    open_items.append({"id": bid, "title": f"[{current_section}] {title}"})
    pct = round((backlog_done * 100.0) / backlog_total) if backlog_total else 100
    tpct = round((task_done * 100.0) / task_total) if task_total else 100
    return {
        "spec_code": spec_code,
        "spec_name": spec_name,
        "closed": closed,
        "open_items": open_items,
        "done_cards": list(reversed(done_cards)),
        "backlog_done": backlog_done,
        "backlog_total": backlog_total,
        "backlog_pct": pct,
        "task_done": task_done,
        "task_total": task_total,
        "task_pct": tpct,
    }


def build_local_board() -> dict[str, Any]:
    local_specs = discover_local_specs()
    parsed_list = [_parse_local_spec_tasks(code, name, path) for code, name, path in local_specs]
    spec_names = [p["spec_name"] for p in parsed_list]
    spec_codes = [p["spec_code"] for p in parsed_list]
    backlog_groups = [
        {
            "spec": p["spec_code"],
            "category": f"{p['spec_name']} · Open",
            "count": len(p["open_items"]),
            "items": p["open_items"],
        }
        for p in parsed_list
        if p["open_items"] and not p["closed"]
    ]
    total_open = sum(len(p["open_items"]) for p in parsed_list if not p["closed"])
    all_done = [c for p in parsed_list for c in p["done_cards"]]
    return {
        "spec": " + ".join(spec_names),
        "specs": spec_names,
        "spec_codes": spec_codes,
        "at": datetime.now(timezone.utc).astimezone().isoformat(timespec="seconds"),
        "stale_minutes": 20,
        "error": None,
        "columns": [
            {"name": "Running", "count": 0, "more": 0, "cards": []},
            {"name": "Landing", "count": 0, "more": 0, "cards": []},
            {"name": "Briefed", "count": 0, "more": 0, "cards": []},
            {"name": "Parked", "count": 0, "more": 0, "cards": []},
            {
                "name": "Backlog",
                "count": total_open,
                "more": 0,
                "cards": backlog_groups,
            },
            {"name": "Done", "count": len(all_done), "more": 0, "cards": all_done[:30]},
        ],
    }


def build_local_progress() -> dict[str, Any]:
    local_specs = discover_local_specs()
    parsed_list = [_parse_local_spec_tasks(code, name, path) for code, name, path in local_specs]
    backlog_done = sum(p["backlog_done"] for p in parsed_list)
    backlog_total = sum(p["backlog_total"] for p in parsed_list)
    open_total = sum(len(p["open_items"]) for p in parsed_list)
    task_done = sum(p["task_done"] for p in parsed_list)
    task_total = sum(p["task_total"] for p in parsed_list)
    backlog_pct = round((backlog_done * 100.0) / backlog_total) if backlog_total else 100
    task_pct = round((task_done * 100.0) / task_total) if task_total else 100
    return {
        "product": [
            {
                "name": "Client Classes (read/write)",
                "done": 295,
                "total": 295,
                "percent": 100,
                "detail": ["356,445 / 356,445 verified"],
            },
            {
                "name": "Explorer Spec Backlog Items",
                "done": backlog_done,
                "total": backlog_total,
                "percent": backlog_pct,
                "detail": [f"{open_total} deferred/open across {len(parsed_list)} spec(s)"],
            },
            {
                "name": "Explorer Checklist Tasks",
                "done": task_done,
                "total": task_total,
                "percent": task_pct,
                "detail": [f"{task_done} of {task_total} tasks complete"],
            },
        ],
        "specs": [
            {
                "name": p["spec_name"],
                "done": p["backlog_done"],
                "total": p["backlog_total"],
                "percent": p["backlog_pct"],
                "detail": [f"Tasks {p['task_done']}/{p['task_total']}"],
            }
            for p in parsed_list
        ],
        "program": {
            "name": "program",
            "done": backlog_done,
            "total": backlog_total,
            "percent": backlog_pct,
            "detail": [f"{len(parsed_list)} explorer spec(s) tracked"],
        },
        "spend": {"total": {"api_usd": 0.0, "theoretical_usd": 0.0}, "rows": []},
    }


def build_board_merge() -> dict[str, Any]:
    board = build_local_board()
    err = None

    sessions, remotes = load_sessions_and_remotes()
    agy_spend, conv_usd = compute_agy_spend(sync_remotes=False)
    auto_workstreams: dict[str, dict[str, Any]] = {}
    coord_id = ""
    if AUTONOMOUS_037_PATH.exists():
        try:
            auto_data = json.loads(AUTONOMOUS_037_PATH.read_text(encoding="utf-8"))
            if isinstance(auto_data, dict):
                coord_id = str(auto_data.get("coordinator_id") or "").strip()
                if isinstance(auto_data.get("workstreams"), dict):
                    auto_workstreams = auto_data["workstreams"]
        except Exception:
            pass

    pkg_meta: dict[str, dict[str, Any]] = {}
    done_pkgs: set[str] = set()
    active_auto_pkgs: set[str] = set()
    seen_active_cids: set[str] = set()
    for ws in auto_workstreams.values():
        if not isinstance(ws, dict) or not ws.get("package"):
            continue
        pkg_id = str(ws["package"])
        pkg_meta[pkg_id] = ws
        st = str(ws.get("status") or "").lower()
        if st in ("done", "merged", "completed", "killed", "cancelled"):
            done_pkgs.add(pkg_id)
        elif st in ("implementing", "working", "running", "landing", "integrating"):
            active_auto_pkgs.add(pkg_id)
            for key in ("implementer_id", "researcher_id", "planner_id"):
                cid_val = str(ws.get(key) or "").strip()
                if cid_val:
                    seen_active_cids.add(cid_val)

    cols = {c["name"]: c for c in board.get("columns", []) if isinstance(c, dict) and "name" in c}
    running_col = cols.get("Running")
    parked_col = cols.get("Parked")
    landing_col = cols.get("Landing")
    done_col = cols.get("Done")
    if running_col is None:
        running_col = {"name": "Running", "count": 0, "more": 0, "cards": []}
        board.setdefault("columns", []).append(running_col)
    if landing_col is None:
        landing_col = {"name": "Landing", "count": 0, "more": 0, "cards": []}
        board.setdefault("columns", []).append(landing_col)
    if done_col is None:
        done_col = {"name": "Done", "count": 0, "more": 0, "cards": []}
        board.setdefault("columns", []).append(done_col)

    running_cards: list[dict[str, Any]] = list(running_col.get("cards") or [])
    by_pkg: dict[str, dict[str, Any]] = {
        str(c.get("id")): c for c in running_cards if isinstance(c, dict) and c.get("id")
    }
    landing_cards: list[dict[str, Any]] = list(landing_col.get("cards") or [])
    landing_ids: set[str] = {
        str(c.get("id")) for c in landing_cards if isinstance(c, dict) and c.get("id")
    }
    for c in done_col.get("cards") or []:
        if isinstance(c, dict) and c.get("id"):
            done_pkgs.add(str(c["id"]))

    def _remote_is_stale(info: dict[str, Any], pkg_id: str, now_ts: float) -> bool:
        if pkg_id in done_pkgs:
            return True
        if pkg_id in active_auto_pkgs:
            return False
        started = str(info.get("started_at") or "").strip()
        if not started:
            return False
        try:
            dt = datetime.fromisoformat(started)
            if dt.tzinfo is None:
                dt = dt.replace(tzinfo=timezone.utc)
            return (now_ts - dt.timestamp()) > 4 * 3600
        except Exception:
            return False

    now_epoch = time.time()
    active_entries: list[dict[str, Any]] = []
    landing_entries: list[dict[str, Any]] = []
    seen_landing_pkgs: set[str] = set()
    seen_active_pkgs: set[str] = set()
    for pkg_id, info in remotes.items():
        if not isinstance(info, dict):
            continue
        if _remote_is_stale(info, pkg_id, now_epoch):
            continue
        st = str(info.get("status", "working") or "working").lower()
        entry = {"pkg_id": pkg_id, "host": info.get("host", "remote"), **info}
        rem_cid = str(info.get("conv_id") or info.get("conversationId") or "").strip()
        if st in ("landing", "integrating"):
            landing_entries.append(entry)
            seen_landing_pkgs.add(pkg_id)
            if rem_cid:
                seen_active_cids.add(rem_cid)
        elif st in ("working", "running", "active"):
            active_entries.append(entry)
            seen_active_pkgs.add(pkg_id)
            if rem_cid:
                seen_active_cids.add(rem_cid)

    for ws in auto_workstreams.values():
        if not isinstance(ws, dict) or not ws.get("package"):
            continue
        pkg_id = str(ws["package"])
        st = str(ws.get("status") or "").lower()
        base = {
            "spec": "037",
            "pkg_id": pkg_id,
            "item": ws.get("backlog_id") or "",
            "title": ws.get("title") or pkg_id,
            "host": ws.get("host") or "local",
            "status": st,
            "commit": ws.get("commit") or "",
            "model": ws.get("model") or "inherit",
            "conv_id": ws.get("implementer_id") or "",
        }
        if st in ("landing", "integrating") and pkg_id not in seen_landing_pkgs:
            landing_entries.append(base)
            seen_landing_pkgs.add(pkg_id)
        elif st in ("implementing", "working", "running") and pkg_id not in seen_landing_pkgs and pkg_id not in seen_active_pkgs:
            active_entries.append({**base, "status": "working"})
            seen_active_pkgs.add(pkg_id)

    for cid, sess in sessions.items():
        if not isinstance(sess, dict):
            continue
        if sess.get("status") not in ("working", "running"):
            continue
        if coord_id and str(cid) == coord_id:
            continue
        if str(cid) in seen_active_cids:
            continue
        if str(cid).startswith("pending:"):
            ce = sess.get("_created_epoch")
            if not isinstance(ce, (int, float)) or (now_epoch - float(ce)) > 120.0:
                continue
        hb = sess.get("_heartbeat_epoch")
        if isinstance(hb, (int, float)) and (now_epoch - float(hb)) > 1800.0:
            continue
        pkg_id = sess.get("pkg_id")
        if pkg_id and (pkg_id in done_pkgs or pkg_id in seen_landing_pkgs or pkg_id in seen_active_pkgs):
            continue
        if pkg_id:
            seen_active_pkgs.add(pkg_id)
        seen_active_cids.add(str(cid))
        # Only put named packages or active subagents cleanly as cards (or coordinator session).
        active_entries.append({"conv_id": cid, **sess})

    def _item_for(ent: dict[str, Any], pkg_id: str | None) -> str:
        item = str(ent.get("item") or ent.get("backlog_id") or "").strip()
        if not item and pkg_id and pkg_id in pkg_meta:
            item = str(pkg_meta[pkg_id].get("backlog_id") or "").strip()
        if not item:
            hay = f"{ent.get('title') or ''} {ent.get('role') or ''}"
            m = BACKLOG_ID_RE.search(hay)
            if m:
                item = m.group(1)
        return item

    allowed_specs = local_spec_codes()
    active_pkg_ids: set[str] = set()
    for ent in active_entries:
        ent_spec = str(ent.get("spec") or "").strip()
        if ent_spec and ent_spec not in allowed_specs:
            continue
        pkg_id = ent.get("pkg_id")
        if pkg_id and pkg_id in seen_landing_pkgs:
            continue
        cid = str(ent.get("conv_id") or "")
        usd_val = round(conv_usd.get(cid, 0.0), 4) if cid in conv_usd else None
        host = ent.get("host") or "local"
        model = ent.get("model") or "inherit"
        item = _item_for(ent, pkg_id)
        if pkg_id:
            active_pkg_ids.add(pkg_id)
        if pkg_id and pkg_id in by_pkg:
            card = by_pkg[pkg_id]
            card["runtime"] = "agy"
            card["model"] = model
            if item and not card.get("item"):
                card["item"] = item
            if cid:
                card["agy_conv_id"] = cid
            if usd_val is not None:
                card["agy_usd"] = usd_val
            card["host"] = host
            card["state"] = ent.get("status") or card.get("state") or "working"
            if ent.get("started_at"):
                card["started"] = ent["started_at"]
            if ent.get("seen_at"):
                card["checked"] = ent["seen_at"]
        elif pkg_id:
            new_card = {
                "spec": ent.get("spec") or "037",
                "id": pkg_id,
                "item": item,
                "title": ent.get("title") or ent.get("role") or pkg_id,
                "role": ent.get("role") or "",
                "started": ent.get("started_at") or "",
                "seen": ent.get("seen_at") or "",
                "state": ent.get("status") or "working",
                "host": host,
                "runtime": "agy",
                "model": model,
                "agy_conv_id": cid,
                "agy_usd": usd_val,
                "reach": "live",
            }
            running_cards.append(new_card)
            by_pkg[pkg_id] = new_card

    for ent in landing_entries:
        pkg_id = str(ent.get("pkg_id") or "")
        if not pkg_id or pkg_id in landing_ids:
            continue
        cid = str(ent.get("conv_id") or "")
        usd_val = round(conv_usd.get(cid, 0.0), 4) if cid in conv_usd else None
        card = {
            "spec": ent.get("spec") or "037",
            "id": pkg_id,
            "item": _item_for(ent, pkg_id),
            "title": ent.get("title") or pkg_id,
            "host": ent.get("host") or "local",
            "runtime": "agy",
            "model": ent.get("model") or "inherit",
            "state": ent.get("status") or "landing",
            "commit": ent.get("commit") or "",
            "agy_conv_id": cid,
            "agy_usd": usd_val,
        }
        landing_cards.append(card)
        landing_ids.add(pkg_id)

    if seen_landing_pkgs:
        running_cards = [
            c for c in running_cards
            if not (isinstance(c, dict) and c.get("id") in seen_landing_pkgs)
        ]

    done_cards: list[dict[str, Any]] = list(done_col.get("cards") or [])
    existing_done_ids: set[str] = {
        str(c.get("id")) for c in done_cards if isinstance(c, dict) and c.get("id")
    }
    explorer_done: list[dict[str, Any]] = []
    for ws in reversed(list(auto_workstreams.values())):
        if not isinstance(ws, dict):
            continue
        pkg_id = str(ws.get("package") or "")
        commit = str(ws.get("commit") or "").strip()
        if str(ws.get("status") or "").lower() != "done" or not pkg_id or not commit:
            continue
        if pkg_id in existing_done_ids:
            continue
        done_card: dict[str, Any] = {
            "spec": "037",
            "id": pkg_id,
            "item": ws.get("backlog_id") or "",
            "title": ws.get("title") or pkg_id,
            "host": ws.get("host") or "local",
            "runtime": "agy",
            "commit": commit,
        }
        ws_usd = 0.0
        has_ws_usd = False
        for key in ("conv_id", "implementer_id", "researcher_id", "planner_id"):
            cid_val = str(ws.get(key) or "").strip()
            if cid_val and cid_val in conv_usd:
                ws_usd += conv_usd[cid_val]
                has_ws_usd = True
        if has_ws_usd:
            done_card["agy_usd"] = round(ws_usd, 4)
        explorer_done.append(done_card)
        existing_done_ids.add(pkg_id)
    if explorer_done:
        done_col["count"] = int(done_col.get("count") or len(done_cards)) + len(explorer_done)
        done_col["cards"] = (explorer_done + done_cards)[:12]
    for card in done_col.get("cards") or []:
        if not isinstance(card, dict) or "agy_usd" in card:
            continue
        pkg_id = str(card.get("id") or "")
        ws = pkg_meta.get(pkg_id)
        if not isinstance(ws, dict):
            continue
        ws_usd = 0.0
        has_ws_usd = False
        for key in ("conv_id", "implementer_id", "researcher_id", "planner_id"):
            cid_val = str(ws.get(key) or "").strip()
            if cid_val and cid_val in conv_usd:
                ws_usd += conv_usd[cid_val]
                has_ws_usd = True
        if has_ws_usd:
            card["agy_usd"] = round(ws_usd, 4)
            card["runtime"] = "agy"
            if not card.get("host") and ws.get("host"):
                card["host"] = ws["host"]

    hide_from_parked = active_pkg_ids | seen_landing_pkgs
    if parked_col is not None and hide_from_parked:
        new_parked = [
            c for c in (parked_col.get("cards") or [])
            if not (isinstance(c, dict) and c.get("id") in hide_from_parked)
        ]
        parked_col["cards"] = new_parked
        parked_col["count"] = len(new_parked)

    running_col["cards"] = running_cards
    running_col["count"] = len(running_cards)
    landing_col["cards"] = landing_cards
    landing_col["count"] = len(landing_cards)

    board["agy"] = {
        "active_count": len(active_entries),
        "remotes_synced_at": agy_spend.get("remotes_synced_at"),
        "total_agy_usd": agy_spend.get("total_usd", 0.0),
    }
    return board


def build_progress_merge(sync_remotes: bool = False) -> dict[str, Any]:
    harness = build_local_progress()
    err = None
    agy, _ = compute_agy_spend(sync_remotes=sync_remotes, auto_sync_if_stale=False)
    now_iso = datetime.now(timezone.utc).astimezone().isoformat(timespec="seconds")
    return {
        "harness": harness,
        "harness_error": err,
        "agy": agy,
        "fetched_at": now_iso,
    }


def _fmt_int(n: int) -> str:
    return f"{int(n):,}"


def _fmt_usd(val: float | None) -> str:
    if val is None:
        return "unpriced"
    return f"${val:,.2f}"


def render_markdown(sync_remotes: bool = False) -> str:
    agy, _ = compute_agy_spend(sync_remotes=sync_remotes, auto_sync_if_stale=False)
    lines: list[str] = []
    lines.append("### Antigravity Theoretical Spend")
    lines.append("")
    lines.append("| spec | theoretical | sessions | turns | input | cache reads | output | cached |")
    lines.append("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    for r in agy["by_spec"]:
        lines.append(
            f"| {r['spec']} | {_fmt_usd(r['usd'])} | {_fmt_int(r['sessions'])} | "
            f"{_fmt_int(r['turns'])} | {_fmt_int(r['input_tokens'])} | "
            f"{_fmt_int(r['cache_read_tokens'])} | {_fmt_int(r['output_tokens'])} | "
            f"{r['cached_percent']:.1f}% |"
        )
    if agy["by_model"]:
        lines.append("")
        lines.append("| model | host | rates ($/1M in/cached/out) | turns | theoretical |")
        lines.append("| --- | --- | --- | ---: | ---: |")
        for m in agy["by_model"]:
            rates = m.get("rates")
            rate_str = (
                f"${rates['input']:.2f} / ${rates['cached_input']:.3f} / ${rates['output']:.2f}"
                if rates
                else "unpriced"
            )
            lines.append(
                f"| {m['model']} | {m['host']} | {rate_str} | {_fmt_int(m['turns'])} | {_fmt_usd(m['usd'])} |"
            )
    if agy["unpriced_tokens"] > 0:
        lines.append("")
        lines.append(
            f"> **Unpriced:** {_fmt_int(agy['unpriced_turns'])} turns / {_fmt_int(agy['unpriced_tokens'])} tokens "
            f"({', '.join(agy['unpriced_models'])}) omitted from USD totals per route_prices.toml."
        )
    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description="Antigravity DDON telemetry and billing")
    parser.add_argument("--board-merge", action="store_true")
    parser.add_argument("--progress-merge", action="store_true")
    parser.add_argument("--markdown", action="store_true")
    parser.add_argument("--sync-remotes", action="store_true")
    args = parser.parse_args()

    if args.board_merge:
        sys.stdout.write(json.dumps(build_board_merge()))
        return 0
    if args.progress_merge:
        sys.stdout.write(json.dumps(build_progress_merge(sync_remotes=args.sync_remotes)))
        return 0
    if args.markdown:
        sys.stdout.write(render_markdown(sync_remotes=args.sync_remotes))
        return 0

    parser.print_help()
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
