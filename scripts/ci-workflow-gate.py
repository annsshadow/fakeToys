#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""C24 structural guard with an executable injection self-test.

Hard requirements:
  1. pull_request has no `paths:` filter (paths-filtered workflows can never be required checks)
  2. every workflow has exactly one aggregate gate with `if: always()`
  3. PR workflows have an in-workflow `changes` job using dorny/paths-filter
  4. the gate depends on every other job and declares its always_on/gated splits
  5. the workflow's OWN gate Python body, executed with injected needs results,
     fails when a path-matched gated job is reported skipped ("paths 命中必跑")

The guard extracts the heredoc Python block from each workflow's gate step and
runs it in-process. The workflow's real gate logic is therefore the single source
of truth; a placeholder gate cannot pass the self-test. `--node-verify` runs the
same YAML parse through node -e, which spawns the Python parser from Node as the
repository does not vendor a JS YAML dependency.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

import yaml

NODE_VERIFY = r"""
const fs = require('fs');
const { execFileSync } = require('child_process');
const dir = '.github/workflows';
for (const file of fs.readdirSync(dir).filter((f) => f.endsWith('.yml'))) {
  const p = `${dir}/${file}`;
  const output = execFileSync('python', ['-c',
    "import sys,yaml;yaml.safe_load(open(sys.argv[1],encoding='utf-8'))", p],
    { encoding: 'utf8' });
  if (output.trim()) process.stdout.write(output);
}
console.log('parsed all workflow YAML');
"""

ROOT = Path(__file__).resolve().parents[1]
CHANGE_FILTER = "dorny/paths-filter"
CONTRACT_PATH = ROOT / "scripts" / "workflow-gate-contract.yml"


def load(path: Path) -> dict[str, Any]:
    try:
        doc = yaml.safe_load(path.read_text(encoding="utf-8"))
    except Exception as exc:
        raise ValueError(f"YAML 解析失败: {exc}") from exc
    if not isinstance(doc, dict):
        raise ValueError("workflow 顶层不是映射")
    if "on" not in doc and True in doc:
        doc["on"] = doc.pop(True)
    return doc


CONTRACT_PATHS = (
    ROOT / "scripts" / "workflow-gate-contract.yml",
    ROOT / "scripts" / "security-supplychain-contract.yml",
)


def contracts() -> dict[str, Any]:
    result: dict[str, Any] = {}
    for path in CONTRACT_PATHS:
        if not path.exists():
            continue
        data = yaml.safe_load(path.read_text(encoding="utf-8"))
        if isinstance(data, dict):
            result.update(data)
    return result


def needs_list(raw: Any) -> list[str]:
    if raw is None:
        return []
    if isinstance(raw, str):
        return [raw]
    if isinstance(raw, list):
        return [str(item) for item in raw]
    return []


def gate_python_body(step: dict[str, Any], path_name: str) -> str:
    """Extract the `python3 - ... <<'PY' ... PY` block from a gate step."""
    text = str(step.get("run") or "")
    match = re.search(r"<<'PY'\n(.*?)\n\s*PY", text, re.S)
    if not match:
        raise ValueError(f"{path_name}: gate 步骤没有可执行的 python heredoc")
    lines = match.group(1).splitlines()
    indents = [len(line) - len(line.lstrip()) for line in lines if line.strip()]
    common = min(indents) if indents else 0
    return "\n".join(line[common:] if line.strip() else "" for line in lines)


def run_injected(code: str, args: list[str]) -> int:
    """Run the workflow's own gate Python body with injected argv values."""
    original = sys.argv
    sys.argv = ["<workflow-gate-self-test>", *args]
    try:
        try:
            exec(compile(code, "<workflow-gate-body>", "exec"), {"__name__": "__main__"})  # noqa: S102
        except SystemExit as exc:
            return int(exc.code or 0)
        except Exception as exc:
            print(f"::error::注入执行 gate 失败: {exc}", file=sys.stderr)
            return 99
        return 0
    finally:
        sys.argv = original


