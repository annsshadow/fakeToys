// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * mocked e2e 的共用登录 helper（t554）。
 *
 * 与 login.write.spec.ts 同一套 mock 口径（who 返回 admin 用户、其余 API 宽松成功），
 * 但注册在 **context** 级：同一个 context 里后开的新页也带着这份 mock 与登录 token，
 * 这样 pages.usability.spec 可以逐路由独立开页。
 *
 * ⚠️ mocked 契约用例：不证明真实后端集成。
 */

import { expect, type BrowserContext, type Page } from '@playwright/test'

/** who 返回的登录用户（admin 路由守卫需要 roleList）。 */
export const E2E_USER = {
  id: 1,
  unique: 'e2e-user',
  name: 'E2E 用户',
  roles: ['admin'],
  roleList: ['admin'],
}

/** 在 context 上拦截全部 `/oa4rust-api/**`。 */
export async function mockBackend(context: BrowserContext): Promise<void> {
  await context.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    if (path.endsWith('/authentication/who')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: E2E_USER }),
      })
    }
    // 列表类端点返回数组（真实后端如此）；返回 {} 会让视图的 .filter 抛 TypeError,
    // 那是 mock 形状问题，不是产品缺陷。
    const data = /\/list|\/all\b|\/records?\b/i.test(path) ? [] : {}
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ type: 'success', data }),
    })
  })
}

/** mocked 后端 + UI 登录（token 落 localStorage，同 context 的新页共享）。 */
export async function loginAsAdmin(page: Page): Promise<void> {
  await mockBackend(page.context())
  await page.goto('login')
  await page.getByPlaceholder('请输入用户名').fill('e2e-user')
  await page.getByPlaceholder('请输入密码').fill('e2e-pass')
  await page.getByRole('button', { name: '登 录' }).click()
  await expect(page).toHaveURL(/\/workbench\//)
}
