// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { defineConfig, devices } from '@playwright/test'

// 本地 mock e2e：不需要后端、数据库或真实账号，所有 /oa4rust-api 请求由 spec 用 page.route 拦截。
// 独立于根 playwright.config.ts：根配置的 globalSetup 强制要求 E2E_USERNAME/E2E_PASSWORD 并预检活服务，
// 而本轨只验证 desktop 前端在真浏览器里的登录 → 待办 → 审批详情 → 流转节点。
// 运行：pnpm test:e2e:mocked（在 oa4rust 根目录）。
const BASE_URL = 'http://127.0.0.1:5173/oa4rust/'

export default defineConfig({
  testDir: '.',
  testMatch: '**/*.spec.ts',
  fullyParallel: false,
  forbidOnly: true,
  retries: 0,
  workers: 1,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  // 产物统一落到 oa4rust/test-results/（根 .gitignore 已忽略），不入库。
  reporter: [['list'], ['html', { open: 'never', outputFolder: '../../../../test-results/mocked-html' }]],
  use: {
    baseURL: BASE_URL,
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
    video: 'off',
  },
  webServer: {
    // webServer 的 cwd 默认为配置文件所在目录；../../../.. 即 oa4rust 根。
    // vite 配置已固定 port 5173、host true、base /oa4rust/。
    command: 'pnpm --dir ../../../.. dev',
    url: BASE_URL,
    reuseExistingServer: true,
    timeout: 120_000,
  },
  projects: [{ name: 'mocked-chromium', use: { ...devices['Desktop Chrome'] } }],
  outputDir: '../../../../test-results/mocked',
})
