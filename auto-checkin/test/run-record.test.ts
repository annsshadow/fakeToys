// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// C23：跨项目 run record（从 auto-checkin 起步）。
// 静态导入 run-record 是安全的：数据目录在追加时解析，不受模块加载顺序影响。
// runner 里 store.ts 在 import 时确定数据目录，因此 runner 只用动态导入。
import assert from "node:assert/strict";
import { test } from "node:test";
import { existsSync, mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { AppConfig, CheckinResult } from "../src/types.js";
import {
  appendRunRecord,
  deriveErrorClass,
  validateRunRecord,
  type RunRecord,
} from "../src/run-record.js";

const DATA_DIR = mkdtempSync(join(tmpdir(), "auto-checkin-run-record-"));
process.env.AUTO_CHECKIN_DATA_DIR = DATA_DIR;
process.env.AUTO_CHECKIN_LOCK_DIR = mkdtempSync(join(tmpdir(), "auto-checkin-run-record-lock-"));
const RECORD_PATH = join(DATA_DIR, "run-records.jsonl");

function result(overrides: Partial<CheckinResult> = {}): CheckinResult {
  return {
    siteId: "xingchi",
    siteName: "星驰API",
    timestamp: new Date().toISOString(),
    status: "failed",
    reward: null,
    balance: 12345.67,
    currency: "积分",
    message: "登录失败：邮箱 alice@example.com 余额 12345.67",
    screenshot: "screenshots/xingchi-2026.png",
    durationMs: 42,
    ...overrides,
  };
}

function readRecords(): unknown[] {
  if (!existsSync(RECORD_PATH)) return [];
  return readFileSync(RECORD_PATH, "utf8")
    .split("\n")
    .filter((line) => line.trim() !== "")
    .map((line) => JSON.parse(line) as unknown);
}

test("deriveErrorClass 把自由文本失败消息收敛为结构化枚举", () => {
  assert.equal(deriveErrorClass("WAF 人机验证（滑块），请重试"), "challenge_required");
  assert.equal(deriveErrorClass("会话已过期，请重新登录"), "auth_expired");
  assert.equal(deriveErrorClass("网络异常 timeout"), "network");
  assert.equal(deriveErrorClass("找不到元素 selector 漂移"), "selector_drift");
  assert.equal(deriveErrorClass("未知错误 xyz"), "unknown");
  assert.equal(deriveErrorClass(""), "unknown");
});

test("appendRunRecord 每次追加一行，字段稳定且通过 schema 校验", () => {
  const first = appendRunRecord(result());
  const second = appendRunRecord(result({ status: "success", message: "已签到" }));
  const records = readRecords();
  assert.equal(records.length, 2);
  for (const rec of records) {
    assert.equal(validateRunRecord(rec), true);
  }
  assert.notEqual(first.run_id, second.run_id);
  assert.deepEqual(Object.keys(records[0] as object).sort(), Object.keys(records[1] as object).sort());
  assert.equal((records[0] as RunRecord).run_id, first.run_id);
  assert.equal((records[1] as RunRecord).run_id, second.run_id);
  assert.equal((records[1] as RunRecord).status, "success");
});

test("run record 不泄露邮箱/余额/截图内容，也不含绝对路径", () => {
  const rec = appendRunRecord(result({
    message: "邮箱 alice@example.com 余额 12345.67 截图内容 SECRET_PIXEL_DATA",
    screenshot: "screenshots/xingchi-2026.png",
  }));
  const line = readFileSync(RECORD_PATH, "utf8")
    .split("\n")
    .find((text) => text.includes(rec.run_id));
  assert.ok(line, "应能在 JSONL 中找到刚写入的记录");
  for (const secret of ["alice@example.com", "12345.67", "SECRET_PIXEL_DATA", "余额"]) {
    assert.equal(line.includes(secret), false, `run record 泄漏了 ${secret}`);
  }
  assert.equal(rec.message, "");
  assert.deepEqual(rec.artifacts, [{ kind: "screenshot", path: "screenshots/xingchi-2026.png" }]);
  assert.equal(line.includes(DATA_DIR), false);
});

test("绝对路径或越界路径的截图产物不会被写入", () => {
  const absolute = appendRunRecord(result({ screenshot: "/var/tmp/shot.png" }));
  assert.deepEqual(absolute.artifacts, []);
  const traversal = appendRunRecord(result({ screenshot: "screenshots/../../secrets.png" }));
  assert.deepEqual(traversal.artifacts, []);
});

test("validateRunRecord 拒绝非法字段", () => {
  const good = appendRunRecord(result());
  assert.equal(validateRunRecord(good), true);
  assert.equal(validateRunRecord({ ...good, run_id: undefined }), false);
  assert.equal(validateRunRecord({ ...good, status: "weird" }), false);
  assert.equal(validateRunRecord({ ...good, error_class: "free text" }), false);
  assert.equal(validateRunRecord({ ...good, started_at: 123 }), false);
  assert.equal(validateRunRecord({ ...good, artifacts: "screenshots/x.png" }), false);
});

test("runSite 结束时追加一条 run record（与结果状态一致）", async () => {
  // runner → store 在 import 时确定数据目录，必须晚于 env 设置再动态导入。
  const { runSite } = await import("../src/runner.js");
  const before = readRecords().length;
  const cfg: AppConfig = {
    schedule: { cron: "0 9 * * *", timezone: "Asia/Shanghai", runOnStartup: false },
    browser: { headless: true, timeoutMs: 1000 },
    sites: { agentrouter: { enabled: false } },
    panel: { host: "127.0.0.1", port: 8787, token: "" },
  };
  const out = await runSite("agentrouter", cfg);
  assert.equal(out?.status, "skipped");
  const after = readRecords();
  assert.equal(after.length, before + 1);
  const record = after[after.length - 1] as RunRecord;
  assert.equal(record.status, "skipped");
  assert.equal(record.component, "agentrouter");
  assert.equal(validateRunRecord(record), true);
});
