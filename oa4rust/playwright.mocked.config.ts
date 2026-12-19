// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * mocked Playwright e2e（t507，方案 B）：纯前端 + page.route，不加载 globalSetup、
 * 不需要真实后端。真实集成仍由 Rust 测试与 live e2e（CI，playwright.config.ts）负责。
 *
 * 运行：pnpm exec playwright test --config=playwright.mocked.config.ts
 * 前端：vite dev server，固定 127.0.0.1:5173（子路径 /oa4rust/）。
 */

import { defineConfig, devices } from '@playwright/test'

const BASE_URL = 'http://127.0.0.1:5173/oa4rust/'

export default defineConfig({
  testDir: './e2e-mocked',
  testMatch: '**/*.spec.ts',
  fullyParallel: false,
  workers: 1,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  // 刻意没有 globalSetup：不登录真实服务。
  reporter: 'list',
  // 并发跑（多个 agent / 重复运行）会共用 test-results 时，trace 工件在
  // browserContext.close 阶段互相踩踏（ENOENT，t556 实测复现）。每次运行用独立目录。
  outputDir: process.env.PLAYWRIGHT_OUTPUT_DIR ?? `test-results/run-${process.pid}`,
  use: {
    baseURL: BASE_URL,
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
  },
  webServer: {
    command: 'pnpm --filter @oa4rust/desktop dev -- --port 5173 --strictPort',
    url: BASE_URL,
    reuseExistingServer: true,
    timeout: 120_000,
  },
  projects: [{ name: 'mocked-chromium', use: { ...devices['Desktop Chrome'] } }],
})
