// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * RecycleApp 源码级负向守卫（t794）。
 *
 * 可行为化的断言（业务区块 testid、文案、列表行与按钮、批量操作）已迁到
 * RecycleApp.business.behavior.test.ts 的真挂载用例。这里只保留**无法从 DOM 观测**的负向断言：
 * 页面文本不得出现 API 路径 / 调试入口，已删除的孪生端点函数不得加回。
 */
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

describe('RecycleApp 源码级负向守卫', () => {
  const source = readFileSync(fileURLToPath(new URL('./RecycleApp.vue', import.meta.url)), 'utf8')
  const template = source.slice(source.indexOf('<template>'), source.indexOf('</template>'))

  it('页面不暴露 API 路径，也没有孪生端点调试入口', () => {
    expect(template).not.toContain('/api/')
    // t11：loadRecycleTwin 已删除；此守卫防止把“孪生端点”提示加回模板。
    expect(template).not.toContain('孪生端点')
  })

  it('loadRecycleTwin 已删除，不得加回', () => {
    expect(source).not.toContain('function loadRecycleTwin(')
  })
})
