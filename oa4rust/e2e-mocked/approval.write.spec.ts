// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 审批通过/驳回的 mocked 契约用例（t512）。
 *
 * ⚠️ mocked 契约用例：后端由 page.route 拦截，不证明真实后端集成
 * （那由 Rust 测试与 live e2e 负责）。
 *
 * 端点（domainFacades.ts:104-115）与选择器（ApprovalTaskDetail.vue）：
 *  - GET  /processplatform/service/processing/task/{id}       详情（basic 对象）
 *  - GET  ${SURFACE}/attachment/list/work/{workId}            附件
 *  - GET  ${SURFACE}/worklog/list/workorworkcompleted/{id}    流转日志
 *  - POST /task/{id}/complete                                通过
 *  - POST /task/{id}/reject                                  驳回
 */

import { expect, test, type Page } from '@playwright/test'

type Mode = 'approve-ok' | 'reject-ok' | 'approve-fail'

type Seen = { approve: unknown[]; reject: unknown[] }

async function bootAndLogin(page: Page): Promise<void> {
  await page.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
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
  await page.goto('login')
  await page.getByPlaceholder('请输入用户名').fill('e2e-user')
  await page.getByPlaceholder('请输入密码').fill('e2e-pass')
  await page.getByRole('button', { name: '登 录' }).click()
  await expect(page).toHaveURL(/\/workbench\//)
}

async function mockApproval(page: Page, mode: Mode, seen: Seen): Promise<void> {
  await page.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    const method = route.request().method()
    if (path.endsWith('/authentication/who')) {
      // page.goto 会整页重载：会话从 who 重建（与登录成功用例同口径）。
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          type: 'success',
          data: { id: 1, unique: 'e2e-user', name: 'E2E 用户', roles: ['admin'] },
        }),
      })
    }
    if (method === 'POST' && path.endsWith('/complete')) {
      seen.approve.push(route.request().postDataJSON())
      if (mode === 'approve-fail') {
        return route.fulfill({
          status: 400,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '意见必填' }),
        })
      }
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: {} }),
      })
    }
    if (method === 'POST' && path.endsWith('/reject')) {
      seen.reject.push(route.request().postDataJSON())
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: {} }),
      })
    }
    if (path.includes('/attachment/list/work/') || path.includes('/worklog/list/workorworkcompleted/')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: [] }),
      })
    }
    if (path.includes('/task/') && method === 'GET') {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          type: 'success',
          data: {
            id: 'task-1',
            work: 'work-1',
            title: '测试审批任务',
            person: 'e2e-user',
            task_status: 'active',
          },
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

async function openDetail(page: Page): Promise<void> {
  await page.goto('approval/detail/task-1')
  await expect(page.getByTestId('approval-task-detail-view')).toBeVisible()
  await expect(page.locator('#approval-opinion')).toBeVisible()
}

for (const mode of ['approve-ok', 'reject-ok', 'approve-fail'] as const) {
  test(`审批动作（${mode}）：载荷含意见、界面反馈与按钮状态一致`, async ({ page }) => {
    const seen: Seen = { approve: [], reject: [] }
    await bootAndLogin(page)
    await mockApproval(page, mode, seen)
    await openDetail(page)

    await page.locator('#approval-opinion').fill('同意，请继续')
    if (mode === 'reject-ok') {
      await page.getByRole('button', { name: '驳回' }).click()
      expect(seen.reject).toHaveLength(1)
      expect(seen.reject[0]).toMatchObject({ opinion: '同意，请继续' })
    } else {
      await page.getByRole('button', { name: '审批通过' }).click()
      expect(seen.approve).toHaveLength(1)
      expect(seen.approve[0]).toMatchObject({ opinion: '同意，请继续' })
    }

    if (mode === 'approve-fail') {
      // 业务失败：错误文案可见（服务端文案优先），按钮恢复可点。
      await expect(page.locator('.error-msg, [role="alert"]').first()).toBeVisible()
      await expect(page.getByRole('button', { name: '审批通过' })).toBeEnabled()
    } else {
      // 成功：写请求只发一次。
      expect(seen.approve.length + seen.reject.length).toBe(1)
    }
  })
}
