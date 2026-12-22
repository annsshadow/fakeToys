// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// C11：可观测性基线——消费 C23 run record 产出 p95 / 失败率读数。
// 核心纪律：不伪造监控数据。无样本时读数必须是 null（"无可观测数据"），
// 而不是 0ms / 0%（那会被误读成"很快"、"很健康"的假象）。
import assert from "node:assert/strict";
import { test } from "node:test";
import { mkdtempSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  percentile,
  computeRunMetrics,
  readRunRecords,
  loadRunMetrics,
} from "../src/metrics.js";
import type { RunRecord } from "../src/run-record.js";

function rec(overrides: Partial<RunRecord> = {}): RunRecord {
  return {
    schema_version: "1.0",
    run_id: "r-" + Math.random().toString(36).slice(2),
    project: "auto-checkin",
    component: "xingchi",
    operation: "checkin",
    started_at: "2026-01-01T00:00:00.000Z",
    ended_at: "2026-01-01T00:00:01.000Z",
    duration_ms: 1000,
    status: "success",
    error_class: null,
    counters: {},
    degraded: false,
    backend: null,
    message: "",
    artifacts: [],
    request_id: null,
    meta: {},
    ...overrides,
  };
}

test("percentile 线性插值：空→null、单值、偶数样本、p95", () => {
  assert.equal(percentile([], 0.95), null, "无样本不得返回伪造数字");
  assert.equal(percentile([42], 0.95), 42);
  assert.equal(percentile([10, 20, 30, 40], 0.5), 25, "偶数样本中位数应为插值");
  assert.ok(Math.abs((percentile([1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 0.95) ?? 0) - 9.55) < 1e-9);
  // 内部排序，未排序输入也给出正确分位数（避免调用方忘排序得到假读数）
  assert.equal(percentile([5, 1, 3], 0.5), 3);
});

test("computeRunMetrics：p95/失败率/按错误分类读数", () => {
  const records: RunRecord[] = [];
  for (let i = 1; i <= 8; i++) {
    records.push(rec({ duration_ms: i * 100 })); // 100..800 成功
  }
  records.push(rec({ status: "failed", error_class: "network", duration_ms: 1000 }));
  records.push(rec({ status: "failed", error_class: "auth_expired", duration_ms: 2000 }));
  records.push(rec({ status: "skipped", duration_ms: 0 })); // 跳过不计入分母

  const m = computeRunMetrics(records);
  assert.equal(m.sampleCount, 10, "有效样本应排除 skipped");
  assert.equal(m.successCount, 8);
  assert.equal(m.failedCount, 2);
  assert.equal(m.skippedCount, 1);
  assert.equal(m.failureRate, 0.2, "失败率 = 失败 / (成功+失败)，排除 skipped");
  // sorted = [100..800,1000,2000], n=10, h=8.55 → 1000+0.55*(2000-1000)=1550
  assert.equal(m.p50Ms, 550);
  assert.ok(Math.abs((m.p95Ms ?? 0) - 1550) < 1e-9);
  assert.equal(m.maxMs, 2000);
  assert.deepEqual(m.byErrorClass, { network: 1, auth_expired: 1 });
});

test("空样本与全 skipped：失败率/p95 为 null，不伪造健康假象", () => {
  const empty = computeRunMetrics([]);
  assert.equal(empty.sampleCount, 0);
  assert.equal(empty.failureRate, null, "无有效样本失败率必须 null");
  assert.equal(empty.p50Ms, null);
  assert.equal(empty.p95Ms, null);
  assert.equal(empty.maxMs, null);

  const skippedOnly = computeRunMetrics([rec({ status: "skipped" }), rec({ status: "skipped" })]);
  assert.equal(skippedOnly.sampleCount, 0);
  assert.equal(skippedOnly.failureRate, null);
  assert.equal(skippedOnly.p95Ms, null);
});

test("失败率口径排除 skipped（与面板 successRate 同口径）", () => {
  const records = [rec({ status: "success" }), rec({ status: "failed", error_class: "site_error" })];
  for (let i = 0; i < 8; i++) records.push(rec({ status: "skipped" }));
  const m = computeRunMetrics(records);
  assert.equal(m.failureRate, 0.5, "1 失败 / (1 成功 + 1 失败) = 0.5，不是 0.1");
});

test("readRunRecords 用 schema 校验，诚实上报无效行数而非静默丢弃", () => {
  const dir = mkdtempSync(join(tmpdir(), "auto-checkin-metrics-"));
  const path = join(dir, "run-records.jsonl");
  const valid = rec({ duration_ms: 111, status: "failed", error_class: "network" });
  writeFileSync(path, [
    JSON.stringify(valid),
    "{broken json",                              // JSON 解析失败
    JSON.stringify({ ...rec(), status: "weird" }), // schema 校验拒绝
    "",                                           // 空行不计入
  ].join("\n"), "utf8");
  const out = readRunRecords(path);
  assert.equal(out.records.length, 1, "只接受通过 schema 校验的行");
  assert.equal(out.invalidLines, 2, "无效行必须被计数上报，不得静默丢弃");
  assert.equal(out.records[0].run_id, valid.run_id);
});

test("loadRunMetrics 文件不存在时返回空指标，不编造数据", () => {
  const path = join(mkdtempSync(join(tmpdir(), "auto-checkin-metrics-")), "absent.jsonl");
  assert.equal(existsSync(path), false);
  const m = loadRunMetrics(path);
  assert.equal(m.sampleCount, 0);
  assert.equal(m.failureRate, null);
  assert.equal(m.p95Ms, null);
});
