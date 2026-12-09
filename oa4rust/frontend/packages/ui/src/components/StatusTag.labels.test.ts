// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment node
// 约束：不新增 @vue/test-utils 依赖；SSR 渲染断言是队长确认过的等价覆盖。
// 说明：workspace 里没有安装 @vue/test-utils（@oa4rust/ui 的依赖清单中不存在，
// 本任务的范围也只有 StatusTag.vue 与这个测试文件，不能改 package.json），
// 因此用 Vue 自带的 SSR 渲染器挂载组件并断言渲染文本，覆盖与挂载测试相同的四类断言。
import { createSSRApp, h } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { describe, expect, it } from 'vitest'
import StatusTag from './StatusTag.vue'

async function renderStatus(props: { status: string; labelMap?: Record<string, string> }): Promise<string> {
  const html = await renderToString(createSSRApp({ render: () => h(StatusTag, props) }))
  const match = html.match(/<span[^>]*>([\s\S]*)<\/span>/)
  return match ? match[1].trim() : ''
}

describe('StatusTag 默认中文标签', () => {
  it('不传 labelMap 时后端枚举渲染为中文', async () => {
    expect(await renderStatus({ status: 'active' })).toBe('生效中')
    expect(await renderStatus({ status: 'published' })).toBe('已发布')
    expect(await renderStatus({ status: 'draft' })).toBe('草稿')
  })

  it('显式 labelMap 优先于默认标签', async () => {
    expect(await renderStatus({ status: 'active', labelMap: { active: '在线' } })).toBe('在线')
  })

  it('未知枚举原样输出，不显示空白', async () => {
    expect(await renderStatus({ status: 'weird_state' })).toBe('weird_state')
  })

  it('大写枚举同样命中中文', async () => {
    expect(await renderStatus({ status: 'ACTIVE' })).toBe('生效中')
    expect(await renderStatus({ status: 'Published' })).toBe('已发布')
  })
})
