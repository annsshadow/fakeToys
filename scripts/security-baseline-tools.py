#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""C25 supply-chain helper: lock consistency, gitleaks/pip-audit baseline guards and liveness, SBOM and SBOM diff."""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
BASELINE = ROOT / ".gitleaks.baseline.json"
REPORT = ROOT / ".gitleaks-report.json"
PIP_AUDIT_BASELINE = ROOT / "pip-audit-baseline.json"
LOCK = ROOT / "augmentor" / "requirements.lock.json"
REQ_INCLUDE = re.compile(r"^\s*-r\s+(.+?)\s*$")
REQ_LINE = re.compile(
    r"^\s*([A-Za-z0-9][A-Za-z0-9._-]*)(?:\[[^\]]+\])?\s*(?:[=<>!~].*)?$"
)
LOCAL_PATH = re.compile(r"^\s*[-./]")


def parse_requirements(path: Path, seen: set[Path] | None = None) -> list[str]:
    """Return package names from a requirements file, resolving `-r` includes."""
    seen = set() if seen is None else seen
    path = path.resolve()
    if path in seen:
        return []
    seen.add(path)
    if not path.is_file():
        raise ValueError(f"requirements 文件不存在: {path.relative_to(ROOT)}")
    names: list[str] = []
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        include = REQ_INCLUDE.match(line)
        if include:
            names.extend(parse_requirements(path.parent / include.group(1), seen))
            continue
        if LOCAL_PATH.match(line) or line.startswith(("--", "-e", "-c", "-f", "-i")):
            continue
        match = REQ_LINE.match(line)
        if match:
            name = match.group(1).lower().replace("_", "-")
            if name not in names:
                names.append(name)
    return names


def load_json(path: Path) -> list[dict[str, Any]]:
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError as exc:
        raise ValueError(f"文件不存在: {path.relative_to(ROOT)}") from exc
    except json.JSONDecodeError as exc:
        raise ValueError(f"JSON 解析失败: {path.relative_to(ROOT)}: {exc}") from exc
    if not isinstance(payload, list):
        raise ValueError(f"期望 JSON 数组: {path.relative_to(ROOT)}")
    return [item for item in payload if isinstance(item, dict)]


def finding_id(item: dict[str, Any]) -> tuple[Any, ...]:
    return (
        item.get("RuleID"),
        item.get("File"),
        item.get("Commit"),
        item.get("Secret"),
        item.get("Match"),
        item.get("StartLine"),
        item.get("EndLine"),
        item.get("StartColumn"),
        item.get("EndColumn"),
    )


def baseline_guard() -> int:
    baseline = load_json(BASELINE)
    report = load_json(REPORT)
    baseline_ids = {finding_id(item) for item in baseline}
    new = [item for item in report if finding_id(item) not in baseline_ids]
    if new:
        print(f"::error::gitleaks found {len(new)} new finding(s); baseline accepts reviewed findings only", file=sys.stderr)
        for item in new[:20]:
            print(
                f"  {item.get('File')}:{item.get('StartLine')} {item.get('RuleID')}",
                file=sys.stderr,
            )
        return 1
    print(
        f"gitleaks baseline OK: {len(report)} finding(s), "
        f"{len(baseline_ids)} baseline entry/entries"
    )
    return 0


def _display(path: Path) -> str:
    """报错用的路径写法：仓内用相对路径，仓外用绝对路径（`--baseline` 可指临时副本）"""
    try:
        return str(path.resolve().relative_to(ROOT))
    except ValueError:
        return str(path)


def _load_pip_audit_json(path: Path) -> Any:
    """读 pip-audit 的 JSON 文件

    pip-audit 报告与基线文件的顶层都是**对象**（报告是
    `{"dependencies": [...], "fixes": []}`），不是 `load_json` 只接受的数组，
    所以这一族单独一只读法，形状由各自的消费者判。
    """
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError as exc:
        raise ValueError(f"文件不存在: {_display(path)}") from exc
    except json.JSONDecodeError as exc:
        raise ValueError(f"JSON 解析失败: {_display(path)}: {exc}") from exc


