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
import tempfile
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
    "llm-lab-tests": "由 llm-lab-ci.yml 的 numpy-gate pytest 覆盖（带 skip 基线断言与 ruff 门禁），避免与 warnings-gate 重复调度同一套 pytest",
}

# 脚本级孤儿（不在 check-warnings 的 CHECKS 里，因此**不能**作为上面的登记条目：
# orphan_check() 会把「登记表有、CHECKS 没有」判为登记表腐烂并红）：
#   - scripts/multi-instance-check.mjs：需真实 PG + 双实例 + 名为 lyp-pg 的容器
#   - scripts/check-slo.mjs：需 1M 仿真库 + RATE_LIMIT_SCALE=100 的 API 实测结果
# 两者都**不进 PR CI**；可执行 SOP（前置/命令/输出/退出码/失败判读/坑）见
# docs/work/cross/ops/2026-12-18-001-multi-instance-and-slo-sop.md（t289）。

ONLY_RE = re.compile(r'--only\s+([A-Za-z0-9_,\- ]+)')
CHECK_ID_RE = re.compile(r"\bid:\s*'([^']+)'")


class _NoDuplicateKeysLoader(yaml.SafeLoader):
    """拒绝同一映射中的重复键（GitHub Actions 会静默取最后一个，极易掩盖坏合并）。"""


def _construct_mapping_no_dup(loader, node, deep=False):
    mapping = {}
    for key_node, value_node in node.value:
        key = loader.construct_object(key_node, deep=deep)
        if key in mapping:
            raise ValueError(f"YAML 重复键: {key}")
        mapping[key] = loader.construct_object(value_node, deep=deep)
    return mapping


_NoDuplicateKeysLoader.add_constructor(
    yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG, _construct_mapping_no_dup
)


def load(path: Path) -> dict[str, Any]:
    try:
        doc = yaml.load(path.read_text(encoding="utf-8"), Loader=_NoDuplicateKeysLoader)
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
    除 run 里的内联赋值外，step 的 ``env:`` 里的静态值同样算（如 ai-platform-ci
    把 ALWAYS_ON_JSON/GATED_JSON 写在 env 里）。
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
    for name, raw in (step.get("env") or {}).items():
        raw = str(raw).strip()
        if "${{" in raw or name in literals:
            continue
        try:
            literals[name] = json.loads(raw)
        except json.JSONDecodeError:
            continue
    return literals


# gate body 里的分类变量名 → 契约字段名。
GATE_CLASSIFICATION_FIELDS = {
    "always_on": "always_on",
    "gated": "gated",
    # oa4rust-ci 的 body 用 backend_gated 表示「backend 变更才跑」的 gated 子集；
    # 该 workflow 的 gated 成员全部是 backend 型，集合不一致时下面的比对会红。
    "backend_gated": "gated",
    "optional": "optional",
    "pair": "pair",
    "filtermap": "filter_map",
    "filter_map": "filter_map",
    "schedule_only": "schedule_only",
}
GATE_CLASSIFICATION_ASSIGN_RE = re.compile(
    r"^\s*(always_on|gated|backend_gated|optional|pair|filtermap|filter_map|schedule_only)\s*=\s*(.*)$"
)
GATE_STRING_RE = re.compile(r"\"([^\"]*)\"|'([^']*)'")


def gate_body_classifications(code: str) -> dict[str, dict[str, Any]]:
    """gate body 里分类表的来源（按契约字段归类）。

    - ``{"source": "argv", "positions": [3]}``：值来自 ``sys.argv[N]``，由 gate 步骤
      的静态字面量（run 里的 NAME='...' 或 env:）校验；
    - ``{"source": "literal", "members": [...]}``：body 里硬编码的 list/set/dict 字面量；
    - ``{"source": "unparsed", "raw": ...}``：有赋值但既不是 argv 也抽不出字面量。

    没有出现在返回表里的字段 = body 根本不读它。
    """
    result: dict[str, dict[str, Any]] = {}
    lines = code.split("\n")
    i = 0
    while i < len(lines):
        match = GATE_CLASSIFICATION_ASSIGN_RE.match(lines[i])
        if not match:
            i += 1
            continue
        name, rhs = match.group(1), match.group(2)
        while (rhs.count("[") + rhs.count("{") + rhs.count("(")
               > rhs.count("]") + rhs.count("}") + rhs.count(")")) and i + 1 < len(lines):
            i += 1
            rhs += "\n" + lines[i]
        field_name = GATE_CLASSIFICATION_FIELDS[name]
        if field_name in result:
            # 重复赋值不静默取第一个：条件重赋值会让比对失真，统一 fail-loud。
            result[field_name] = {"source": "unparsed", "raw": "分类表被重复赋值"}
        elif "sys.argv" in rhs:
            positions = sorted({int(pos) for pos in re.findall(r"sys\.argv\[(\d+)\]", rhs)})
            result[field_name] = {"source": "argv", "positions": positions}
        else:
            members = [a or b for a, b in GATE_STRING_RE.findall(rhs)]
            result[field_name] = (
                {"source": "literal", "members": members}
                if members else {"source": "unparsed", "raw": rhs.strip()}
            )
        i += 1
    return result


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
    schedule_only: list[str] = ctx.get("schedule_only", [])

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
    if name == "SCHEDULE_ONLY_JSON":
        return json.dumps(schedule_only, ensure_ascii=False)
    if name == "EVENT_NAME":
        return "schedule" if mode == "schedule" else "push"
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


