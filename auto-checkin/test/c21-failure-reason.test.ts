// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// C21/B2：失败分类结构化。词表必须与 C23/D1 共用同一集合，
// 否则同一失败在 run record 与面板里会得到两种分类。
import assert from "node:assert/strict";
import { test } from "node:test";
import { FAILURE_REASONS, classifyFailure, isRetryableFailure } from "../src/types.js";
import { ERROR_CLASSES, deriveErrorClass } from "../src/run-record.js";

test("C21/B2 失败原因枚举与 C23/D1 词表完全一致", () => {
  assert.deepEqual([...FAILURE_REASONS], [...ERROR_CLASSES]);
});

test("classifyFailure 把自由文本映射为结构化枚举（非自由文本）", () => {
  const cases: Array<[string, string]> = [
    ["登录失败，请重新登录", "auth_expired"],
    ["检测到阿里云 WAF 人机验证（滑块）", "challenge_required"],
    ["fetch failed: ETIMEDOUT", "network"],
    ["selector 未找到元素", "selector_drift"],
    ["签到接口失败：系统维护", "site_error"],
    ["配置中已禁用", "validation"],
    ["完全无法归类的提示", "unknown"],
    ["", "unknown"],
  ];
  for (const [message, expected] of cases) {
    assert.equal(classifyFailure(message), expected, `message=${message}`);
    assert.ok(FAILURE_REASONS.includes(classifyFailure(message)));
  }
});

test("classifyFailure 与 C23 deriveErrorClass 对同一消息结论一致", () => {
  const messages = [
    "会话已过期，请重新登录",
    "人机验证 challenge 未完成",
    "网络 timeout",
    "元素定位 selector 变更",
    "配置中已禁用",
    "签到接口失败",
    "没有关键词的提示",
    "",
  ];
  for (const message of messages) {
    assert.equal(
      classifyFailure(message),
      deriveErrorClass(message),
      `同一消息两种分类：${message}`,
    );
  }
});

test("isRetryableFailure：仅网络/站点错误可重试，人机验证与配置错误不可重试", () => {
  assert.equal(isRetryableFailure("network"), true);
  assert.equal(isRetryableFailure("site_error"), true);
  assert.equal(isRetryableFailure("challenge_required"), false);
  assert.equal(isRetryableFailure("auth_expired"), false);
  assert.equal(isRetryableFailure("validation"), false);
  assert.equal(isRetryableFailure("selector_drift"), false);
  assert.equal(isRetryableFailure("unknown"), false);
});
