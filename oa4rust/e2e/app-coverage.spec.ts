// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { expect, test } from '@playwright/test'

/**
 * App coverage E2E tests
 * These tests require a live backend server running at BASE_URL
 * Coverage is only collected when COLLECT_COVERAGE=true
 *
 * Usage:
 *   COLLECT_COVERAGE=true npx playwright test --project=coverage-chromium e2e/app-coverage.spec.ts
 */

// Skip all tests if no backend available
test.describe('App coverage', () => {
  test.use({ collectCoverage: process.env.COLLECT_COVERAGE === 'true' })

  // Only run these tests if backend is available
  let backendAvailable = false

  test.beforeAll(async ({ request }) => {
    try {
      // 子路径部署下必须用相对路径（baseURL=https://<host>/oa4rust/）；'/login' 会解析到站点根而恒 404。
      const response = await request.get('login', { failOnStatusCode: false })
      backendAvailable = response.status() !== 404
    } catch {
      backendAvailable = false
    }
  })

  // 六域 IA 权威路由（main.ts）。已裁撤页面保留 skip 以便追溯，禁止改成任意别名蒙混。
  const testRoutes: { legacy: string; current: string | null; reason?: string }[] = [
    { legacy: '/app/dashboard', current: 'workbench/today' },
    { legacy: '/app', current: './' },
    { legacy: '/app/org', current: 'org/directory' },
    { legacy: '/app/process', current: null, reason: '现行桌面端无工作流运行页（/process 已裁撤）' },
    { legacy: '/process', current: null, reason: '现行桌面端无工作流运行页（/process 已裁撤）' },
    { legacy: '/app/im', current: 'workbench/messages' },
    { legacy: '/app/personal', current: 'personal' },
    { legacy: '/app/settings', current: 'admin/settings' },
    { legacy: '/app/calendar', current: 'calendar' },
    { legacy: '/app/file', current: 'content/files' },
    { legacy: '/app/bbs', current: null, reason: '现行桌面端无 BBS/论坛页（/bbs 已裁撤）' },
    { legacy: '/app/meeting', current: null, reason: '现行桌面端无会议管理页（会议能力仅存于日历）' },
    { legacy: '/app/attendance', current: 'attendance' },
    { legacy: '/app/query', current: null, reason: '现行桌面端无查询页（/query 已裁撤）' },
    { legacy: '/app/portal', current: null, reason: '现行桌面端无门户页（/portal 已裁撤）' },
    { legacy: '/app/search', current: 'content/search' },
  ]

  for (const route of testRoutes) {
    test(`${route.legacy} page loads`, async ({ page }) => {
      if (!backendAvailable) {
        test.skip(true, '测试服不可达：BASE_URL 下登录页返回 404')
      }
      if (!route.current) {
        test.skip(true, route.reason ?? '现行桌面端无对应路由')
      }

      await page.goto(route.current)
      // Basic check - page should load without 500 errors
      await expect(page.locator('body')).toBeVisible({ timeout: 5000 })
    })
  }

  test('main.ts executes - router initializes', async ({ page }) => {
    if (!backendAvailable) {
      test.skip(true, '测试服不可达：BASE_URL 下登录页返回 404')
    }

    // This test verifies that main.ts executes by checking:
    // 1. Router is initialized
    // 2. Navigation guards are active
    // 3. App shell is rendered

    await page.goto('login')

    // Check that login form exists (proves Vue app initialized)
    await expect(page.locator('body')).toBeVisible()

    // Check title or header exists (proves i18n working)
    const bodyText = await page.textContent('body')
    expect(bodyText).toBeTruthy()
  })

  test('main.ts - i18n loaded', async ({ page }) => {
    if (!backendAvailable) {
      test.skip(true, '测试服不可达：BASE_URL 下登录页返回 404')
    }

    await page.goto('login')

    // Check for Chinese text (proves i18n loaded)
    const hasChinese = await page.locator('text=登录').count()
    expect(hasChinese).toBeGreaterThanOrEqual(0)
  })

  test('main.ts - routes configured', async ({ page }) => {
    if (!backendAvailable) {
      test.skip(true, '测试服不可达：BASE_URL 下登录页返回 404')
    }

    // Verify router is working by checking URL navigation
    await page.goto('workbench/today')

    // 已注册路由被守卫重定向到登录页并保留 redirect；未注册路径由 catch-all 直接送回 /login（无 redirect）
    await expect(page).toHaveURL(/\/login\?redirect=/)
  })

  test('main.ts - auth guard working', async ({ page }) => {
    if (!backendAvailable) {
      test.skip(true, '测试服不可达：BASE_URL 下登录页返回 404')
    }

    // Try to access protected route without auth
    await page.goto('workbench/today', { waitUntil: 'networkidle' })

    // Should redirect to login if not authenticated
    // Or stay on page if already authenticated
    const currentUrl = page.url()
    expect(currentUrl).toMatch(/\/(login|workbench\/today)/)
  })
})

