// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment jsdom
import { createApp, h, nextTick } from 'vue'
import { describe, expect, it } from 'vitest'
import DataTable from './DataTable.vue'

const columns = [{ key: 'name', label: '名称' }]
const rows = [{ id: 'r-1', name: '示例行' }]

function mountTable() {
  const clicks: Array<Record<string, unknown>> = []
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp({
    render: () =>
      h(DataTable, {
        columns,
        rows,
        rowKey: (row: Record<string, unknown>) => String(row.id ?? ''),
        rowAttrs: () => ({ tabindex: '0', 'data-testid': 'row' }),
        onRowClick: (row: Record<string, unknown>) => clicks.push(row),
      }),
  })
  app.mount(host)
  return { host, app, clicks }
}

describe('DataTable 行键盘语义', () => {
  it('可聚焦行按 Enter / 空格触发 rowClick', async () => {
    const { host, app, clicks } = mountTable()
    const row = host.querySelector('[data-testid="row"]') as HTMLElement
    row.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    row.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
    row.dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true, cancelable: true }))
    await nextTick()
    expect(clicks).toEqual([rows[0], rows[0], rows[0]])
    app.unmount()
    host.remove()
  })

  it('行内按钮的键盘事件不误触发行点击', async () => {
    const { host, app, clicks } = mountTable()
    const row = host.querySelector('[data-testid="row"]') as HTMLElement
    const button = document.createElement('button')
    row.querySelector('td')?.appendChild(button)
    button.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
    await nextTick()
    expect(clicks).toEqual([])
    app.unmount()
    host.remove()
  })
})
