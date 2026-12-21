// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import type { Page } from "playwright";
import type { SiteCredentials } from "../types.js";

/**
 * new-api / one-api 系面板的通用客户端。
 *
 * 这类公益站面板（new-api / one-api 分支）共享接口约定：
 *   - GET  /api/user/self           读取当前用户信息（含 quota 余额）
 *   - POST /api/user/logout         退出登录
 *   - POST /api/user/check_in       部分分支的签到接口
 *
 * ⚠️ 登录必须走「真实登录页表单」而非纯接口：
 *   实测部分站的登录页需要真实浏览器环境——例如有 Cloudflare
 *   Turnstile（需等页面 JS 算出 token），纯 page.request.post 会因
 *   "Turnstile token 为空" 被拒。因此统一用 domLogin() 填表登录。
 *
 * 所有 API 读取都用 page 内 fetch（同源、自动带 HttpOnly Cookie）。
 */

export interface NewApiUser {
  quota: number | null;
  username: string | null;
}

export interface LoginOptions {
  /** 登录页路径，默认 /login */
  loginPath?: string;
  /** 登录前需先点击的"展开表单"按钮文案（如 agentrouter 的"使用 邮箱或用户名 登录"） */
  expandButtonText?: string;
  /** 是否需要等待 Turnstile token（登录页带 Turnstile 的面板=true） */
  waitTurnstile?: boolean;
}

const FETCH_TIMEOUT_MS = 15_000;

/** 页面内 fetch 读取 JSON 接口（同源，自动带 Cookie） */
async function pageFetch(page: Page, path: string): Promise<{ status: number; json: any }> {
  return page.evaluate(async ({ p, timeoutMs }) => {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    try {
      const r = await fetch(p, { credentials: "include", signal: controller.signal });
      let json: any = null;
      try {
        json = await r.clone().json();
      } catch {
        json = null;
      }
      return { status: r.status, json };
    } catch {
      return { status: 0, json: null };
    } finally {
      clearTimeout(timer);
    }
  }, { p: path, timeoutMs: FETCH_TIMEOUT_MS });
}

async function pagePost(page: Page, path: string): Promise<{ status: number; json: any }> {
  return page.evaluate(async ({ p, timeoutMs }) => {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    try {
      const r = await fetch(p, { method: "POST", credentials: "include", signal: controller.signal });
      let json: any = null;
      try {
        json = await r.clone().json();
      } catch {
        json = null;
      }
      return { status: r.status, json };
    } catch {
      return { status: 0, json: null };
    } finally {
      clearTimeout(timer);
    }
  }, { p: path, timeoutMs: FETCH_TIMEOUT_MS });
}

/** SPA 偶尔会在显式 goto 期间抢先跳转；只对这种可恢复竞争重试一次。 */
export async function gotoWithNavigationRetry(page: Page, url: string): Promise<void> {
  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      await page.goto(url, { waitUntil: "domcontentloaded" });
      return;
    } catch (err) {
      const message = (err as Error).message;
      const recoverable = /interrupted by another navigation|net::ERR_ABORTED/i.test(message);
      if (!recoverable || attempt >= 2) throw err;
      await page.waitForLoadState("domcontentloaded").catch(() => {});
      await page.waitForTimeout(500 * (attempt + 1));
    }
  }
}

/**
 * 判断响应体是否为阿里云 WAF 的 JS 挑战页（而非接口 JSON）。
 *
 * 实测（2026-10）：AgentRouter 的 /api/user/self 会返回 HTTP 200 + text/html，
 * body 里带 <meta name="aliyun_waf_aa">。页面内 SPA 请求被 WAF 拦下时，
 * 接口既不报错也不返回 JSON——若不识别就会被误判成"接口读不到余额"。
 */
