// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { expect, test } from '@playwright/test'
import { assertNo404OrServerErrors, auditApiResponses, expectSuccessfulWrite, login, uniqueFlag } from './support/live'

test('starts, renders, and returns a workflow through visible web controls', async ({ page }) => {
  const audit = auditApiResponses(page)
  const title = `S3 运行闭环 ${uniqueFlag('work')}`

  test.skip(true, '当前桌面端无工作流运行页（/app/process 已裁撤；审批由 /approval/* 承载，选择器不兼容）')
  await login(page)
  await page.goto('/app/process')
  await expect(page.getByRole('heading', { name: '工作流待办' })).toBeVisible()

  // 通过可见 web 控件从零发起流程：选流程（seed-approval-flow）→ 填标题 →
  // Xform 填报（申请原因）→ 提交 → 我发起的可见 → 发起人办理 begin 任务审批通过。
  const processName = process.env.E2E_PROCESS_NAME ?? 'seed-approval-flow'
  await page.getByRole('button', { name: /发起流程/ }).click()
  await page.locator('#start-flow').selectOption({ label: processName })
  await page.locator('#start-title').fill(title)
  await page.getByLabel(/申请原因/).fill('S3 GUI E2E round-trip')
  const startResponse = audit.waitForWrite((response) =>
    /\/service\/processing\/work$/.test(new URL(response.url()).pathname),
  )
  await page.getByRole('button', { name: '发起', exact: true }).click()
  await expectSuccessfulWrite(await startResponse)

  // 新侧栏也含"我发起的"nav-item；tab 状态断言限定主内容区，避免 strict mode 歧义。
  await expect(page.locator('#main-content').getByRole('button', { name: '我发起的', exact: true })).toHaveClass(/active/)
  // 三个页签列表用 v-show 常驻 DOM，同一标题在三个列表各出现一次；必须限定当前页签列表。
  const startedItem = page.getByTestId('work-started-list').locator('.item-title', { hasText: title })
  await expect(startedItem).toBeVisible()
  await startedItem.click()
  await expect(page.getByLabel(/申请原因/)).toHaveValue('S3 GUI E2E round-trip')

  const completeResponse = audit.waitForWrite((response) =>
    /\/api\/task\/[^/]+\/complete$/.test(new URL(response.url()).pathname),
  )
  await page.getByLabel(/处理意见/).fill('S3 GUI E2E approved')
  await page.getByRole('button', { name: /审批通过/ }).click()
  await expectSuccessfulWrite(await completeResponse)
  // 审批完成后工作收尾为 completed，待办中不再出现
  await page.locator('#main-content').getByRole('button', { name: '待我处理' }).click()
  await expect(page.getByTestId('work-pending-list').locator('.item-title', { hasText: title })).toHaveCount(0)
  await assertNo404OrServerErrors(audit)
})