def pip_audit_identities(report: Any) -> set[tuple[str, str, str]]:
    """从 pip-audit 报告里取 `(package, version, id)` 身份集合

    同一 id 在报告里可能出现多次（实测 chromadb 的 PYSEC-2026-311 出现 2 次），
    身份是集合 ⇒ 重复不改变读数。
    """
    if not isinstance(report, dict) or not isinstance(report.get("dependencies"), list):
        raise ValueError("pip-audit 报告格式不对：顶层须为含 dependencies 数组的对象")
    identities: set[tuple[str, str, str]] = set()
    for dep in report["dependencies"]:
        if not isinstance(dep, dict):
            continue
        name, version = dep.get("name"), dep.get("version")
        for vuln in dep.get("vulns") or []:
            if isinstance(vuln, dict) and vuln.get("id"):
                identities.add((str(name), str(version), str(vuln["id"])))
    return identities


def load_pip_audit_baseline(path: Path) -> list[dict[str, Any]]:
    """读 pip-audit 基线（顶层对象里的 `entries` 数组）"""
    payload = _load_pip_audit_json(path)
    if not isinstance(payload, dict) or not isinstance(payload.get("entries"), list):
        raise ValueError(
            f"pip-audit 基线格式不对：顶层须为含 entries 数组的对象: {_display(path)}"
        )
    return [entry for entry in payload["entries"] if isinstance(entry, dict)]


def _baseline_identity(entry: dict[str, Any]) -> tuple[str, str, str]:
    return (str(entry.get("package")), str(entry.get("version")), str(entry.get("id")))


def pip_audit_guard(report_path: Path, baseline_path: Path = PIP_AUDIT_BASELINE) -> int:
    """pip-audit 报告对已复核基线：基线外的新条目必红，消失的条目只提示"""
    try:
        findings = pip_audit_identities(_load_pip_audit_json(report_path))
        baseline = load_pip_audit_baseline(baseline_path)
    except (ValueError, OSError) as exc:
        print(f"::error::{exc}", file=sys.stderr)
        return 1

    # 基线是「已复核」的登记簿：只贴 id 不写理由/日期的条目不算复核过。
    incomplete = [
        entry for entry in baseline
        if not str(entry.get("reason") or "").strip()
        or not str(entry.get("reviewed") or "").strip()
    ]
    if incomplete:
        print(
            f"::error::pip-audit 基线有 {len(incomplete)} 条缺 reason/reviewed，"
            f"请补写可核验的事实与复核日期: {_display(baseline_path)}",
            file=sys.stderr,
        )
        for entry in incomplete[:20]:
            print(
                f"  {entry.get('package')} {entry.get('version')} {entry.get('id')}",
                file=sys.stderr,
            )
        return 1

    baseline_ids = {_baseline_identity(entry) for entry in baseline}
    new = sorted(findings - baseline_ids)
    if new:
        print(
            f"::error::pip-audit found {len(new)} finding(s) not in the reviewed baseline",
            file=sys.stderr,
        )
        for package, version, vuln_id in new[:20]:
            print(f"  {package} {version} {vuln_id}", file=sys.stderr)
        return 1

    # 上限基线：修好或上游发版后必须回来删条目，所以「少了」只提示、不判红
    # （与 laiyipao 的 check-counts 在 total < limit 时的口径一致）。
    stale = sorted(baseline_ids - findings)
    if stale:
        print(
            f"::notice::pip-audit 基线有 {len(stale)} 条已不再出现在报告里，"
            f"请更新 {_display(baseline_path)}（修好或上游发版后删条目）",
            file=sys.stderr,
        )
        for package, version, vuln_id in stale[:20]:
            print(f"  {package} {version} {vuln_id}", file=sys.stderr)

    print(
        f"pip-audit baseline OK: {len(findings)} finding(s), "
        f"{len(baseline_ids)} baseline entry/entries"
    )
    return 0


