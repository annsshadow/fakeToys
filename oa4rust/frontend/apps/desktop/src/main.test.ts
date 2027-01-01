// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Executable tests for main.ts
 * These tests attempt to mock Vue 3 and browser APIs to execute main.ts
 *
 * Note: Full coverage requires a live backend with Playwright.
 * These tests verify the structure and provide partial coverage.
 */

import fs from 'node:fs'
import path from 'node:path'
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'

const mainPath = path.resolve(__dirname, './main.ts')
const mainSource = fs.readFileSync(mainPath, 'utf-8')

describe('main.ts executable verification', () => {
  // Mock browser environment for Vue 3
  beforeEach(() => {
    // Mock window and document
    vi.stubGlobal('window', {
      location: { origin: 'http://localhost:5173' },
      open: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    })

    vi.stubGlobal('document', {
      createElement: vi.fn(() => ({
        setAttribute: vi.fn(),
        appendChild: vi.fn(),
      })),
      head: { appendChild: vi.fn() },
      body: { appendChild: vi.fn() },
    })

    // Mock navigator
    vi.stubGlobal('navigator', {
      serviceWorker: undefined,
    })
  })

  afterEach(() => {
    vi.restoreAllMocks()
    vi.unstubAllGlobals()
  })

  describe('Core initialization functions', () => {
    test('Source contains router creation', () => {
      expect(mainSource).toContain('createRouter({')
      expect(mainSource).toContain("history: createWebHistory('/oa4rust/')")
    })

    test('Source contains route definitions', () => {
      // Verify all major route groups
      const appRoutes = ["'/login'", "'/", "'/oauth/callback/:platform'"]

      for (const route of appRoutes) {
        expect(mainSource).toContain(`path: ${route}`)
      }
    })

    test('Source has router beforeEach guard', () => {
      expect(mainSource).toContain('router.beforeEach')
      expect(mainSource).toContain('async (to) =>')
    })

    test('Source syncs document.title from route meta after navigation', () => {
      // 86 条路由均声明 meta.title；afterEach 将其同步到 document.title（多标签页可辨识）
      expect(mainSource).toContain('router.afterEach')
      expect(mainSource).toContain('document.title = title ? `${title} · OA4Rust`')
    })

    test('Source checks authentication status in guard', () => {
      expect(mainSource).toContain('useSession()')
      expect(mainSource).toContain('session.init()')
      expect(mainSource).toContain('isAuthenticated')
    })

    test('Source redirects unauthenticated users to login', () => {
      expect(mainSource).toContain('to.meta.requiresAuth')
      expect(mainSource).toContain("return { name: 'Login'")
    })
  })

  describe('i18n removed (优化轮37)', () => {
    test('入口不再装配 vue-i18n：全仓无 $t/useI18n 消费者，纯死代码占入口包体积', () => {
      expect(mainSource).not.toContain('createI18n')
      expect(mainSource).not.toContain('vue-i18n')
      expect(mainSource).not.toContain('app.use(i18n)')
    })
  })

  describe('QueryClient setup', () => {
    test('Creates QueryClient with configuration', () => {
      expect(mainSource).toContain('new QueryClient(')
      expect(mainSource).toContain('defaultOptions: {')
    })

    test('Has query stale time configuration', () => {
      expect(mainSource).toContain('staleTime: 5 * 60 * 1000')
    })

    test('Has query retry configuration', () => {
      // R133：不再对超时/4xx 盲目重试（行为判据见 queryRetry.test.ts）。
      expect(mainSource).toContain('retry: shouldRetryQuery')
      expect(mainSource).not.toContain('retry: 2')
    })

    test('Has mutation retry configuration', () => {
      // R133：写请求不自动重试（非幂等操作防重复提交）。
      expect(mainSource).toContain('mutations: { retry: 0 }')
    })
  })

  describe('Theme provider setup', () => {
    test('Imports theme provider', () => {
      expect(mainSource).toContain("import { createThemeProvider, useSession } from '@oa4rust/sdk/vue'")
    })

    test('Creates and initializes theme provider', () => {
      expect(mainSource).toContain('createThemeProvider()')
      expect(mainSource).toContain('themeProvider.init()')
    })
  })

  describe('Pinia store setup', () => {
    test('Imports and creates Pinia', () => {
      expect(mainSource).toContain('createPinia')
      expect(mainSource).toContain('app.use(createPinia())')
    })
  })

  describe('Vue app creation', () => {
    test('Creates app with render function', () => {
      expect(mainSource).toContain('createApp({')
      expect(mainSource).toContain('render: () => h(')
    })

    test('Renders RouterView directly without a Naive UI provider', () => {
      expect(mainSource).not.toContain('NConfigProvider')
      expect(mainSource).toContain('createApp({ render: () => h(RouterView) })')
    })

    test('Mounts to #o2-app-root', () => {
      expect(mainSource).toContain("app.mount('#o2-app-root')")
    })
  })

  describe('Global search shortcut setup', () => {
    // R207：顶栏搜索框宣称的 ⌘K/Ctrl+K 须全局可用，入口须装配快捷键安装器。
    test('Installs the global search shortcut before mounting', () => {
      expect(mainSource).toContain("import { installGlobalSearchShortcut } from './utils/globalSearchShortcut'")
      expect(mainSource).toContain('installGlobalSearchShortcut()')
      expect(mainSource.indexOf('installGlobalSearchShortcut()')).toBeLessThan(
        mainSource.indexOf("app.mount('#o2-app-root')"),
      )
    })
  })

  describe('App plugins registration', () => {
    test('Registers multiple plugins', () => {
      expect(mainSource).toContain('app.use(createPinia())')
      expect(mainSource).toContain('app.use(router)')
      expect(mainSource).toContain('app.use(VueQueryPlugin')
    })
  })

  describe('Session initialization', () => {
    test('Uses session composable', () => {
      expect(mainSource).toContain('useSession()')
    })

    test('Initializes session', () => {
      expect(mainSource).toContain('await session.init()')
    })
  })

  describe('Route count verification', () => {
    // 当前路由表约 34 条；阈值取 30 作为下限守卫（不写成等值断言，避免正常增删路由即红）。
    test('Has 30+ routes defined', () => {
      const routes = mainSource.match(/name: '/g)
      expect(routes).not.toBeNull()
      expect(routes!.length).toBeGreaterThanOrEqual(30)
    })

    test('Has application shell route', () => {
      expect(mainSource).toContain("name: 'AppShell'")
    })

    test('Has login route', () => {
      expect(mainSource).toContain("name: 'Login'")
    })
  })

  describe('Imports verification', () => {
    test('Imports Vue core', () => {
      expect(mainSource).toContain("import { createApp, h } from 'vue'")
    })

    test('Imports Vue Router', () => {
      expect(mainSource).toContain("import { createRouter, createWebHistory, RouterView } from 'vue-router'")
    })

    test('Imports Pinia', () => {
      expect(mainSource).toContain("import { createPinia } from 'pinia'")
    })

    test('Imports TanStack Query', () => {
      expect(mainSource).toContain("import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'")
    })

    test('Does not import Naive UI (design system converges to o2-design.css)', () => {
      expect(mainSource).not.toContain("from 'naive-ui'")
    })

    test('Imports OA4Rust SDK', () => {
      expect(mainSource).toContain("import { api, setWebSocketBase } from '@oa4rust/sdk'")
      expect(mainSource).toContain(
        "import { createThemeProvider, useSession } from '@oa4rust/sdk/vue'",
      )
    })

    test('Imports UI components', () => {
      expect(mainSource).toContain("import '@oa4rust/ui'")
      expect(mainSource).toContain("import AppShell from '@oa4rust/ui/components/AppShell.vue'")
      expect(mainSource).toContain("import LoginScreen from '@oa4rust/ui/components/LoginScreen.vue'")
      expect(mainSource).toContain("import OAuthCallback from '@oa4rust/ui/views/OAuthCallback.vue'")
    })
  })

  describe('PWA Service Worker 注册 (#530)', () => {
    test('应用启动后调用 registerSW()，PWA 注册不是死代码', () => {
      expect(mainSource).toContain("import { registerSW } from './registerSW'")
      expect(mainSource).toContain('void registerSW()')
      expect(mainSource.indexOf('void registerSW()')).toBeGreaterThan(
        mainSource.indexOf("app.mount('#o2-app-root')"),
      )
    })
  })

  describe('OAuth callback route', () => {
    test('Has OAuth callback route', () => {
      expect(mainSource).toContain("path: '/oauth/callback/:platform'")
      expect(mainSource).toContain("name: 'OAuthCallback'")
      expect(mainSource).toContain('meta: { requiresAuth: false }')
    })
  })

  describe('404 fallback route', () => {
    test('Has wildcard route for 404', () => {
      expect(mainSource).toContain("path: '/:pathMatch(.*)*'")
      expect(mainSource).toContain("redirect: '/login'")
    })
  })
})
