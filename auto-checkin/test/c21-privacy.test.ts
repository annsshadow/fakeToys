// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// C21/B5 + B8：截图端点鉴权、面板 API 脱敏、部署文档无真值。
import assert from "node:assert/strict";
import { test } from "node:test";
import { createServer } from "node:http";
import { mkdtempSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import type { AddressInfo } from "node:net";

// 必须在导入 store/server 前设置，隔离数据目录、截图目录与锁目录
const DATA_DIR = mkdtempSync(join(tmpdir(), "auto-checkin-c21-"));
process.env.AUTO_CHECKIN_DATA_DIR = DATA_DIR;
process.env.AUTO_CHECKIN_LOCK_DIR = DATA_DIR;
process.env.PLAYWRIGHT_BROWSERS_PATH = mkdtempSync(join(tmpdir(), "auto-checkin-c21-browsers-"));

const { createApp } = await import("../src/server.js");
const { addRecord } = await import("../src/store.js");
import type { AppConfig } from "../src/types.js";

function config(token: string): AppConfig {
  return {
    schedule: { cron: "0 9 * * *", timezone: "Asia/Shanghai", runOnStartup: false },
    browser: { headless: true, timeoutMs: 45000 },
    sites: {},
    panel: { host: "127.0.0.1", port: 0, token },
  };
}

async function withServer(
  token: string,
  fn: (base: string) => Promise<void>,
): Promise<void> {
  const server = createServer(createApp(config(token)));
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", () => r()));
  const { port } = server.address() as AddressInfo;
  try {
    await fn(`http://127.0.0.1:${port}`);
  } finally {
    await new Promise<void>((r, j) => server.close((e) => (e ? j(e) : r())));
  }
}

/** 构造一张写入临时 data 目录的假截图，路径形如 screenshots/xxx.png */
function fakeScreenshot(name: string): string {
  // 服务端 express.static 挂载的是 <repo>/screenshots（见 src/config.ts ROOT_DIR），
  // 测试写到这里，避免污染真实运行截图目录（用独立的 c21- 文件名前缀）。
  const dir = resolve("screenshots");
  mkdirSync(dir, { recursive: true });
  const file = join(dir, `c21-${name}`);
  writeFileSync(file, Buffer.from("89504e470d0a1a0a", "hex"));
  return `screenshots/c21-${name}`;
}

test("设置 PANEL_TOKEN 后 /screenshots 必须带 token 才可读", async () => {
  const shot = fakeScreenshot("c21-token.png");
  await withServer("secret-token", async (base) => {
    const denied = await fetch(`${base}/${shot}`);
    assert.equal(denied.status, 401, "截图必须受 token 保护");
    const allowed = await fetch(`${base}/${shot}`, { headers: { "X-Token": "secret-token" } });
    assert.equal(allowed.status, 200, "带正确 token 的截图应可读取");
  });
});

test("错误 token 拿不到截图；查询串 token 不被接受（防日志泄漏）", async () => {
  const shot = fakeScreenshot("c21-query.png");
  await withServer("secret-token", async (base) => {
    assert.equal((await fetch(`${base}/${shot}`, { headers: { "X-Token": "wrong" } })).status, 401);
    const qs = await fetch(`${base}/${shot}?token=secret-token`);
    assert.equal(qs.status, 401, "查询串 token 会进代理日志，必须拒绝");
  });
});

test("未设置 PANEL_TOKEN 时截图保持可读（向后兼容）", async () => {
  const shot = fakeScreenshot("c21-open.png");
  await withServer("", async (base) => {
    const r = await fetch(`${base}/${shot}`);
    assert.equal(r.status, 200);
  });
});

test("面板 API 响应与 CSV 不回显账号邮箱与余额数值", async () => {
  addRecord({
    siteId: "vyceai", siteName: "VyceAI", timestamp: new Date().toISOString(),
    status: "failed", reward: null, balance: 12345.67, currency: "$",
    durationMs: 10, message: "登录失败 alice@example.com 余额 12345.67",
    screenshot: null,
  });
  await withServer("", async (base) => {
    const json = await (await fetch(`${base}/api/records`)).text();
    const csv = await (await fetch(`${base}/api/records.csv`)).text();
    for (const body of [json, csv]) {
      assert.ok(!body.includes("alice@example.com"), `邮箱泄漏：${body}`);
      assert.ok(!body.includes("12345.67"), `余额数值泄漏：${body}`);
    }
  });
});

test("DEPLOY.md 不含真实主机名/SID/机器名（B8）", () => {
  const md = readFileSync(resolve("DEPLOY.md"), "utf8");
  assert.ok(!md.includes("PC-20260417JOSA"), "不得包含真实主机名");
  assert.ok(!md.includes("dragonpro"), "不得包含真实机器名");
  assert.ok(!md.includes("S-1-5-21-"), "不得包含真实用户 SID");
  assert.ok(md.includes("<DEPLOY_HOST>"), "应提供占位符供替换");
});

test("C20：面板截图链接不再用无头的新标签直接导航，README 不误称静态资源免鉴权", () => {
  const app = readFileSync(resolve("src/public/app.js"), "utf8");
  const html = readFileSync(resolve("src/public/index.html"), "utf8");
  const readme = readFileSync(resolve("README.md"), "utf8");
  // 截图链接是带 data-shot 的按钮，点击后走 openShot() 的 fetch + X-Token
  assert.ok(!/href=[\"'`]\/\$\{esc\(s\.lastScreenshot\)\}/.test(app), "不得把截图挂成无头的 href 新标签导航");
  assert.ok(app.includes("data-shot=") && app.includes("async function openShot("), "截图应走带 token 的 fetch 预览");
  assert.ok(app.includes('headers["X-Token"]'), "fetch 拦截器须带 X-Token");
  assert.ok(html.includes('id="shot-modal"'), "页面须有截图预览浮层节点");
  assert.ok(!readme.includes("失败截图等静态资源不带头即可加载"), "README 不得再误称截图免鉴权");
  assert.ok(readme.includes("/screenshots/") && readme.includes("需凭据"), "README 应写明截图受 token 保护");
});
