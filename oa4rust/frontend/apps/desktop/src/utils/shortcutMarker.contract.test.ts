// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * R207 wiring contract: AppShell advertises ⌘K on its topbar search box, so
 * the box must carry a stable marker and the desktop entry must install the
 * global shortcut before mounting (same lifecycle as other a11y installers).
 */
import fs from 'node:fs'
import path from 'node:path'
import { describe, expect, test } from 'vitest'

const mainSource = fs.readFileSync(path.resolve(__dirname, '../main.ts'), 'utf-8')

describe('R207 global search shortcut wiring', () => {
  // t843：① 已删，覆盖者 = AppShell.aiShell.behavior.test.ts 的 DOM 断言
  // （挂载后 [data-oa-global-search] 存在且可聚焦）。
  // ② 保留：main.ts 是应用入口、有副作用，不能 import；安装顺序只能靠源码断言。
  test('main.ts installs the global shortcut before mounting the app', () => {
    // t898：容忍空白/引号风格（格式化不应打红这条接线守卫）。
    expect(mainSource).toMatch(
      /import\s*\{\s*installGlobalSearchShortcut\s*\}\s*from\s*['"]\.\/utils\/globalSearchShortcut['"]/,
    )
    const installAt = mainSource.search(/installGlobalSearchShortcut\(\s*\)/)
    const mountAt = mainSource.search(/app\.mount\(\s*['"]#o2-app-root['"]\s*\)/)
    expect(installAt).toBeGreaterThan(-1)
    expect(mountAt).toBeGreaterThan(installAt)
  })
})
