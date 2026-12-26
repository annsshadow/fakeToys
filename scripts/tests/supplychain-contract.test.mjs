// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/** C25 门禁自测：workflow 结构 + gitleaks 基线语义 + 注入式 gate。
 *  先于实现落地；任何一条被削弱，测试必须红。
 */

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const WORKFLOW = join(ROOT, ".github", "workflows", "supplychain-security.yml");
const CONTRACT = join(ROOT, "scripts", "security-supplychain-contract.yml");
const GUARD = join(ROOT, "scripts", "ci-workflow-gate.py");
const TOOLS = join(ROOT, "scripts", "security-baseline-tools.py");
const PIP_AUDIT_BASELINE = join(ROOT, "pip-audit-baseline.json");

function python(script, ...args) {
  const r = spawnSync("python", [script, ...args], { cwd: ROOT, encoding: "utf8", timeout: 120_000 });
  if (r.error) throw r.error;
  return r;
}

test("workflow 与 contract 存在且 pull_request 无 paths 过滤", () => {
  const yml = readFileSync(WORKFLOW, "utf8");
  const contract = readFileSync(CONTRACT, "utf8");
  assert.match(yml, /pull_request:/);
  assert.match(contract, /always_on:/);
  assert.match(contract, /gated:/);
  const prBlock = yml.split(/^  pull_request:/m)[1]?.split(/^  [a-z_]+:/m)[0] || "";
  assert.doesNotMatch(prBlock, /^\s*paths:/m);
});

test("guard 通过（含 changes job / 聚合 gate / paths 命中必跑注入）", () => {
  const r = python(GUARD, "--self-test", "--workflows", WORKFLOW);
  assert.equal(r.status, 0, `${r.stdout}\n${r.stderr}`);
  assert.match(r.stdout, /workflow gate OK/);
});

test("Python lock 一致性门禁在当前仓库是可执行的（有锁则过，无锁必红）", () => {
  const r = python(TOOLS, "lock-check");
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /Python lock consistency OK/);
});

test("gitleaks baseline 新增 finding 必红，基线内 finding 放行", () => {
  const good = python(TOOLS, "baseline-guard");
  assert.equal(good.status, 0, good.stderr);
  assert.match(good.stdout, /gitleaks baseline OK/);
  const report = join(ROOT, ".gitleaks-report.json");
  const original = readFileSync(report, "utf8");
  try {
    const findings = JSON.parse(original);
    findings.push({
      RuleID: "injected",
      File: "scripts/tests/supplychain-contract.test.mjs",
      Commit: "",
      Secret: "x",
      Match: "x",
      StartLine: 9999,
      EndLine: 9999,
      StartColumn: 1,
      EndColumn: 2,
    });
    writeFileSync(report, JSON.stringify(findings));
    const bad = python(TOOLS, "baseline-guard");
    assert.equal(bad.status, 1);
    assert.match(bad.stdout + bad.stderr, /new finding\(s\)/);
  } finally {
    writeFileSync(report, original);
  }
});

// ── pip-audit 基线闸门（T218）──────────────────────────────────────────
// 身份取自 CI artifact `pip-audit-report`（pip-audit 2.10.1，审计
// augmentor/requirements.txt，190 个依赖）。PYSEC-2026-311 在真实报告里
// 出现两次，身份去重之后仍是一条。
const CURRENT_VULNS = [
  ["chromadb", "1.5.9", "PYSEC-2026-311"],
  ["chromadb", "1.5.9", "PYSEC-2026-311"],
  ["chromadb", "1.5.9", "PYSEC-2026-3813"],
  ["chromadb", "1.5.9", "PYSEC-2026-3814"],
  ["chromadb", "1.5.9", "PYSEC-2026-3815"],
  ["orjson", "3.13.0", "PYSEC-2026-4403"],
  ["orjson", "3.13.0", "PYSEC-2026-4404"],
  ["orjson", "3.13.0", "PYSEC-2026-4405"],
  ["orjson", "3.13.0", "PYSEC-2026-4406"],
  ["pillow", "13.0.0", "CVE-2026-137940"],
];

function pipAuditReport(vulns = CURRENT_VULNS) {
  const dependencies = new Map();
  for (const [name, version, id] of vulns) {
    if (!dependencies.has(name)) dependencies.set(name, { name, version, vulns: [] });
    dependencies.get(name).vulns.push({ id, fix_versions: [], aliases: [], description: "" });
  }
  return { dependencies: [...dependencies.values()], fixes: [] };
}