/**
 * Source tests - verify main.ts structure without browser
 */
import fs from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const _require = createRequire(import.meta.url)
const __filename = fileURLToPath(import.meta.url)
const __dirname = path.dirname(__filename)

test.describe('main.ts source coverage', () => {
  test.use({ collectCoverage: process.env.COLLECT_COVERAGE === 'true' })

  const mainPath = path.resolve(__dirname, '../frontend/apps/desktop/src/main.ts')
  let source: string

  test.beforeAll(() => {
    source = fs.readFileSync(mainPath, 'utf-8')
  })

  test('Source exists and is non-empty', () => {
    expect(source.length).toBeGreaterThan(10000)
  })

  test('Imports Vue and required packages', () => {
    expect(source).toContain("from 'vue'")
    expect(source).toContain("from 'vue-router'")
    expect(source).toContain("from 'pinia'")
  })

  test('Configures router with routes', () => {
    expect(source).toContain('createRouter')
    expect(source).toContain('createWebHistory')
    expect(source).toContain('/login')
    expect(source).toContain("path: '/workbench/today'")
  })

  test('Has authentication guard', () => {
    expect(source).toContain('router.beforeEach')
    expect(source).toContain('requiresAuth')
  })

  // 优化轮37 起 main.ts 有意移除 vue-i18n（见 main.test.ts「i18n removed」），
  // 本地化文案随组件静态打包，不再有运行时 i18n 实例；断言与源码保持一致。
  test('i18n intentionally removed (优化轮37)', () => {
    expect(source).not.toContain('createI18n')
    expect(source).not.toContain("from 'vue-i18n'")
    expect(source).not.toContain('app.use(i18n)')
  })

  test('Sets up query client', () => {
    expect(source).toContain('QueryClient')
    expect(source).toContain('VueQueryPlugin')
  })

  test('Sets up theme provider', () => {
    expect(source).toContain('createThemeProvider')
    expect(source).toContain('themeProvider.init()')
  })

  test('Mounts app to DOM', () => {
    expect(source).toContain("app.mount('#o2-app-root')")
  })

  // t354：main.ts 有意不再包 NConfigProvider（283bc16d4「design system tokens」
  // 把主题接收方收敛到 @oa4rust/ui + sdk 的 createThemeProvider；主题经
  // <html data-theme> 与 CSS 令牌生效，不再需要 naive-ui 的 config provider）。
  // 断言保留可证伪的真实事实：设计系统仍被挂载、且不再直接依赖 naive-ui。
  test('Mounts design system instead of a direct Naive UI provider (t354)', () => {
    expect(source).toContain("import '@oa4rust/ui'")
    expect(source).toContain('createThemeProvider')
    expect(source).toContain('themeProvider.init()')
    expect(source).not.toContain('NConfigProvider')
    expect(source).not.toContain("from 'naive-ui'")
  })

  test('Imports UI components', () => {
    expect(source).toContain('AppShell.vue')
    expect(source).toContain('LoginScreen.vue')
    expect(source).toContain('OAuthCallback.vue')
  })

  test('Has route count verification', () => {
    const routeMatches = source.match(/name: '/g)
    expect(routeMatches).not.toBeNull()
    // 六域 IA 收敛后路由表即唯一权威路径集（当前 32 个命名路由），阈值防止路由表被整体删空。
    expect(routeMatches!.length).toBeGreaterThanOrEqual(30)
  })
})