def pip_audit_liveness(report_path: Path,
                       baseline_path: Path = PIP_AUDIT_BASELINE) -> int:
    """核对基线条目还活着：仍在报告里，且上游仍无修复版本。

    基线是**上限**而不是永久豁免。没有这一道，上游发了修复版、或条目从依赖树
    里消失之后，基线只会越来越长，而 `pip-audit-guard` 依然放行。

    报告缺失按 **SKIP** 处理（exit 0 + `::notice::`）：本机常常没有 pip-audit
    产物（它要联网装依赖），那是「没跑」而不是「跑挂了」。报告在场但不是
    合法 JSON 则照常判红——那是产物坏了，不该被当成离线。
    """
    if not report_path.exists():
        print(
            f"::notice::没有 pip-audit 报告（{_display(report_path)}），"
            "跳过基线存活性核对（离线时不误红）",
            file=sys.stderr,
        )
        return 0
    try:
        report = _load_pip_audit_json(report_path)
        baseline = load_pip_audit_baseline(baseline_path)
    except (ValueError, OSError) as exc:
        print(f"::error::{exc}", file=sys.stderr)
        return 1
    if not isinstance(report, dict) or not isinstance(report.get("dependencies"), list):
        print("::error::pip-audit 报告格式不对：顶层须为含 dependencies 数组的对象", file=sys.stderr)
        return 1

    # 身份 → 那条 vuln（同一 id 重复出现时以后者为准，fix_versions 相同）
    found: dict[tuple[str, str, str], dict[str, Any]] = {}
    for dep in report["dependencies"]:
        if not isinstance(dep, dict):
            continue
        for vuln in dep.get("vulns") or []:
            if isinstance(vuln, dict) and vuln.get("id"):
                found[(str(dep.get("name")), str(dep.get("version")), str(vuln["id"]))] = vuln

    failures: list[tuple[tuple[str, str, str], str]] = []
    for entry in baseline:
        identity = _baseline_identity(entry)
        vuln = found.get(identity)
        if vuln is None:
            failures.append((identity, "条目已不在当前报告里（依赖树或上游变了）"))
            continue
        fixes = vuln.get("fix_versions") or []
        if fixes:
            failures.append((identity, "上游已发布修复版本 " + ", ".join(map(str, fixes))))

    if failures:
        print(
            f"::error::pip-audit 基线有 {len(failures)} 条已失效，"
            f"请升级依赖并更新 {_display(baseline_path)}",
            file=sys.stderr,
        )
        for (package, version, vuln_id), why in failures[:20]:
            print(f"  {package} {version} {vuln_id}: {why}", file=sys.stderr)
        return 1

    print(
        f"pip-audit baseline liveness OK: {len(baseline)} entry/entries "
        "still present and unpatchable"
    )
    return 0


def lock_check() -> int:
    """Direct requirements names must match the committed generated lock file."""
    requirements = sorted((ROOT / "augmentor").glob("requirements*.txt"))
    if not requirements:
        print("::error::未找到 augmentor/requirements*.txt，无法检查 Python 锁一致性", file=sys.stderr)
        return 1
    try:
        lock = json.loads(LOCK.read_text(encoding="utf-8"))
    except FileNotFoundError as exc:
        print(
            "::error::缺少 augmentor/requirements.lock.json；请先运行 "
            "scripts/generate-python-lock.py 生成锁文件并提交，再用 pip-audit 审计",
            file=sys.stderr,
        )
        return 1
    except json.JSONDecodeError as exc:
        print(f"::error::requirements.lock.json 解析失败: {exc}", file=sys.stderr)
        return 1
    if not isinstance(lock, dict):
        print("::error::requirements.lock.json 顶层必须是对象", file=sys.stderr)
        return 1
    failures: list[str] = []
    for path in requirements:
        # 与 scripts/generate-python-lock.py 同一口径：CRLF 与 LF 同哈希，
        # 否则锁文件只在一种检出方式下一致（CI 是 LF）。
        digest = hashlib.sha256(path.read_bytes().replace(b"\r\n", b"\n")).hexdigest()
        names = parse_requirements(path)
        entry = lock.get(path.name)
        if not isinstance(entry, dict):
            failures.append(f"{path.name}: 锁文件缺少条目")
            continue
        if entry.get("sha256") != digest:
            failures.append(f"{path.name}: requirements 内容已变，请重新生成锁文件")
        locked = entry.get("packages")
        if not isinstance(locked, list):
            failures.append(f"{path.name}: 锁文件 packages 必须是数组")
            continue
        expected = {str(name).lower().replace("_", "-") for name in names}
        actual = {str(name).lower().replace("_", "-") for name in locked}
        if expected != actual:
            missing = sorted(expected - actual)
            extra = sorted(actual - expected)
            failures.append(
                f"{path.name}: 直接依赖不一致 missing={missing} extra={extra}"
            )
    if failures:
        for failure in failures:
            print(f"::error::Python lock consistency: {failure}", file=sys.stderr)
        return 1
    print(
        f"Python lock consistency OK: {len(requirements)} requirements file(s) "
        f"match augmentor/requirements.lock.json"
    )
    return 0