def injection_self_check() -> list[str]:
    """注入模式本身必须有牙。

    为什么单独测这一层：``audit()`` 里的 ``inject("always")`` 是「always_on 成员
    被跳过必须判红」这条断言的**唯一**触发路径。它一旦被删掉，``--self-test``
    会全绿——门禁看着有牙，其实没人喂它。所以这里不经过 audit()，直接断言每个
    注入模式产出的 needs 状态，删掉任何一个模式都会让本函数变红。
    """
    failures: list[str] = []
    ctx: dict[str, Any] = {
        "workflow": "<self-check>",
        "mode": "good",
        "target": "",
        "needs": ["a", "b", "c"],
        "always_on": ["a"],
        "gated": ["b"],
        "optional": ["c"],
        "pair": [],
        "schedule_only": [],
        "filter_map": {},
        "backend_gated": ["b"],
        "frontend_gated": [],
    }

    def states(**overrides: Any) -> dict[str, str]:
        local = {**ctx, **overrides}
        raw = arg_value("NEEDS_JSON", local)
        return {job: entry["result"] for job, entry in json.loads(raw).items()}

    expectations = (
        ("good", {}, {"a": "success", "b": "success", "c": "success"},
         "全 success 模式没把所有 job 置成 success"),
        ("always", {"mode": "always"}, {"a": "skipped", "b": "success", "c": "success"},
         "always 模式没把 always_on 成员置成 skipped（这条断言就失去唯一触发路径）"),
        ("optional", {"mode": "optional"}, {"a": "success", "b": "success", "c": "skipped"},
         "optional 模式没把 optional 成员置成 skipped"),
        ("bad", {"mode": "bad", "target": "b"}, {"a": "success", "b": "skipped", "c": "success"},
         "bad 模式没把 target 置成 skipped"),
    )
    for label, overrides, want, message in expectations:
        ran_arm(f"inject-{label}")
        got = states(**overrides)
        if got != want:
            failures.append(f"注入模式 {label}: {message}（实得 {got}）")

    # pair 模式的语义是「互斥对两个都 skipped」：pair 为空时不该伪造出第三个状态。
    ran_arm("inject-pair")
    pair_ctx = {**ctx, "mode": "pair", "needs": ["a", "b"], "gated": [], "optional": [],
                "pair": ["a", "b"]}
    pair_states = {
        job: entry["result"]
        for job, entry in json.loads(arg_value("NEEDS_JSON", pair_ctx)).items()
    }
    if pair_states != {"a": "skipped", "b": "skipped"}:
        failures.append(f"注入模式 pair: 互斥对没有两个都置成 skipped（实得 {pair_states}）")

    # always_on 为空时 always 模式不得凭空制造 skipped（否则会把空契约测成有牙）。
    empty = {**ctx, "mode": "always", "needs": ["b", "c"], "always_on": []}
    empty_states = {
        job: entry["result"]
        for job, entry in json.loads(arg_value("NEEDS_JSON", empty)).items()
    }
    if any(state != "success" for state in empty_states.values()):
        failures.append(f"注入模式 always: always_on 为空时不应跳过任何 job（实得 {empty_states}）")
    return failures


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
        ran_arm("argv-unregistered")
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

    def expect_fail(arm: str, label: str, checks: list[str], only: set[str],
                    registry: dict[str, str], needle: str) -> None:
        ran_arm(arm)
        fails = orphan_check(checks, only, registry)
        if not any(needle in failure for failure in fails):
            problems.append(f"注入自检未红/未点名：{label}（实际 {fails}）")

    expect_fail("orphan-unwired", "未登记的不接线 id",
                ["__SELF_TEST_UNWIRED__"], set(), {}, "__SELF_TEST_UNWIRED__")
    expect_fail(
        "orphan-empty-reason",
        "登记但理由为空",
        ["__SELF_TEST_EMPTY_REASON__"],
        set(),
        {"__SELF_TEST_EMPTY_REASON__": "   "},
        "__SELF_TEST_EMPTY_REASON__",
    )
    expect_fail(
        "orphan-stale",
        "登记表有、CHECKS 没有",
        [],
        set(),
        {"__SELF_TEST_STALE__": "过期理由"},
        "__SELF_TEST_STALE__",
    )
    ran_arm("orphan-wired-positive")
    if orphan_check(["__SELF_TEST_OK__"], {"__SELF_TEST_OK__"}, {}):
        problems.append("注入自检误报：已接线的 id 被判定为孤儿")
    return problems


# ──────────── 孤儿测试：scripts/tests 下的测试文件必须有调用点或登记 ────────────


TESTS_DIR = ROOT / "scripts" / "tests"

# 已知不接线的测试：必须写明理由（空理由即红）。
UNWIRED_TESTS: dict[str, str] = {
    "supplychain-contract.test.mjs": (
        "guard 部分已被 ci-workflow-gate.py --self-test 全量覆盖；基线自测与 "
        "supplychain-security.yml 的生产门禁重复；接线还需 .gitleaks-report.json / "
        "pip-audit-baseline.json 等输入"
    ),
}


def test_files() -> list[str]:
    """scripts/tests 下的测试文件（*.test.mjs 与 test_*.py）。"""
    if not TESTS_DIR.is_dir():
        return []
    return sorted(
        path.name
        for path in TESTS_DIR.iterdir()
        if path.is_file()
        and (
            path.name.endswith(".test.mjs")
            or (path.name.startswith("test_") and path.suffix == ".py")
        )
    )


