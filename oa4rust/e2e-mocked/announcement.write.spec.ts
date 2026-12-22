// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 公告管理写操作的 mocked 契约用例（t514）。
 *
 * ⚠️ mocked 契约用例：后端由 page.route 拦截，不证明真实后端集成
 * （那由 Rust 测试与 live e2e 负责）。
 *
 * 端点（AnnouncementAdmin.vue:133/152/174/210）：
 *  - GET  /ai/assemble/control/ann/list
 *  - POST /ai/assemble/control/ann/create  body {title, content}
 *  - POST /ai/assemble/control/ann/update  body {id, title, content}
 *  - POST /ai/assemble/control/ann/delete/{id}
 */

import { expect, test, type Page } from '@playwright/test'

type Mode = 'create-ok' | 'create-fail'

type Seen = { create: unknown[] }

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

async function mockAnnouncement(page: Page, mode: Mode, seen: Seen): Promise<void> {
  await page.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    const method = route.request().method()
    if (path.endsWith('/authentication/who')) {
      // page.goto 整页重载：会话从 who 重建（t512 已证明必需）。
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          type: 'success',
          data: { id: 1, unique: 'e2e-user', name: 'E2E 用户', roles: ['admin'], roleList: ['admin'] },
        }),
      })
    }
    if (method === 'POST' && path.endsWith('/ai/assemble/control/ann/create')) {
      seen.create.push(route.request().postDataJSON())
      if (mode === 'create-fail') {
        return route.fulfill({
          status: 400,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '标题已存在' }),
        })
      }
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: {} }),
      })
    }
    if (path.endsWith('/ai/assemble/control/ann/list')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: [] }),
      })
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ type: 'success', data: {} }),
    })
  })
}

for (const mode of ['create-ok', 'create-fail'] as const) {
  test(`公告发布（${mode}）：载荷正确、反馈与按钮状态一致、不重复提交`, async ({ page }) => {
    const seen: Seen = { create: [] }
    await bootAndLogin(page)
    await mockAnnouncement(page, mode, seen)
    await page.goto('admin/announcements')
    await expect(page.locator('#ann-title')).toBeVisible()

    await page.locator('#ann-title').fill('E2E 公告')
    await page.locator('#ann-content').fill('E2E 正文')
    await page.getByRole('button', { name: '发布公告' }).click()

    expect(seen.create).toHaveLength(1)
    expect(seen.create[0]).toMatchObject({ title: 'E2E 公告', content: 'E2E 正文' })

    if (mode === 'create-fail') {
      await expect(page.locator('#ann-form-error')).toBeVisible()
    }
    // loading 解除：按钮恢复可点（文案回到「发布公告」）。
    await expect(page.getByRole('button', { name: '发布公告' })).toBeEnabled()
  })
}

// ── 第二批（t544）：公告编辑 / 删除 ────────────────────────────────────────
// 端点（AnnouncementAdmin.vue）：POST /ai/assemble/control/ann/update {id,title,content}（:210，
// saving 守卫 :208-217）、POST /ai/assemble/control/ann/delete/{id}（:174，deleting 守卫）。

type RowMode = 'edit-ok' | 'edit-fail' | 'delete-ok' | 'delete-fail'
type RowSeen = { update: unknown[]; delete: string[] }

async function mockRowActions(page: Page, mode: RowMode, seen: RowSeen): Promise<void> {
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
    if (method === 'GET' && path.endsWith('/ai/assemble/control/ann/list')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          type: 'success',
          data: [{ id: 'ann-1', title: 'E2E 公告', content: '原文' }],
        }),
      })
    }
    if (method === 'POST' && path.endsWith('/ai/assemble/control/ann/update')) {
      seen.update.push(route.request().postDataJSON())
      await new Promise((r) => setTimeout(r, 300))
      if (mode === 'edit-fail') {
        return route.fulfill({
          status: 400,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '标题重复' }),
        })
      }
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: {} }),
      })
    }
    if (method === 'POST' && path.includes('/ai/assemble/control/ann/delete/')) {
      seen.delete.push(path)
      await new Promise((r) => setTimeout(r, 300))
      if (mode === 'delete-fail') {
        return route.fulfill({
          status: 400,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '公告不存在' }),
        })
      }
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: {} }),
      })
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ type: 'success', data: {} }),
    })
  })
}

for (const mode of ['edit-ok', 'edit-fail'] as const) {
  test(`公告编辑（${mode}）：载荷正确、在途禁用、失败原文可见`, async ({ page }) => {
    const seen: RowSeen = { update: [], delete: [] }
    await bootAndLogin(page)
    await mockRowActions(page, mode, seen)
    await page.goto('admin/announcements')
    await page.getByTestId('announcement-row').first().getByRole('button', { name: '编辑' }).click()
    await expect(page.getByTestId('announcement-edit')).toBeVisible()

    await page.locator('#ann-edit-title').fill('E2E 公告 改')
    const save = page.locator('.announcement-edit button[type="submit"]')
    await save.click()

    await expect(save, '写请求在途时按钮必须禁用').toBeDisabled()
    await expect.poll(() => seen.update.length, { timeout: 5000 }).toBe(1)
    expect(seen.update[0]).toMatchObject({ id: 'ann-1', title: 'E2E 公告 改' })

    if (mode === 'edit-fail') {
      await expect(page.getByTestId('announcement-edit-error')).toContainText('标题重复')
      await expect(save, '失败后按钮必须恢复').toBeEnabled()
    } else {
      // 成功：面板关闭（cancelEdit）并提示「公告已更新」。
      await expect(page.getByTestId('announcement-edit')).toHaveCount(0)
      await expect(page.locator('.oa4-toast[role="status"]').first()).toContainText('公告已更新')
    }
  })
}

for (const mode of ['delete-ok', 'delete-fail'] as const) {
  test(`公告删除（${mode}）：确认前零请求、载荷正确、在途禁用、失败原文可见`, async ({ page }) => {
    const seen: RowSeen = { update: [], delete: [] }
    await bootAndLogin(page)
    await mockRowActions(page, mode, seen)
    await page.goto('admin/announcements')
    await page.getByTestId('announcement-row').first().getByRole('button', { name: '删除' }).click()
    await expect(page.getByTestId('announcement-confirm')).toBeVisible()
    expect(seen.delete, '确认前不得发请求').toHaveLength(0)

    const confirm = page.getByRole('button', { name: '确认删除' })
    await confirm.click()

    await expect(confirm, '写请求在途时按钮必须禁用').toBeDisabled()
    await expect.poll(() => seen.delete.length, { timeout: 5000 }).toBe(1)
    expect(seen.delete[0]).toContain('/ai/assemble/control/ann/delete/ann-1')

    if (mode === 'delete-fail') {
      await expect(page.getByTestId('announcement-write-error')).toContainText('公告不存在')
    }
  })
}