export function isWafChallengeBody(text: string): boolean {
  return /name=["']aliyun_waf_/i.test(text);
}

/**
 * 读取当前登录用户信息；未登录返回 null。
 * 兼容两类 new-api 分支：Cookie 会话，以及 localStorage token + 请求头鉴权的面板。
 *
 * @param log 可选诊断回调。接口被 WAF 挑战页拦截时会回报原因，避免把"被风控拦截"
 *            伪装成"余额读不到"。
 */
export async function fetchSelf(
  page: Page,
  baseUrl: string,
  log?: (m: string) => void,
): Promise<NewApiUser | null> {
  // 注意：page.evaluate 回调内禁止具名嵌套函数（tsx/esbuild 会注入浏览器端不存在的 __name）
  const result = await page.evaluate(async () => {
    const requestText = async (
      input: string,
      init: RequestInit = {},
    ): Promise<{ status: number; text: string }> => {
      const controller = new AbortController();
      const timer = setTimeout(() => controller.abort(), 15000);
      try {
        const response = await fetch(input, { ...init, signal: controller.signal });
        return { status: response.status, text: await response.text() };
      } finally {
        clearTimeout(timer);
      }
    };
    let token = "";
    let userId = "";
    try {
      for (const k of Object.keys(localStorage)) {
        const raw = localStorage.getItem(k) || "";
        if (!token) {
          const m = raw.match(/"access_token"\s*:\s*"([^"]+)"/);
          if (m) token = m[1];
        }
        if (!userId) {
          const mi = raw.match(/"id"\s*:\s*(\d+)/);
          if (mi) userId = mi[1];
        }
      }
    } catch {}
    const headers: Record<string, string> = {};
    if (token) headers["Authorization"] = "Bearer " + token;
    if (userId) headers["New-Api-User"] = userId;
    let wafBlocked = false;

    // 优先接口（Cookie/token 会话）
    try {
      const r = await requestText("/api/user/self", { credentials: "include", headers });
      const t = r.text;
      // 注意：evaluate 回调内不能用模块作用域的函数（浏览器端不存在），正则必须内联
      if (/name=["']aliyun_waf_/i.test(t)) wafBlocked = true;
      if (t.trim().startsWith("{")) {
        const j = JSON.parse(t);
        if (j && j.success === true && j.data) {
          return {
            user: {
              quota: typeof j.data.quota === "number" ? j.data.quota : null,
              username: typeof j.data.username === "string" ? j.data.username : (typeof j.data.display_name === "string" ? j.data.display_name : null),
            },
            wafBlocked,
          };
        }
      }
    } catch {}

    // token 刷新型分支（localStorage token + refresh cookie）：先用 refresh cookie 换 access_token，再带头重试。
    // 先查状态码：agentrouter 等站点没有这个端点（404），不解析错误体、不产生噪音。
    try {
      const rr = await requestText("/api/user/auth/refresh", { method: "POST", credentials: "include" });
      const rt = rr.text;
      if (rr.status === 200 && rt.trim().startsWith("{")) {
        const rj = JSON.parse(rt);
        const at = rj?.data?.access_token;
        if (at) {
          const r2 = await requestText("/api/user/self", {
            credentials: "include",
            headers: { Authorization: "Bearer " + at },
          });
          const t2 = r2.text;
          if (/name=["']aliyun_waf_/i.test(t2)) wafBlocked = true;
          if (t2.trim().startsWith("{")) {
            const j2 = JSON.parse(t2);
            if (j2 && j2.success === true && j2.data) {
              return {
                user: {
                  quota: typeof j2.data.quota === "number" ? j2.data.quota : null,
                  username: typeof j2.data.username === "string" ? j2.data.username : (typeof j2.data.display_name === "string" ? j2.data.display_name : null),
                },
                wafBlocked,
              };
            }
          }
        }
      }
    } catch {}

    // 兜底：直接从 localStorage 的 user 对象读（绕开 WAF/token 接口，适配 AgentRouter 等）
    // 只用来确认"是谁登录了"，绝不用于余额计算：这里的 quota 可能是 SPA 初始化时的
    // 残留值（实测读到过 quota=0），拿它做差值会误报巨额奖励。
    try {
      for (const k of Object.keys(localStorage)) {
        const raw = localStorage.getItem(k) || "";
        if (raw.trim().startsWith("{") && raw.indexOf('"username"') >= 0 && raw.indexOf('"quota"') >= 0) {
          const obj = JSON.parse(raw);
          const u = obj && typeof obj.username === "string" ? obj : obj.user || obj.data || obj;
          if (u && typeof u.username === "string") {
            return { user: { quota: null, username: u.username }, wafBlocked };
          }
        }
      }
    } catch {}
    return { user: null, wafBlocked };
  });
  if (result?.wafBlocked) {
    log?.("接口返回阿里云 WAF 挑战页（非 JSON），余额可能被风控拦截");
  }
  if (!result?.user?.username) return null;
  return { quota: result.user.quota, username: result.user.username };
}

/**
 * WAF / CDN 的基础设施 cookie 前缀。
 *
 * 实测（2026-10，AgentRouter）：站点只在 /api/user/self 上挂了阿里云 WAF 挑战，
 * 放行凭证是 acw_tc。若连同站点会话一起清掉，重新登录后接口立刻又被挑战，
 * 导致"领取前余额能读到、领取后读不到"的假失败。
 * Cloudflare 的 cf_clearance 同理，清掉就得重新做人机验证。
 */
const INFRA_COOKIE_PREFIXES = ["acw_", "_c_", "cdn_sec", "cf_"];

function isInfraCookie(name: string): boolean {
  return INFRA_COOKIE_PREFIXES.some((p) => name.startsWith(p));
}

/**
 * 退出登录：服务端退会话 + 清本站会话 Cookie + 清客户端存储，等价于页面手动退出。
 *
 * ⚠️ 三步缺一不可（AgentRouter 奖励在"登录"动作发放，需真正退干净再重登才发）：
 *   1. POST /api/user/logout —— 通知服务端退会话；
 *   2. 清本站域名 Cookie —— 实测退出接口不会让会话 Cookie 失效，若残留，
 *      oauthLogin 的 isSessionAlive 兜底会访问受保护页发现未被踢回登录页，
 *      误判"仍登录"而跳过真正的 OAuth 重登；
 *   3. 清 localStorage/sessionStorage —— new-api 把 user（含 quota）与
 *      access_token 缓存于此，残留会让 fetchSelf 从缓存直接读出旧余额误判"仍登录"。
 * 仅清本站域名，不动第三方（GitHub 会话在 github.com 域，保留则重登免密）。
 * WAF/CDN 的基础设施 cookie 保留（见 INFRA_COOKIE_PREFIXES）。
 */
export async function logout(page: Page, baseUrl: string): Promise<void> {
  await pagePost(page, "/api/user/logout").catch(() => {});
  try {
    const host = new URL(baseUrl).hostname;
    const ctx = page.context();
    const cookies = await ctx.cookies();
    const ours = cookies.filter((c) => c.domain.replace(/^\./, "").endsWith(host));
    for (const cookie of ours) {
      if (isInfraCookie(cookie.name)) continue;
      await ctx.clearCookies({ name: cookie.name, domain: cookie.domain });
    }
  } catch {}
  await page
    .evaluate(() => {
      try {
        localStorage.clear();
        sessionStorage.clear();
      } catch {}
    })
    .catch(() => {});
}

/** 尝试调用签到接口。返回 null 表示接口不存在（404） */
export async function apiCheckIn(
  page: Page,
): Promise<{ ok: boolean; message: string } | null> {
  const { status, json } = await pagePost(page, "/api/user/check_in");
  if (status === 404) return null;
  return { ok: json?.success === true, message: json?.message ?? `HTTP ${status}` };
}

/** 关闭 new-api 面板常见的公告弹窗 */
async function dismissModals(page: Page): Promise<void> {
  for (const name of ["今日不再显示", "关闭", "Close", "我知道了", "确定"]) {
    await page
      .getByRole("button", { name, exact: false })
      .first()
      .click({ timeout: 1500 })
      .catch(() => {});
  }
  await page.waitForTimeout(400);
}

/**
 * 真实浏览器 DOM 登录。返回登录后的用户信息（失败为 null）。
 * 已在持久化上下文中登录过则直接复用会话。
 */
export async function domLogin(
  page: Page,
  baseUrl: string,
  creds: SiteCredentials,
  log: (m: string) => void,
  opts: LoginOptions = {},
): Promise<NewApiUser | null> {
  // 先探测是否已是登录态（复用持久化 Cookie）
  await page.goto(baseUrl, { waitUntil: "domcontentloaded" }).catch(() => {});
  await page.waitForTimeout(1500);
  let self = await fetchSelf(page, baseUrl);
  if (self) {
    log("已是登录态（复用会话）");
    return self;
  }

  // 打开登录页
  const loginUrl = `${baseUrl}${opts.loginPath ?? "/login"}`;
  await gotoWithNavigationRetry(page, loginUrl);
  await page.waitForTimeout(3000);
  await dismissModals(page);

  // 部分站点需先点"展开账密表单"
  if (opts.expandButtonText) {
    await page
      .getByRole("button", { name: opts.expandButtonText, exact: false })
      .first()
      .click({ timeout: 3000 })
      .catch(() => {});
    await page.waitForTimeout(1500);
  }

  // 填密码：type=password 最可靠，跨站通用
  const filledPass = await fillFirst(page, ['input[type="password"]'], creds.password);
  // 填用户名：先试常见 name/type，再试 placeholder，最后兜底"第一个非密码可见输入框"
  let filledUser = await fillFirst(
    page,
    ['input[name="username"]', 'input[type="email"]', 'input[name="email"]'],
    creds.email,
  );
  if (!filledUser) filledUser = await fillByPlaceholder(page, creds.email);
  if (!filledUser) filledUser = await fillFirstTextInput(page, creds.email);
  if (!filledUser || !filledPass) {
    log(`未找到登录表单输入框（user=${filledUser} pass=${filledPass}）`);
    return null;
  }

  // 等待 Turnstile token（若该站有）
  if (opts.waitTurnstile) {
    log("等待 Cloudflare Turnstile token…");
    const ok = await waitTurnstileToken(page, 15000);
    log(ok ? "Turnstile token 就绪" : "Turnstile token 超时（仍尝试提交）");
  }

  // 点击登录按钮
  await clickLogin(page);
  await page.waitForTimeout(4500);

  self = await fetchSelf(page, baseUrl);
  if (self) log(`登录成功${self.username ? `（${self.username}）` : ""}`);
  else log("登录后仍未获取到用户信息（凭据或验证码可能未通过）");
  return self;
}

async function fillFirst(page: Page, selectors: string[], value: string): Promise<boolean> {
  for (const sel of selectors) {
    const loc = page.locator(sel).first();
    if ((await loc.count()) > 0) {
      const ok = await loc.fill(value, { timeout: 3000 }).then(() => true).catch(() => false);
      if (ok) return true;
    }
  }
  return false;
}

/** 按常见 placeholder 文案填用户名/邮箱输入框 */
async function fillByPlaceholder(page: Page, value: string): Promise<boolean> {
  const phs = [/you@example\.com/i, /email/i, /用户名|电子邮件|邮箱/, /username/i];
  for (const ph of phs) {
    const loc = page.getByPlaceholder(ph).first();
    if ((await loc.count()) > 0) {
      const ok = await loc.fill(value, { timeout: 3000 }).then(() => true).catch(() => false);
      if (ok) return true;
    }
  }
  return false;
}

/** 兜底：填第一个可见的、非密码、非隐藏的文本输入框 */
async function fillFirstTextInput(page: Page, value: string): Promise<boolean> {
  const loc = page
    .locator('input:not([type="password"]):not([type="hidden"]):not([type="checkbox"]):not([type="submit"])')
    .first();
  if ((await loc.count()) === 0) return false;
  return loc.fill(value, { timeout: 3000 }).then(() => true).catch(() => false);
}

/** 轮询等待隐藏字段 cf-turnstile-response 出现非空 token */
async function waitTurnstileToken(page: Page, timeoutMs: number): Promise<boolean> {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const len = await page.evaluate(() => {
      const t = document.querySelector('input[name="cf-turnstile-response"]') as HTMLInputElement | null;
      return t ? t.value.length : -1;
    });
    if (len > 20) return true;
    await page.waitForTimeout(800);
  }
  return false;
}

async function clickLogin(page: Page): Promise<void> {
  // 优先精确"登录"/"Login"按钮
  for (const name of ["登录", "Login", "登 录", "Sign in"]) {
    const btn = page.getByRole("button", { name, exact: true }).last();
    if ((await btn.count()) > 0) {
      const ok = await btn.click({ timeout: 3000 }).then(() => true).catch(() => false);
      if (ok) return;
    }
  }
  // 兜底：提交型按钮
  await page.locator('button[type="submit"]').last().click({ timeout: 3000 }).catch(() => {});
}

/** 访问受保护页，若未被重定向回登录页则视为会话有效（适配 token 类分支） */
export async function isSessionAlive(page: Page, baseUrl: string): Promise<boolean> {
  for (const path of ["/panel/personal", "/console", "/dashboard", "/profile", "/panel"]) {
    try {
      await page.goto(`${baseUrl}${path}`, { waitUntil: "domcontentloaded" });
      await page.waitForTimeout(2000);
      const url = page.url();
      if (!/\/login|\/sign-?in|\/register|\/oauth/i.test(url) && url.includes(new URL(baseUrl).hostname)) {
        return true;
      }
    } catch {
      // 该路径不存在，试下一个
    }
  }
  return false;
}

/** new-api 的 quota 通常 500000 = $1 */
export function quotaToDisplay(quota: number | null): { value: number | null; currency: string } {
  if (quota === null) return { value: null, currency: "quota" };
  return { value: Number((quota / 500000).toFixed(4)), currency: "$" };
}

/**
 * GitHub OAuth 登录（复用持久化会话里的 GitHub 登录态）。
 *
 * 前提：该站的持久化会话中已登录过 GitHub（通过 `npm run login -- <站点>`
 * 一次性手动完成）。之后本函数点「使用 GitHub 继续」→ GitHub 自动授权跳回
 * → 完成站点登录，全程无需再输 GitHub 密码。
 *
 * 返回登录后的用户信息；若 GitHub 会话失效（需重新手动登录）返回 { needManual: true }。
 */
export type OAuthProvider = "github" | "linuxdo";

/**
 * OAuth 可能新开弹窗完成（实测 AgentRouter 会 window.open 到 GitHub）。
 * 返回真正承载 OAuth 流程的页面：弹窗优先，否则回退原页面（同页跳转的站点）。
 *
 * @param loginUrl 刚点下按钮时主页面所在的登录页地址。主页面一旦离开它，
 *                 说明是同页跳转，无需再等弹窗。
 */
export async function adoptOAuthPopup(
  page: Page,
  knownPages: Set<Page>,
  loginUrl: string,
  timeoutMs: number,
  log: (m: string) => void,
): Promise<Page> {
  const parkedAt = normalizeUrl(loginUrl);
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const popup = page
      .context()
      .pages()
      .find((p) => !knownPages.has(p) && !p.isClosed());
    if (popup) {
      // window.open 刚建时是 about:blank，随后才跳到第三方授权页。
      // 立刻返回会拿到空 URL，既认不出授权页也认不出"未登录"页。
      const settled = await waitForPopupUrl(popup, deadline);
      if (!settled) {
        log("OAuth 弹窗已关闭，按原页面继续");
        if (normalizeUrl(page.url()) !== parkedAt) return page;
        continue;
      }
      log(`检测到 OAuth 弹窗（${safeUrl(popup)}），改为跟踪弹窗`);
      return popup;
    }
    // 弹窗可能瞬间打开又关闭（GitHub 会话有效时授权很快）；
    // 主页面此时若已离开登录页，按同页跳转处理。
    // 不能用 /login/ 这类正则判断——GitHub 授权页路径里也含 "login"。
    if (normalizeUrl(page.url()) !== parkedAt) return page;
    await page.waitForTimeout(300);
  }
  return page;
}

/** 等弹窗从 about:blank 跳到真实地址；期间被关掉则返回 false。 */
async function waitForPopupUrl(popup: Page, deadline: number): Promise<boolean> {
  while (Date.now() < deadline) {
    if (popup.isClosed()) return false;
    if (safeUrl(popup) !== "about:blank") return true;
    await popup.waitForTimeout(200).catch(() => {});
  }
  return false;
}

function safeUrl(p: Page): string {
  try {
    return p.url();
  } catch {
    return "";
  }
}

/** 去掉 query/hash 与尾斜杠，用于比较"是否还停在同一个页面" */
function normalizeUrl(url: string): string {
  try {
    const u = new URL(url);
    return `${u.origin}${u.pathname}`.replace(/\/$/, "");
  } catch {
    return url;
  }
}

const PROVIDER_META: Record<OAuthProvider, { label: RegExp; authHost: RegExp; needLogin: RegExp; authorize: RegExp }> = {
  github: {
    label: /GitHub/i,
    authHost: /github\.com/i,
    needLogin: /github\.com\/(login|session)/i,
    authorize: /Authorize/i,
  },
  linuxdo: {
    label: /LinuxDO|Linux ?Do/i,
    authHost: /linux\.do|connect\.linux\.do/i,
    needLogin: /linux\.do\/(login|session|sign)/i,
    authorize: /授权|同意|Authorize|Approve|允许/i,
  },
};

export async function oauthLogin(
  page: Page,
  baseUrl: string,
  provider: OAuthProvider,
  log: (m: string) => void,
  loginPath = "/login",
  forceLogin = false,
): Promise<{ user: NewApiUser | null; needManual: boolean }> {
  const meta = PROVIDER_META[provider];
  // forceLogin=true：跳过"复用会话"判断，强制走真实 OAuth 往返（用于退出后重登发奖，
  // 否则 SPA 页面不立即跳转会被 isSessionAlive 误判为"仍登录"而根本不点登录按钮）。
  let self: NewApiUser | null = null;
  if (!forceLogin) {
    // 已登录则直接复用
    await page.goto(baseUrl, { waitUntil: "domcontentloaded" }).catch(() => {});
    await page.waitForTimeout(1500);
    self = await fetchSelf(page, baseUrl, log);
    if (self) {
      log("已是登录态（复用会话）");
      return { user: self, needManual: false };
    }
    // 兜底：token 类分支 fetchSelf 读不到，用「访问受保护页是否被踢回登录页」判断
    const reused = await isSessionAlive(page, baseUrl);
    if (reused) {
      log("已是登录态（会话复用，接口读取受限）");
      return { user: { quota: null, username: null }, needManual: false };
    }
  }

  // 打开登录页，点第三方登录按钮
  const loginUrl = `${baseUrl}${loginPath}`;
  await gotoWithNavigationRetry(page, loginUrl);
  await page.waitForTimeout(2500);
  await dismissModals(page);

  const btnByRole = page.getByRole("button", { name: meta.label }).first();
  const linkByRole = page.getByRole("link", { name: meta.label }).first();
  const btn = (await btnByRole.count()) > 0 ? btnByRole : linkByRole;
  if ((await btn.count()) === 0) {
    log(`未找到 ${provider} 登录按钮`);
    return { user: null, needManual: false };
  }
  log(`点击「使用 ${provider} 继续」，等待授权跳转…`);
  // 部分站点（实测 AgentRouter）用 window.open 新开弹窗做 OAuth 往返，
  // 原页面 URL 全程不动。只盯原 page 会把"弹窗里卡在 GitHub 登录页"误判成流程走完。
  const knownPages = new Set(page.context().pages());
  await btn.click().catch(() => {});
  await page.waitForTimeout(1500);
  const target = await adoptOAuthPopup(page, knownPages, loginUrl, 8000, log);

  const host = new URL(baseUrl).hostname;
  // 落在第三方授权页则点授权
  if (meta.authHost.test(safeUrl(target))) {
    const auth = target.getByRole("button", { name: meta.authorize }).first();
    if ((await auth.count()) > 0) {
      log(`点击 ${provider} 授权…`);
      await auth.click().catch(() => {});
      await target.waitForTimeout(5000).catch(() => {});
    }
  }
  // 仍停在第三方登录页 = 该平台会话已过期，需手动。
  // 这条以前永远命中不了：AgentRouter 的 OAuth 走弹窗，原 page 的 URL 从未离开 /login。
  if (meta.needLogin.test(safeUrl(target))) {
    log(`${provider} 会话已过期（停在 ${safeUrl(target).slice(0, 60)}），需先运行：npm run login -- <站点>`);
    if (target !== page) await target.close().catch(() => {});
    return { user: null, needManual: true };
  }
  // 等待跳回站点（弹窗授权成功后常自行关闭，属正常路径）
  await target
    .waitForURL((u) => u.hostname.includes(host), { timeout: 15000 })
    .catch(() => {});
  if (target !== page) await target.close().catch(() => {});
  // 会话 Cookie 写在共享 context 上，回原页面重新加载才能读到
  await page.goto(baseUrl, { waitUntil: "domcontentloaded" }).catch(() => {});
  await page.waitForTimeout(2000);
  self = await fetchSelf(page, baseUrl, log);
  if (self) log(`登录成功${self.username ? `（${self.username}）` : ""}`);
  else log("OAuth 后仍未获取到用户信息");
  return { user: self, needManual: false };
}
