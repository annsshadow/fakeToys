// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t699 回归：草稿箱「继续编辑」→ router.push 的 path/query 形状（真挂载行为断言）。
 *
 * 场景：jsdom 真挂载 DraftBoxView；listMine 返回一行草稿；点击该行的「继续编辑」按钮；
 * 用 router 替身捕获 push 实参，断言 path 与 query.draft 是该行的真实 id。
 * 断言的是用户点按钮的**结果**（push 实参），不是源码文本，因此改引号/空白不影响判据。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  pushes: [] as unknown[],
  rows: [] as Record<string, unknown>[],
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (p: string) => {
      if (p.includes('/draft/list/my/paging/')) {
        return { data: H.rows, count: H.rows.length }
      }
      return { type: 'success', data: {} }
    }),
    post: vi.fn(async (p: string) => {
      if (p.includes('/draft/list/my/paging/')) {
        return { data: H.rows, count: H.rows.length }
      }
      return { data: {} }
    }),
    put: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
    upload: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: null } }),
  extractErrorMessage: (e: unknown) => String((e as Error)?.message ?? ''),
  ApiError: class ApiError extends Error {},
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<unknown>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      isLoading.value = true
      try {
        data.value = await opts.queryFn()
        error.value = null
      } catch (e) {
        error.value = e
      } finally {
        isLoading.value = false
      }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
  useQueryClient: () => ({ invalidateQueries: async () => {} }),
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ query: {}, params: {} }),
  useRouter: () => ({
    push: (loc: unknown) => {
      H.pushes.push(loc)
      return Promise.resolve()
    },
  }),
}))

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

describe('t699 草稿箱继续编辑跳转 query 形状', () => {
  beforeEach(() => {
    H.pushes.length = 0
    H.rows = [
      { id: 'd-7', title: '草稿七', processName: '报销流程', status: 'draft', createTime: '' },
    ]
    document.body.innerHTML = ''
  })

  it('点击「继续编辑」→ router.push 携带 path 与 query.draft 真值', async () => {
    const { default: View } = await import('./DraftBoxView.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(View)
    app.mount(host)
    await settle()
    try {
      const btn = [...host.querySelectorAll('button')].find(
        (b) => b.textContent?.trim() === '继续编辑',
      ) as HTMLButtonElement | undefined
      expect(btn, '草稿行未渲染出「继续编辑」按钮').toBeTruthy()
      btn!.click()
      await settle(10)
      expect(H.pushes, '继续编辑应只跳一次且带真实草稿 id').toEqual([
        { path: '/approval/start', query: { draft: 'd-7' } },
      ])
    } finally {
      app.unmount()
      host.remove()
    }
  })

  it('多草稿时query.draft 取被点击行的 id，不是固定值或首行', async () => {
    H.rows = [
      { id: 'd-first', title: '第一行', status: 'draft' },
      { id: 'd-second', title: '第二行', status: 'draft' },
    ]
    const { default: View } = await import('./DraftBoxView.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(View)
    app.mount(host)
    await settle()
    try {
      const buttons = [...host.querySelectorAll('button')].filter(
        (b) => b.textContent?.trim() === '继续编辑',
      ) as HTMLButtonElement[]
      expect(buttons).toHaveLength(2)
      buttons[1].click()
      await settle(10)
      expect(H.pushes).toEqual([{ path: '/approval/start', query: { draft: 'd-second' } }])
    } finally {
      app.unmount()
      host.remove()
    }
  })

  it('缺失 id 的草稿点击「继续编辑」不跳转（防御性口径）', async () => {
    H.rows = [{ title: '无 id 草稿', status: 'draft' }]
    const { default: View } = await import('./DraftBoxView.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(View)
    app.mount(host)
    await settle()
    try {
      const btn = [...host.querySelectorAll('button')].find(
        (b) => b.textContent?.trim() === '继续编辑',
      ) as HTMLButtonElement | undefined
      expect(btn).toBeTruthy()
      btn!.click()
      await settle(10)
      expect(H.pushes, '无 id 不应跳转').toEqual([])
    } finally {
      app.unmount()
      host.remove()
    }
  })
})
