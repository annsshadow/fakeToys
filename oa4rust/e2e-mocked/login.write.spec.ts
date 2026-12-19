// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 登录写操作的 mocked 契约用例（t507）。
 *
 * ⚠️ 这些是 **mocked 契约用例**：后端由 page.route 拦截，不证明真实后端集成
 * （那由 Rust 测试与 live e2e 负责）。覆盖：请求载荷、业务失败(4xx)、409、超时/网络错误、
 * loading 解除与「一次点击只发一次请求」。
 */

import { expect, test, type Page } from '@playwright/test'

type Mode = 'business-error' | 'conflict' | 'timeout'

type Seen = { loginPayloads: unknown[] }

async function mockApi(page: Page, mode: Mode, seen: Seen): Promise<void> {
  await page.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    if (path.endsWith('/authentication/login')) {
      seen.loginPayloads.push(route.request().postDataJSON())
      if (mode === 'business-error') {
        return route.fulfill({
          status: 400,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '用户名或密码错误' }),
        })
      }
      if (mode === 'conflict') {
        return route.fulfill({
          status: 409,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '会话冲突，请重新登录' }),
        })
      }
      return route.abort('timedout')
    }
    if (path.endsWith('/authentication/who')) {
      return route.fulfill({
        status: 401,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'error', message: '未登录' }),
      })
    }
    // 其余启动期请求：宽松成功，避免无关接口阻塞登录页渲染。
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ type: 'success', data: {} }),
    })
  })
}

async function fillAndSubmit(page: Page): Promise<void> {
  await page.getByPlaceholder('请输入用户名').fill('e2e-user')
  await page.getByPlaceholder('请输入密码').fill('e2e-pass')
  await page.getByRole('button', { name: '登 录' }).click()
}

for (const mode of ['business-error', 'conflict', 'timeout'] as const) {
  test(`登录失败（${mode}）：载荷正确、错误可见、loading 解除、只发一次请求`, async ({ page }) => {
    const seen: Seen = { loginPayloads: [] }
    await mockApi(page, mode, seen)
    await page.goto('login')
    await fillAndSubmit(page)

    // 界面反馈：错误可见且仍在登录页。
    await expect(page.locator('.error-msg, [role="alert"]').first()).toBeVisible()
    await expect(page).toHaveURL(/\/login/)

    // 请求载荷：只在第一次提交时断言。
    expect(seen.loginPayloads).toHaveLength(1)
    expect(seen.loginPayloads[0]).toMatchObject({
      credential: 'e2e-user',
      password: 'e2e-pass',
    })

    // loading 解除：按钮恢复可点，且再点一次会发第二个请求（不是永久 disabled）。
    const button = page.getByRole('button', { name: '登 录' })
    await expect(button).toBeEnabled()
    await button.click()
    await expect.poll(() => seen.loginPayloads.length).toBe(2)
  })
}

test('登录成功：who 返回用户 → 跳转工作台并渲染 AppShell', async ({ page }) => {
  const seen: Seen = { loginPayloads: [] }
  await page.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    if (path.endsWith('/authentication/login')) {
      seen.loginPayloads.push(route.request().postDataJSON())
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: null }),
      })
    }
    if (path.endsWith('/authentication/who')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          type: 'success',
          data: { id: 1, unique: 'e2e-user', name: 'E2E 用户', roles: ['admin'] },
        }),
      })
    }
    // AppShell / 工作台启动依赖的其余端点：宽松成功（本用例只证“能进工作台”）。
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ type: 'success', data: {} }),
    })
  })

  await page.goto('login')
  await fillAndSubmit(page)
  await expect(page).toHaveURL(/\/workbench\//)
  await expect(page.getByTestId('workbench-today-view')).toBeVisible()
})

type PwdSeen = { passwordPayloads: unknown[] }

async function mockPersonalApi(
  page: Page,
  mode: 'success' | 'business-error',
  seen: PwdSeen,
): Promise<void> {
  await page.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    if (path.endsWith('/person/password')) {
      seen.passwordPayloads.push(route.request().postDataJSON())
      if (mode === 'business-error') {
        return route.fulfill({
          status: 400,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '旧密码错误' }),
        })
      }
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: {} }),
      })
    }
    if (path.endsWith('/authentication/who')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          type: 'success',
          data: { id: 1, unique: 'e2e-user', name: 'E2E 用户', roles: ['admin'] },
        }),
      })
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ type: 'success', data: {} }),
    })
  })
}

async function openPasswordForm(page: Page): Promise<void> {
  // 先走一次 mocked 登录，保证会话已初始化（直接 goto 会被 requiresAuth 守卫重定向）。
  await page.goto('login')
  await fillAndSubmit(page)
  await expect(page).toHaveURL(/\/workbench\//)
  // Personal.vue 没有「安全设置」导航：密码表单就在 data-testid="personal-password"
  // 区块里（#oldPwd/#newPwd/#confirmPwd，Personal.vue:54-75），直接进页面即可。
  await page.goto('personal')
  await expect(page.locator('#oldPwd')).toBeVisible()
}

for (const mode of ['success', 'business-error'] as const) {
  test(`改密（${mode}）：载荷正确、成功清空/失败保留并显示服务端文案`, async ({ page }) => {
    const seen: PwdSeen = { passwordPayloads: [] }
    await mockPersonalApi(page, mode, seen)
    await openPasswordForm(page)

    await page.locator('#oldPwd').fill('old-pass-1')
    await page.locator('#newPwd').fill('new-pass-1')
    await page.locator('#confirmPwd').fill('new-pass-1')
    await page.getByRole('button', { name: '保存修改' }).click()

    expect(seen.passwordPayloads).toHaveLength(1)
    expect(seen.passwordPayloads[0]).toMatchObject({
      oldPassword: 'old-pass-1',
      newPassword: 'new-pass-1',
    })
    if (mode === 'success') {
      await expect(page.locator('#oldPwd')).toHaveValue('')
    } else {
      await expect(page.locator('.error-msg')).toContainText('旧密码错误')
      await expect(page.locator('#oldPwd')).toHaveValue('old-pass-1')
    }
    await expect(page.getByRole('button', { name: '保存修改' })).toBeEnabled()
  })
}
