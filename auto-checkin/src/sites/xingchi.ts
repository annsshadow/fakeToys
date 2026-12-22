// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import type { SiteAdapter, AdapterContext, AdapterOutcome } from "../types.js";

const BASE_URL = "https://xingchiapi.com";
const API = "/api/v1";
const CURRENCY = "额度";

/** 星驰 /api/v1/user/checkin 返回的签到状态（字段来自 sub2api 面板） */
interface CheckinStatus {
  enabled?: boolean;
  amount?: number;
  claimed_today?: boolean;
  total_count?: number;
  total_amount?: number;
}

type Stage =
  | "success"
  | "already"
  | "session"
  | "refresh"
  | "session-changed"
  | "status"
  | "disabled"
  | "claim"
  | "unconfirmed";

/** page.evaluate 一次跑完「刷新令牌 → 查状态 → 领取 → 复查」，只把结论带回 Node 侧 */
interface ProbeResult {
  stage: Stage;
  message?: string;
  amount?: number | null;
  status?: CheckinStatus | null;
}

const FAILURE_SHOTS: Record<string, string> = {
  session: "xingchi-login-required",
  refresh: "xingchi-login-required",
  "session-changed": "xingchi-login-required",
  status: "xingchi-status-failed",
  disabled: "xingchi-status-failed",
  claim: "xingchi-claim-failed",
  unconfirmed: "xingchi-claim-unconfirmed",
};

/**
 * 星驰 API 公益站（sub2api 面板）每日签到。
 *
 * 登录页有 Cloudflare Turnstile，脚本直接 POST /auth/login 过不了人机验证；
 * 因此走 `npm run login -- xingchi` 人工登录一次（Linux.do 或邮箱密码），
 * 会话（localStorage 里的 refresh_token）随 sessions/xingchi 持久化。
 *
 * 签到接口只认网页登录 JWT，不认 sk- 模型 API key：
 *   POST /api/v1/auth/refresh { refresh_token }  → 轮换后的 access_token / refresh_token
 *   GET  /api/v1/user/checkin                    → 今日状态
 *   POST /api/v1/user/checkin                    → 领取，返回 { status, amount }
 * refresh_token 每次刷新都会轮换，必须写回 localStorage，否则次日失效。
 */
