// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * SearchApp 业务化契约（t799 后）。
 *
 * 可行为化的部分已迁到 SearchApp.business.behavior.test.ts 的真挂载用例：
 * 搜索面板/表单两个 testid、「全局搜索」「跨查询设计与查询视图的统一检索」文案、
 * type=search 输入 + 提交按钮 + v-model 绑定。
 *
 * 这里保留两类：
 *  - 结果区/分类 tab（需要精确的响应形状才能驱动，行为侧尚未覆盖）；
 *  - 源码级负向守卫（不暴露 /api/、无孪生端点函数）。
 */
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

describe('SearchApp 业务视图契约（保留项）', () => {
  const source = readFileSync(fileURLToPath(new URL('./SearchApp.vue', import.meta.url)), 'utf8')
  const template = source.slice(source.indexOf('<template>'), source.indexOf('</template>'))

  it('结果区与分类 tab 区块存在（需精确响应形状，行为侧未覆盖）', () => {
    for (const id of ['search-results', 'search-results-tabs']) {
      expect(template, `缺少业务区块 data-testid: ${id}`).toContain(`data-testid="${id}"`)
    }
  })

  it('结果区按全部/查询设计/查询视图分类呈现 tab', () => {
    expect(template).toContain('全部结果')
    expect(template).toContain('查询设计')
    expect(template).toContain('查询视图')
    expect(template).toMatch(/role="tablist"/)
    expect(template).toMatch(/v-for="r in results"/)
  })

  it('默认视图不渲染 /* 端点调试按钮，副标题不暴露 API 路径', () => {
    expect(template).not.toContain('/api/')
    // t11：loadSearchTwin 已删除；断言升级为「函数定义不存在」，加回源码即变红。
    expect(source).not.toContain('function loadSearchTwin(')
    expect(template).not.toContain('孪生端点')
  })
})