SBOM_PATH = ROOT / "sbom.cdx.json"
CARGO_LOCK = ROOT / "oa4rust" / "backend" / "Cargo.lock"


def discover_lockfiles(name: str) -> list[Path]:
    """仓库里所有被 git 跟踪的 `name` 锁文件，按路径排序。

    # 为什么是发现式而不是写死清单

    写死清单时，新增一棵依赖树会**静默**不进 SBOM：t299 实测
    `docs/site/go.sum`（oink）与 `laiyipao/miniapp/pnpm-lock.yaml`
    （@dcloudio）都从未被收集。漏掉不会报错，只会让供应链覆盖慢慢失真。

    用 `git ls-files` 而不是文件系统遍历：只看被跟踪的文件，
    不会被 vendor/、node_modules/ 或本地临时副本混进来。
    """
    try:
        completed = subprocess.run(
            ["git", "ls-files", "--", name, f"*/{name}"],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
        )
    except (OSError, subprocess.CalledProcessError) as exc:
        raise RuntimeError(f"git ls-files 失败，无法发现 {name}: {exc}") from exc
    paths: list[Path] = []
    for line in completed.stdout.splitlines():
        rel = line.strip().replace("\\", "/")
        if not rel:
            continue
        # git ls-files 只给被跟踪的文件，这里再防一手显式的 vendor/ 与 node_modules/。
        parts = rel.split("/")
        if "vendor" in parts or "node_modules" in parts:
            continue
        paths.append(ROOT / rel)
    return sorted(dict.fromkeys(paths))


# 所有被跟踪的 go.sum / pnpm-lock.yaml（发现式，见 discover_lockfiles）。
GO_SUMS = discover_lockfiles("go.sum")
PNPM_LOCKS = tuple(discover_lockfiles("pnpm-lock.yaml"))


def cargo_sbom_components() -> list[dict[str, Any]]:
    """Cargo.lock 的 [[package]] 块：name + version + checksum（有则带）。"""
    if not CARGO_LOCK.is_file():
        return []
    components: list[dict[str, Any]] = []
    block: dict[str, str] = {}
    lines = CARGO_LOCK.read_text(encoding="utf-8").splitlines() + ["[[package]]"]
    for raw in lines:
        line = raw.strip()
        if line == "[[package]]":
            name, version = block.get("name"), block.get("version")
            if name and version:
                component: dict[str, Any] = {
                    "bom-ref": f"cargo:{name}@{version}",
                    "type": "library",
                    "name": name,
                    "version": version,
                }
                checksum = block.get("checksum")
                if checksum:
                    component["hashes"] = [{"alg": "SHA-256", "content": checksum}]
                components.append(component)
            block = {}
        elif "=" in line and not line.startswith("#"):
            key, _, value = line.partition("=")
            block[key.strip()] = value.strip().strip('"')
    return components


def go_sbom_components() -> list[dict[str, Any]]:
    """全部 go.sum：同一 module@version 只出一条（真实模块 hash 优先于 /go.mod hash）。

    遍历 GO_SUMS（发现式）：docs/site/go.sum 与 laiyipao/server/go.sum 都算。
    不同 go.sum 里同名模块的**不同版本**各自成条（bom-ref 带版本），不会互相覆盖；
    同名同版本只保留一条（本来就是同一个组件）。
    """
    seen: dict[tuple[str, str], str] = {}
    for go_sum in GO_SUMS:
        if not go_sum.is_file():
            continue
        for raw in go_sum.read_text(encoding="utf-8").splitlines():
            parts = raw.split()
            if len(parts) < 2:
                continue
            module, version = parts[0], parts[1]
            mod_only = version.endswith("/go.mod")
            if mod_only:
                version = version[: -len("/go.mod")]
            key = (module, version)
            if key not in seen or not mod_only:
                seen[key] = parts[2] if len(parts) > 2 else ""
    return [
        {
            "bom-ref": f"go:{module}@{version}",
            "type": "library",
            "name": module,
            "version": version,
        }
        for module, version in sorted(seen)
    ]


