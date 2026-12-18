#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""C24 structural guard with an executable injection self-test.

Hard requirements:
  1. pull_request has no `paths:` filter (paths-filtered workflows can never be required checks)
  2. every workflow has exactly one aggregate gate with `if: always()`
  3. PR workflows have an in-workflow `changes` job using dorny/paths-filter
  4. the gate depends on every other job and the contract classifies each job as
     always_on / gated / optional / pair (gate.needs must equal their union)
  5. the workflow's OWN gate Python body, executed with injected needs results,
     fails when a path-matched gated job is reported skipped ("paths 命中必跑");
     the injected argv is built from the gate step's own `python3 - "$A" "$B" ...`
     variable names (unregistered names fail loud instead of guessing a shape)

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
WORKFLOWS = ROOT / ".github" / "workflows"
CHECK_WARNINGS = ROOT / "scripts" / "check-warnings.mjs"

# check-warnings 的 CHECKS id 若不在任何 workflow 的 `--only` 白名单里，必须登记在此
# 并写明理由（空理由即红）。id 从 CHECKS 里消失后条目也必须删除，防登记表腐烂。
# 理由以“当前代码”为准，不照抄文档。
UNWIRED_CHECKS: dict[str, str] = {
    "rust": "由 oa4rust-ci.yml 的 `cargo clippy --workspace --all-targets -- -D warnings` 等价覆盖（比 check 更严）",
    "desktop": "由 oa4rust-web.yml 的 desktop `pnpm build` 覆盖",
    "mobile": "由 oa4rust-web.yml 的 mobile H5 / 微信小程序构建覆盖",
    "go": "由 laiyipao-ci.yml 的 `go vet`、`gofmt`、`go test` 覆盖",
    "admin": "由 laiyipao-ci.yml 的 admin `pnpm build` 覆盖",
    "miniapp": "由 laiyipao-ci.yml 的 miniapp `pnpm build:h5` 覆盖",
    "auto-checkin": "由 auto-checkin-ci.yml 的 `tsc --noEmit` + `npm test` 覆盖",
    "augmentor": "由 ai-platform-ci.yml 的 `python -W error::SyntaxWarning -m compileall` 覆盖",
}

# 脚本级孤儿（不在 check-warnings 的 CHECKS 里，因此**不能**作为上面的登记条目：
# orphan_check() 会把「登记表有、CHECKS 没有」判为登记表腐烂并红）：
#   - scripts/multi-instance-check.mjs：需真实 PG + 双实例 + 名为 lyp-pg 的容器
#   - scripts/check-slo.mjs：需 1M 仿真库 + RATE_LIMIT_SCALE=100 的 API 实测结果
# 两者都**不进 PR CI**；可执行 SOP（前置/命令/输出/退出码/失败判读/坑）见
# docs/work/cross/ops/2026-12-18-001-multi-instance-and-slo-sop.md（t289）。

ONLY_RE = re.compile(r'--only\s+([A-Za-z0-9_,\- ]+)')
CHECK_ID_RE = re.compile(r"\bid:\s*'([^']+)'")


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


GATE_ARGV_RE = re.compile(r"python3?\s+-\s+((?:\"\$[A-Z0-9_]+\"\s*)+)")
GATE_ENV_RE = re.compile(r"(?m)^\s*([A-Z][A-Z0-9_]*)='([^']*)'\s*$")


def gate_argv_names(step: dict[str, Any], path_name: str) -> list[str]:
    """gate 步骤 `python3 - "$A" "$B" ...` 的变量名与顺序。

    注入侧必须按 gate 自己声明的 argv 契约传参，而不是按 workflow 名字猜形状：
    gate 新增一个变量（OPTIONAL_JSON / PAIR_JSON / FILTER_JSON ...）时这里自动
    跟上；未登记的变量由 arg_value() fail-loud。
    """
    text = str(step.get("run") or "")
    match = GATE_ARGV_RE.search(text)
    if not match:
        raise ValueError(f"{path_name}: gate 步骤没有 `python3 - \"$VAR\" ...` 参数")
    return re.findall(r"\$([A-Z0-9_]+)", match.group(1))


def gate_literal_env(step: dict[str, Any]) -> dict[str, Any]:
    """gate 步骤里 ``NAME='JSON'`` 形式的静态字面量（同名多次赋值取第一次）。

    第一次赋值就是默认事件（push/PR）的分支；``${{ ... }}`` 动态值不参与。
    用于把 contract 的分类与 workflow 自己的字面量对撞——contract 漂移
    （例如把 optional 的 job 又列回 always_on）会当场变红。
    """
    literals: dict[str, Any] = {}
    for match in GATE_ENV_RE.finditer(str(step.get("run") or "")):
        name, raw = match.group(1), match.group(2)
        if "${{" in raw or name in literals:
            continue
        try:
            literals[name] = json.loads(raw)
        except json.JSONDecodeError:
            continue
    return literals


