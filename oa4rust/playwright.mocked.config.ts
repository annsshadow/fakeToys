// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * mocked Playwright e2e（t507，方案 B）：纯前端 + page.route，不加载 globalSetup、
 * 不需要真实后端。真实集成仍由 Rust 测试与 live e2e（CI，playwright.config.ts）负责。
 *
 * 运行：pnpm exec playwright test --config=playwright.mocked.config.ts
 * 前端：vite dev server，默认 127.0.0.1:5173（子路径 /oa4rust/）。
 * 端口可用 PLAYWRIGHT_MOCKED_PORT 覆盖，PLAYWRIGHT_MOCKED_STRICT_PORT=false 可关闭 strictPort，
 * PLAYWRIGHT_MOCKED_BASE_URL 可覆盖完整访问地址（与端口保持一致）。
 */

import { defineConfig, devices } from '@playwright/test'

const MOCKED_PORT = process.env.PLAYWRIGHT_MOCKED_PORT ?? '5173'
const MOCKED_STRICT_PORT = process.env.PLAYWRIGHT_MOCKED_STRICT_PORT !== 'false'
const BASE_URL = process.env.PLAYWRIGHT_MOCKED_BASE_URL ?? `http://127.0.0.1:${MOCKED_PORT}/oa4rust/`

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
    command: `pnpm --filter @oa4rust/desktop dev -- --port ${MOCKED_PORT}${MOCKED_STRICT_PORT ? ' --strictPort' : ''}`,
    url: BASE_URL,
    reuseExistingServer: true,
    timeout: 120_000,
  },
  projects: [{ name: 'mocked-chromium', use: { ...devices['Desktop Chrome'] } }],
})
