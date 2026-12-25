// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 催办（我发起的审批）：GET /processplatform/service/processing/task/{id}/urge。
 *
 * t105 M11：催办没有 busy/disabled，同一 tick 连点确认会发两次请求，
 * 在途时列表按钮仍可点。本测试反证：去掉 busy 守卫或 disabled 绑定即判红。
 */
// @vitest-environment jsdom
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  works: [] as Record<string, unknown>[],
  tasks: [] as Record<string, unknown>[],
  urgeCalls: 0,
  release: null as null | (() => void),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.includes('/processing/get/')) {
        return Promise.resolve({ data: { tasks: H.tasks }, type: 'success', message: '' })
      }
      if (path.includes('/work/list/my/paging/')) {
        return Promise.resolve({ data: H.works, type: 'success', message: '' })
      }
      if (path.includes('/urge')) {
        H.urgeCalls += 1
        // 挂起，模拟服务端未响应：在途期间必须保持 busy。
        return new Promise((resolve) => {
          H.release = () => resolve({ data: {}, type: 'success', message: '' })
        })
      }
      return Promise.resolve({ data: [], type: 'success', message: '' })
    },
    post: () => Promise.resolve({ data: H.works, type: 'success', message: '' }),
    put: () => Promise.resolve({ data: {}, type: 'success', message: '' }),
    delete: () => Promise.resolve({ data: {} }),
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    Promise.resolve(opts.queryFn?.())
      .then((v: unknown) => {
        data.value = v
      })
      .catch((e: unknown) => {
        error.value = e
      })
    return { data, error, isLoading, refetch: () => Promise.resolve() }
  },
}))

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./StartedWorkView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 80; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, app }
}

async function settle(host: HTMLElement, n = 200): Promise<void> {
  void host
  for (let i = 0; i < n; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

function rowList(host: HTMLElement): HTMLElement[] {
  return Array.from(host.querySelectorAll('[data-testid="started-work-row"]')) as HTMLElement[]
}

function buttonByText(root: ParentNode, label: string): HTMLButtonElement | null {
  return (
    (Array.from(root.querySelectorAll('button')).find((b) => b.textContent?.trim() === label) as
      | HTMLButtonElement
      | undefined) ?? null
  )
}

beforeEach(() => {
  H.works = [{ id: 'work-1', title: '待处理事项', workStatus: 'pending' }]
  H.tasks = [{ id: 'task-1' }]
  H.urgeCalls = 0
  H.release = null
})

describe('催办：在途 busy/disabled', () => {
  it('① 在途时催办按钮禁用，连点确认只发一次请求，完成后复位', async () => {
    const { host, app } = await mountView()
    await settle(host)
    buttonByText(rowList(host)[0]!, '催办')!.click()
    await settle(host)
    const confirm = buttonByText(host.querySelector('[role="dialog"]')!, '确认催办')!
    // 同一 tick 连点：DOM 尚未重渲染，旧实现会并发两次。
    confirm.click()
    confirm.click()
    await settle(host)
    expect(H.urgeCalls).toBe(1)
    expect(buttonByText(rowList(host)[0]!, '催办')!.disabled).toBe(true)
    H.release!()
    await settle(host)
    expect(buttonByText(rowList(host)[0]!, '催办')!.disabled).toBe(false)
    app.unmount()
    host.remove()
  })
})