def arg_value(name: str, ctx: dict[str, Any]) -> str:
    """gate argv 变量名 → 注入值。

    按变量名注册（不是按 workflow 名字硬编码形状）。ctx 里的 mode 为
    "good"（全 success，pair 恰好跑一个）/ "bad"（target=skipped 且其过滤器命中）/
    "pair"（pair 两个都 skipped）/ "optional"（optional 全 skipped）/
    "always"（always_on 全 skipped）。未登记的变量名必须 fail-loud 并点名。
    """
    mode: str = ctx["mode"]
    target: str = ctx["target"]
    needs: list[str] = ctx["needs"]
    gated: list[str] = ctx["gated"]
    always_on: list[str] = ctx["always_on"]
    optional: list[str] = ctx["optional"]
    pair: list[str] = ctx["pair"]
    filter_map: dict[str, str] = ctx["filter_map"]

    if name == "NEEDS_JSON":
        results = {job: {"result": "success"} for job in needs}
        if pair:
            # 互斥对正常只有一个跑：good/bad 模式先跳过第一个，让 pair 断言成立。
            results[pair[0]] = {"result": "skipped"}
        if mode == "bad":
            results[target] = {"result": "skipped"}
        elif mode == "pair":
            for job in pair:
                results[job] = {"result": "skipped"}
        elif mode == "optional":
            # optional job 在 push/PR 下本来就该 skipped；若 contract 误把它算进
            # always_on，gate 会因此判红，本模式就会失败。
            for job in optional:
                results[job] = {"result": "skipped"}
        elif mode == "always":
            # always_on 的 job 被跳过必须判红。没有这个模式时，把 gate body 里
            # `if name in always_on and state == "skipped"` 整条删掉也不会让
            # --self-test 变红（其它模式从不把 always_on 成员置成 skipped）。
            for job in always_on:
                results[job] = {"result": "skipped"}
        return json.dumps(results, ensure_ascii=False)
    if name == "MATCHED_JSON":
        # supplychain-security 的 matched 按**过滤器名**索引；其余按 job 名。
        keys = sorted(set(filter_map.values())) if filter_map else gated
        matched = {key: mode == "good" for key in keys}
        if mode == "bad":
            matched[filter_map.get(target, target)] = True
        return json.dumps(matched, ensure_ascii=False)
    if name == "ALWAYS_ON_JSON":
        return json.dumps(always_on, ensure_ascii=False)
    if name == "GATED_JSON":
        return json.dumps(gated, ensure_ascii=False)
    if name == "OPTIONAL_JSON":
        return json.dumps(optional, ensure_ascii=False)
    if name == "PAIR_JSON":
        return json.dumps(pair, ensure_ascii=False)
    if name == "FILTER_JSON":
        return json.dumps(filter_map, ensure_ascii=False)
    if name == "FILTERS_JSON":
        # 真实 CI 的 needs.changes.outputs.<filter> 是字符串 "true"/"false"，
        # gate body 用 `filters.get(name) == "true"` 判定；注入 bool 会永远为假。
        return json.dumps(
            {job: ("true" if mode == "bad" and job == target else "false") for job in gated},
            ensure_ascii=False,
        )
    if name == "BACKEND_CHANGED":
        return "true" if mode == "bad" and target in ctx["backend_gated"] else "false"
    if name == "FRONTEND_CHANGED":
        return "true" if mode == "bad" and target in ctx["frontend_gated"] else "false"
    raise ValueError(
        f"{ctx['workflow']}: 未登记的 gate argv 变量 {name}（注入侧不知道该传什么形状）"
    )


def registry_self_check() -> list[str]:
    """未登记的 argv 变量必须 fail-loud 并点名（防止静默传错形状）。"""
    ctx: dict[str, Any] = {
        "workflow": "<self-check>",
        "mode": "good",
        "target": "",
        "needs": [],
        "always_on": [],
        "gated": [],
        "optional": [],
        "pair": [],
        "filter_map": {},
        "backend_gated": [],
        "frontend_gated": [],
    }
    try:
        arg_value("__SELF_TEST_UNKNOWN_ARGV__", ctx)
    except ValueError as exc:
        if "__SELF_TEST_UNKNOWN_ARGV__" in str(exc):
            return []
        return [f"未登记 argv 的报错没有点名变量：{exc}"]
    return ["未登记的 argv 变量被静默接受了"]


# ─────────────────── 孤儿门禁：CHECKS id 必须被 CI 覆盖或登记不接线 ───────────────────


