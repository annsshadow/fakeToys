// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import assert from "node:assert/strict";
import { test } from "node:test";
import { xingchiAdapter } from "../src/sites/xingchi.js";
import { FakePage, makeAdapterCtx, type FetchStubResult } from "./fake-page.js";

const json = (data: unknown, status = 200): FetchStubResult => ({ status, body: JSON.stringify(data) });

const REFRESH_OK = json({
  code: 0,
  data: { access_token: "at_new", refresh_token: "rt_new", expires_in: 3600 },
});

test("success：刷新并写回轮换令牌 → 查状态 → 领取 → 复查落账", async () => {
  let gets = 0;
  const writes: Array<{ key: string; value: string }> = [];
  const page = new FakePage({
    url: "https://xingchiapi.com/",
    localStorage: { refresh_token: "rt_old", auth_token: "at_stale" },
    storageWrites: writes,
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": (_url, init) => {
        if (init?.method === "POST") {
          return json({
            code: 0,
            data: { status: { claimed_today: true, amount: 300, total_count: 5, total_amount: 1500 }, amount: 300 },
          });
        }
        gets++;
        if (gets === 1) {
          return json({ code: 0, data: { enabled: true, amount: 300, claimed_today: false, total_count: 4, total_amount: 1200 } });
        }
        return json({ code: 0, data: { enabled: true, amount: 300, claimed_today: true, total_count: 5, total_amount: 1500 } });
      },
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "success");
  assert.equal(out.reward, 300);
  assert.equal(out.balance, null);
  assert.equal(out.currency, "额度");
  assert.equal(out.message, "签到成功 +300 额度 · 累计 5 次 / 1500 额度");
  assert.equal(out.screenshot, null);
  assert.equal(page.isClosed(), true);

  // 请求序列与鉴权：refresh 不带 Bearer；后续全部用新 access_token
  assert.deepEqual(
    page.fetchCalls.map((c) => `${c.init?.method} ${c.url}`),
    [
      "POST /api/v1/auth/refresh",
      "GET /api/v1/user/checkin",
      "POST /api/v1/user/checkin",
      "GET /api/v1/user/checkin",
    ],
  );
  const refreshHeaders = page.fetchCalls[0].init?.headers as Record<string, string>;
  assert.equal(refreshHeaders.Authorization, undefined);
  assert.equal(page.fetchCalls[0].init?.body, JSON.stringify({ refresh_token: "rt_old" }));
  for (const call of page.fetchCalls.slice(1)) {
    assert.equal((call.init?.headers as Record<string, string>).Authorization, "Bearer at_new");
  }

  // 轮换后的 refresh_token / access_token / 过期时间必须写回 localStorage
  assert.deepEqual(writes.filter((w) => w.key !== "token_expires_at"), [
    { key: "auth_token", value: "at_new" },
    { key: "refresh_token", value: "rt_new" },
  ]);
  const expires = writes.find((w) => w.key === "token_expires_at");
  assert.ok(expires && Number(expires.value) > Date.now(), "token_expires_at 应为未来的毫秒时间戳");
});

test("already：claimed_today=true 直接返回，不触发领取", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": json({ code: 0, data: { access_token: "at_new", refresh_token: "rt_new" } }),
      "/user/checkin": json({
        code: 0,
        data: { enabled: true, claimed_today: true, total_count: 4, total_amount: 1200 },
      }),
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "already");
  assert.equal(out.reward, 0);
  assert.equal(out.currency, "额度");
  assert.equal(out.message, "今日已签到 · 累计 4 次 / 1200 额度");
  assert.equal(out.screenshot, null);
  assert.deepEqual(
    page.fetchCalls.map((c) => `${c.init?.method} ${c.url}`),
    ["POST /api/v1/auth/refresh", "GET /api/v1/user/checkin"],
    "已签到不得再 POST 领取",
  );
});

test("disabled：站点关闭每日签到 → failed + 截图", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": json({ code: 0, data: { enabled: false, claimed_today: false } }),
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.message, "站点当前未启用每日签到");
  assert.equal(out.screenshot, "xingchi-status-failed.png");
});