def workflow_texts() -> list[str]:
    """全部 workflow 的可执行文本（steps[].run）。

    刻意不取 YAML 原文：注释里提到测试文件名不算接线（否则删掉 run 步骤、
    只留一句注释也能骗绿）。
    """
    texts: list[str] = []
    for path in sorted(WORKFLOWS.glob("*.yml")):
        doc = load(path)
        for job in (doc.get("jobs") or {}).values():
            if not isinstance(job, dict):
                continue
            for step in job.get("steps") or []:
                if isinstance(step, dict) and step.get("run"):
                    texts.append(str(step["run"]))
    return texts


def orphan_test_check(
    names: list[str] | None = None,
    texts: list[str] | None = None,
    registry: dict[str, str] | None = None,
) -> list[str]:
    """每个测试文件：被某个 workflow 引用，或在登记表里带非空理由；登记表不得有腐尸。"""
    names = test_files() if names is None else names
    blob = "\n".join(workflow_texts() if texts is None else texts)
    registry = UNWIRED_TESTS if registry is None else registry
    failures: list[str] = []
    for name in names:
        if f"scripts/tests/{name}" in blob or name in blob:
            continue
        if name not in registry:
            failures.append(
                f"测试 `scripts/tests/{name}` 无调用点：不在任何 workflow，也未登记不接线理由"
            )
        elif not registry[name].strip():
            failures.append(f"测试 `scripts/tests/{name}` 的不接线登记理由为空")
    for name in registry:
        if name not in names:
            failures.append(f"不接线登记表里的 `{name}` 已不存在（请删除，防登记表腐烂）")
    return failures


def orphan_test_self_check() -> list[str]:
    """注入自检：无调用点 / 空理由 / 登记腐尸必须红，已接线不得误报。"""
    problems: list[str] = []

    def expect_fail(
        arm: str,
        label: str,
        names: list[str],
        texts: list[str],
        registry: dict[str, str],
        needle: str,
    ) -> None:
        ran_arm(arm)
        fails = orphan_test_check(names, texts, registry)
        if not any(needle in failure for failure in fails):
            problems.append(f"注入自检未红/未点名：{label}（实际 {fails}）")

    expect_fail(
        "orphan-test-unwired",
        "未登记的孤儿测试", ["__self_test_orphan__.py"], [], {}, "__self_test_orphan__")
    expect_fail(
        "orphan-test-empty-reason",
        "登记但理由为空",
        ["__self_test_empty__.mjs"],
        [],
        {"__self_test_empty__.mjs": "  "},
        "__self_test_empty__",
    )
    expect_fail(
        "orphan-test-stale",
        "登记表有、测试文件没了",
        [],
        [],
        {"__self_test_stale__.mjs": "过期理由"},
        "__self_test_stale__",
    )
    ran_arm("orphan-test-wired-positive")
    if orphan_test_check(
            ["wired.test.mjs"], ["node --test scripts/tests/wired.test.mjs"], {}):
        problems.append("注入自检误报：已接线的测试被判定为孤儿")
    return problems


# ──────────── gated job 的 check 输入根必须被 paths 过滤器覆盖 ────────────


# 全仓扫描的特殊根：任何改动都可能影响该 check，只有覆盖整个仓库的模式才算覆盖。
REPO_ROOT = "<repo>"

# check id → 它实际读取的输入根（workspace 相对路径前缀）。依据是
# scripts/check-warnings.mjs 的 CHECKS 实现（cmd 调用的脚本 / custom 函数）：
#   license            check-license-headers.mjs：git ls-files 全仓源码 → <repo>
#   docs-integrity     check-docs-integrity.mjs：docs/**、README.md，并数
#                      .github/workflows/*.yml 条数（repo-scale）→ 三个根
#   script-paths       check-warnings.mjs 自己的 CHECKS 表：任何被引用的本地脚本
#                      都可能变 → <repo>
#   admin-config-drift laiyipao/admin 的枚举副本 vs laiyipao/server 的白名单
#   rust-lints         oa4rust/backend/**（workspace 的 [lints] 继承）
#   llm-lab            llm-lab/**（python compileall）
#   llm-lab-tests      已不接线，由 llm-lab-ci.yml 的 pytest 覆盖
#   augmentor-web      augmentor/web/**（build + lint）
#   generated-tests    oa4rust/backend/**（生成器与产物）+ scripts/**（调度器）
#   openapi-paths      oa4rust/backend/** + scripts/**
#   generated-artifacts oa4rust/backend/** + scripts/**
#   r7-readonly-cross-check oa4rust/backend/**（脚本读源码与基线）+ scripts/**
CHECK_INPUT_ROOTS: dict[str, list[str]] = {
    "license": [REPO_ROOT],
    "docs-integrity": ["docs", "README.md", ".github/workflows"],
    "script-paths": [REPO_ROOT],
    "admin-config-drift": ["laiyipao/server", "laiyipao/admin"],
    "rust-lints": ["oa4rust/backend"],
    "llm-lab": ["llm-lab"],
    "augmentor-web": ["augmentor/web"],
    "generated-tests": ["oa4rust/backend", "scripts"],
    "openapi-paths": ["oa4rust/backend", "scripts"],
    "generated-artifacts": ["oa4rust/backend", "scripts"],
    "r7-readonly-cross-check": ["oa4rust/backend", "scripts"],
}


