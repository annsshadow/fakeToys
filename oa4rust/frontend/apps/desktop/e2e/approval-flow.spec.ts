// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { expect, test, type Page } from '@playwright/test'

// 全程不连真库、不使用真实账号：/oa4rust-api 的每个请求都由本文件的 route 拦截并返回假数据。
// 断言只用可见文本与 role，不读取源码字符串。

const USER = { unique: 'e2e-user', name: 'E2E 用户', roleList: ['employee'] }
const TODO_TASK = {
  id: 'task-1',
  title: '差旅报销审批',
  processName: '费用报销',
  applicationName: '财务',
  taskStatus: 'active',
  createTime: '2026-12-21 09:00:00',
}
const TASK_DETAIL = {
  title: '差旅报销审批',
  activity: 'manager_approve',
  person: '张三',
  task_status: 'active',
  work: 'work-1',
  start_time: '2026-12-21 09:00:00',
  due_time: '',
  formData: { amount: '1200', reason: '出差' },
}
const FLOW_LOG = [
  { action: '提交申请', person: '王五', createTime: '2026-12-21 08:30:00', content: '提交' },
  { action: '部门经理审批', person: '张三', createTime: '2026-12-21 09:10:00', content: '同意' },
]

/** 用最小假后端替代真实服务：who 按登录状态返回 401/用户，业务端点回固定夹具。 */
async function mockBackend(page: Page): Promise<void> {
  let loggedIn = false
  await page.route('**/oa4rust-api/**', async (route) => {
    const url = new URL(route.request().url())
    const path = url.pathname.replace(/^\/oa4rust-api/, '')
    const method = route.request().method()
    const json = (body: unknown) =>
      route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(body) })

    if (path === '/authentication/who') {
      if (!loggedIn) {
        return route.fulfill({
          status: 401,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '未登录' }),
        })
      }
      // api 客户端把响应体原样当作 ApiResponse：session 读 resp.data 作为用户对象。
      return json({ type: 'success', data: USER })
    }
    if (path === '/authentication/login' && method === 'POST') {
      loggedIn = true
      return json({ type: 'success' })
    }
    if (path === '/processplatform/assemble/surface/task/list/my/paging/1/size/20') {
      return json({ type: 'success', data: { data: [TODO_TASK] } })
    }
    if (path === '/processplatform/service/processing/task/task-1') {
      return json({ type: 'success', data: { data: TASK_DETAIL } })
    }
    if (path === '/processplatform/assemble/surface/worklog/list/workorworkcompleted/work-1') {
      return json({ type: 'success', data: { data: FLOW_LOG } })
    }
    // 其余端点（工作台计数、附件、消息等）统一回空成功信封，保证背景请求不红。
    return json({ type: 'success', data: { data: [], total: 0, count: 0 } })
  })
}

test('登录 → 待我审批 → 审批详情 → 流转节点', async ({ page }) => {
  await mockBackend(page)

  await page.goto('login')
  await page.getByPlaceholder('请输入用户名').fill('e2e-user')
  await page.getByPlaceholder('请输入密码').fill('e2e-password')
  await page.getByRole('button', { name: '登 录' }).click()

  // 登录后落在工作台，侧栏导航可见。
  await expect(page).toHaveURL(/\/workbench\/today$/)
  const nav = page.getByRole('navigation', { name: '主导航' })
  await nav.getByRole('button', { name: '待我审批' }).click()

  // 待办列表来自假后端，标题可见。
  await expect(page).toHaveURL(/\/approval\/todo$/)
  await expect(page.getByRole('heading', { name: '待我审批' })).toBeVisible()
  await page.getByRole('link', { name: '差旅报销审批' }).click()

  // 审批详情：基本信息 + 流转记录（流程节点）。
  await expect(page).toHaveURL(/\/approval\/detail\/task-1$/)
  await expect(page.getByRole('heading', { name: '审批任务详情' })).toBeVisible()
  await expect(page.getByTestId('task-status')).toContainText('进行中')
  await expect(page.getByRole('heading', { name: '流转记录' })).toBeVisible()

  const flowRows = page.getByTestId('flow-log-row')
  await expect(flowRows).toHaveCount(2)
  await expect(flowRows.first()).toContainText('提交申请')
  await expect(flowRows.first()).toContainText('办理人：王五')
  await expect(flowRows.nth(1)).toContainText('部门经理审批')
  await expect(flowRows.nth(1)).toContainText('意见：同意')
})