def audit(path: Path, self_test: bool) -> tuple[list[str], dict[str, Any] | None]:
    failures: list[str] = []
    try:
        doc = load(path)
    except ValueError as exc:
        return [f"{path.name}: {exc}"], None

    trigger = doc.get("on")
    if not isinstance(trigger, dict):
        return [f"{path.name}: on 触发器不是映射"], None
    is_pr = "pull_request" in trigger
    pr = trigger.get("pull_request") or {}
    if is_pr and isinstance(pr, dict) and "paths" in pr:
        failures.append(f"{path.name}: pull_request 仍带 paths 过滤（与 required check 互斥）")

    jobs = doc.get("jobs")
    if not isinstance(jobs, dict) or not jobs:
        return failures + [f"{path.name}: 缺少 jobs"], None

    if "workflow_call" in trigger and "pull_request" not in trigger:
        return failures, None

    if is_pr:
        changes = jobs.get("changes")
        if not isinstance(changes, dict):
            failures.append(f"{path.name}: 缺少 changes job")
        else:
            text = json.dumps(changes.get("steps") or [], ensure_ascii=False)
            if CHANGE_FILTER not in text:
                failures.append(f"{path.name}: changes job 未使用 {CHANGE_FILTER}")

    gate_id = "gate" if "gate" in jobs else None
    if gate_id is None:
        candidates = [
            name
            for name, job in jobs.items()
            if isinstance(job, dict)
            and str(job.get("if") or "").strip() == "always()"
            and job.get("needs")
        ]
        if len(candidates) != 1:
            failures.append(f"{path.name}: 期望恰好 1 个聚合 gate，实际 {len(candidates)} 个")
            return failures, None
        gate_id = candidates[0]
    gate = jobs[gate_id]
    if str(gate.get("if") or "").strip() != "always()":
        failures.append(f"{path.name}: gate.if 不是 always()，实际 {gate.get('if')!r}")

    deps = needs_list(gate.get("needs"))
    others = [name for name in jobs if name != gate_id]
    if sorted(deps) != sorted(others):
        failures.append(
            f"{path.name}: gate.needs={sorted(deps)} 与 jobs={sorted(others)} 不一致"
        )

    contract = (contracts().get(path.name) or {}) if isinstance(contracts().get(path.name), dict) else {}
    declared_always = [str(name) for name in contract.get("always_on") or []]
    declared_gated = [str(name) for name in contract.get("gated") or []]
    if not declared_always and not declared_gated:
        failures.append(f"{path.name}: gate contract 未声明 always_on/gated")
    if sorted(declared_always + declared_gated) != sorted(deps):
        failures.append(
            f"{path.name}: gate contract needs={sorted(declared_always + declared_gated)} 与 gate.needs={sorted(deps)} 不一致"
        )
    config = {"always_on": declared_always, "gated": declared_gated, "needs": sorted(deps)}

    steps = gate.get("steps") or []
    decision_steps = [s for s in steps if isinstance(s, dict) and "Decide gate result" in str(s.get("name") or "")]
    code = ""
    if len(decision_steps) != 1:
        failures.append(f"{path.name}: 期望恰好 1 个 Decide gate result 步骤")
    else:
        try:
            code = gate_python_body(decision_steps[0], path.name)
        except ValueError as exc:
            failures.append(str(exc))

    if self_test and code and not failures:
        good = {name: {"result": "success"} for name in deps}
        args_good = [json.dumps(good, ensure_ascii=False)]
        if path.name == "laiyipao-ci.yml":
            args_good += ["false", "false"]
        elif path.name == "oa4rust-ci.yml":
            args_good += ["false"]
        else:
            args_good += [
                json.dumps({name: True for name in declared_gated}, ensure_ascii=False),
                json.dumps(declared_always, ensure_ascii=False),
                json.dumps(declared_gated, ensure_ascii=False),
            ]
        rc = run_injected(code, args_good)
        if rc != 0:
            failures.append(f"{path.name}: 注入全 success 时 gate 未通过（exit {rc}）")
        if not declared_gated:
            if "pull_request" in doc.get("on", {}) and "paths" not in str(gate.get("steps", "")):
                failures.append(f"{path.name}: PR workflow 没有 path-gated job，无法证明 paths 命中必跑")
        else:
            for target in declared_gated:
                bad = dict(good)
                bad[target] = {"result": "skipped"}
                args_bad = [json.dumps(bad, ensure_ascii=False)]
                if path.name == "laiyipao-ci.yml":
                    backend = "true" if target == "server" else "false"
                    frontend = "true" if target in ("admin", "miniapp") else "false"
                    args_bad += [backend, frontend]
                elif path.name == "oa4rust-ci.yml":
                    args_bad += ["true"]
                else:
                    matched = {name: False for name in declared_gated}
                    matched[target] = True
                    args_bad += [
                        json.dumps(matched, ensure_ascii=False),
                        json.dumps(declared_always, ensure_ascii=False),
                        json.dumps(declared_gated, ensure_ascii=False),
                    ]
                rc = run_injected(code, args_bad)
                if rc == 0:
                    failures.append(
                        f"{path.name}: 注入 {target}=skipped 且 paths 命中时 gate 仍通过（exit {rc}）"
                    )
    return failures, config


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--stats", action="store_true")
    parser.add_argument("--workflows", nargs="*")
    parser.add_argument("--node-verify", action="store_true")
    args = parser.parse_args(argv)
    if args.node_verify:
        import subprocess

        result = subprocess.run(["node", "-e", NODE_VERIFY], cwd=ROOT, capture_output=True, text=True)
        if result.stdout:
            print(result.stdout, end="")
        if result.stderr:
            print(result.stderr, end="", file=sys.stderr)
        return result.returncode
    paths = [Path(p) for p in args.workflows] if args.workflows else sorted((ROOT / ".github/workflows").glob("*.yml"))
    if not paths:
        print("::error::未找到 workflow", file=sys.stderr)
        return 2
    failures: list[str] = []
    total_jobs = 0
    total_pg = 0
    for path in paths:
        file_failures, config = audit(path, args.self_test)
        failures.extend(file_failures)
        try:
            doc = load(path)
        except ValueError:
            continue
        jobs = doc.get("jobs") or {}
        job_count = len(jobs)
        pg_count = sum(
            1
            for job in jobs.values()
            if isinstance(job, dict) and "postgres" in (job.get("services") or {})
        )
        total_jobs += job_count
        total_pg += pg_count
        if args.stats:
            print(f"{path.name}: jobs={job_count} pg_services={pg_count}")
            if config:
                print(f"  gate: always_on={config['always_on']} gated={config['gated']}")
    if args.stats:
        print(f"TOTAL: jobs={total_jobs} pg_services={total_pg}")
    if failures:
        for failure in failures:
            print(f"::error::{failure}", file=sys.stderr)
        return 1
    print(f"workflow gate OK: {len(paths)} workflow(s) checked")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