test("缺少 refresh_token → failed 并提示重新登录", async () => {
  const page = new FakePage({ localStorage: { auth_user: '{"id":1}' } });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.screenshot, "xingchi-login-required.png");
  assert.match(out.message, /未检测到登录会话（refresh_token 缺失）/);
  assert.match(out.message, /npm run login -- xingchi/);
  assert.equal(page.fetchCalls.length, 0, "无会话时不得发起任何接口请求");
});

test("refresh 被 WAF/登录页拦截（HTTP 200 但非 JSON）→ failed 并提示重新登录", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: { "/auth/refresh": { status: 200, body: "<!doctype html><html>challenge</html>" } },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.screenshot, "xingchi-login-required.png");
  assert.match(out.message, /刷新登录令牌失败：HTTP 200 非 JSON 响应/);
  assert.match(out.message, /npm run login -- xingchi/);
});

test("refresh 超时 → 给出可读原因", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": () => {
        throw Object.assign(new Error("aborted"), { name: "AbortError" });
      },
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.message, "刷新登录令牌失败：请求超时；请运行：npm run login -- xingchi");
});

test("refresh 响应缺少 access_token → failed（不回退到旧令牌）", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old", auth_token: "at_stale" },
    fetchRoutes: { "/auth/refresh": json({ code: 0, data: { refresh_token: "rt_new" } }) },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.screenshot, "xingchi-login-required.png");
  assert.equal(out.message, "刷新登录令牌失败：服务端未返回 access_token；请运行：npm run login -- xingchi");
  assert.equal(page.fetchCalls.length, 1, "未拿到新令牌时不得继续调用签到接口");
});

test("refresh 期间 refresh_token 被其它页面轮换 → 不写回旧响应，提示重试", async () => {
  const writes: Array<{ key: string; value: string }> = [];
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    storageWrites: writes,
    fetchRoutes: {
      "/auth/refresh": (_url, _init, storage) => {
        // 模拟并发标签页先一步完成刷新
        storage!.setItem("refresh_token", "rt_other_tab");
        return REFRESH_OK;
      },
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.screenshot, "xingchi-login-required.png");
  assert.match(out.message, /刷新期间会话被其它页面更新/);
  assert.match(out.message, /npm run login -- xingchi/);
  assert.ok(
    writes.every((w) => w.key !== "auth_token" && w.value !== "rt_new"),
    "不得用旧响应的令牌覆盖其它标签页刚写入的会话",
  );
  assert.equal(page.fetchCalls.length, 1, "会话已变化时不得继续调用签到接口");
});

test("查询签到状态返回业务错误 → failed", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": json({ code: 1, message: "令牌无效" }),
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.screenshot, "xingchi-status-failed.png");
  assert.equal(out.message, "查询签到状态失败：令牌无效");
});

test("查询签到状态响应缺少 claimed_today → failed（不把未知当未签）", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": json({ code: 0, data: { enabled: true } }),
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.message, "查询签到状态失败：响应缺少 claimed_today");
});

test("查询签到状态网络异常 → failed", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": () => {
        throw new Error("network down");
      },
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.screenshot, "xingchi-status-failed.png");
  assert.equal(out.message, "查询签到状态失败：network down");
});

test("领取时返回 CHECKIN_ALREADY_CLAIMED → already", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": (_url, init) =>
        init?.method === "POST"
          ? json({ code: 1, reason: "CHECKIN_ALREADY_CLAIMED", message: "今日已签到" })
          : json({ code: 0, data: { enabled: true, claimed_today: false } }),
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "already");
  assert.equal(out.reward, 0);
  assert.equal(out.message, "今日已签到");
  assert.equal(out.screenshot, null);
});

test("领取返回业务错误 → failed + 站点原始提示", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": (_url, init) =>
        init?.method === "POST"
          ? json({ code: 1, message: "名额已满" })
          : json({ code: 0, data: { enabled: true, claimed_today: false } }),
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.screenshot, "xingchi-claim-failed.png");
  assert.equal(out.message, "签到失败：名额已满");
});

