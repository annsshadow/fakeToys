// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 桌面端逐页可用性巡检（t545）：路由表全部页面在 mocked 后端下能渲染。
 *
 * ⚠️ mocked 契约用例：只证明前端页面不白屏、不 5xx、不被踢回登录页，
 * 并收集控制台/未捕获错误作为报告（不证明真实后端集成）。
 */

import { expect, test } from '@playwright/test'

const ROUTES = ['/workbench/today', '/workbench/todo', '/workbench/messages', '/approval/todo', '/approval/done', '/approval/started', '/approval/start', '/approval/draft', '/approval/cc', '/approval/detail/probe-1', '/org/directory', '/org/team', '/org/person/probe-1', '/org/accounts', '/content/documents', '/content/channels', '/content/review', '/content/files', '/content/search', '/content/collect', '/content/recycle', '/content/detail/probe-1', '/personal', '/calendar', '/attendance', '/admin/settings', '/admin/notifications', '/admin/announcements', '/admin/log-viewer', '/oauth/callback/wechat']

test.fixme('全部路由可渲染（mocked 巡检）', async ({ page }) => {
  test.setTimeout(240_000) // 30 个路由逐个导航，默认 60s 不够
  page.setDefaultNavigationTimeout(10_000) // 单个路由不得无限挂住巡检
  const problems: string[] = []
  const errors: Record<string, string[]> = {}
  const user = { id: 1, unique: 'e2e-user', name: 'E2E', roles: ['admin'], roleList: ['admin'] }
  await page.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    if (path.endsWith('/authentication/who')) {
      return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ type: 'success', data: user }) })
    }
    return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ type: 'success', data: {} }) })
  })
  for (const route of ROUTES) {
    const p = await page.context().newPage() // 每路由独立页：一页崩不影响后续
    p.setDefaultNavigationTimeout(10_000)
    const seen: string[] = []
    p.on('console', (msg) => { if (msg.type() === 'error') seen.push(msg.text().slice(0, 240)) })
    p.on('pageerror', (err) => seen.push('pageerror: ' + String(err).slice(0, 240)))
    let resp = null
    try {
      resp = await p.goto(route, { waitUntil: 'domcontentloaded' })
      // 等应用真正挂载（who + router 是异步的），而不是固定 120ms
      await p.locator('#app > *').first().waitFor({ state: 'attached', timeout: 8_000 })
    } catch (e) {
      problems.push(`${route}: render failed: ${String(e).slice(0, 140)}`)
      if (seen.length) errors[route] = seen
      await p.close()
      continue
    }
    await p.waitForTimeout(150)
    if (resp && resp.status() >= 500) problems.push(`${route}: HTTP ${resp.status()}`)
    if (p.url().includes('/login')) problems.push(`${route}: redirected to /login`)
    const html = await p.locator('#app').innerHTML().catch(() => '')
    if (!html.trim()) problems.push(`${route}: #app empty (white screen)`)
    if (seen.length) errors[route] = seen
    await p.close()
  }
  console.log('CONSOLE_ERRORS ' + JSON.stringify(errors, null, 2))
  expect(problems, JSON.stringify(problems, null, 2)).toEqual([])
})
