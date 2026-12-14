// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// check-slo.mjs 的守卫测试（"守卫的守卫"，与 coverage-gate.test.mjs 同惯例）：
// 不但验证正确路径 PASS，更要验证该红的必须红 —— 预算超线、漂移、缺样本、
// 上调未 force 四种情况一个都不能漏。

import { checkSlo, updateBaseline, STATUS } from './check-slo.mjs';

let bad = 0;
function check(cond, msg) {
  if (cond) console.log(`PASS ${msg}`);
  else { console.error(`FAIL ${msg}`); bad++; }
}

const base = {
  meta: { what: 'fixture', updated_at: '2026-01-01' },
  paths: {
    '/auth/guest': { budget_ms: 500, p50_ms: 30, p95_ms: 35, p99_ms: 39, qps: 600 },
    '/redeem': { budget_ms: 300, p50_ms: 18, p95_ms: 21, p99_ms: 25, qps: 1000 },
  },
};
const good = [
  { label: '/auth/guest', total: 100, p50_ms: 31, p95_ms: 36, p99_ms: 40, qps: 600, err_rate: 0 },
  { label: '/redeem', total: 100, p50_ms: 19, p95_ms: 22, p99_ms: 26, qps: 1000, err_rate: 0 },
];

// 1. 正确输入全绿。
{
  const r = checkSlo(base, good);
  check(r.ok && r.checks.length === 2 && r.checks.every((c) => c.status === STATUS.PASS), '达标样本判 PASS');
}

// 2. 预算超线（p95 > budget）必须 BUDGET_BREACH 且整体 fail。
{
  const r = checkSlo(base, [
    good[0],
    { ...good[1], p95_ms: 301 },
  ]);
  check(!r.ok && r.checks.find((c) => c.label === '/redeem').status === STATUS.BUDGET_BREACH, 'p95 超预算判 BUDGET_BREACH');
}

// 3. 错误率非 0 必须 fail（即使 p95 达标）。
{
  const r = checkSlo(base, [{ ...good[0], err_rate: 0.01 }, good[1]]);
  check(!r.ok && r.checks.find((c) => c.label === '/auth/guest').status === STATUS.BUDGET_BREACH, 'err_rate > 0 判 BUDGET_BREACH');
}

// 4. 漂移 > 20% 必须 REVIEW（变好超过 20% 也一样要复核）。
{
  const r = checkSlo(base, [{ ...good[0], p95_ms: 27 }, good[1]]); // -22.9%
  check(!r.ok && r.checks.find((c) => c.label === '/auth/guest').status === STATUS.REVIEW, '变好超过 20% 判 REVIEW');
}

// 5. 缺样本必须 MISSING（不得当成 PASS）。
{
  const r = checkSlo(base, [good[0]]);
  check(!r.ok && r.missing.includes('/redeem') && r.checks.find((c) => c.label === '/redeem').status === STATUS.MISSING, '缺测路径判 MISSING');
}

// 6. 零样本（total=0）即使 p95=0 也必须 MISSING —— 防 playertest 空样本假绿。
{
  const r = checkSlo(base, [{ ...good[0], total: 0, p95_ms: 0 }, good[1]]);
  check(!r.ok && r.missing.includes('/auth/guest'), '零样本判 MISSING（防假绿）');
}

// 7. 基线外路径必须 EXTRA，不被静默忽略。
{
  const r = checkSlo(base, [...good, { label: '/new', total: 10, p95_ms: 10, err_rate: 0 }]);
  check(!r.ok && r.extra.includes('/new'), '基线外路径判 EXTRA');
}

// 8. --update：小幅更新可刷新，不改入参。
{
  const next = updateBaseline(base, [{ ...good[0], p95_ms: 36 }, good[1]]); // +2.86% < 5%
  check(next.paths['/auth/guest'].p95_ms === 36 && base.paths['/auth/guest'].p95_ms === 35, 'update 刷新基线且不改入参');
}

// 9. --update 上调 > 5% 未 force 必须拒绝。
{
  let threw = false;
  try { updateBaseline(base, [{ ...good[0], p95_ms: 40 }, good[1]]); } catch { threw = true; } // +14.3%
  check(threw, '上调超过 +5% 未 force 必须拒绝');
}

// 10. --update --force 允许上调。
{
  const next = updateBaseline(base, [{ ...good[0], p95_ms: 40 }, good[1]], { force: true });
  check(next.paths['/auth/guest'].p95_ms === 40, 'force 后允许上调');
}

console.log(bad === 0 ? 'check-slo.test.mjs: 全部通过' : `check-slo.test.mjs: ${bad} 项失败`);
process.exit(bad === 0 ? 0 : 1);
