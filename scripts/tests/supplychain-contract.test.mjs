// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/** C25 门禁自测：workflow 结构 + gitleaks 基线语义 + 注入式 gate。
 *  先于实现落地；任何一条被削弱，测试必须红。
 */

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const WORKFLOW = join(ROOT, ".github", "workflows", "supplychain-security.yml");
const CONTRACT = join(ROOT, "scripts", "security-supplychain-contract.yml");
const GUARD = join(ROOT, "scripts", "ci-workflow-gate.py");
const TOOLS = join(ROOT, "scripts", "security-baseline-tools.py");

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
