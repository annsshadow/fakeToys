// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// check-slo.mjs — 玩家主链路 SLO 基线守卫（C18 准备 / R82 既有约定）。
//
// slo_baseline.json 的 meta 早已写明"守卫=check-slo.mjs（预算线 + 漂移>20%
// 复核线）"，但脚本一直缺席 —— 基线表引用了一个不存在的守卫。本脚本补上它：
//
//   1. 预算线：每条路径实测 p95_ms <= baseline.budget_ms，且 err_rate == 0。
//      超线 = FAIL（与 cmd/playertest 的 pass 判据同源）。
//   2. 漂移复核线：实测 p95_ms 相对基线 p95_ms 偏差 > DRIFT_PCT（默认 20%）
//      = REVIEW。性能突然变好也要复核 —— 可能是统计口径变了，不是真变快。
//   3. 缺样本 = MISSING，同样是 FAIL：延续 metrics_baseline.go 的纪律
//      "缺样本一律 insufficient_data，绝不降级为 ok"。没测的路径不能算健康。
//
// 输入是 cmd/playertest -json 的真实输出（result[]：label/p95_ms/p50_ms/
// p99_ms/qps/err_rate/budget_ms），本脚本不编造任何观测值。
//
// 用法（值为占位符，真值由部署/CI 注入）：
//   node scripts/check-slo.mjs <report.json>
//   node scripts/check-slo.mjs <report.json> --baseline <baseline.json>
//   node scripts/check-slo.mjs <report.json> --update [--force]
//     --update 用实测值刷新 p50/p95/p99/qps 与 updated_at；若某路径 p95 上调
//     超过 +5%，必须带 --force 并在提交信息里说明理由（与 meta.note 一致）。
//
// 退出码：0 = 全绿；1 = 存在 FAIL/REVIEW/MISSING；2 = 参数或文件错误。

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const DEFAULT_DRIFT_PCT = 20;
const UPDATE_FORCE_PCT = 5;

export const STATUS = Object.freeze({
  PASS: 'PASS',
  BUDGET_BREACH: 'BUDGET_BREACH',
  REVIEW: 'REVIEW',
  MISSING: 'MISSING',
  EXTRA: 'EXTRA',
});

/**
 * 把实测报告按基线逐条归类。纯函数，不读文件、不产生副作用。
 * @param {object} baseline slo_baseline.json 解析结果
 * @param {Array<object>} reports playertest result[]
 * @param {{driftPct?: number}} opts
 * @returns {{ok: boolean, checks: Array<object>, missing: string[], extra: string[]}}
 */
export function checkSlo(baseline, reports, opts = {}) {
  const driftPct = Number.isFinite(opts.driftPct) ? opts.driftPct : DEFAULT_DRIFT_PCT;
  const paths = baseline?.paths ?? {};
  const byLabel = new Map();
  for (const r of Array.isArray(reports) ? reports : []) {
    if (r && typeof r.label === 'string') byLabel.set(r.label, r);
  }

  const checks = [];
  const missing = [];
  for (const [label, base] of Object.entries(paths)) {
    const obs = byLabel.get(label);
    if (!obs || !Number.isFinite(obs.p95_ms) || !(obs.total > 0)) {
      missing.push(label);
      checks.push({ label, status: STATUS.MISSING, observedP95: null, budgetMs: base.budget_ms, driftPct: null });
      byLabel.delete(label);
      continue;
    }

    const p95 = obs.p95_ms;
    const budgetMs = base.budget_ms;
    const errRate = Number.isFinite(obs.err_rate) ? obs.err_rate : 0;
    const budgetOk = p95 <= budgetMs && errRate === 0;
    const drift = base.p95_ms > 0 ? ((p95 - base.p95_ms) / base.p95_ms) * 100 : 0;
    const driftOk = Math.abs(drift) <= driftPct;

    let status = STATUS.PASS;
    if (!budgetOk) status = STATUS.BUDGET_BREACH;
    else if (!driftOk) status = STATUS.REVIEW;

    checks.push({
      label,
      status,
      observedP95: p95,
      budgetMs,
      errRate,
      driftPct: Number.isFinite(drift) ? Number(drift.toFixed(2)) : null,
    });
    byLabel.delete(label);
  }

  // 报告里出现基线没有的路径：明示，防止"多测了一个接口却没人认领"。
  const extra = [...byLabel.keys()];
  for (const label of extra) {
    checks.push({ label, status: STATUS.EXTRA, observedP95: byLabel.get(label).p95_ms ?? null });
  }

  const ok = checks.every((c) => c.status === STATUS.PASS);
  return { ok, checks, missing, extra };
}

