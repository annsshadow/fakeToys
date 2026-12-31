// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { defineConfig, devices } from '@playwright/test'

const BASE_URL = process.env.BASE_URL ?? 'http://localhost:3000'
const COLLECT_COVERAGE = process.env.COLLECT_COVERAGE === 'true'

export default defineConfig({
  testDir: './e2e',
  testMatch: '**/*.spec.ts',
  fullyParallel: false,
  forbidOnly: true,
  retries: process.env.CI ? 2 : 0,
  // 所有用例共用同一个管理员账号：并发 worker 同时登录实测会偶发停留在 /login
  // （7 worker 一次跑出 4/63 登录失败）；串行 63 个用例仅约 25s，用确定性换少量耗时。
  workers: 1,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  globalSetup: './e2e/global-setup.ts',
  reporter: COLLECT_COVERAGE
    ? [
        ['list'],
        ['html', { open: 'never', outputFolder: 'playwright-coverage/html' }],
        ['json', { outputFile: 'playwright-coverage/results.json' }],
      ]
    : [['list'], ['html', { open: 'never' }], ['json', { outputFile: 'test-results/results.json' }]],
  use: {
    baseURL: BASE_URL,
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
    video: 'only-on-failure',
    // Coverage collection - only enabled when COLLECT_COVERAGE=true
    collectCoverage: COLLECT_COVERAGE,
    coverageDir: 'playwright-coverage',
    coverageReporters: ['lcov', 'json', 'html'],
  },
  projects: [
    {
      name: 'live-chromium',
      use: {
        ...devices['Desktop Chrome'],
        collectCoverage: COLLECT_COVERAGE,
        baseURL: BASE_URL,
      },
    },
    {
      name: 'coverage-chromium',
      use: {
        ...devices['Desktop Chrome'],
        // 与 live-chromium 同一口径：由 COLLECT_COVERAGE=true 统一驱动，不再硬编码采集。
        collectCoverage: COLLECT_COVERAGE,
        baseURL: BASE_URL,
      },
    },
  ],
  outputDir: 'test-results',
})

/**
 * To run coverage-enabled E2E tests:
 * COLLECT_COVERAGE=true E2E_USERNAME=admin E2E_PASSWORD=admin123 npx playwright test
 *
 * Requires:
 * 1. Live backend server running at BASE_URL (default: http://localhost:3000)
 * 2. Database accessible
 * 3. E2E_USERNAME and E2E_PASSWORD env vars set
 */
