// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 个人中心设置写操作的 mocked 契约用例（t531）。
 *
 * ⚠️ mocked 契约用例：后端由 page.route 拦截，不证明真实后端集成。
 *
 * 取证（Personal.vue）：
 *  - 首屏读：GET /personal/info（:167-180，信封 data 里 name/mobile/email）、
 *    GET /person/signature/list（:148-151）、GET /person/empower/list/currentperson（:398-399）。
 *  - 写：PUT /personal/update（:231，只提交改动字段；成功 notice「资料已保存」并
 *    session.init(true) + invalidate；失败或 200+type:error 写 profileError）；
 *    PUT /person/password（:261，body {oldPassword,newPassword}；onSuccess 里 type:error
 *    走中文化文案并 toast，失败 onError 写 pwdError）。
 */

import { expect, test, type Page } from '@playwright/test'

type Mode = 'profile-ok' | 'profile-fail' | 'password-fail'
type Seen = { writes: Array<{ method: string; path: string; body: unknown }> }

async function bootAndLogin(page: Page): Promise<void> {
  await page.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    if (path.endsWith('/authentication/who')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          type: 'success',
          data: { id: 1, unique: 'e2e-user', name: 'E2E 用户', roles: ['admin'], roleList: ['admin'] },
        }),
      })
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ type: 'success', data: {} }),
    })
  })
  await page.goto('login')
  await page.getByPlaceholder('请输入用户名').fill('e2e-user')
  await page.getByPlaceholder('请输入密码').fill('e2e-pass')
  await page.getByRole('button', { name: '登 录' }).click()
  await expect(page).toHaveURL(/\/workbench\//)
}

async function mockPersonal(page: Page, mode: Mode, seen: Seen): Promise<void> {
  await page.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    const method = route.request().method()
    if (path.endsWith('/authentication/who')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          type: 'success',
          data: { id: 1, unique: 'e2e-user', name: 'E2E 用户', roles: ['admin'], roleList: ['admin'] },
        }),
      })
    }
    if (method === 'GET' && path.endsWith('/personal/info')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: { name: 'E2E 用户', mobile: '', email: '' } }),
      })
    }
    if (method === 'PUT' && path.endsWith('/personal/update')) {
      seen.writes.push({ method, path, body: route.request().postDataJSON() })
      await new Promise((r) => setTimeout(r, 300))
      if (mode === 'profile-fail') {
        return route.fulfill({
          status: 400,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '姓名已存在' }),
        })
      }
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: {} }),
      })
    }
    if (method === 'PUT' && path.endsWith('/person/password')) {
      seen.writes.push({ method, path, body: route.request().postDataJSON() })
      await new Promise((r) => setTimeout(r, 300))
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'error', message: 'password length must be between 6 and 64' }),
      })
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ type: 'success', data: [] }),
    })
  })
}

test('个人资料保存成功：只发改动字段、在途禁用、成功后回列表态', async ({ page }) => {
  const seen: Seen = { writes: [] }
  await bootAndLogin(page)
  await mockPersonal(page, 'profile-ok', seen)
  await page.goto('personal')
  await expect(page.getByTestId('personal-business-view')).toBeVisible()

  await page.getByRole('button', { name: '编辑资料' }).click()
  await page.locator('#profileName').fill('E2E 改名')
  const save = page.locator('.profile-actions button[type="submit"]')
  await save.click()

  await expect(save, '写请求在途时按钮必须禁用').toBeDisabled()
  await expect.poll(() => seen.writes.length, { timeout: 5000 }).toBe(1)
  expect(seen.writes[0].method).toBe('PUT')
  expect(seen.writes[0].path).toContain('/personal/update')
  // 只提交改动字段（未改的 mobile/email 不得出现，否则会覆盖原值）。
  expect(seen.writes[0].body).toEqual({ name: 'E2E 改名' })

  await expect(page.getByText('资料已保存')).toBeVisible()
  await expect(page.getByRole('button', { name: '编辑资料' })).toBeVisible()
})

test('个人资料保存失败：服务端文案可见、表单保留、按钮恢复', async ({ page }) => {
  const seen: Seen = { writes: [] }
  await bootAndLogin(page)
  await mockPersonal(page, 'profile-fail', seen)
  await page.goto('personal')

  await page.getByRole('button', { name: '编辑资料' }).click()
  await page.locator('#profileName').fill('E2E 改名')
  const save = page.locator('.profile-actions button[type="submit"]')
  await save.click()

  await expect.poll(() => seen.writes.length, { timeout: 5000 }).toBe(1)
  await expect(page.locator('[data-oa-field-error]')).toContainText('姓名已存在')
  await expect(save, '失败后按钮必须恢复').toBeEnabled()
  await expect(page.locator('#profileName')).toHaveValue('E2E 改名')
})

test('修改密码业务失败：200+type:error 也要中文化提示且不清空表单', async ({ page }) => {
  const seen: Seen = { writes: [] }
  await bootAndLogin(page)
  await mockPersonal(page, 'password-fail', seen)
  await page.goto('personal')

  await page.locator('#oldPwd').fill('old-pass-1')
  await page.locator('#newPwd').fill('new-pass-1')
  await page.locator('#confirmPwd').fill('new-pass-1')
  const save = page.locator('.pwd-form button[type="submit"]')
  await save.click()

  await expect(save, '写请求在途时按钮必须禁用').toBeDisabled()
  await expect.poll(() => seen.writes.length, { timeout: 5000 }).toBe(1)
  expect(seen.writes[0].path).toContain('/person/password')
  expect(seen.writes[0].body).toEqual({ oldPassword: 'old-pass-1', newPassword: 'new-pass-1' })

  await expect(page.locator('.pwd-form [data-oa-field-error]')).toContainText('新密码长度需为 6-64 位')
  await expect(page.locator('#oldPwd')).toHaveValue('old-pass-1')
  await expect(save).toBeEnabled()
})