/**
 * 生成 --update 后的新基线对象（纯函数，不改入参）。
 * 上调超过 UPDATE_FORCE_PCT 且未 force 时抛错，要求说明。
 */
export function updateBaseline(baseline, reports, opts = {}) {
  const force = opts.force === true;
  const next = structuredClone(baseline);
  const byLabel = new Map(
    (Array.isArray(reports) ? reports : []).filter((r) => r && typeof r.label === 'string').map((r) => [r.label, r]),
  );
  const raises = [];
  for (const [label, base] of Object.entries(next.paths)) {
    const obs = byLabel.get(label);
    if (!obs || !Number.isFinite(obs.p95_ms) || !(obs.total > 0)) continue;
    const raisePct = base.p95_ms > 0 ? ((obs.p95_ms - base.p95_ms) / base.p95_ms) * 100 : 0;
    if (raisePct > UPDATE_FORCE_PCT) raises.push({ label, raisePct: Number(raisePct.toFixed(2)) });
    next.paths[label] = {
      ...base,
      p50_ms: obs.p50_ms,
      p95_ms: obs.p95_ms,
      p99_ms: obs.p99_ms,
      qps: obs.qps,
    };
  }
  if (raises.length > 0 && !force) {
    const err = new Error(
      `以下路径 p95 上调超过 +${UPDATE_FORCE_PCT}%，需 --force 并在提交信息说明理由：${raises.map((r) => `${r.label} +${r.raisePct}%`).join('; ')}`,
    );
    err.raises = raises;
    throw err;
  }
  next.meta = { ...next.meta, updated_at: new Date().toISOString().slice(0, 10) };
  return next;
}

function parseArgs(argv) {
  const positional = [];
  const flags = new Set();
  let baselinePath = fileURLToPath(new URL('./slo_baseline.json', import.meta.url));
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--update' || a === '--force') flags.add(a);
    else if (a === '--baseline') baselinePath = argv[++i];
    else if (a.startsWith('--')) throw new Error(`未知参数: ${a}`);
    else positional.push(a);
  }
  if (positional.length !== 1) throw new Error('用法: check-slo.mjs <report.json> [--baseline <path>] [--update [--force]]');
  return { reportPath: positional[0], baselinePath, flags };
}

function main() {
  let args;
  try {
    args = parseArgs(process.argv.slice(2));
  } catch (e) {
    console.error(`[check-slo] 参数错误: ${e.message}`);
    process.exit(2);
  }
  let baseline, reports;
  try {
    baseline = JSON.parse(fs.readFileSync(args.baselinePath, 'utf8'));
    reports = JSON.parse(fs.readFileSync(args.reportPath, 'utf8'));
    if (!Array.isArray(reports)) throw new Error('报告 JSON 顶层必须是 result 数组');
  } catch (e) {
    console.error(`[check-slo] 读取输入失败: ${e.message}`);
    process.exit(2);
  }

  if (args.flags.has('--update')) {
    try {
      const next = updateBaseline(baseline, reports, { force: args.flags.has('--force') });
      fs.writeFileSync(args.baselinePath, JSON.stringify(next, null, 2) + '\n', 'utf8');
      console.log(`[check-slo] 基线已刷新: ${path.basename(args.baselinePath)}（${next.meta.updated_at}）`);
      process.exit(0);
    } catch (e) {
      console.error(`[check-slo] 拒绝更新: ${e.message}`);
      process.exit(1);
    }
  }

  const result = checkSlo(baseline, reports);
  for (const c of result.checks) {
    const detail = c.status === STATUS.PASS
      ? `p95=${c.observedP95}ms <= budget=${c.budgetMs}ms drift=${c.driftPct}%`
      : c.status === STATUS.MISSING
        ? '缺样本（未测或 0 样本）'
        : c.status === STATUS.EXTRA
          ? '基线未登记该路径'
          : `p95=${c.observedP95}ms budget=${c.budgetMs}ms drift=${c.driftPct}% err=${c.errRate}%`;
    console.log(`[check-slo] ${c.status.padEnd(13)} ${c.label}  ${detail}`);
  }
  if (result.ok) {
    console.log(`[check-slo] PASS：${result.checks.length} 条路径全部达标`);
    process.exit(0);
  }
  console.error(`[check-slo] FAIL：存在未达标/待复核/缺测路径（missing=${result.missing.length}, extra=${result.extra.length}）`);
  process.exit(1);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
