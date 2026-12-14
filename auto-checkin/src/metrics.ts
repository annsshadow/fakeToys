// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// C11：可观测性基线——从 C23 run record（JSONL）计算 p95 / 失败率读数。
//
// 纪律（对应"不伪造监控数据"）：
//   1. 无样本时 p95 / 失败率为 null（"没有观测数据"），绝不返回 0ms / 0%。
//   2. schema 校验拒绝的行计入 invalidLines 上报，不静默丢弃——静默丢弃会让
//      "失败率 0%" 看起来像健康，实际是数据被吞了。
//   3. 纯函数（computeRunMetrics / percentile）不读文件、不碰全局状态，单测
//      无需造 run record 文件即可验证口径。
import { existsSync, readFileSync } from "node:fs";
import { runRecordPath, validateRunRecord, type ErrorClass, type RunRecord } from "./run-record.js";

/** 线性插值分位数；输入内部排序。空样本返回 null（不是伪造的 0）。 */
export function percentile(values: number[], q: number): number | null {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  if (sorted.length === 1) return sorted[0];
  const h = (sorted.length - 1) * q;
  const lo = Math.floor(h);
  const hi = Math.ceil(h);
  if (lo === hi) return sorted[lo];
  return sorted[lo] + (h - lo) * (sorted[hi] - sorted[lo]);
}

/**
 * 本地类型守卫：复用 C23 的 validateRunRecord（不改 C23 域文件），
 * 把它收窄为类型谓词，供 readRunRecords 安全存入 RunRecord[]。
 */
function isRunRecord(value: unknown): value is RunRecord {
  return validateRunRecord(value);
}

export interface RunMetrics {
  /** 有效样本数（success/partial/failed，排除 skipped 与无效行）。 */
  sampleCount: number;
  successCount: number;
  failedCount: number;
  skippedCount: number;
  /** 失败率 = failed / (sampleCount)，无有效样本时为 null。 */
  failureRate: number | null;
  /** 延迟分位数（毫秒），无有效样本时为 null。 */
  p50Ms: number | null;
  p95Ms: number | null;
  maxMs: number | null;
  /** 按结构化失败分类的计数（仅 failed 记录，error_class 非 null）。 */
  byErrorClass: Partial<Record<ErrorClass, number>>;
  /** 从文件读取时被 schema 拒绝/JSON 解析失败的行数。 */
  invalidLines: number;
}

/**
 * 从 run records 计算指标。纯函数——不读文件。
 * skipped（未执行）与无效记录不进 p95/失败率分母：与面板 successRate 同口径，
 * 否则大量 skipped 会把真实失败率稀释成假的低值。
 */
export function computeRunMetrics(records: RunRecord[], invalidLines = 0): RunMetrics {
  let successCount = 0;
  let failedCount = 0;
  let skippedCount = 0;
  const durations: number[] = [];
  const byErrorClass: Partial<Record<ErrorClass, number>> = {};

  for (const rec of records) {
    if (rec.status === "skipped") {
      skippedCount++;
      continue;
    }
    successCount++; // success / partial 均视为已执行成功（与面板口径一致）
    durations.push(rec.duration_ms);
    if (rec.status === "failed") {
      failedCount++;
      if (rec.error_class) {
        byErrorClass[rec.error_class] = (byErrorClass[rec.error_class] ?? 0) + 1;
      }
    }
  }

  const sampleCount = durations.length; // = successCount（含 failed）
  return {
    sampleCount,
    successCount: sampleCount - failedCount,
    failedCount,
    skippedCount,
    failureRate: sampleCount === 0 ? null : failedCount / sampleCount,
    p50Ms: percentile(durations, 0.5),
    p95Ms: percentile(durations, 0.95),
    maxMs: sampleCount === 0 ? null : Math.max(...durations),
    byErrorClass,
    invalidLines,
  };
}

/** 读 JSONL 并用 C23 schema 校验；坏行计入 invalidLines 上报。 */
export function readRunRecords(path: string): { records: RunRecord[]; invalidLines: number } {
  if (!existsSync(path)) return { records: [], invalidLines: 0 };
  const text = readFileSync(path, "utf8");
  const records: RunRecord[] = [];
  let invalidLines = 0;
  for (const line of text.split("\n")) {
    if (line.trim() === "") continue;
    try {
      const parsed: unknown = JSON.parse(line);
      if (isRunRecord(parsed)) {
        records.push(parsed);
      } else {
        invalidLines++;
      }
    } catch {
      invalidLines++;
    }
  }
  return { records, invalidLines };
}

/** 从默认 run record 路径加载并计算指标；文件不存在返回全空指标。 */
export function loadRunMetrics(path: string = runRecordPath()): RunMetrics {
  const { records, invalidLines } = readRunRecords(path);
  return computeRunMetrics(records, invalidLines);
}
