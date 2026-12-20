// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * AppShell 移动端抽屉键盘可用性（t772）。
 *
 * 320px 视口下只用键盘走一遍：
 *   Enter 打开抽屉 → aria-expanded 同步、焦点进入侧栏、侧栏可见；
 *   Shift+Tab 从第一项回绕到最后一项（焦点不逃出抽屉）；
 *   Escape 关闭 → 焦点回到顶栏开关、侧栏移出视口并恢复 inert。
 *
 * 运行：pnpm exec playwright test --config=playwright.mocked.config.ts shell-drawer-keyboard
 */

import { expect, test, type Page } from '@playwright/test'

import { loginAsAdmin } from './support/session'

// 与 packages/ui/src/components/focusTrap.ts 的 FOCUSABLE 保持一致
const FOCUSABLE = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(',')

function sidebarRight(page: Page): Promise<number> {
  return page.locator('#shell-sidebar').evaluate((el) => el.getBoundingClientRect().right)
}

test.describe('AppShell 移动端抽屉键盘', () => {
  test('320px：Enter 打开抽屉、Tab 受限、Escape 关闭并归还焦点', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 })
    await loginAsAdmin(page)

    const shell = page.locator('.app-shell')
    const toggle = page.getByRole('button', { name: '展开或收起侧边栏' })
    const sidebar = page.locator('#shell-sidebar')
    const sidebarHasInert = (): Promise<boolean> => sidebar.evaluate((el) => el.hasAttribute('inert'))

    await expect(shell).toHaveClass(/mobile/)
    await expect(toggle).toHaveAttribute('aria-expanded', 'false')
    await expect(toggle).toHaveAttribute('aria-controls', 'shell-sidebar')
    expect(await sidebarRight(page), '关闭的抽屉应在视口外').toBeLessThanOrEqual(0)
    expect(await sidebarHasInert(), '关闭的抽屉应 inert').toBe(true)

    await toggle.focus()
    await page.keyboard.press('Enter')

    await expect(shell).toHaveClass(/drawer-open/)
    await expect(toggle).toHaveAttribute('aria-expanded', 'true')
    expect(await sidebarHasInert(), '打开的抽屉不应 inert').toBe(false)
    expect(
      await page.evaluate(() => document.activeElement?.closest('.sidebar') !== null),
      '打开后焦点应进入抽屉',
    ).toBe(true)

    // Shift+Tab：从第一项回绕到最后一项，焦点不逃出抽屉
    await page.keyboard.press('Shift+Tab')
    expect(
      await sidebar.evaluate((el, sel) => {
        const items = Array.from(el.querySelectorAll(sel))
        return items.length > 0 && document.activeElement === items[items.length - 1]
      }, FOCUSABLE),
      'Shift+Tab 从第一项应回绕到最后一项',
    ).toBe(true)

    await page.keyboard.press('Escape')

    await expect(shell).not.toHaveClass(/drawer-open/)
    await expect(toggle).toHaveAttribute('aria-expanded', 'false')
    expect(await sidebarHasInert(), '关闭后抽屉应恢复 inert').toBe(true)
    expect(
      await page.evaluate(() => document.activeElement?.classList.contains('collapse-btn')),
      'Escape 关闭后焦点应回到顶栏开关',
    ).toBe(true)
    expect(await sidebarRight(page), '关闭后抽屉应移出视口').toBeLessThanOrEqual(0)
  })
})