export const xingchiAdapter: SiteAdapter = {
  id: "xingchi",
  name: "星驰API",
  baseUrl: BASE_URL,
  authType: "oauth",

  async checkin(ctx: AdapterContext): Promise<AdapterOutcome> {
    const page = await ctx.browserContext.newPage();
    try {
      // 打开一个站点同源的轻量 JSON 接口页，才能读写它的 localStorage 并发起同源请求。
      // 不直接打开 /dashboard：SPA 启动时自己的 axios 拦截器也会拿旧 refresh_token 去刷新，
      // 与下面的刷新竞争同一个会轮换的令牌（后到的一方会把新会话覆盖掉）。
      await page.goto(`${BASE_URL}${API}/settings/public`, {
        waitUntil: "domcontentloaded",
        timeout: ctx.config.browser.timeoutMs,
      });
      const result: ProbeResult = await page.evaluate(async (api): Promise<ProbeResult> => {
        // 常量必须写在回调内部：Playwright 只序列化函数源码，外层模块变量在页面里不存在
        const REQUEST_TIMEOUT_MS = 15_000;
        const CONFIRM_ATTEMPTS = 3;
        interface ApiEnvelope {
          code?: number;
          message?: string;
          reason?: string;
          data?: {
            status?: CheckinStatus;
            amount?: number;
            access_token?: string;
            refresh_token?: string;
            expires_in?: number;
            enabled?: boolean;
            claimed_today?: boolean;
            total_count?: number;
            total_amount?: number;
          } | null;
        }
        interface CallResult {
          httpStatus: number;
          body: ApiEnvelope | null;
        }

        const errorText = (e: unknown): string => {
          const err = e as { name?: string; message?: string } | null;
          if (err?.name === "AbortError") return "请求超时";
          return err?.message || String(e);
        };

        const call = async (
          method: "GET" | "POST",
          path: string,
          token?: string,
          payload?: unknown,
        ): Promise<CallResult> => {
          const controller = new AbortController();
          const timer = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);
          try {
            const headers: Record<string, string> = { Accept: "application/json" };
            if (token) headers.Authorization = `Bearer ${token}`;
            if (payload !== undefined) headers["Content-Type"] = "application/json";
            const response = await fetch(`${api}${path}`, {
              method,
              headers,
              credentials: "include",
              body: payload === undefined ? undefined : JSON.stringify(payload),
              signal: controller.signal,
            });
            const text = await response.text();
            let body: ApiEnvelope | null = null;
            try {
              body = JSON.parse(text) as ApiEnvelope;
            } catch {
              body = null;
            }
            return { httpStatus: response.status, body };
          } finally {
            clearTimeout(timer);
          }
        };

        const isOk = (body: ApiEnvelope | null): body is ApiEnvelope & { data: NonNullable<ApiEnvelope["data"]> } =>
          !!body && body.code === 0 && body.data != null;

        const failText = (r: CallResult, fallback: string): string => {
          if (!r.body) return `HTTP ${r.httpStatus} 非 JSON 响应（可能被 WAF/登录页拦截）`;
          return r.body.message || fallback;
        };

        const num = (v: unknown): number | null =>
          typeof v === "number" && Number.isFinite(v) ? v : null;

        // 1. 用持久化会话里的 refresh_token 换新令牌；服务端会轮换 refresh_token，必须写回
        const refreshToken = localStorage.getItem("refresh_token");
        if (!refreshToken) {
          return { stage: "session", message: "未检测到登录会话（refresh_token 缺失）" };
        }
        let refreshed: CallResult;
        try {
          refreshed = await call("POST", "/auth/refresh", undefined, { refresh_token: refreshToken });
        } catch (e) {
          return { stage: "refresh", message: `刷新登录令牌失败：${errorText(e)}` };
        }
        if (!isOk(refreshed.body)) {
          return {
            stage: "refresh",
            message: `刷新登录令牌失败：${failText(refreshed, "服务端未返回 access_token")}`,
          };
        }
        const tokenData = refreshed.body.data;
        const accessToken = tokenData.access_token;
        if (!accessToken) {
          return { stage: "refresh", message: "刷新登录令牌失败：服务端未返回 access_token" };
        }
        // 其它标签页/进程已经换过令牌时不要用旧响应覆盖新的 refresh_token
        if (localStorage.getItem("refresh_token") !== refreshToken) {
          return { stage: "session-changed", message: "刷新期间会话被其它页面更新，本次未写回旧令牌" };
        }
        localStorage.setItem("auth_token", accessToken);
        if (typeof tokenData.refresh_token === "string" && tokenData.refresh_token) {
          localStorage.setItem("refresh_token", tokenData.refresh_token);
        }
        if (typeof tokenData.expires_in === "number") {
          localStorage.setItem("token_expires_at", String(Date.now() + tokenData.expires_in * 1000));
        }

        // 2. 查询今日签到状态
        let current: CallResult;
        try {
          current = await call("GET", "/user/checkin", accessToken);
        } catch (e) {
          return { stage: "status", message: `查询签到状态失败：${errorText(e)}` };
        }
        if (!isOk(current.body)) {
          return { stage: "status", message: `查询签到状态失败：${failText(current, "响应格式异常")}` };
        }
        const status = current.body.data as CheckinStatus;
        if (status.enabled === false) {
          return { stage: "disabled", message: "站点当前未启用每日签到", status };
        }
        if (status.claimed_today === true) {
          return { stage: "already", status };
        }
        if (status.claimed_today !== false) {
          return { stage: "status", message: "查询签到状态失败：响应缺少 claimed_today", status };
        }

        // 3. 触发领取
        let claimed: CallResult;
        try {
          claimed = await call("POST", "/user/checkin", accessToken, {});
        } catch (e) {
          return { stage: "claim", message: `签到请求失败：${errorText(e)}`, status };
        }
        if (!claimed.body) {
          return { stage: "claim", message: `签到请求失败：${failText(claimed, "")}`, status };
        }
        if (claimed.body.code !== 0) {
          if (claimed.body.reason === "CHECKIN_ALREADY_CLAIMED") {
            return { stage: "already", status, message: claimed.body.message || "今日已签到" };
          }
          return {
            stage: "claim",
            message: `签到失败：${claimed.body.message || `HTTP ${claimed.httpStatus}`}`,
            status,
          };
        }
        const claimData = claimed.body.data;
        if (!claimData) {
          return { stage: "claim", message: "签到失败：响应缺少 data", status };
        }
        const reward = num(claimData.amount) ?? num(claimData.status?.amount);

        // 4. 复查落账：POST 200 不等于真的签上，轮询到 claimed_today=true 才判成功
        let latest: CheckinStatus | null = null;
        let lastError = "";
        for (let attempt = 0; attempt < CONFIRM_ATTEMPTS; attempt++) {
          if (attempt > 0) await new Promise((resolve) => setTimeout(resolve, 1000));
          try {
            const again = await call("GET", "/user/checkin", accessToken);
            if (isOk(again.body)) {
              const s = again.body.data as CheckinStatus;
              latest = s;
              if (s.claimed_today === true) {
                return { stage: "success", amount: reward, status: s };
              }
              lastError = "复查时仍显示今日未签到";
            } else {
              lastError = `复查失败：${failText(again, "响应格式异常")}`;
            }
          } catch (e) {
            lastError = `复查失败：${errorText(e)}`;
          }
        }
        return {
          stage: "unconfirmed",
          message: `签到接口返回成功，但未能确认落账（${lastError}）`,
          amount: reward,
          status: latest ?? claimData.status ?? null,
        };
      }, API);

      if (result.stage === "success") {
        const head = result.amount == null ? "签到成功" : `签到成功 +${result.amount} 额度`;
        return {
          status: "success",
          reward: result.amount ?? null,
          balance: null,
          currency: CURRENCY,
          message: `${head}${totalsText(result.status)}`,
          screenshot: null,
        };
      }
      if (result.stage === "already") {
        return {
          status: "already",
          reward: 0,
          balance: null,
          currency: CURRENCY,
          message: `今日已签到${totalsText(result.status)}`,
          screenshot: null,
        };
      }
      const shot = await ctx.saveScreenshot(page, FAILURE_SHOTS[result.stage] ?? "xingchi-error");
      const needLogin = result.stage === "session" || result.stage === "refresh" || result.stage === "session-changed";
      const message = needLogin
        ? `${result.message ?? "登录会话不可用"}；请运行：npm run login -- xingchi`
        : (result.message ?? "星驰签到失败");
      return fail(message, shot);
    } catch (err) {
      const shot = await ctx.saveScreenshot(page, "xingchi-error");
      return fail(`异常：${(err as Error).message}`, shot);
    } finally {
      await page.close();
    }
  },
};

function totalsText(status: CheckinStatus | null | undefined): string {
  if (!status || typeof status.total_count !== "number" || typeof status.total_amount !== "number") return "";
  return ` · 累计 ${status.total_count} 次 / ${status.total_amount} 额度`;
}

function fail(message: string, screenshot: string | null): AdapterOutcome {
  return { status: "failed", reward: null, balance: null, currency: null, message, screenshot };
}