def pnpm_sbom_components() -> list[dict[str, Any]]:
    """全部 pnpm-lock.yaml 的 packages 键（name@version）。

    遍历 PNPM_LOCKS（发现式）：根、oa4rust、laiyipao/admin、laiyipao/miniapp 都算。

    用 PyYAML 解析（lock 本身就是 YAML）。若 YAML 损坏（例如上游合入冲突标记）或
    packages 不是映射（旧/新格式漂移），退化为正则提取 `/name@version` 形键并打印
    提示——这是退化口径，宁可少收也不猜。
    """
    try:
        import yaml
    except ImportError as exc:  # pragma: no cover - CI 的 sbom job 会装 PyYAML
        raise RuntimeError("解析 pnpm-lock.yaml 需要 PyYAML：pip install pyyaml") from exc
    components: list[dict[str, Any]] = []
    for path in PNPM_LOCKS:
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8")
        try:
            payload = yaml.safe_load(text) or {}
        except yaml.YAMLError as exc:
            print(
                f"WARN: {path.relative_to(ROOT)} YAML 解析失败，退化为正则提取：{exc}",
                file=sys.stderr,
            )
            payload = {}
        packages = payload.get("packages") if isinstance(payload, dict) else None
        keys: list[str] = []
        if isinstance(packages, dict):
            keys = [str(key) for key in packages]
        else:
            print(
                f"WARN: {path.relative_to(ROOT)} 的 packages 不是映射，退化为正则提取",
                file=sys.stderr,
            )
            keys = [
                f"/{m.group(1)}@{m.group(2)}"
                for m in re.finditer(
                    r"(?m)^\s+'?/?((?:@[^/\s'@]+/)?[^@\s'/]+)@([^:\s']+?)'?:\s*$",
                    text,
                )
            ]
        for key in keys:
            entry = key.lstrip("/").split("(", 1)[0]  # 去 peer 后缀
            if "@" not in entry:
                continue
            name, version = entry.rsplit("@", 1)
            if not name or not version:
                continue
            components.append(
                {
                    "bom-ref": f"npm:{name}@{version}",
                    "type": "library",
                    "name": name,
                    "version": version,
                }
            )
    return components


def python_sbom_components() -> list[dict[str, Any]]:
    """augmentor/requirements.lock.json 的直接依赖名。

    口径限制（不是解析失败）：lock 只记名字与 requirements 的 sha256，仓库里没有
    解析后的版本号，所以不写 version（CycloneDX 的 version 可选），也不编造版本。
    要版本只能在 CI 里真跑 pip 解析（本任务明确不引入）。
    """
    if not LOCK.is_file():
        return []
    payload = json.loads(LOCK.read_text(encoding="utf-8"))
    names: set[str] = set()
    for entry in payload.values():
        for name in (entry or {}).get("packages") or []:
            names.add(str(name).lower().replace("_", "-"))
    return [
        {"bom-ref": f"pypi:{name}", "type": "library", "name": name}
        for name in sorted(names)
    ]


