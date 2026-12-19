// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 内容中心「新建文档」写操作的 mocked 契约用例（t530）。
 *
 * ⚠️ mocked 契约用例：后端由 page.route 拦截，不证明真实后端集成。
 *
 * 取证（ContentDocumentsView.vue / domainFacades.ts）：
 *  - 首屏：GET /document/list/mine（:291，`data` 数组 + 信封 count）、
 *    GET /cms/core/entity/column/list（:285，栏目下拉）。
 *  - 写：POST /document（:301，body {title, categoryId, content}），由
 *    requestCreate（:163-167）→ ConfirmDialog「确认执行」→ confirmWrite（:210-267）发出；
 *    成功写 writeNotice「文档已新建…」，失败写 writeError（服务端原文）。
 */

import { expect, test, type Page } from '@playwright/test'

type Mode = 'create-ok' | 'create-fail'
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

async function mockContent(page: Page, mode: Mode, seen: Seen): Promise<void> {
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
    if (method === 'GET' && path.endsWith('/document/list/mine')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: [], count: 0 }),
      })
    }
    if (method === 'GET' && path.endsWith('/cms/core/entity/column/list')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: [{ id: 'col-1', name: '新闻栏目' }] }),
      })
    }
    if (method === 'POST' && path.endsWith('/document')) {
      seen.writes.push({ method, path, body: route.request().postDataJSON() })
      // 300ms 延迟：让「在途 → 按钮禁用」窗口可观测。
      await new Promise((r) => setTimeout(r, 300))
      if (mode === 'create-fail') {
        return route.fulfill({
          status: 400,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '标题重复' }),
        })
      }
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: { id: 'doc-new' } }),
      })
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ type: 'success', data: [] }),
    })
  })
}

for (const mode of ['create-ok', 'create-fail'] as const) {
  test(`内容中心新建文档（${mode}）：载荷正确、反馈一致、在途禁用`, async ({ page }) => {
    const seen: Seen = { writes: [] }
    await bootAndLogin(page)
    await mockContent(page, mode, seen)
    await page.goto('content/documents')

    await expect(page.getByTestId('content-documents-view')).toBeVisible()
    await page.getByTestId('content-create-document').click()
    const editor = page.getByTestId('content-document-editor')
    await expect(editor).toBeVisible()

    await editor.getByLabel('文档标题').fill('E2E 文档')
    await editor.getByLabel('所属栏目').selectOption('col-1')
    await editor.getByLabel('文档正文').fill('E2E 正文')
    const save = editor.getByRole('button', { name: '创建文档' })
    await save.click()

    // 二次确认之前绝不发请求。
    expect(seen.writes, '未确认就发了请求').toHaveLength(0)
    await page.getByRole('button', { name: '确认执行' }).click()

    // 在途：编辑器提交按钮与确认框都进入 busy，不得重复提交。
    await expect(save, '写请求在途时按钮必须禁用').toBeDisabled()
    await expect.poll(() => seen.writes.length, { timeout: 5000 }).toBe(1)
    expect(seen.writes[0].method).toBe('POST')
    expect(seen.writes[0].path).toContain('/document')
    expect(seen.writes[0].body).toMatchObject({
      title: 'E2E 文档',
      categoryId: 'col-1',
      content: 'E2E 正文',
    })

    if (mode === 'create-fail') {
      await expect(page.getByTestId('content-write-error')).toContainText('标题重复')
    } else {
      await expect(page.getByTestId('content-write-notice')).toContainText('文档已新建')
    }
    // 结束后按钮恢复。
    await expect(page.getByTestId('content-create-document')).toBeEnabled()
  })
}
