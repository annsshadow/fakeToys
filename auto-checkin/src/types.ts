// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// 全局共享类型定义

export interface SiteCredentials {
  email: string;
  password: string;
}

export interface SiteConfig {
  enabled: boolean;
}

export interface AppConfig {
  schedule: {
    cron: string;
    timezone: string;
    runOnStartup: boolean;
  };
  browser: {
    headless: boolean;
    timeoutMs: number;
  };
  sites: Record<string, SiteConfig>;
  panel: {
    host: string;
    port: number;
    token: string;
  };
  /** 第 61 轮：签到结果 webhook 通知（webhookUrl 可为空 = 不通知；URL 可含 secret，
   *  走 config.json（不入库）或环境变量 AUTO_CHECKIN_WEBHOOK_URL） */
  notify?: {
    webhookUrl: string;
  };
  /** 第 60 轮：签到失败后的自动重试策略（不配置 = 不重试，旧行为不变） */
  retry?: {
    enabled: boolean;
    /** 失败后最多重试次数（不含首次运行） */
    attempts: number;
    /** 相邻两次尝试的间隔毫秒 */
    intervalMs: number;
  };
}

/**
 * C21/B2：结构化失败分类。
 * 与 C23/D1 的 ERROR_CLASSES 共用一套词表——同一失败在 run record 与面板里
 * 必须归入同一类，否则可观测口径会自相矛盾。此处独立定义（不 import C23），
 * 避免把观测副产物反向耦合进领域类型；一致性由测试钉住。
 */
export const FAILURE_REASONS = [
  "auth_expired",
  "challenge_required",
  "network",
  "selector_drift",
  "site_error",
  "model_error",
  "validation",
  "unknown",
] as const;
export type FailureReason = (typeof FAILURE_REASONS)[number];

/** 自由文本 → 结构化失败原因；只输出枚举，不回传原文。 */
export function classifyFailure(message: string): FailureReason {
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

/** 分层重试判据：人机验证/登录失效/配置错误重试只会重复撞墙或毫无意义。 */
export function isRetryableFailure(reason: FailureReason): boolean {
  return reason === "network" || reason === "site_error";
}

/** 单次签到的结果 */
export interface CheckinResult {
  siteId: string;
  siteName: string;
  /** ISO 时间戳 */
  timestamp: string;
  /** 成功领取 / 今日已领 / 失败 / 跳过 */
  status: "success" | "already" | "failed" | "skipped";
  /** 本次领取到的奖励量（quota 差值），领取前后余额已知时才有值 */
  reward: number | null;
  /** 领取后的账户余额 */
  balance: number | null;
  /** 展示用货币/单位，如 "$" 或 "credits" */
  currency: string | null;
  /** 人类可读的说明或错误信息 */
  message: string;
  /** 失败时的截图相对路径（若有） */
  screenshot: string | null;
  /** 本次耗时（毫秒） */
  durationMs: number;
}

/** 站点适配器接口：每个公益站实现一个 */
export interface SiteAdapter {
  id: string;
  name: string;
  /** 站点根地址，用于拼接接口与页面 */
  baseUrl: string;
  /**
   * 认证方式：站点均需先 `npm run login -- <id>` 在真实浏览器里建立持久化会话
   * （GitHub/LinuxDO 授权，或人工过一次人机验证，如 AgentRouter / Xingchi）
   */
  authType: "oauth";
  /**
   * 登录成功后是否还要人工通过 `/api/user/self` 的 WAF 滑块（AgentRouter）。
   * 默认 false：其它站点登录成功即可直接签到。
   */
  wafGate?: boolean;
  /**
   * 执行一次签到/领奖。适配器内部负责登录、触发领取、读取余额。
   * 通过 ctx 提供浏览器、配置、日志等能力。
   */
  checkin(ctx: AdapterContext): Promise<AdapterOutcome>;
}

/** 适配器返回的原始结果（runner 会补齐 siteId/时间等字段） */
export interface AdapterOutcome {
  status: CheckinResult["status"];
  reward: number | null;
  balance: number | null;
  currency: string | null;
  message: string;
  screenshot?: string | null;
}

export interface AdapterContext {
  config: AppConfig;
  /** 供适配器创建页面的 Playwright 浏览器上下文（每站独立持久化会话） */
  browserContext: import("playwright").BrowserContext;
  log: (msg: string) => void;
  /** 失败时保存截图，返回相对路径 */
  saveScreenshot: (page: import("playwright").Page, tag: string) => Promise<string | null>;
}
