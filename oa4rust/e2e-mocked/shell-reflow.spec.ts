// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * AppShell 响应式布局几何（t768）：补 R469 保留的 CSS 源码断言 ③④⑤。
 *
 * jsdom 没有布局引擎，几何只能在真浏览器里断言，所以挂 e2e-mocked 轨
 * （纯前端 + page.route，不需要真实后端）：
 *   - 320px：移动端 sidebar 初始被 transform 移出屏幕；点顶栏折叠按钮后
 *     抽屉可见，且 main-area / topbar / content 的 margin-left 为 0。
 *   - 1280px：sidebar 常驻；折叠切换让 sidebar 宽度与 main-area 的
 *     margin-left 一起变小，再切回恢复。
 *
 * 注：模板里 aria-label「切换侧边栏」的 .logo 在抽屉内部，抽屉关闭时它
 * 本身在屏幕外、用户点不到；用户实际可达的开关是顶栏的 .collapse-btn
 * （aria-label「展开或收起侧边栏」），本 spec 点的是后者。
 *
 * 运行：pnpm exec playwright test --config=playwright.mocked.config.ts shell-reflow
 */

import { expect, test, type Page } from '@playwright/test'

import { loginAsAdmin } from './support/session'

function sidebarWidth(page: Page): Promise<number> {
  return page.locator('.sidebar').evaluate((el) => el.getBoundingClientRect().width)
}

function sidebarLeft(page: Page): Promise<number> {
  return page.locator('.sidebar').evaluate((el) => el.getBoundingClientRect().left)
}

function sidebarRight(page: Page): Promise<number> {
  return page.locator('.sidebar').evaluate((el) => el.getBoundingClientRect().right)
}

function marginLeft(page: Page, selector: string): Promise<string> {
  return page
    .locator(selector)
    .first()
    .evaluate((el) => getComputedStyle(el).marginLeft)
}

test.describe('AppShell 响应式几何', () => {
  test('320px：侧栏初始隐藏，切换后可见，主区不左移', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 })
    await loginAsAdmin(page)

    const shell = page.locator('.app-shell')
    const toggle = page.getByRole('button', { name: '展开或收起侧边栏' })

    // 初始：移动端模式、抽屉关闭，sidebar 被 translateX(-100%) 移出屏幕左侧。
    await expect(shell).toHaveClass(/mobile/)
    await expect(shell).not.toHaveClass(/drawer-open/)
    // translateX(-100%)：整块在视口左侧之外（right 恰好为 0）。只看 left<=0 不够，
    // 因为 left:0 且没有 transform 时也满足，所以断言 right。
    expect(await sidebarRight(page)).toBeLessThanOrEqual(0)

    // 移动端主区域不能被桌面侧栏宽度顶开。
    expect(await marginLeft(page, '.main-area')).toBe('0px')
    expect(await marginLeft(page, '.topbar')).toBe('0px')
    expect(await marginLeft(page, '.content')).toBe('0px')

    // 点顶栏折叠按钮 → 抽屉打开，sidebar 进入视口。
    await toggle.click()
    await expect(shell).toHaveClass(/drawer-open/)
    await expect.poll(() => sidebarLeft(page)).toBeGreaterThanOrEqual(0)
    expect(await sidebarWidth(page)).toBeGreaterThan(200)

    // 再点一次 → 收起，回到初始状态。
    await toggle.click()
    await expect(shell).not.toHaveClass(/drawer-open/)
    await expect.poll(() => sidebarRight(page)).toBeLessThanOrEqual(0)
  })

  test('1280px：侧栏常驻，collapsed 切换有效', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 })
    await loginAsAdmin(page)

    const shell = page.locator('.app-shell')
    const toggle = page.getByRole('button', { name: '展开或收起侧边栏' })

    await expect(shell).not.toHaveClass(/mobile/)
    const expandedWidth = await sidebarWidth(page)
    expect(expandedWidth).toBeGreaterThan(200)
    const expandedMargin = Number.parseFloat(await marginLeft(page, '.main-area'))
    expect(expandedMargin).toBeGreaterThan(200)

    // 折叠：宽度与主区 margin-left 一起缩小（有过渡，轮询到稳定值）。
    await toggle.click()
    await expect(shell).toHaveClass(/collapsed/)
    await expect.poll(() => sidebarWidth(page)).toBeLessThan(expandedWidth)
    await expect
      .poll(async () => Number.parseFloat(await marginLeft(page, '.main-area')))
      .toBeLessThan(expandedMargin)

    // 展开：恢复。
    await toggle.click()
    await expect(shell).not.toHaveClass(/collapsed/)
    await expect.poll(() => sidebarWidth(page)).toBe(expandedWidth)
    await expect
      .poll(async () => Number.parseFloat(await marginLeft(page, '.main-area')))
      .toBe(expandedMargin)
  })
})
