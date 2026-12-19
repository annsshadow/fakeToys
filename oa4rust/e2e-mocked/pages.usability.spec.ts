// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 桌面端逐页可用性巡检（t545 建，t550 转正）：路由表全部页面在 mocked 后端下
 * 1) 能渲染（不白屏、不 5xx、不被踢回登录页）；
 * 2) 控制台**没有真实前端错误**（噪声走白名单，每条带理由）；
 * 3) 页面主要交互可点击且不抛未捕获异常。
 *
 * 现状（t550）：直接 goto 受保护路由时应用在无 token 的重载下不挂载（`#app > *` 8s 超时），
 * 需要先登录（同 login.write.spec）或预置 token 才能转正，故仍为 fixme。
 *
 * ⚠️ mocked 契约用例：后端由 page.route 拦截，不证明真实后端集成
 * （真实集成由 Rust 测试与 live e2e 负责）。
 */

import { expect, test } from '@playwright/test'

const ROUTES = [
  '/workbench/today',
  '/workbench/todo',
  '/workbench/messages',
  '/approval/todo',
  '/approval/done',
  '/approval/started',
  '/approval/start',
  '/approval/draft',
  '/approval/cc',
  '/approval/detail/probe-1',
  '/org/directory',
  '/org/team',
  '/org/person/probe-1',
  '/org/accounts',
  '/content/documents',
  '/content/channels',
  '/content/review',
  '/content/files',
  '/content/search',
  '/content/collect',
  '/content/recycle',
  '/content/detail/probe-1',
  '/personal',
  '/calendar',
  '/attendance',
  '/admin/settings',
  '/admin/notifications',
  '/admin/announcements',
  '/admin/log-viewer',
]

/**
 * 控制台 error 白名单（噪声，不是前端错误）。每条都必须有理由：
 * - `Failed to load resource ... 404`：mocked 环境里未拦截的静态资源/非 API 路径
 *   （favicon、字体、devtools 等）由 vite dev server 回 404；API 请求已被 page.route 全量拦截。
 * - `Download the Vue Devtools`：Vue 在 dev 构建下的提示，非错误。
 */
const NOISE: Array<{ re: RegExp; why: string }> = [
  { re: /^Failed to load resource: the server responded with a status of 404/, why: 'vite dev 的未拦截静态资源 404' },
  { re: /Download the Vue Devtools/i, why: 'Vue dev 提示' },
]

/** 「真实前端错误」类别：未捕获异常、组件异常、响应式死循环、重复 key 等。 */
const REAL_ERROR: Array<{ re: RegExp; kind: string }> = [
  { re: /^pageerror: /, kind: 'uncaught-exception' },
  { re: /Uncaught|TypeError|ReferenceError|RangeError|SyntaxError/, kind: 'js-exception' },
  { re: /Maximum recursive updates/i, kind: 'reactivity-loop' },
  { re: /Duplicate keys/i, kind: 'duplicate-keys' },
  { re: /\[Vue warn\]: Unhandled error/i, kind: 'component-error' },
]

function classify(message: string): 'real' | 'noise' | 'unknown' {
  for (const { re } of REAL_ERROR) if (re.test(message)) return 'real'
  for (const { re } of NOISE) if (re.test(message)) return 'noise'
  return 'unknown'
}

test.fixme('全部路由可渲染且无真实控制台错误（mocked 巡检）', async ({ page }) => {
  test.setTimeout(360_000) // 30 个路由 ×（渲染 + 点击），默认 60s 不够
  const problems: string[] = []
  const unknownNoise: Record<string, string[]> = {}
  const user = { id: 1, unique: 'e2e-user', name: 'E2E', roles: ['admin'], roleList: ['admin'] }
  await page.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    if (path.endsWith('/authentication/who')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: user }),
      })
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ type: 'success', data: {} }),
    })
  })

  for (const route of ROUTES) {
    const p = await page.context().newPage() // 每路由独立页：一页崩不影响后续
    p.setDefaultNavigationTimeout(10_000)
    const consoleErrors: string[] = []
    p.on('console', (msg) => {
      if (msg.type() === 'error') consoleErrors.push(msg.text().slice(0, 240))
    })
    p.on('pageerror', (err) => consoleErrors.push('pageerror: ' + String(err).slice(0, 240)))

    let resp = null
    try {
      resp = await p.goto(route, { waitUntil: 'domcontentloaded' })
      await p.locator('#app > *').first().waitFor({ state: 'attached', timeout: 8_000 })
    } catch (e) {
      problems.push(`${route}: render failed: ${String(e).slice(0, 140)}`)
      await p.close()
      continue
    }
    await p.waitForTimeout(150)
    if (resp && resp.status() >= 500) problems.push(`${route}: HTTP ${resp.status()}`)
    if (p.url().includes('/login')) problems.push(`${route}: redirected to /login`)
    const html = await p.locator('#app').innerHTML().catch(() => '')
    if (!html.trim()) problems.push(`${route}: #app empty (white screen)`)

    // 真实错误必须红；未知类别单独收集（不冒充噪声，也不直接判红）。
    for (const message of consoleErrors) {
      const kind = classify(message)
      if (kind === 'real') problems.push(`${route}: real console error: ${message}`)
      else if (kind === 'unknown') (unknownNoise[route] ??= []).push(message)
    }

    // 点击级巡检：主区域内第一个可点击元素，点了不得抛未捕获异常。
    const target = p.locator('main button:visible, main a:visible').first()
    if ((await target.count()) > 0) {
      const before = consoleErrors.length
      await target.click({ timeout: 3_000 }).catch(() => {})
      await p.waitForTimeout(250)
      for (const message of consoleErrors.slice(before)) {
        if (classify(message) === 'real') problems.push(`${route}: click caused: ${message}`)
      }
    }
    await p.close()
  }

  console.log('UNKNOWN_CONSOLE ' + JSON.stringify(unknownNoise, null, 2))
  expect(problems, JSON.stringify(problems, null, 2)).toEqual([])
})
