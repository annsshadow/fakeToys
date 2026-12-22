// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 考勤申诉审核的 mocked 契约用例（t525，接续 t521 note 050 的 L 项）。
 *
 * ⚠️ mocked 契约用例：后端由 page.route 拦截，不证明真实后端集成。
 *
 * 取证（AttendanceApp.vue 的 setup 与模板）：
 *  - 首屏 query（:573/:599/:614）：GET /attendance/assemble/control/attendancedetail/filter/list?month&page&size
 *    → 归一成数组 + 顶层 count；POST …/v2/leave/list/1/size/50 → {data:{data:[]}}；
 *    GET /attendance/appeal/list → {data:[]}。
 *  - 「申诉审核」按钮（:67）在 `<EndpointFold>` 的 `#group-appeal` 插槽里；EndpointFold 默认折叠
 *    （`v-show="open"`，open=false），必须先点 `[data-testid="endpoint-fold-toggle"]` 才可见。
 *  - 写操作：PUT /attendance/assemble/control/attendanceappealInfo/audit body {}（attWrite3 分支），
 *    成功 toast「考勤操作已提交」，失败 toast「操作失败: <服务端 message>」。
 */

import { expect, test, type Page } from '@playwright/test'

type Mode = 'audit-ok' | 'audit-fail' | 'check-ok' | 'check-fail'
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

async function mockAttendance(page: Page, mode: Mode, seen: Seen): Promise<void> {
  await page.route('**/oa4rust-api/**', async (route) => {
    const path = new URL(route.request().url()).pathname
    const method = route.request().method()
    if (path.endsWith('/authentication/who')) {
      // page.goto 整页重载：会话从 who 重建（t512/t514 口径）。
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          type: 'success',
          data: { id: 1, unique: 'e2e-user', name: 'E2E 用户', roles: ['admin'], roleList: ['admin'] },
        }),
      })
    }
    if (method === 'GET' && path.endsWith('/attendancedetail/filter/list')) {
      // 真实形状：data 是数组，count 在信封顶层（AttendanceApp.vue:581-594 的归一）。
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: [], count: 0 }),
      })
    }
    if (method === 'POST' && path.endsWith('/v2/leave/list/1/size/50')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: { data: [] } }),
      })
    }
    if (method === 'GET' && path.endsWith('/attendance/appeal/list')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: [] }),
      })
    }
    if (method === 'PUT' && path.endsWith('/attendance/assemble/control/attendanceappealInfo/check')) {
      seen.writes.push({ method, path, body: route.request().postDataJSON() })
      await new Promise((r) => setTimeout(r, 300))
      if (mode === 'check-fail') {
        return route.fulfill({
          status: 400,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '申诉记录不存在' }),
        })
      }
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: {} }),
      })
    }
    if (method === 'PUT' && path.endsWith('/attendance/assemble/control/attendanceappealInfo/audit')) {
      seen.writes.push({ method, path, body: route.request().postDataJSON() })
      // 300ms 延迟：让「在途 → 按钮禁用」的窗口可观测，断言不靠运气。
      await new Promise((r) => setTimeout(r, 300))
      if (mode === 'audit-fail') {
        return route.fulfill({
          status: 400,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '申诉状态不允许审核' }),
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

for (const mode of ['audit-ok', 'audit-fail'] as const) {
  test(`考勤申诉审核（${mode}）：载荷正确、反馈一致、连点不重复提交`, async ({ page }) => {
    const seen: Seen = { writes: [] }
    await bootAndLogin(page)
    await mockAttendance(page, mode, seen)
    await page.goto('attendance')

    // 申诉按钮在默认折叠的 EndpointFold 里：先展开。
    await page.getByTestId('endpoint-fold-toggle').click()
    const audit = page.getByRole('button', { name: '申诉审核' })
    await expect(audit).toBeVisible()
    await audit.click()

    await expect.poll(() => seen.writes.length, { timeout: 5000 }).toBe(1)
    expect(seen.writes[0].method).toBe('PUT')
    expect(seen.writes[0].path).toContain('/attendanceappealInfo/audit')
    expect(seen.writes[0].body).toEqual({})

    if (mode === 'audit-fail') {
      await expect(page.locator('.oa4-toast[role="alert"]').first()).toContainText('操作失败: 申诉状态不允许审核')
    } else {
      await expect(page.locator('.oa4-toast[role="status"]').first()).toContainText('考勤操作已提交')
    }

    // 再次点击：在途时按钮必须禁用，且只多一次请求（不重复提交）。
    const before = seen.writes.length
    await audit.click()
    await expect(audit, '写请求在途时按钮必须禁用（防重复提交）').toBeDisabled()
    await expect.poll(() => seen.writes.length, { timeout: 5000 }).toBe(before + 1)
    await expect(audit, '请求结束后按钮必须恢复可点').toBeEnabled()
  })
}

for (const mode of ['check-ok', 'check-fail'] as const) {
  test(`考勤申诉校验（${mode}）：载荷正确、反馈一致、在途禁用不重复提交`, async ({ page }) => {
    const seen: Seen = { writes: [] }
    await bootAndLogin(page)
    await mockAttendance(page, mode, seen)
    await page.goto('attendance')

    await page.getByTestId('endpoint-fold-toggle').click()
    const check = page.getByRole('button', { name: '申诉校验' })
    await expect(check).toBeVisible()
    await check.click()

    await expect.poll(() => seen.writes.length, { timeout: 5000 }).toBe(1)
    expect(seen.writes[0].method).toBe('PUT')
    expect(seen.writes[0].path).toContain('/attendanceappealInfo/check')
    expect(seen.writes[0].body).toEqual({})

    if (mode === 'check-fail') {
      await expect(page.locator('.oa4-toast[role="alert"]').first()).toContainText('操作失败: 申诉记录不存在')
    } else {
      await expect(page.locator('.oa4-toast[role="status"]').first()).toContainText('考勤操作已提交')
    }

    const before = seen.writes.length
    await check.click()
    await expect(check, '写请求在途时按钮必须禁用（防重复提交）').toBeDisabled()
    await expect.poll(() => seen.writes.length, { timeout: 5000 }).toBe(before + 1)
    await expect(check, '请求结束后按钮必须恢复可点').toBeEnabled()
  })
}