def application_sbom_components() -> list[dict[str, Any]]:
    """本仓库自己的 5 个 application 产物（保留原 bom-ref 形状）。"""
    targets = [
        ("npm/root", ROOT / "package.json"),
        ("npm/oa4rust", ROOT / "oa4rust" / "package.json"),
        ("npm/augmentor-web", ROOT / "augmentor" / "web" / "package.json"),
        ("npm/laiyipao-admin", ROOT / "laiyipao" / "admin" / "package.json"),
        ("npm/laiyipao-miniapp", ROOT / "laiyipao" / "miniapp" / "package.json"),
    ]
    components: list[dict[str, Any]] = []
    for kind, path in targets:
        if not path.is_file():
            continue
        try:
            payload = json.loads(path.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            continue
        # 根 package.json 没有 name；若回退到 checkout 目录名，SBOM 会随本地
        # worktree 与 CI 路径不同而漂移。根产物固定用仓库名，子项目保持原回退。
        fallback_name = "fakeToys" if kind == "npm/root" else path.parent.name
        name = payload.get("name") or fallback_name
        version = payload.get("version") or "0.0.0"
        components.append(
            {
                "bom-ref": f"{kind}:{name}",
                "type": "application",
                "name": str(name),
                "version": str(version),
            }
        )
    return components


def sbom_components() -> list[dict[str, Any]]:
    """全部组件，按 bom-ref 去重后排序（确定性）。"""
    components = (
        cargo_sbom_components()
        + go_sbom_components()
        + pnpm_sbom_components()
        + python_sbom_components()
        + application_sbom_components()
    )
    unique = {component["bom-ref"]: component for component in components}
    return [unique[ref] for ref in sorted(unique)]


def render_sbom() -> str:
    """渲染 SBOM 文本：无时间戳、无随机 serialNumber、无绝对路径。"""
    return (
        json.dumps(
            {
                "bomFormat": "CycloneDX",
                "specVersion": "1.6",
                "version": 1,
                "components": sbom_components(),
            },
            ensure_ascii=False,
            indent=2,
        )
        + "\n"
    )


def build_sbom() -> int:
    """生成真实依赖清单的 CycloneDX SBOM，并自检确定性（两次独立生成逐字节一致）。"""
    first = render_sbom()
    second = render_sbom()
    if first != second:
        print(
            "::error::SBOM 生成不确定：同一输入两次生成结果不同",
            file=sys.stderr,
        )
        return 1
    # newline="\n"：固定行尾，Windows 本地生成与 CI（Linux）逐字节一致。
    SBOM_PATH.write_text(first, encoding="utf-8", newline="\n")
    # 机器可读输出走 stdout、人类摘要走 stderr：
    # `python ... sbom > sbom.json` 得到的必须是可解析的 SBOM，
    # 而不是一行摘要（验收/管道消费都是按这个口径写的）。
    sys.stdout.write(first)
    sys.stdout.flush()
    components = sbom_components()
    kinds: dict[str, int] = {}
    for component in components:
        prefix = component["bom-ref"].split(":", 1)[0].rstrip("/")
        if component["type"] == "application":
            prefix = "application"
        kinds[prefix] = kinds.get(prefix, 0) + 1
    detail = ", ".join(f"{key}={value}" for key, value in sorted(kinds.items()))
    print(
        f"SBOM written: {SBOM_PATH.relative_to(ROOT)} "
        f"({len(components)} component(s): {detail})",
        file=sys.stderr,
    )
    if any(component["bom-ref"].startswith("pypi:") for component in components):
        print(
            "注：pypi 组件无 version 是口径限制（augmentor/requirements.lock.json "
            "只记包名与 sha256），不是解析失败。",
            file=sys.stderr,
        )
    return 0


def load_sbom_components(path: Path) -> dict[str, dict[str, Any]]:
    """读一份 CycloneDX SBOM 的 bom-ref → component 映射。"""
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError as exc:
        raise ValueError(f"SBOM 文件不存在: {path}") from exc
    except json.JSONDecodeError as exc:
        raise ValueError(f"SBOM 不是合法 JSON: {path}: {exc}") from exc
    components = payload.get("components") if isinstance(payload, dict) else None
    if not isinstance(components, list):
        raise ValueError(f"{path}: 不是 CycloneDX SBOM（缺少 components 数组）")
    result: dict[str, dict[str, Any]] = {}
    for component in components:
        if isinstance(component, dict) and component.get("bom-ref"):
            result[str(component["bom-ref"])] = component
    return result


def sbom_diff(base_path: Path, head_path: Path) -> int:
    """两份 SBOM 的组件集合差（按 bom-ref）。

    输出一行一个组件：`+ <bom-ref> (type=..., version=...)` 为新增，
    `- ...` 为删除。语义与 `git diff --exit-code` 一致：无变化 exit 0，
    有变化 exit 1（可直接当 CI 判据），参数/文件错误 exit 2。
    """
    base = load_sbom_components(base_path)
    head = load_sbom_components(head_path)
    added = sorted(set(head) - set(base))
    removed = sorted(set(base) - set(head))
    if not added and not removed:
        print("SBOM 组件无变化（base 与 head 的 bom-ref 集合相同）")
        return 0
    for ref in added:
        component = head[ref]
        print(f"+ {ref} (type={component.get('type')}, version={component.get('version', '-')})")
    for ref in removed:
        component = base[ref]
        print(f"- {ref} (type={component.get('type')}, version={component.get('version', '-')})")
    print(f"SBOM 组件变化：新增 {len(added)}，删除 {len(removed)}")
    return 1


ACCEPTED_ADDITIONS = ROOT / "scripts" / "sbom-accepted-additions.json"


def component_identity(component: dict[str, Any]) -> tuple[str, str]:
    """组件的（生态前缀, name）：`npm:@emnapi/core@2.0.0` → ("npm", "@emnapi/core")。

    判据按它而不是 bom-ref：bom-ref 含版本，同一包升级会被误判成「新增」。
    """
    ref = str(component.get("bom-ref") or "")
    ecosystem = ref.split(":", 1)[0] if ":" in ref else ""
    return ecosystem, str(component.get("name") or "")


def is_external_dependency(component: dict[str, Any]) -> bool:
    """该组件是不是「外部依赖」。

    两类不算是：
    - type=application：本仓库自己的 application 产物（如 npm/root:fakeToys）；
    - cargo 且没有 hashes：workspace 内部 crate（registry 依赖都带 checksum，
      见 cargo_sbom_components 的 checksum 字段）。
    """
    if component.get("type") == "application":
        return False
    ecosystem, _ = component_identity(component)
    if ecosystem == "cargo" and not component.get("hashes"):
        return False
    return True


def load_accepted_additions(path: Path) -> dict[tuple[str, str], dict[str, Any]]:
    """已复核接受的新增外部依赖：{(ecosystem, name): 条目}。

    只做**精确匹配**：name 里出现 `*` / `?` 直接报错，不允许通配豁免。
    """
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        return {}
    except json.JSONDecodeError as exc:
        raise ValueError(f"已复核清单不是合法 JSON: {path}: {exc}") from exc
    entries = payload.get("accepted") if isinstance(payload, dict) else None
    if not isinstance(entries, list):
        raise ValueError(f'{path}: 顶层必须是 {{"accepted": [...]}}')
    out: dict[tuple[str, str], dict[str, Any]] = {}
    for entry in entries:
        if not isinstance(entry, dict):
            raise ValueError(f"{path}: 条目必须是对象: {entry!r}")
        missing = [k for k in ("ecosystem", "name", "reason", "source") if not entry.get(k)]
        if missing:
            raise ValueError(f"{path}: 条目缺少字段 {missing}: {entry!r}")
        name = str(entry["name"])
        if any(ch in name for ch in "*?"):
            raise ValueError(f"{path}: 不允许通配豁免: {name!r}")
        out[(str(entry["ecosystem"]), name)] = entry
    return out


def sbom_diff_gate(base_path: Path, head_path: Path,
                   accepted_path: Path | None = None) -> int:
    """base/head SBOM 的**新增外部依赖门禁**（P1-3，给 PR 轨用）。

    与 sbom_diff 的区别只在「怎么判红」：

    - sbom_diff 是给人看的 diff：任何变化都 exit 1；
    - 本判据只对**真正新引入的外部依赖**开红，其余列出但不阻塞：
        版本变化（同一生态+name 的另一个版本）、删除/降级、
        非外部组件（application / cargo 无 checksum 的 workspace crate）、
        以及 scripts/sbom-accepted-additions.json 里逐条复核过的精确 name。
    - 参数/文件错误仍是 exit 2。

    为什么要分开而不是在 workflow 里 grep `+`：退出码是判据，文本格式不是；
    在 shell 里解析 diff 输出会让「格式一变门禁静默变绿」。
    """
    base = load_sbom_components(base_path)
    head = load_sbom_components(head_path)
    accepted = load_accepted_additions(accepted_path or ACCEPTED_ADDITIONS)
    base_names = {component_identity(component) for component in base.values()}
    added = sorted(set(head) - set(base))
    removed = sorted(set(base) - set(head))

    blocking: list[str] = []
    version_changes: list[str] = []
    accepted_hits: list[str] = []
    for ref in added:
        component = head[ref]
        if not is_external_dependency(component):
            continue
        key = component_identity(component)
        if key in base_names:
            version_changes.append(ref)
        elif key in accepted:
            accepted_hits.append(ref)
        else:
            blocking.append(ref)

    for ref in blocking:
        component = head[ref]
        print(f"+ {ref} (type={component.get('type')}, version={component.get('version', '-')})")
    for ref in accepted_hits:
        component = head[ref]
        key = component_identity(component)
        print(f"= {ref} 已复核接受：{accepted[key]['reason']}（来源 {accepted[key]['source']}）")
    for ref in version_changes:
        component = head[ref]
        print(f"~ {ref} (type={component.get('type')}) 版本变化（不阻塞）")
    for ref in removed:
        component = base[ref]
        print(f"- {ref} (type={component.get('type')}, version={component.get('version', '-')})")

    if blocking:
        print(
            f"SBOM 新引入外部依赖：{len(blocking)} 个（必须复核；"
            f"版本变化 {len(version_changes)}、已复核接受 {len(accepted_hits)}、删除 {len(removed)}）"
        )
        return 1
    print(
        f"SBOM 无未复核的新增外部依赖（版本变化 {len(version_changes)}、"
        f"已复核接受 {len(accepted_hits)}、删除 {len(removed)}）"
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "command",
        choices=(
            "baseline-guard", "lock-check", "sbom",
            "pip-audit-guard", "pip-audit-liveness",
            "sbom-diff", "sbom-diff-gate",
        ),
    )
    parser.add_argument(
        "report",
        nargs="?",
        help=(
            "pip-audit JSON 报告路径（pip-audit-guard 必填；"
            "pip-audit-liveness 省略时用仓库根的 pip-audit-report.json）；"
            "sbom-diff 时是 base SBOM 路径"
        ),
    )
    parser.add_argument(
        "head",
        nargs="?",
        help="sbom-diff 的第二份（head）SBOM 路径；base 用上一个位置参数",
    )
    parser.add_argument(
        "--baseline",
        default=str(PIP_AUDIT_BASELINE),
        help="pip-audit 基线路径（仅 pip-audit-guard 使用；默认仓库根 pip-audit-baseline.json）",
    )
    args = parser.parse_args()
    if args.command in ("sbom-diff", "sbom-diff-gate"):
        if not args.report or not args.head:
            parser.error(f"{args.command} 需要两份 SBOM：{args.command} <base.json> <head.json>")
        try:
            if args.command == "sbom-diff-gate":
                return sbom_diff_gate(Path(args.report), Path(args.head))
            return sbom_diff(Path(args.report), Path(args.head))
        except (OSError, ValueError) as exc:
            print(f"::error::{args.command}: {exc}", file=sys.stderr)
            return 2
    if args.head is not None:
        parser.error(f"{args.command} 不接受第二个位置参数: {args.head}")
    if args.command in ("pip-audit-guard", "pip-audit-liveness"):
        if args.command == "pip-audit-liveness":
            report = Path(args.report) if args.report else ROOT / "pip-audit-report.json"
            return pip_audit_liveness(report, Path(args.baseline))
        if args.report is None:
            parser.error("pip-audit-guard 需要一个 pip-audit JSON 报告路径")
        return pip_audit_guard(Path(args.report), Path(args.baseline))
    if args.report is not None:
        parser.error(f"{args.command} 不接受位置参数: {args.report}")
    if args.baseline != str(PIP_AUDIT_BASELINE):
        parser.error("--baseline 只用于 pip-audit-guard")
    if args.command == "baseline-guard":
        return baseline_guard()
    if args.command == "lock-check":
        return lock_check()
    return build_sbom()


if __name__ == "__main__":
    raise SystemExit(main())