def workflow_path_filters(path: Path) -> dict[str, list[str]]:
    """workflow 里 dorny/paths-filter 的 ``filters:`` 块 → {过滤器名: [模式]}。"""
    doc = load(path)
    filters: dict[str, list[str]] = {}
    for job in (doc.get("jobs") or {}).values():
        if not isinstance(job, dict):
            continue
        for step in job.get("steps") or []:
            if not isinstance(step, dict) or CHANGE_FILTER not in str(step.get("uses") or ""):
                continue
            raw = (step.get("with") or {}).get("filters")
            if not isinstance(raw, str):
                continue
            parsed = yaml.safe_load(raw) or {}
            if not isinstance(parsed, dict):
                continue
            for name, patterns in parsed.items():
                if isinstance(patterns, list):
                    filters.setdefault(str(name), []).extend(str(p) for p in patterns)
    return filters


def job_only_ids(job: dict[str, Any]) -> set[str]:
    """一个 job 的所有 step 里 ``--only`` 跑到的 check id。"""
    ids: set[str] = set()
    for step in job.get("steps") or []:
        if not isinstance(step, dict):
            continue
        for text in _strings(step):
            for match in ONLY_RE.finditer(text):
                for token in match.group(1).split(","):
                    token = token.strip()
                    if re.fullmatch(r"[a-z0-9][a-z0-9-]*", token):
                        ids.add(token)
    return ids


def root_covered(root: str, patterns: list[str]) -> bool:
    """输入根是否被 paths 模式覆盖（``<root>/**``、更宽的 ``**``、或 root 下的具体文件）。"""
    for raw in patterns:
        pattern = str(raw).strip().strip("'\"")
        if not pattern or pattern.startswith("!"):
            continue
        if root == REPO_ROOT:
            # 全仓扫描：只有覆盖整个仓库的模式才算。
            if pattern in ("**", "**/*") or pattern.startswith("**"):
                return True
            continue
        base = pattern
        for suffix in ("/**/*", "/**"):
            if base.endswith(suffix):
                base = base[: -len(suffix)]
                break
        if not base or base in ("**", "*"):
            return True
        if base == root or root.startswith(base + "/"):
            return True  # 同根或更宽的祖先目录
        if base.startswith(root + "/"):
            return True  # root 下的具体文件/子目录模式
    return False


def check_paths_coverage(
    paths: list[Path] | None = None,
    roots: dict[str, list[str]] | None = None,
) -> list[str]:
    """gated job 里实跑的每个 check，其输入根必须被该 job 依赖的 paths 过滤器覆盖。

    旧实现没有任何断言：把某个输入树从过滤器里删掉（t298 那样刻意收窄，或误删），
    门禁仍然全绿，只有人读注释才能发现。
    """
    paths = sorted(WORKFLOWS.glob("*.yml")) if paths is None else paths
    roots = CHECK_INPUT_ROOTS if roots is None else roots
    failures: list[str] = []
    seen_checks: set[str] = set()
    for path in paths:
        doc = load(path)
        jobs = doc.get("jobs") or {}
        contract = contracts().get(path.name) or {}
        if not isinstance(contract, dict):
            contract = {}
        always_on = {str(name) for name in contract.get("always_on") or []}
        gated = {str(name) for name in contract.get("gated") or []}
        optional = {str(name) for name in contract.get("optional") or []}
        filters = workflow_path_filters(path)
        for job_name, job in jobs.items():
            if not isinstance(job, dict):
                continue
            only = job_only_ids(job)
            if not only:
                continue
            seen_checks |= only
            condition = str(job.get("if") or "").strip()
            unconditional = condition in ("", "always()", "true", "${{ always() }}")
            if job_name in always_on or unconditional:
                continue  # always_on job 无条件跑，不需要 paths 覆盖
            if job_name not in gated and job_name not in optional:
                continue
            # job 依赖哪些过滤器：if 里 `needs.<job>.outputs.<filter>`
            filter_names = set(
                re.findall(
                    r"needs\.[A-Za-z0-9_-]+\.outputs\.([A-Za-z0-9_-]+)", condition))
            patterns: list[str] = []
            for name in sorted(filter_names):
                patterns.extend(filters.get(name, []))
            for check_id in sorted(only):
                if check_id not in roots:
                    failures.append(
                        f"{path.name}: check `{check_id}` 在 gated job {job_name} 里实跑，"
                        "但 CHECK_INPUT_ROOTS 未登记它的输入根（不能静默跳过）")
                    continue
                for root in roots[check_id]:
                    if not root_covered(root, patterns):
                        failures.append(
                            f"{path.name}: check {check_id} 的输入根 {root} 不在 job "
                            f"{job_name} 的 paths 过滤器里：改 {root} 的 PR 会跳过 {check_id}")
    for check_id in roots:
        if check_id not in seen_checks:
            failures.append(
                f"CHECK_INPUT_ROOTS 里的 `{check_id}` 已不出现在任何 workflow 的 --only"
                "（登记表腐尸，请删除）")
    return failures


