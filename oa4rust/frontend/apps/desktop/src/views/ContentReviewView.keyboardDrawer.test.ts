// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t994 · 内容审核待审行的键盘可达性与审核抽屉的焦点/ Esc 语义。
 *
 * 修前：待审 `<tr @click>` 不可聚焦、没有 keydown（键盘用户打不开审核抽屉）；
 * 抽屉是手写 role=dialog，但不在全局 modalFocus 的管理范围（只接管
 * .modal-overlay 等类名），打开后焦点仍留在背景表格，Escape 也关不掉。
 *
 * 本测试真挂载 ContentReviewView（mock 传输层与 vue-query），断言：
 *  - 行可聚焦，Enter / 空格打开审核抽屉；
 *  - 抽屉打开后焦点进入抽屉；
 *  - Escape 关闭抽屉并把焦点还给触发行。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  rows: [] as Record<string, unknown>[],
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve({ data: {} }),
    post: () =>
      Promise.resolve({
        data: H.rows,
        type: 'success',
        message: '',
        count: H.rows.length,
        size: 0,
        position: 0,
      }),
    put: () => Promise.resolve({ data: { type: 'success' } }),
    delete: () => Promise.resolve({ data: {} }),
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve()
      .then(() => opts.queryFn())
      .then((v: unknown) => {
        data.value = v
      })
      .catch((e: unknown) => {
        error.value = e
      })
    return { data, error, isLoading, isError, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

async function mountView() {
  const { default: View } = await import('./ContentReviewView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) {
      return () => h('a', { href: props.to }, slots.default?.())
    },
  })
  app.mount(host)
  for (let i = 0; i < 60; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, app }
}

function press(el: HTMLElement, key: string): void {
  el.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }))
}

function row(host: HTMLElement): HTMLElement {
  const el = host.querySelector('[data-testid="content-review-row"]') as HTMLElement | null
  if (!el) throw new Error('待审行未渲染')
  return el
}

function drawer(host: HTMLElement): HTMLElement | null {
  return host.querySelector('[data-testid="content-review-actions"]')
}

beforeEach(() => {
  document.body.innerHTML = ''
  H.rows = [
    {
      id: 'doc-1',
      title: '年度规划稿',
      category_id: '综合',
      creator: '张三',
      create_time: '2026-12-01 09:00:00',
      status: 'draft',
    },
  ]
})

describe('ContentReview 行与审核抽屉的键盘语义（t994）', () => {
  it('① 行可聚焦，Enter 打开审核抽屉', async () => {
    const { host, app } = await mountView()
    const tr = row(host)
    expect(tr.getAttribute('tabindex'), '待审行必须可聚焦').toBe('0')
    tr.focus()
    press(tr, 'Enter')
    await nextTick()
    await nextTick()
    expect(drawer(host), 'Enter 必须打开审核抽屉').not.toBeNull()
    app.unmount()
    host.remove()
  })

  it('② 抽屉打开后焦点进入抽屉，Escape 关闭并把焦点还给触发行', async () => {
    const { host, app } = await mountView()
    const tr = row(host)
    tr.focus()
    press(tr, ' ')
    await nextTick()
    await nextTick()
    const panel = drawer(host)
    expect(panel, '空格必须打开审核抽屉').not.toBeNull()
    expect(panel!.contains(document.activeElement), '焦点必须进入抽屉').toBe(true)

    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))
    await nextTick()
    await nextTick()
    expect(drawer(host), 'Escape 必须关闭抽屉').toBeNull()
    expect(document.activeElement, '关闭后焦点必须回到触发行').toBe(tr)
    app.unmount()
    host.remove()
  })
})