test("领取接口被网关拦截（非 JSON）→ failed", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": (_url, init) =>
        init?.method === "POST"
          ? { status: 502, body: "<html>bad gateway</html>" }
          : json({ code: 0, data: { enabled: true, claimed_today: false } }),
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.screenshot, "xingchi-claim-failed.png");
  assert.equal(out.message, "签到请求失败：HTTP 502 非 JSON 响应（可能被 WAF/登录页拦截）");
});

test("领取请求网络异常 → failed", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": (_url, init) => {
        if (init?.method === "POST") throw new Error("socket hang up");
        return json({ code: 0, data: { enabled: true, claimed_today: false } });
      },
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.screenshot, "xingchi-claim-failed.png");
  assert.equal(out.message, "签到请求失败：socket hang up");
});

test("领取成功响应缺少 data → failed", async () => {
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": (_url, init) =>
        init?.method === "POST"
          ? json({ code: 0, data: null })
          : json({ code: 0, data: { enabled: true, claimed_today: false } }),
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.screenshot, "xingchi-claim-failed.png");
  assert.equal(out.message, "签到失败：响应缺少 data");
});

test("领取后复查始终未确认落账 → failed（POST 成功不等于签到成功）", async () => {
  let gets = 0;
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": (_url, init) => {
        if (init?.method === "POST") {
          return json({ code: 0, data: { status: { amount: 300 }, amount: 300 } });
        }
        gets++;
        if (gets === 1) return json({ code: 0, data: { enabled: true, claimed_today: false } });
        if (gets === 2) throw new Error("conn reset");
        if (gets === 3) return json({ code: 1, message: "临时错误" });
        return json({ code: 0, data: { enabled: true, claimed_today: false, total_count: 4, total_amount: 1200 } });
      },
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.reward, null);
  assert.equal(out.screenshot, "xingchi-claim-unconfirmed.png");
  assert.equal(out.message, "签到接口返回成功，但未能确认落账（复查时仍显示今日未签到）");
  assert.equal(gets, 4, "应复查满 3 次（1 次初始 + 3 次复查）");
});

test("落账有延迟：复查第二次才 claimed_today=true → success，奖励可回退到 status.amount", async () => {
  let gets = 0;
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": (_url, init) => {
        if (init?.method === "POST") {
          return json({ code: 0, data: { status: { amount: 250 } } });
        }
        gets++;
        if (gets === 1) return json({ code: 0, data: { enabled: true, claimed_today: false } });
        if (gets === 2) return json({ code: 0, data: { enabled: true, claimed_today: false } });
        return json({ code: 0, data: { enabled: true, claimed_today: true, total_count: 1, total_amount: 250 } });
      },
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "success");
  assert.equal(out.reward, 250);
  assert.equal(out.message, "签到成功 +250 额度 · 累计 1 次 / 250 额度");
});

test("领取成功但响应不含奖励金额 → success + reward=null", async () => {
  let gets = 0;
  const page = new FakePage({
    localStorage: { refresh_token: "rt_old" },
    fetchRoutes: {
      "/auth/refresh": REFRESH_OK,
      "/user/checkin": (_url, init) => {
        if (init?.method === "POST") {
          return json({ code: 0, data: { status: { claimed_today: true } } });
        }
        gets++;
        return json({ code: 0, data: { enabled: true, claimed_today: gets > 1 } });
      },
    },
  });
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "success");
  assert.equal(out.reward, null);
  assert.equal(out.message, "签到成功");
});

test("浏览器/页面级异常 → failed + xingchi-error 截图，页面仍被关闭", async () => {
  const page = new FakePage();
  page.goto = async () => {
    throw new Error("browser crashed");
  };
  const out = await xingchiAdapter.checkin(makeAdapterCtx(page));

  assert.equal(out.status, "failed");
  assert.equal(out.message, "异常：browser crashed");
  assert.equal(out.screenshot, "xingchi-error.png");
  assert.equal(page.isClosed(), true);
});