def coverage_self_check() -> list[str]:
    """三条注入：过滤器删根 / 全仓扫描移进 gated job / 声明表删登记。"""
    failures: list[str] = []

    def expect(arm: str, label: str, paths: list[Path],
               roots: dict[str, list[str]] | None, needles: list[str]) -> None:
        ran_arm(arm)
        found = check_paths_coverage(paths, roots)
        for needle in needles:
            if not any(needle in failure for failure in found):
                failures.append(f"注入未被发现：{label} 期望 {needle!r}，实得 {found[:3]}")

    def fixture(mutate) -> Path:
        source = WORKFLOWS / "warnings-gate.yml"
        doc = yaml.safe_load(source.read_text(encoding="utf-8"))
        mutate(doc)
        directory = Path(tempfile.mkdtemp(prefix="coverage-fixture-"))
        path = directory / "warnings-gate.yml"
        path.write_text(
            yaml.safe_dump(doc, allow_unicode=True, sort_keys=False), encoding="utf-8")
        return path

    def filter_step(doc: dict[str, Any]) -> dict[str, Any]:
        for job in doc["jobs"].values():
            for step in (job or {}).get("steps") or []:
                if isinstance(step, dict) and CHANGE_FILTER in str(step.get("uses") or ""):
                    return step
        raise AssertionError("fixture：找不到 paths-filter 步骤")

    # (a) 从 filters 块删掉 oa4rust/backend/**。
    def drop_backend(doc: dict[str, Any]) -> None:
        step = filter_step(doc)
        step["with"]["filters"] = re.sub(
            r"\n\s+- 'oa4rust/backend/\*\*'", "", str(step["with"]["filters"]))

    expect("coverage-drop-backend", "删掉 oa4rust/backend/**",
           [fixture(drop_backend)], None, ["rust-lints", "generated-tests"])

    # (b) docs-integrity 从 cheap-gates 移到 gated 的 heavy job。
    def move_docs(doc: dict[str, Any]) -> None:
        for job_name, needle, replacement in (
            ("cheap-gates", ",docs-integrity", ""),
            ("warnings-gate", "rust-lints", "rust-lints,docs-integrity"),
        ):
            for step in doc["jobs"][job_name].get("steps") or []:
                run = str((step or {}).get("run") or "")
                if "--only" not in run:
                    continue
                step["run"] = run.replace(needle, replacement, 1)
                break

    expect("coverage-docs-moved", "docs-integrity 移进 gated job",
           [fixture(move_docs)], None, ["docs-integrity", "docs"])

    # (c) 从声明表删掉一个 check。
    without = {k: v for k, v in CHECK_INPUT_ROOTS.items() if k != "rust-lints"}
    expect("coverage-registry-missing", "声明表删登记",
           [WORKFLOWS / "warnings-gate.yml"], without, ["rust-lints"])
    extra = dict(CHECK_INPUT_ROOTS)
    extra["__self_test_stale__"] = ["nowhere"]
    expect("coverage-registry-stale", "登记表腐尸",
           [WORKFLOWS / "warnings-gate.yml"], extra, ["__self_test_stale__"])
    return failures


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
    try:
        yaml.load(path.read_text(encoding="utf-8"), Loader=_NoDuplicateKeysLoader)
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
    declared_schedule_only = [str(name) for name in contract.get("schedule_only") or []]
    declared_filter = {
        str(key): str(value) for key, value in (contract.get("filter_map") or {}).items()
    }
    # 前后端过滤器只影响注入的 *_CHANGED 值；未声明时按 gated 全算 backend。
    backend_gated = [str(name) for name in contract.get("backend_gated") or declared_gated]
    frontend_gated = [str(name) for name in contract.get("frontend_gated") or []]
    if not declared_always and not declared_gated:
        failures.append(f"{path.name}: gate contract 未声明 always_on/gated")
    # needs 的并集校验必须覆盖 gate 可能拿到的全部分类：always_on+gated+optional+pair。
    classified = (
        declared_always
        + declared_gated
        + declared_optional
        + declared_pair
    )
    for name in declared_schedule_only:
        if name not in classified:
            classified.append(name)
    if sorted(classified) != sorted(deps):
        failures.append(
            f"{path.name}: gate contract needs={sorted(classified)} 与 gate.needs={sorted(deps)} 不一致"
        )
    config = {
        "always_on": declared_always,
        "gated": declared_gated,
        "optional": declared_optional,
        "pair": declared_pair,
        "schedule_only": declared_schedule_only,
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
            ("SCHEDULE_ONLY_JSON", declared_schedule_only),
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

    # 分类表来源必须可被契约校验：argv 来源要有静态字面量，硬编码来源要与契约
    # 集合一致，解析不出就 fail-loud（旧实现只看 argv 字面量，硬编码 body 完全
    # 跳过校验）。
    if decision_steps:
        classifications = gate_body_classifications(code)
        try:
            argv_names = gate_argv_names(decision_steps[0], path.name)
        except ValueError:
            argv_names = []
        for field_name, declared in (
            ("always_on", declared_always),
            ("gated", declared_gated),
            ("optional", declared_optional),
            ("pair", declared_pair),
            ("filter_map", declared_filter),
            ("schedule_only", declared_schedule_only),
        ):
            declared_set = set(declared)
            info = classifications.get(field_name)
            if info is None:
                # optional 允许 body 不读（能跳过本来就是它的语义）；其它分类不读
                # 说明 gate 根本没执行契约里的约束。
                if declared_set and field_name != "optional":
                    failures.append(
                        f"{path.name}: contract 声明了 {field_name}="
                        f"{sorted(declared_set)}，但 gate body 不读它"
                        "（分类表与实现脱节）"
                    )
                continue
            if info["source"] == "argv":
                for position in info["positions"]:
                    if position - 1 >= len(argv_names):
                        failures.append(
                            f"{path.name}: {field_name} 读了 sys.argv[{position}]，"
                            "但 gate 步骤的 argv 里没有这个位置"
                        )
                        continue
                    variable = argv_names[position - 1]
                    if variable not in literals:
                        failures.append(
                            f"{path.name}: {field_name} 来自 argv 变量 {variable}，"
                            "但 gate 步骤里没有它的静态字面量（无法被契约校验）"
                        )
            elif info["source"] == "unparsed":
                failures.append(
                    f"{path.name}: gate body 的 {field_name} 分类表无法静态解析"
                    f"（{info['raw'][:60]!r}）；请改成从 argv 传入或写成字面量"
                )
            else:
                members = set(info["members"])
                if members != declared_set:
                    failures.append(
                        f"{path.name}: gate body 的 {field_name} 与 contract 不一致："
                        f"body 多={sorted(members - declared_set)} "
                        f"contract 多={sorted(declared_set - members)}"
                    )

    # job 级 if 与契约分类的矛盾：always_on 必须恒真，optional 必须有 if 说明为何可跳过。
    def job_condition(name: str) -> str:
        job = jobs.get(name)
        return str((job or {}).get("if") or "").strip()

    always_true = {"", "always()", "true", "${{ always() }}"}
    for name in declared_always:
        condition = job_condition(name)
        if condition not in always_true:
            failures.append(
                f"{path.name}: job {name} 在 contract 的 always_on 里，"
                f"但它的 if 不是恒真：{condition!r}"
            )
    for name in declared_optional:
        if not job_condition(name):
            failures.append(
                f"{path.name}: job {name} 在 contract 的 optional 里，但没有 if；"
                "optional 的语义是「可合法跳过」，必须用 if 说明为什么"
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
        "schedule_only": declared_schedule_only,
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
        if declared_schedule_only and argv_names.count("EVENT_NAME") != 1:
            failures.append(
                f"{path.name}: contract 声明了 schedule_only={declared_schedule_only}，"
                "但 gate 步骤的 argv 没有恰好传入一次 EVENT_NAME"
                "（schedule/workflow_dispatch 必跑判定无法自检）"
            )
        if declared_schedule_only and argv_names.count("EVENT_NAME") == 1:
            rc = inject("schedule")
            if rc != 0:
                failures.append(
                    f"{path.name}: schedule/workflow_dispatch 事件下 schedule_only "
                    f"{declared_schedule_only} 全 success 时 gate 未通过（exit {rc}）"
                )
            ctx_sched = {**base_ctx, "mode": "schedule", "target": ""}
            args_sched = [arg_value(name, ctx_sched) for name in argv_names]
            results_sched = json.loads(args_sched[argv_names.index("NEEDS_JSON")])
            for job in declared_schedule_only:
                results_sched[job] = {"result": "skipped"}
            args_sched[argv_names.index("NEEDS_JSON")] = json.dumps(results_sched)
            rc = run_injected(code, args_sched)
            if rc == 0:
                failures.append(
                    f"{path.name}: schedule/workflow_dispatch 下 schedule_only "
                    f"{declared_schedule_only} 被跳过时 gate 仍通过"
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


# 夹具名册：structural_self_check() 里每个 expect(...) 都必须登记在这里。
# 名册本身是元覆盖——删掉某个夹具会让「实跑名册」缺一项从而变红，否则
# 「删掉夹具 5 仍全绿」这类退化无人发现（t309 的 F1）。
STRUCTURAL_FIXTURES = (
    "body-drift",
    "argv-drift",
    "always-on-bad-if",
    "optional-drop-if",
    "always-assert-dropped",
)


def roster_failures(declared, executed) -> list[str]:
    """名册与实跑的对账：少了（夹具被删）或多了（名册腐尸）都返回失败。

    抽成纯函数是为了让它自己被自测：判据写在 structural_self_check() 里时，
    把 `if missing:` 改成恒假就能让整条元覆盖失效而 --self-test 仍绿
    （t311 的 finding）。纯函数配合成输入的自测后，判据被禁用会立刻变红。
    """
    failures: list[str] = []
    missing = set(declared) - set(executed)
    extra = set(executed) - set(declared)
    if missing:
        failures.append(
            f"structural_self_check 少跑了夹具 {sorted(missing)}："
            "STRUCTURAL_FIXTURES 登记了它们，但没有任何 expect(...) 执行——"
            "夹具被删掉时 --self-test 会静默变绿"
        )
    if extra:
        failures.append(
            f"structural_self_check 跑了未登记的夹具 {sorted(extra)}："
            "请登记进 STRUCTURAL_FIXTURES，否则删掉它不会被发现"
        )
    return failures


def roster_self_check() -> list[str]:
    """用合成输入验证 roster_failures() 本身有牙（判据被禁用时这里红）。"""
    failures: list[str] = []
    cases = (
        ({"a", "b"}, {"a", "b"}, None, "完全一致时不应报错"),
        ({"a", "b"}, {"a"}, "少跑了夹具", "夹具被删必须报「少跑了夹具」"),
        ({"a"}, {"a", "b"}, "跑了未登记的夹具", "名册腐尸必须报「跑了未登记的夹具」"),
        (set(), {"a"}, "跑了未登记的夹具", "空名册 + 有实跑必须报"),
        ({"a"}, set(), "少跑了夹具", "有名册 + 零实跑必须报"),
    )
    for declared, executed, needle, why in cases:
        if needle == "少跑了夹具":
            ran_arm("roster-missing")
        elif needle == "跑了未登记的夹具":
            ran_arm("roster-extra")
        found = roster_failures(declared, executed)
        if needle is None:
            if found:
                failures.append(f"roster_self_check：{why}，实得 {found}")
            continue
        if not any(needle in item for item in found):
            failures.append(
                f"roster_self_check：{why}（期望含 {needle!r}，实得 {found}）"
                "——roster_failures 的判据是否被改成了恒假？"
            )
    return failures


def structural_self_check() -> list[str]:
    """注入式自检：分类表漂移与 job if 矛盾必须被抓到（拆掉断言则本步变红）。"""
    failures: list[str] = []
    executed: set[str] = set()

    def fixture(workflow: str, mutate, inject: bool = False) -> list[str]:
        source = ROOT / ".github" / "workflows" / workflow
        doc = yaml.safe_load(source.read_text(encoding="utf-8"))
        mutate(doc)
        with tempfile.TemporaryDirectory(prefix="gate-fixture-") as tmp:
            path = Path(tmp) / workflow
            path.write_text(
                yaml.safe_dump(doc, allow_unicode=True, sort_keys=False),
                encoding="utf-8",
            )
            return audit(path, inject)[0]

    def expect(
        label: str,
        workflow: str,
        mutate,
        needles: list[str],
        inject: bool = False,
    ) -> None:
        # 夹具前提失效（真实 workflow 改写成没有那个子串了）必须是清晰的
        # ::error:: 失败，而不是未捕获的 traceback（t309 的 F2）。
        if label in executed:
            failures.append(f"夹具名 {label!r} 重复登记")
        executed.add(label)
        ran_arm(label)
        try:
            found = fixture(workflow, mutate, inject)
        # 前提失效（workflow 被改名/删步骤）必须是清晰的 ::error::，不是裸
        # traceback：gate_run_step 的 next(...) 抛 StopIteration、doc["jobs"]["gate"]
        # 抛 KeyError，都要在这里统一成同一条失败信息（t316 F-316-1）。
        except (AssertionError, StopIteration, KeyError) as exc:
            failures.append(f"夹具 {label}（{workflow}）前提失效：{exc}")
            return
        for needle in needles:
            if not any(needle in failure for failure in found):
                failures.append(
                    f"夹具 {label}：注入未被发现（{workflow} 期望 {needle!r}，实得 {found[:3]}）")

    def gate_run_step(doc: dict[str, Any]) -> dict[str, Any]:
        gate_steps = (doc.get("jobs") or {}).get("gate", {}).get("steps") or []
        for step in gate_steps:
            if isinstance(step, dict) and "Decide gate result" in str(step.get("name") or ""):
                return step
        raise AssertionError(
            "找不到 gate job 里名为 `Decide gate result` 的步骤"
            "（夹具期望该步骤存在，用来读 gate body）"
        )

    # (1) 契约 A / body B：硬编码 always_on 列表多一个 job。
    def body_drift(doc: dict[str, Any]) -> None:
        step = gate_run_step(doc)
        step["run"] = str(step["run"]).replace(
            "always_on = [", 'always_on = ["__self_test_drift__", ', 1)

    expect("body-drift", "oa4rust-ci.yml", body_drift, ["__self_test_drift__", "always_on"])

    # (2) 反向验证：body 从 argv 取分类（warnings-gate），把静态字面量改一个名字。
    def argv_drift(doc: dict[str, Any]) -> None:
        step = gate_run_step(doc)
        run = str(step["run"])
        match = re.search(r"ALWAYS_ON_JSON='(\[[^']*\])'", run)
        if not match:
            raise AssertionError("fixture 前提失效：warnings-gate 没有 ALWAYS_ON_JSON 字面量")
        values = json.loads(match.group(1)) + ["__self_test_argv_drift__"]
        step["run"] = run[: match.start(1)] + json.dumps(values) + run[match.end(1):]

    expect("argv-drift", "warnings-gate.yml", argv_drift, ["__self_test_argv_drift__"])

    # (3) always_on 成员带非恒真 if。
    def bad_if(doc: dict[str, Any]) -> None:
        doc["jobs"]["changes"]["if"] = "github.event_name == 'push'"

    expect("always-on-bad-if", "supplychain-security.yml", bad_if, ["changes", "always_on"])

    # (4) optional 成员没有 if。
    def drop_if(doc: dict[str, Any]) -> None:
        doc["jobs"]["floating-rustsec"].pop("if", None)
        # supplychain-security 的 gate 在 push/PR 下把 floating-rustsec 视为 optional，
        # 若去掉它的 if 却仍让它出现在 OPTIONAL_JSON，contract 就不一致；这里让
        # injection 用 job 条件与 OPTIONAL_JSON 矛盾的同一夹具路径报出 optional 漂移。
        doc["jobs"]["gate"]["steps"][0]["run"] = str(
            doc["jobs"]["gate"]["steps"][0]["run"]
        ).replace('OPTIONAL_JSON=\'["floating-rustsec"]\'', 'OPTIONAL_JSON=\'[]\'')

    expect("optional-drop-if", "supplychain-security.yml", drop_if,
           ["floating-rustsec", "optional"])

    # (5) gate body 里的 always_on 断言被删掉：整条链（arg_value 的 always 模式 →
    # audit 的 inject("always") → body 的 skipped 判定）任何一环断掉都会让这里变红。
    def drop_always_assert(doc: dict[str, Any]) -> None:
        step = gate_run_step(doc)
        run = str(step["run"])
        needle = 'if name in always_on and state == "skipped":'
        if needle not in run:
            raise AssertionError(
                f"fixture 前提失效：warnings-gate 没有 always_on skipped 断言（{needle}）")
        step["run"] = run.replace(needle, "if False and name in always_on and state == \"skipped\":")

    expect("always-assert-dropped", "warnings-gate.yml", drop_always_assert,
           ["always_on", "被跳过时 gate 仍通过"], inject=True)

    # 元覆盖：名册与实跑必须一一对应。少了（夹具被删）或多了（名册腐尸）都红。
    # 判据本身由 roster_self_check() 用合成输入守住。
    failures.extend(roster_failures(STRUCTURAL_FIXTURES, executed))
    failures.extend(roster_self_check())

    return failures


# ──────────── 自证完整性：每个判据都必须有真的跑过的注入臂 ────────────


# 判据 → 注入臂 id。新增判据必须同时登记并让它真的跑过，否则 --self-test
# 末尾的 self_evidence_coverage() 会点名失败（防止「加了判据没加注入」）。
SELF_TEST_ARMS: dict[str, tuple[str, ...]] = {
    # audit()：分类表来源与 job if
    "gate-body-classification": ("body-drift", "argv-drift"),
    "job-if-vs-contract": ("always-on-bad-if", "optional-drop-if"),
    "injected-gate-always": ("always-assert-dropped",),
    # arg_value() 的注入模式
    "injection-good": ("inject-good",),
    "injection-always": ("inject-always",),
    "injection-optional": ("inject-optional",),
    "injection-bad": ("inject-bad",),
    "injection-pair": ("inject-pair",),
    # argv 注册表
    "gate-argv-registry": ("argv-unregistered",),
    # 孤儿 check
    "orphan-check-unwired": ("orphan-unwired",),
    "orphan-check-empty-reason": ("orphan-empty-reason",),
    "orphan-check-stale": ("orphan-stale",),
    "orphan-check-positive": ("orphan-wired-positive",),
    # 孤儿测试
    "orphan-test-unwired": ("orphan-test-unwired",),
    "orphan-test-empty-reason": ("orphan-test-empty-reason",),
    "orphan-test-stale": ("orphan-test-stale",),
    "orphan-test-positive": ("orphan-test-wired-positive",),
    # paths 覆盖
    "paths-coverage-root": ("coverage-drop-backend",),
    "paths-coverage-gated-fullscan": ("coverage-docs-moved",),
    "paths-coverage-unregistered": ("coverage-registry-missing",),
    "paths-coverage-stale": ("coverage-registry-stale",),
    # 夹具名册
    "roster-missing": ("roster-missing",),
    "roster-extra": ("roster-extra",),
}

# 本次 --self-test 进程里跑过的注入臂（只用于末尾对账，不写文件）。
_EXECUTED_ARMS: set[str] = set()


def ran_arm(arm_id: str) -> None:
    """登记一个已执行的注入臂。"""
    _EXECUTED_ARMS.add(arm_id)


def self_evidence_coverage(
    declared: dict[str, tuple[str, ...]] | None = None,
    executed: set[str] | None = None,
) -> list[str]:
    """判据清单与注入臂清单对账：每个判据至少跑过一个臂，臂不得是未登记的黑户。"""
    declared = SELF_TEST_ARMS if declared is None else declared
    executed = _EXECUTED_ARMS if executed is None else executed
    failures: list[str] = []
    for criterion, arms in declared.items():
        if not arms:
            failures.append(f"判据 `{criterion}` 没有登记任何注入臂")
        elif not (set(arms) & executed):
            failures.append(
                f"判据 `{criterion}` 没有跑过任何注入臂（候选 {sorted(arms)}）："
                "加判据不加注入 = 这条判据可能恒绿"
            )
    known = {arm for arms in declared.values() for arm in arms}
    for arm in sorted(executed - known):
        failures.append(f"注入臂 `{arm}` 未登记在任何判据下（请登记，否则删掉它不会被发现）")
    return failures


def self_evidence_self_check() -> list[str]:
    """合成输入验证 self_evidence_coverage 本身有牙（判据被改成恒真时这里红）。"""
    failures: list[str] = []
    cases = (
        ({"c": ("a",)}, {"a"}, None, "一一对应时不应报错"),
        ({"c": ("a",), "d": ("b",)}, {"a"}, "判据 `d`", "判据没有臂必须点名"),
        ({"c": ()}, set(), "没有登记任何注入臂", "空臂列表必须报"),
        ({"c": ("a",)}, {"a", "x"}, "注入臂 `x`", "未登记的臂必须报"),
    )
    for declared, executed, needle, why in cases:
        found = self_evidence_coverage(declared, executed)
        if needle is None:
            if found:
                failures.append(f"self_evidence_self_check：{why}，实得 {found}")
            continue
        if not any(needle in item for item in found):
            failures.append(
                f"self_evidence_self_check：{why}（期望含 {needle!r}，实得 {found}）")
    return failures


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
    # 孤儿测试：scripts/tests 下的测试必须被 workflow 调用或登记理由。
    test_failures = orphan_test_check()
    failures.extend(test_failures)
    if not test_failures and not args.stats:
        print(
            f"orphan test OK: {len(test_files())} 个测试文件"
            f"（{len(UNWIRED_TESTS)} 登记为不接线）"
        )
    # gated job 的 check 输入根必须被 paths 过滤器覆盖。
    coverage_failures = check_paths_coverage()
    failures.extend(coverage_failures)
    if not coverage_failures and not args.stats:
        print(
            f"check paths OK: {len(CHECK_INPUT_ROOTS)} 个 check 的输入根"
            "已被 gated job 的 paths 过滤器覆盖"
        )
    if args.self_test:
        _EXECUTED_ARMS.clear()
        failures.extend(injection_self_check())
        failures.extend(registry_self_check())
        failures.extend(orphan_self_check())
        failures.extend(orphan_test_self_check())
        failures.extend(coverage_self_check())
        failures.extend(structural_self_check())
        # 自证完整性：判据 ↔ 注入臂一一对应（最后跑，前面所有臂都已登记）。
        failures.extend(self_evidence_coverage())
        failures.extend(self_evidence_self_check())
    if failures:
        for failure in failures:
            print(f"::error::{failure}", file=sys.stderr)
        return 1
    print(f"workflow gate OK: {len(paths)} workflow(s) checked")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
