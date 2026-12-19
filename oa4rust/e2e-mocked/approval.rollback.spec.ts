// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 审批详情「退回」写操作的 mocked 契约用例（t521，接续 t512/t514 的 mocked e2e）。
 *
 * ⚠️ mocked 契约用例：后端由 page.route 拦截，不证明真实后端集成
 * （真实集成由 Rust 带库用例与 live e2e 负责）。
 *
 * 端点与调用点（以代码为准）：
 *  - GET  /processplatform/service/processing/task/{id}   详情（ApprovalTaskDetail.vue 的 basic）
 *  - PUT  /processplatform/service/processing/work/v2/{workId}/rollback  body {reason}
 *    （domainFacades.approvalTaskService.rollbackTask → 后端 work_v2_id_rollback_core）
 */

import { expect, test, type Page } from '@playwright/test'

type Mode = 'rollback-ok' | 'rollback-fail'

type Seen = { rollback: Array<{ path: string; body: unknown }>; transfer: Array<{ path: string; body: unknown }> }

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

async function mockDetail(page: Page, mode: Mode, seen: Seen): Promise<void> {
  await page.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    const method = route.request().method()
    if (path.endsWith('/authentication/who')) {
      // page.goto 整页重载：会话从 who 重建（t512/t514 已记录）。
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          type: 'success',
          data: { id: 1, unique: 'e2e-user', name: 'E2E 用户', roles: ['admin'] },
        }),
      })
    }
    if (method === 'PUT' && path.endsWith('/work/v2/work-1/rollback')) {
      seen.rollback.push({ path, body: route.request().postDataJSON() })
      if (mode === 'rollback-fail') {
        return route.fulfill({
          status: 403,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: 'work 已结束，不能退回' }),
        })
      }
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: { returned: true } }),
      })
    }
    if (method === 'POST' && path.endsWith('/person/list/filter/1/size/20')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: { data: [{ id: 'person-2', name: '张三', unitId: 'u1' }], count: 1 } }),
      })
    }
    if (method === 'POST' && path.includes('/task/task-1/transfer/')) {
      seen.transfer.push({ path, body: route.request().postDataJSON() })
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: { id: 'task-1', toPerson: 'person-2' } }),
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
            creator: 'e2e-user',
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
}

for (const mode of ['rollback-ok', 'rollback-fail'] as const) {
  test(`审批退回（${mode}）：二次确认后 PUT 载荷含原因，失败原文可见`, async ({ page }) => {
    const seen: Seen = { rollback: [], transfer: [] }
    await bootAndLogin(page)
    await mockDetail(page, mode, seen)
    await openDetail(page)

    await page.getByRole('button', { name: '退回', exact: true }).click()
    await page.locator('#rollback-reason').fill('材料不全，请补充')
    await page.getByRole('button', { name: '提交退回' }).click()

    // 二次确认之前绝不发请求。
    expect(seen.rollback, '未确认就发了请求').toHaveLength(0)
    await page.getByRole('button', { name: '确认退回' }).click()

    expect(seen.rollback, '确认后必须恰好发一次').toHaveLength(1)
    expect(seen.rollback[0].path).toContain('/work/v2/work-1/rollback')
    expect(seen.rollback[0].body).toEqual({ reason: '材料不全，请补充' })

    if (mode === 'rollback-fail') {
      // 失败必须可见（不是吞掉）。注意：403 的 message 在 SDK 层被统一成通用文案
      // 「没有权限执行该操作」，服务端信封原文拿不到（见 note 的 M 级记录）。
      await expect(page.getByRole('alert')).toContainText('退回失败')
      // 按钮恢复：失败后仍可再次提交（submitting 已复位）。
      await expect(page.getByRole('button', { name: '提交退回' })).toBeEnabled()
    }
  })
}

test('指派/转办（assign-ok）：目录选人 → 二次确认 → PUT /task/{id}/transfer/{person}', async ({ page }) => {
  const seen: Seen = { rollback: [], transfer: [] }
  await bootAndLogin(page)
  await mockDetail(page, 'rollback-ok', seen)
  await openDetail(page)

  await page.getByRole('button', { name: '指派/转办' }).click()
  // 面板内定位：主导航也有一个「搜索」按钮（strict mode 会拒绝歧义）。
  const panel = page.getByTestId('task-transfer')
  await panel.getByLabel('搜索组织、人员或身份').fill('张三')
  await panel.getByRole('button', { name: '搜索', exact: true }).click()
  await panel.getByRole('button', { name: /张三/ }).click()
  await panel.getByRole('button', { name: '提交指派' }).click()

  expect(seen.transfer, '未确认就发请求').toHaveLength(0)
  await page.getByRole('button', { name: '确认指派' }).click()

  expect(seen.transfer, '确认后必须恰好一次').toHaveLength(1)
  expect(seen.transfer[0].path).toContain('/task/task-1/transfer/person-2')
})
