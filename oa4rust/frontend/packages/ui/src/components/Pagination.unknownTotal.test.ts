// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment node
import { createSSRApp, h } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { describe, expect, it } from 'vitest'
import Pagination from './Pagination.vue'

async function renderPagination(props: { page: number; pageSize: number; total: number | null }): Promise<string> {
  return renderToString(createSSRApp({ render: () => h(Pagination, props) }))
}

describe('Pagination 总数未知时不得伪造总数', () => {
  it('total=null：显示「共 — 条」，上一页/下一页都禁用', async () => {
    const html = await renderPagination({ page: 1, pageSize: 20, total: null })
    expect(html).toContain('共 — 条')
    expect(html).toContain('第 1 / 1 页')
    expect(html).not.toContain('共 0 条')
    const buttons = [...html.matchAll(/<button[^>]*>/g)].map((m) => m[0])
    expect(buttons).toHaveLength(2)
    expect(buttons.every((tag) => tag.includes('disabled'))).toBe(true)
  })

  it('total=42：显示真实总数与总页数，下一页可用', async () => {
    const html = await renderPagination({ page: 1, pageSize: 20, total: 42 })
    expect(html).toContain('共 42 条')
    expect(html).toContain('第 1 / 3 页')
    const buttons = [...html.matchAll(/<button[^>]*>/g)].map((m) => m[0])
    expect(buttons[0]).toContain('disabled')
    expect(buttons[1]).not.toContain('disabled')
  })
})
