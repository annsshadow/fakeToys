// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 日历日程创建写操作的 mocked 契约用例（t529）。
 *
 * ⚠️ mocked 契约用例：后端由 page.route 拦截，不证明真实后端集成。
 *
 * 取证（CalendarApp.vue）：
 *  - 首屏：GET /calendar/calendar/list/my（:323-351，信封 data.my_calendars 数组）；
 *    选中日历后：GET /calendar/calendar/{id}（:446）、GET /calendar/event/list/{id}（:494）、
 *    GET /calendar_assemble_control/message/list（:399）、follow/ismanager（:459-460）、
 *    PUT /calendar_assemble_control/event/list/filter（:569）。
 *  - 写：POST /calendar/event/create（:512-518，body {calendarId,title,startTime,endTime,location?}），
 *    成功 toast「事件已创建」、失败 toast「创建事件失败: <服务端 message>」。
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

async function mockCalendar(page: Page, mode: Mode, seen: Seen): Promise<void> {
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
    if (method === 'GET' && path.endsWith('/calendar/calendar/list/my')) {
      // 真实信封：data.my_calendars 才是列表（CalendarApp.vue:332-344）。
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          type: 'success',
          data: { my_calendars: [{ id: 'cal-1', name: '工作日历', color: '#1462be' }] },
        }),
      })
    }
    if (method === 'GET' && path.endsWith('/calendar/calendar/cal-1')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          type: 'success',
          data: { id: 'cal-1', name: '工作日历', calendarType: 'personal', createor: 'e2e-user' },
        }),
      })
    }
    if (method === 'GET' && path.endsWith('/calendar/event/list/cal-1')) {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ type: 'success', data: [] }),
      })
    }
    if (method === 'POST' && path.endsWith('/calendar/event/create')) {
      seen.writes.push({ method, path, body: route.request().postDataJSON() })
      // 300ms 延迟：让「在途 → 按钮禁用」窗口可观测。
      await new Promise((r) => setTimeout(r, 300))
      if (mode === 'create-fail') {
        return route.fulfill({
          status: 400,
          contentType: 'application/json',
          body: JSON.stringify({ type: 'error', message: '日程时间冲突' }),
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
      body: JSON.stringify({ type: 'success', data: [] }),
    })
  })
}

for (const mode of ['create-ok', 'create-fail'] as const) {
  test(`日历新建日程（${mode}）：载荷正确、反馈一致、在途禁用不重复`, async ({ page }) => {
    const seen: Seen = { writes: [] }
    await bootAndLogin(page)
    await mockCalendar(page, mode, seen)
    await page.goto('calendar')

    // 选中「我的日历」里的第一条（列表按钮文字含日历名）。
    await page.getByRole('button', { name: /工作日历/ }).first().click()
    await expect(page.getByTestId('calendar-event-manager')).toBeVisible()

    await page.getByLabel('日程标题').fill('E2E 日程')
    await page.getByLabel('开始时间').fill('2026-12-20T10:00')
    await page.getByLabel('结束时间').fill('2026-12-20T11:00')
    const submit = page.getByRole('button', { name: '新建日程' })
    await submit.click()

    await expect(submit, '写请求在途时按钮必须禁用（防重复提交）').toBeDisabled()
    await expect.poll(() => seen.writes.length, { timeout: 5000 }).toBe(1)
    expect(seen.writes[0].method).toBe('POST')
    expect(seen.writes[0].path).toContain('/calendar/event/create')
    expect(seen.writes[0].body).toMatchObject({
      calendarId: 'cal-1',
      title: 'E2E 日程',
      startTime: '2026-12-20T10:00',
      endTime: '2026-12-20T11:00',
    })

    if (mode === 'create-fail') {
      await expect(page.locator('.oa4-toast[role="alert"]').first()).toContainText(
        '创建事件失败: 日程时间冲突',
      )
    } else {
      await expect(page.locator('.oa4-toast[role="status"]').first()).toContainText('事件已创建')
    }
    // 在途/结束后：按钮必须恢复可点。
    await expect(submit, '请求结束后按钮必须恢复可点').toBeEnabled()
  })
}
