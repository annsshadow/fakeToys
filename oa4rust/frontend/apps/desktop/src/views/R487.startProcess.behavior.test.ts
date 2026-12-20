// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R487 行为断言（t679，note 090 的 it4）：四态 + busy 防重入 + 失败原文。
 *
 * 真挂载 StartProcessView，mock 门面与 vue-query（照 R613/R91 先例）。
 * it3（取数/提交顺序、api 零直连、附件走 uploadFile、XformRuntime v-model）本轮未做。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  processes: [] as unknown[],
  processesMode: 'ok' as 'ok' | 'loading' | 'error',
  startWorkCalls: [] as Array<{ id: string; title: string }>,
  startWorkDelayMs: 0,
  startWorkReject: false,
  refetches: 0,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async () => {
      throw new Error('视图不得直连 api')
    }),
    post: vi.fn(async () => ({ data: {} })),
    put: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
    upload: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'] } } }),
}))

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  processStartService: {
    startableProcesses: vi.fn(async () => {
      if (H.processesMode === 'loading') return new Promise(() => {})
      if (H.processesMode === 'error') throw new Error('流程清单加载失败')
      return { type: 'success', data: H.processes }
    }),
    getProcessDefinition: vi.fn(async () => ({
      type: 'success',
      data: { id: 'p-1', name: '流程一' },
    })),
    getFormDefinition: vi.fn(async () => ({ type: 'success', data: null })),
    startWork: vi.fn(async (id: string, title: string) => {
      H.startWorkCalls.push({ id, title })
      if (H.startWorkDelayMs) await new Promise((r) => setTimeout(r, H.startWorkDelayMs))
      if (H.startWorkReject) throw new Error('发起被拒绝：服务端原文')
      return { type: 'success', data: { id: 'w-1' } }
    }),
    saveWorkData: vi.fn(async () => ({ type: 'success', data: {} })),
  },
  contentCenterService: {
    uploadFile: vi.fn(async () => ({ type: 'success', data: { id: 'f-1' } })),
  },
  draftService: { save: vi.fn(async () => ({ type: 'success', data: {} })) },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(true)
    const isError = ref(false)
    Promise.resolve()
      .then(() => opts.queryFn())
      .then((v: unknown) => {
        data.value = v
      })
      .catch((e: unknown) => {
        error.value = e
        isError.value = true
      })
      .finally(() => {
        isLoading.value = false
      })
    return {
      data,
      error,
      isLoading,
      isError,
      refetch: () => {
        H.refetches += 1
        return Promise.resolve()
      },
    }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ query: {}, params: {} }),
  useRouter: () => ({ push: () => {} }),
}))

async function flush(ms = 0): Promise<void> {
  await new Promise((r) => setTimeout(r, ms))
  await nextTick()
  await new Promise((r) => setTimeout(r, 0))
  await nextTick()
}

async function mount() {
  const { default: View } = await import('./StartProcessView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await flush()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

describe('R487 行为：发起流程四态 + busy 防重入 + 失败原文', () => {
  beforeEach(() => {
    H.processes = []
    H.processesMode = 'ok'
    H.startWorkCalls = []
    H.startWorkDelayMs = 0
    H.startWorkReject = false
    H.refetches = 0
  })

  it('loading：role=status 且显示加载中', async () => {
    H.processesMode = 'loading'
    const { host, unmount } = await mount()
    const status = host.querySelector('[role="status"]')
    expect(status?.textContent ?? '').toContain('加载中')
    unmount()
  })

  it('error：role=alert，点重试真的重新取数', async () => {
    H.processesMode = 'error'
    const { host, unmount } = await mount()
    expect(host.querySelector('[role="alert"]')).not.toBeNull()
    const retry = [...host.querySelectorAll('button')].find((b) => b.textContent?.includes('重试'))
    expect(retry).not.toBeUndefined()
    retry!.click()
    await flush()
    expect(H.refetches).toBeGreaterThanOrEqual(1)
    unmount()
  })

  it('empty：空态文案', async () => {
    H.processes = []
    const { host, unmount } = await mount()
    expect(host.textContent).toContain('暂无可发起的流程')
    unmount()
  })

  it('list：流程清单真渲染', async () => {
    H.processes = [{ id: 'p-1', name: '流程一' }]
    const { host, unmount } = await mount()
    const items = host.querySelectorAll('.process-list li')
    expect(items.length).toBe(1)
    expect(items[0]?.textContent).toContain('流程一')
    unmount()
  })



  it('busy：延迟响应下双击只发一次 startWork', async () => {
    H.processes = [{ id: 'p-1', name: '流程一' }]
    H.startWorkDelayMs = 120
    const { host, unmount } = await mount()
    ;(host.querySelector('.process-item') as HTMLButtonElement).click()
    await flush(60)
    const titleInput = host.querySelector('input[aria-label="事项标题"]') as HTMLInputElement
    expect(titleInput).not.toBeNull()
    titleInput.value = '标题一'
    titleInput.dispatchEvent(new Event('input'))
    await nextTick()
    const submit = [...host.querySelectorAll('button')].find((b) =>
      b.textContent?.includes('发起流程'),
    ) as HTMLButtonElement
    expect(submit).not.toBeUndefined()
    submit.click()
    submit.click()
    await flush(200)
    expect(H.startWorkCalls).toHaveLength(1)
    unmount()
  })

  it('失败原文：startWork 拒绝后展示可读错误', async () => {
    H.processes = [{ id: 'p-1', name: '流程一' }]
    H.startWorkReject = true
    const { host, unmount } = await mount()
    ;(host.querySelector('.process-item') as HTMLButtonElement).click()
    await flush(60)
    const titleInput = host.querySelector('input[aria-label="事项标题"]') as HTMLInputElement
    titleInput.value = '标题二'
    titleInput.dispatchEvent(new Event('input'))
    await nextTick()
    const submit = [...host.querySelectorAll('button')].find((b) =>
      b.textContent?.includes('发起流程'),
    ) as HTMLButtonElement
    submit.click()
    await flush(50)
    expect(host.querySelector('[data-testid="start-submit-error"]')?.textContent ?? '').toContain(
      '发起被拒绝',
    )
    unmount()
  })
})
