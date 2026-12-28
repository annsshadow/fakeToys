// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from '@playwright/test'

/**
 * C17 浏览器级关键路径 E2E。
 *
 * 本地没有运行 H5 dev server / 数据库，不能真实跑；执行时需满足：
 *  1. laiyipao/miniapp dev:h5 已启动，且 BASE_URL 指向该 H5；
 *  2. laiyipao/server 已启动并可用账号登录（账号口令由部署环境注入）。
 * 本文件只提供可复现脚本，本地未真实跑过，不把 skip 说成通过。
 */
test('登录 → 关卡 → 战斗 → 结算 → 终局 → 邮件领取', async ({ page }) => {
  await page.goto('/')
  await page.locator("input[placeholder='用户名']").fill(process.env.LYP_E2E_USERNAME ?? '')
  await page.locator("input[placeholder='口令']").fill(process.env.LYP_E2E_PASSWORD ?? '')
  await page.getByText('登录', { exact: true }).click()

  await page.locator('.action-card').first().click()
  await page.getByText('开始战斗', { exact: false }).first().click()
  await expect(page.locator('body')).toContainText('防线')
  await expect(page.getByText('返回关卡', { exact: true })).toBeVisible({ timeout: 120_000 })
  await page.getByText('返回关卡', { exact: true }).click()

  await page.goto('/#/subPackages/extra/pages/endgame/endgame')
  await page.getByText('打开邮件', { exact: true }).click()
  await expect(page).toHaveURL(/\/pages\/mail\/mail/)

  const claim = page.getByRole('button', { name: '领取' }).first()
  if (await claim.count()) {
    await claim.click()
    await expect(page.getByText('已领取', { exact: true }).first()).toBeVisible()
  }
})
