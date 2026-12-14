// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// C23：跨项目统一 run record（JSONL）。本文件不依赖 store.ts 的 CheckinResult
// 类型（types.ts 属 C21 领地），用结构化最小输入，避免把自由文本消息/余额带进记录。
import { randomUUID } from "node:crypto";
import { appendFileSync, mkdirSync } from "node:fs";
import { dirname, isAbsolute, join, normalize, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const SCHEMA_VERSION = "1.0";
export const PROJECT = "auto-checkin";
export const OPERATION = "checkin";

export const ERROR_CLASSES = [
  "auth_expired",
  "challenge_required",
  "network",
  "selector_drift",
  "site_error",
  // D1 跨项目词表预留（llm-lab 模型错误）；auto-checkin 自身不产生该分类。
  "model_error",
  "validation",
  "unknown",
] as const;
export type ErrorClass = (typeof ERROR_CLASSES)[number];

const RUN_STATUSES = ["success", "partial", "failed", "skipped"] as const;
export type RunStatus = (typeof RUN_STATUSES)[number];

export interface RunArtifact {
  kind: "screenshot";
  /** 相对项目根的路径，绝不写绝对路径。 */
  path: string;
}

/** D1 统一最小 run record schema（仅本项目用到的固定字段，字段集合稳定）。 */
export interface RunRecord {
  schema_version: string;
  run_id: string;
  project: string;
  component: string;
  operation: string;
  started_at: string;
  ended_at: string;
  duration_ms: number;
  status: RunStatus;
  error_class: ErrorClass | null;
  counters: Record<string, number>;
  degraded: boolean;
  backend: string | null;
  /** 隐私优先：固定空串，不复制自由文本消息（可能含邮箱/余额/截图内容）。 */
  message: string;
  artifacts: RunArtifact[];
  request_id: string | null;
  meta: Record<string, string>;
}

export interface RunRecordInput {
  siteId: string;
  status: string;
  durationMs: number;
  /** 仅用于派生 error_class；原文不进入 run record。 */
  message: string;
  screenshot?: string | null;
  startedAt?: string;
}

const ROOT_DIR = resolve(dirname(fileURLToPath(import.meta.url)), "..");

function dataDir(): string {
  return process.env.AUTO_CHECKIN_DATA_DIR
    ? resolve(process.env.AUTO_CHECKIN_DATA_DIR)
    : join(ROOT_DIR, "data");
}

export function runRecordPath(): string {
  return join(dataDir(), "run-records.jsonl");
}

/** 按 D1 枚举对自由文本做确定性分类；只返回枚举值，不回传原文。 */
export function deriveErrorClass(message: string): ErrorClass {
  if (!message) return "unknown";
  if (/WAF|人机|滑块|challenge|captcha|验证/i.test(message)) return "challenge_required";
  if (/会话已过期|会话或领取状态无法确认|重新登录|登录失败|auth|unauthor/i.test(message)) {
    return "auth_expired";
  }
  if (/网络|timeout|timed?\s*out|fetch|ECONN|DNS|ETIMEDOUT/i.test(message)) return "network";
  if (/selector|元素|定位|selector_drift/i.test(message)) return "selector_drift";
  if (/配置|跳过|未配置|disabled/i.test(message)) return "validation";
  if (/异常|失败|error|failed/i.test(message)) return "site_error";
  return "unknown";
}

function normalizeStatus(status: string): RunStatus {
  if (status === "success" || status === "already" || status === "failed" || status === "skipped") {
    return status === "already" ? "success" : status;
  }
  return "failed";
}

/** 只接受相对、位于项目内且不含 .. 的 screenshots/ 路径。 */
function safeArtifactPath(screenshot: string | null | undefined): RunArtifact[] {
  if (!screenshot) return [];
  if (isAbsolute(screenshot) || /^[a-zA-Z]:/.test(screenshot)) return [];
  const normalized = normalize(screenshot).replace(/\\/g, "/");
  if (!normalized.startsWith("screenshots/") || normalized.includes("..")) return [];
  return [{ kind: "screenshot", path: normalized }];
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** 独立 schema 校验：字段齐全、类型正确、枚举合法，供消费方与测试复用。 */
export function validateRunRecord(value: unknown): boolean {
  if (!isRecord(value)) return false;
  if (value.schema_version !== SCHEMA_VERSION) return false;
  if (typeof value.run_id !== "string" || value.run_id.length === 0) return false;
  if (value.project !== PROJECT || value.operation !== OPERATION) return false;
  if (typeof value.component !== "string" || value.component.length === 0) return false;
  if (typeof value.started_at !== "string" || Number.isNaN(Date.parse(value.started_at))) return false;
  if (typeof value.ended_at !== "string" || Number.isNaN(Date.parse(value.ended_at))) return false;
  if (typeof value.duration_ms !== "number" || !Number.isFinite(value.duration_ms) || value.duration_ms < 0) return false;
  if (typeof value.status !== "string" || !RUN_STATUSES.includes(value.status as RunStatus)) return false;
  if (value.error_class !== null && (typeof value.error_class !== "string" || !ERROR_CLASSES.includes(value.error_class as ErrorClass))) {
    return false;
  }
  if (!isRecord(value.counters) || !Object.values(value.counters).every((v) => typeof v === "number" && Number.isFinite(v))) return false;
  if (typeof value.degraded !== "boolean") return false;
  if (value.backend !== null && typeof value.backend !== "string") return false;
  if (typeof value.message !== "string" || value.message !== "") return false;
  if (!Array.isArray(value.artifacts) || !value.artifacts.every((a) =>
    isRecord(a) && a.kind === "screenshot" && typeof a.path === "string" && isSafePath(a.path),
  )) return false;
  if (value.request_id !== null && typeof value.request_id !== "string") return false;
  if (!isRecord(value.meta) || !Object.values(value.meta).every((v) => typeof v === "string")) return false;
  return true;
}

function isSafePath(p: string): boolean {
  if (isAbsolute(p) || /^[a-zA-Z]:/.test(p)) return false;
  const normalized = p.replace(/\\/g, "/");
  return normalized.startsWith("screenshots/") && !normalized.includes("..");
}

/**
 * 追加一条 run record 到 data/run-records.jsonl。
 * 每条记录独立成行；失败分类是枚举，消息固定为空（不泄露邮箱/余额/截图内容）。
 * 任何写入异常都不应影响签到主流程，故此处吞掉错误并由就近日志兜底。
 */
export function appendRunRecord(input: RunRecordInput): RunRecord {
  const ended = new Date();
  const status = normalizeStatus(input.status);
  const durationMs = Number.isFinite(input.durationMs) ? Math.max(0, input.durationMs) : 0;
  const startedAt = input.startedAt ?? new Date(ended.getTime() - durationMs).toISOString();
  const record: RunRecord = {
    schema_version: SCHEMA_VERSION,
    run_id: randomUUID(),
    project: PROJECT,
    component: input.siteId,
    operation: OPERATION,
    started_at: startedAt,
    ended_at: ended.toISOString(),
    duration_ms: durationMs,
    status,
    error_class: status === "failed" ? deriveErrorClass(input.message) : null,
    counters: {},
    degraded: false,
    backend: null,
    message: "",
    artifacts: safeArtifactPath(input.screenshot),
    request_id: null,
    meta: {},
  };
  try {
    const path = runRecordPath();
    mkdirSync(dirname(path), { recursive: true });
    appendFileSync(path, JSON.stringify(record) + "\n", "utf8");
  } catch {
    // run record 是观测副产物，写失败不应让一次成功签到变成失败。
  }
  return record;
}