def check_warnings_ids() -> list[str]:
    """从 check-warnings.mjs 的 CHECKS 数组里取 id（按数组边界切，避免误抓）。"""
    lines = CHECK_WARNINGS.read_text(encoding="utf-8").splitlines()
    try:
        start = next(i for i, line in enumerate(lines) if line.startswith("const CHECKS = ["))
        end = next(
            i for i in range(start + 1, len(lines)) if lines[i].rstrip() in ("];", "]")
        )
    except StopIteration as exc:
        raise ValueError("check-warnings.mjs: 找不到 CHECKS 数组边界") from exc
    return CHECK_ID_RE.findall("\n".join(lines[start : end + 1]))


def _strings(obj: Any):
    if isinstance(obj, str):
        yield obj
    elif isinstance(obj, dict):
        for value in obj.values():
            yield from _strings(value)
    elif isinstance(obj, list):
        for value in obj:
            yield from _strings(value)


def workflow_only_ids() -> set[str]:
    """全部 workflow 里 `--only a,b,c` 白名单的 id 集合（复用同一 YAML 解析）。"""
    ids: set[str] = set()
    for path in sorted(WORKFLOWS.glob("*.yml")):
        doc = load(path)
        for text in _strings(doc):
            for match in ONLY_RE.finditer(text):
                for token in match.group(1).split(","):
                    token = token.strip()
                    if re.fullmatch(r"[a-z0-9][a-z0-9-]*", token):
                        ids.add(token)
    return ids


def orphan_check(
    checks: list[str] | None = None,
    only: set[str] | None = None,
    registry: dict[str, str] | None = None,
) -> list[str]:
    """CHECKS 的每个 id：被 --only 覆盖，或在登记表里带非空理由；登记表不得有腐尸。"""
    checks = check_warnings_ids() if checks is None else checks
    only = workflow_only_ids() if only is None else only
    registry = UNWIRED_CHECKS if registry is None else registry
    failures: list[str] = []
    for check_id in checks:
        if check_id in only:
            continue
        if check_id not in registry:
            failures.append(
                f"CHECKS id `{check_id}` 未接线：不在任何 workflow 的 --only，也未登记不接线理由"
            )
        elif not registry[check_id].strip():
            failures.append(f"CHECKS id `{check_id}` 的不接线登记理由为空")
    for check_id in registry:
        if check_id not in checks:
            failures.append(
                f"不接线登记表里的 `{check_id}` 已不在 CHECKS（请删除，防登记表腐烂）"
            )
    return failures


