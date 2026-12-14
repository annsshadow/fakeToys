// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// C21/B1：事件驱动等待。waitForCondition 必须在条件成立时立即返回，
// 不靠固定 sleep；且超时预算来自 config.browser.timeoutMs，不得超过。
import assert from "node:assert/strict";
import { test } from "node:test";
import { waitForCondition, type WaitForConditionOptions } from "../src/browser.js";

type Clock = { now: number };

/** 可注入时钟的等待器：用假 sleep 推进时间，避免测试真的睡 45 秒。 */
async function waitWithClock(
  condition: () => Promise<boolean> | boolean,
  opts: WaitForConditionOptions,
): Promise<{ ok: boolean; elapsed: number; polls: number }> {
  let elapsed = 0;
  const clock: Clock = { now: 0 };
  const result = await waitForCondition(condition, {
    ...opts,
    now: () => clock.now,
    sleep: async (ms: number) => {
      elapsed += ms;
      clock.now += ms;
    },
  });
  return { ok: result.ok, elapsed, polls: result.polls };
}

test("条件在第 3 次轮询满足时立刻返回，不再继续等到 deadline", async () => {
  let polls = 0;
  const r = await waitWithClock(
    async () => ++polls >= 3,
    { timeoutMs: 10_000, intervalMs: 100 },
  );
  assert.equal(r.ok, true);
  assert.equal(r.polls, 3);
  assert.equal(r.elapsed, 200, "事件成立时应只等两次间隔，不吃满 10 秒预算");
});

test("条件始终不满足时按预算超时，且不超过 deadline", async () => {
  let polls = 0;
  const r = await waitWithClock(
    () => { polls++; return false; },
    { timeoutMs: 1000, intervalMs: 100 },
  );
  assert.equal(r.ok, false);
  assert.equal(r.elapsed, 1000, "应恰好在超时预算处停止");
  assert.ok(polls >= 10, "轮询次数应与预算/间隔一致");
});

test("条件首次即为真时不产生任何 sleep", async () => {
  const r = await waitWithClock(() => true, { timeoutMs: 5000, intervalMs: 100 });
  assert.equal(r.ok, true);
  assert.equal(r.elapsed, 0);
  assert.equal(r.polls, 1);
});

test("负超时/负间隔被夹取为 0，不使用固定 sleep 默认值偷懒", async () => {
  const r = await waitWithClock(() => false, { timeoutMs: -1, intervalMs: -1 });
  assert.equal(r.ok, false);
  assert.equal(r.elapsed, 0);
  assert.equal(r.polls, 1);
});