// 独立临时目录：绝不碰 CI 用的 pip-audit-report.json 与真基线。
function withTempDir(fn) {
  const dir = mkdtempSync(join(tmpdir(), "pip-audit-guard-"));
  try {
    return fn(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test("pip-audit 基线覆盖当前报告（真实 9 条身份全命中 ⇒ 绿）", () => withTempDir((dir) => {
  const report = join(dir, "report.json");
  writeFileSync(report, JSON.stringify(pipAuditReport()));
  const r = python(TOOLS, "pip-audit-guard", report);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /pip-audit baseline OK: 9 finding\(s\), 9 baseline entry\/entries/);
}));

test("pip-audit 基线外的新 vuln 必红，并点名 id", () => withTempDir((dir) => {
  const report = join(dir, "report.json");
  writeFileSync(report, JSON.stringify(
    pipAuditReport([...CURRENT_VULNS, ["evil-pkg", "9.9.9", "PYSEC-2099-999"]]),
  ));
  const r = python(TOOLS, "pip-audit-guard", report);
  assert.equal(r.status, 1);
  assert.match(r.stdout + r.stderr, /PYSEC-2099-999/);
  assert.match(r.stderr, /::error::/);
}));

test("基线条目缺 reason/reviewed 必红（临时基线副本，不动真文件）", () => withTempDir((dir) => {
  const report = join(dir, "report.json");
  writeFileSync(report, JSON.stringify(pipAuditReport()));
  for (const field of ["reason", "reviewed"]) {
    const baseline = JSON.parse(readFileSync(PIP_AUDIT_BASELINE, "utf8"));
    delete baseline.entries[0][field];
    const copy = join(dir, `baseline-without-${field}.json`);
    writeFileSync(copy, JSON.stringify(baseline));
    const r = python(TOOLS, "pip-audit-guard", report, "--baseline", copy);
    assert.equal(r.status, 1, `缺 ${field} 仍放行`);
    // 只断言与编码无关的部分：Windows 控制台的 GBK 会把中文 stderr 打花，
    // 中文文案本身由人工命令复核，这里钉的是前缀、条数与条目身份。
    assert.match(r.stderr, /::error::/);
    assert.match(r.stderr, /PYSEC-2026-311/);
  }
}));

test("基线里已消失的条目只打 notice、不判红", () => withTempDir((dir) => {
  const report = join(dir, "report.json");
  const withoutOne = CURRENT_VULNS.filter(([, , id]) => id !== "PYSEC-2026-4406");
  writeFileSync(report, JSON.stringify(pipAuditReport(withoutOne)));
  const r = python(TOOLS, "pip-audit-guard", report);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stderr, /::notice::/);
  assert.match(r.stderr, /PYSEC-2026-4406/);
}));

test("pip-audit 报告缺失 ⇒ 红且带中文错误", () => {
  const r = python(TOOLS, "pip-audit-guard", join(ROOT, "no-such-pip-audit-report.json"));
  assert.equal(r.status, 1);
  assert.match(r.stderr, /::error::/);
  assert.match(r.stderr, /no-such-pip-audit-report\.json/);
});

// ── pip-audit 基线存活性（T230）────────────────────────────────────────
// 基线是上限而不是永久豁免：上游发了修复版、或条目从依赖树里消失，
// 都要有东西把它逼回台面，否则它只是一份越来越长的免死金牌。

test("pip-audit 基线存活性：条目仍在报告里且仍无修复版本 ⇒ 绿", () => withTempDir((dir) => {
  const report = join(dir, "report.json");
  writeFileSync(report, JSON.stringify(pipAuditReport()));
  const r = python(TOOLS, "pip-audit-liveness", report);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /pip-audit baseline liveness OK: 9 entry\/entries still present and unpatchable/);
}));

test("pip-audit 基线存活性：条目从报告里消失 ⇒ 红并点名", () => withTempDir((dir) => {
  const report = join(dir, "report.json");
  const withoutOne = CURRENT_VULNS.filter(([, , id]) => id !== "PYSEC-2026-4406");
  writeFileSync(report, JSON.stringify(pipAuditReport(withoutOne)));
  const r = python(TOOLS, "pip-audit-liveness", report);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /::error::/);
  assert.match(r.stderr, /PYSEC-2026-4406/);
}));

test("pip-audit 基线存活性：上游已有修复版本 ⇒ 红并点名版本", () => withTempDir((dir) => {
  const report = join(dir, "report.json");
  const payload = pipAuditReport();
  const orjson = payload.dependencies.find((dep) => dep.name === "orjson");
  orjson.vulns.find((vuln) => vuln.id === "PYSEC-2026-4406").fix_versions = ["3.14.0"];
  writeFileSync(report, JSON.stringify(payload));
  const r = python(TOOLS, "pip-audit-liveness", report);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /PYSEC-2026-4406/);
  assert.match(r.stderr, /3\.14\.0/);
}));

test("pip-audit 基线存活性：没有报告（离线）⇒ SKIP 而不是误红", () => withTempDir((dir) => {
  const r = python(TOOLS, "pip-audit-liveness", join(dir, "absent-report.json"));
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stderr, /::notice::/);
}));

test("pip-audit 基线存活性：报告不是 JSON ⇒ 红", () => withTempDir((dir) => {
  const report = join(dir, "report.json");
  writeFileSync(report, "{not-json");
  const r = python(TOOLS, "pip-audit-liveness", report);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /::error::/);
}));