def orphan_self_check() -> list[str]:
    """注入自检：三条不满足的形态必须红并点名，正向形态不得误报。"""
    problems: list[str] = []

    def expect_fail(label: str, checks: list[str], only: set[str], registry: dict[str, str], needle: str) -> None:
        fails = orphan_check(checks, only, registry)
        if not any(needle in failure for failure in fails):
            problems.append(f"注入自检未红/未点名：{label}（实际 {fails}）")

    expect_fail("未登记的不接线 id", ["__SELF_TEST_UNWIRED__"], set(), {}, "__SELF_TEST_UNWIRED__")
    expect_fail(
        "登记但理由为空",
        ["__SELF_TEST_EMPTY_REASON__"],
        set(),
        {"__SELF_TEST_EMPTY_REASON__": "   "},
        "__SELF_TEST_EMPTY_REASON__",
    )
    expect_fail(
        "登记表有、CHECKS 没有",
        [],
        set(),
        {"__SELF_TEST_STALE__": "过期理由"},
        "__SELF_TEST_STALE__",
    )
    if orphan_check(["__SELF_TEST_OK__"], {"__SELF_TEST_OK__"}, {}):
        problems.append("注入自检误报：已接线的 id 被判定为孤儿")
    return problems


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
    declared_optional = [str(name) for name in contract.get("optional") or []]
    declared_pair = [str(name) for name in contract.get("pair") or []]
    declared_filter = {
        str(key): str(value) for key, value in (contract.get("filter_map") or {}).items()
    }
    # 前后端过滤器只影响注入的 *_CHANGED 值；未声明时按 gated 全算 backend。
    backend_gated = [str(name) for name in contract.get("backend_gated") or declared_gated]
    frontend_gated = [str(name) for name in contract.get("frontend_gated") or []]
    if not declared_always and not declared_gated:
        failures.append(f"{path.name}: gate contract 未声明 always_on/gated")
    # needs 的并集校验必须覆盖 gate 可能拿到的全部分类：always_on+gated+optional+pair。
    classified = declared_always + declared_gated + declared_optional + declared_pair
    if sorted(classified) != sorted(deps):
        failures.append(
            f"{path.name}: gate contract needs={sorted(classified)} 与 gate.needs={sorted(deps)} 不一致"
        )
    config = {
        "always_on": declared_always,
        "gated": declared_gated,
        "optional": declared_optional,
        "pair": declared_pair,
        "filter_map": declared_filter,
        "needs": sorted(deps),
    }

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

    if decision_steps:
        # contract 是人工维护的分类表，workflow 里的字面量是事实来源：
        # 两边不一致就报，不靠人眼复核（floating-rustsec / secrets-baseline 这类漂移）。
        literals = gate_literal_env(decision_steps[0])
        for var, declared in (
            ("ALWAYS_ON_JSON", declared_always),
            ("GATED_JSON", declared_gated),
            ("OPTIONAL_JSON", declared_optional),
            ("PAIR_JSON", declared_pair),
            ("FILTER_JSON", declared_filter),
        ):
            if var not in literals:
                continue
            literal = literals[var]
            if isinstance(literal, list):
                literal = [str(item) for item in literal]
            elif isinstance(literal, dict):
                literal = {str(key): str(value) for key, value in literal.items()}
            if literal != declared:
                failures.append(
                    f"{path.name}: contract 与 workflow 的 {var} 不一致："
                    f"contract={declared} workflow={literal}"
                )

    if self_test and code and not failures:
        # 注入参数按 gate 步骤自己的 argv 变量名与顺序生成（不再按 workflow 名字
        # 硬编码形状）：gate 加参数时这里自动跟上，未登记的变量 fail-loud。
        try:
            argv_names = gate_argv_names(decision_steps[0], path.name)
        except ValueError as exc:
            failures.append(str(exc))
            return failures, config
        base_ctx: dict[str, Any] = {
            "workflow": path.name,
            "needs": sorted(deps),
            "always_on": declared_always,
            "gated": declared_gated,
            "optional": declared_optional,
            "pair": declared_pair,
            "filter_map": declared_filter,
            "backend_gated": backend_gated,
            "frontend_gated": frontend_gated,
        }

        def inject(mode: str, target: str = "") -> int | None:
            ctx = {**base_ctx, "mode": mode, "target": target}
            try:
                args = [arg_value(name, ctx) for name in argv_names]
            except ValueError as exc:
                failures.append(str(exc))
                return None
            return run_injected(code, args)

        rc = inject("good")
        if rc is not None and rc != 0:
            failures.append(f"{path.name}: 注入全 success 时 gate 未通过（exit {rc}）")
        if not declared_gated and not declared_pair:
            if "pull_request" in doc.get("on", {}) and "paths" not in str(gate.get("steps", "")):
                failures.append(f"{path.name}: PR workflow 没有 path-gated job，无法证明 paths 命中必跑")
        for target in declared_gated:
            rc = inject("bad", target)
            if rc == 0:
                failures.append(
                    f"{path.name}: 注入 {target}=skipped 且 paths 命中时 gate 仍通过（exit {rc}）"
                )
        if declared_pair:
            rc = inject("pair")
            if rc == 0:
                failures.append(
                    f"{path.name}: pair {declared_pair} 两个都 skipped 时 gate 仍通过（exit {rc}）"
                )
        if declared_optional:
            rc = inject("optional")
            if rc != 0:
                failures.append(
                    f"{path.name}: optional {declared_optional} 被跳过时 gate 未通过"
                    f"（exit {rc}；contract 是否把它算进 always_on？）"
                )
        if declared_always:
            # always_on 成员被跳过必须判红——这一条是 gate body 最容易悄悄丢掉的
            # 断言：没有本模式时删掉它 --self-test 依然全绿。
            rc = inject("always")
            if rc == 0:
                failures.append(
                    f"{path.name}: always_on {declared_always} 被跳过时 gate 仍通过"
                    f"（exit {rc}；gate body 的 always_on 断言是否被删掉了？）"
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
    # 孤儿门禁：CHECKS 的每个 id 必须被 CI 覆盖或在登记表里带理由。
    try:
        orphan_failures = orphan_check()
        covered = len(workflow_only_ids())
        registered = len(UNWIRED_CHECKS)
        total_ids = len(check_warnings_ids())
    except ValueError as exc:
        orphan_failures = [str(exc)]
        covered = registered = total_ids = 0
    failures.extend(orphan_failures)
    if not orphan_failures and not args.stats:
        print(
            f"orphan gate OK: {total_ids} CHECKS ids "
            f"({covered} 由 --only 覆盖，{registered} 登记为不在 check-warnings 接线)"
        )
    if args.self_test:
        failures.extend(registry_self_check())
        failures.extend(orphan_self_check())
    if failures:
        for failure in failures:
            print(f"::error::{failure}", file=sys.stderr)
        return 1
    print(f"workflow gate OK: {len(paths)} workflow(s) checked")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
