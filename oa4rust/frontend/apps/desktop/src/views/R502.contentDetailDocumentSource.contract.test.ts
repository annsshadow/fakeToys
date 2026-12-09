// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R502：内容详情页 source=document 分支走 document 域详情（GET /document/{id}）。
 * 两端锁死：article 域仍是 GET /cms/article/{id}，document 域是 GET /document/{id}；
 * 反证：把 document 分支改回 getArticleDetail 后，②⑤ 必红（实跑结果见任务报告）。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string }>,
  route: { params: { id: 'doc-1' } as Record<string, string>, query: { source: 'document' } as Record<string, string> },
  documentDetail: {} as Record<string, unknown>,
  documentError: '',
  articleDetail: {} as Record<string, unknown>,
}))

vi.mock('vue-router', () => ({ useRoute: () => H.route }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ verb: 'get', path })
      if (path.startsWith('/document/') && path.includes('/review/audit')) {
        return Promise.resolve({ type: 'success', data: [], count: 0, size: 20 })
      }
      if (path.startsWith('/document/')) {
        if (H.documentError) return Promise.reject(new Error(H.documentError))
        return Promise.resolve({ type: 'success', data: H.documentDetail })
      }
      if (path.startsWith('/cms/article/')) return Promise.resolve({ type: 'success', data: H.articleDetail })
      return Promise.resolve({ type: 'success', data: [] })
    },
    post: (path: string) => { H.calls.push({ verb: 'post', path }); return Promise.resolve({ type: 'success', data: {} }) },
    put: (path: string) => { H.calls.push({ verb: 'put', path }); return Promise.resolve({ type: 'success', data: {} }) },
    delete: (path: string) => { H.calls.push({ verb: 'delete', path }); return Promise.resolve({ type: 'success', data: {} }) },
    upload: (path: string) => { H.calls.push({ verb: 'post', path }); return Promise.resolve({ type: 'success', data: {} }) },
  },
  ApiError: class ApiError extends Error {
    status: number
    payload?: unknown
    constructor(message: string, status = 0, payload?: unknown) { super(message); this.name = 'ApiError'; this.status = status; this.payload = payload }
  },
  extractErrorMessage: (response: unknown) => {
    const r = response as { type?: unknown; message?: unknown } | null
    return r?.type === 'error' ? String(r.message ?? '') : ''
  },
  useSession: () => ({ state: { user: null } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<any>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      if (opts.enabled && opts.enabled.value === false) return
      isLoading.value = true
      try { data.value = await opts.queryFn(); error.value = null } catch (e) { error.value = e; data.value = null } finally { isLoading.value = false }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
}))

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ContentDetailView.vue')

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() }
}

async function mountView() {
  const { default: View } = await import('./ContentDetailView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  await settle()
  return { host, app }
}

beforeEach(() => {
  H.calls.length = 0
  H.route = { params: { id: 'doc-1' }, query: { source: 'document' } }
  H.documentDetail = { id: 'doc-1', title: '季度报告', content: '正文内容', status: 'published', create_time: '2026-12-01 10:00:00', category_id: 'c-1', creator: 'p-1' }
  H.documentError = ''
  H.articleDetail = { title: '示例文章', content: '文章正文', category: '通知', editor: '王工', updateTime: '2026-12-09' }
})

describe('R502 内容详情页 document 域分支', () => {
  it('①门面两端路径：article 仍是 /cms/article/{id}，document 是 /document/{id}', async () => {
    const { contentCenterService } = await import('../../../../packages/apis/src/domainFacades')
    await contentCenterService.getArticleDetail('a-1')
    expect(H.calls).toEqual([{ verb: 'get', path: '/cms/article/a-1' }])
    H.calls.length = 0
    await contentCenterService.getDocumentDetail('d-1')
    expect(H.calls).toEqual([{ verb: 'get', path: '/document/d-1' }])
  })

  it('②source=document 挂载：只请求 /document/{id}，标题/状态/创建时间进 DOM', async () => {
    H.route = { params: { id: 'd-1' }, query: { source: 'document' } }
    const { host, app } = await mountView()
    expect(H.calls).toContainEqual({ verb: 'get', path: '/document/d-1' })
    expect(H.calls.some((c) => c.path.startsWith('/cms/article/'))).toBe(false)
    const text = host.textContent ?? ''
    expect(text).toContain('季度报告')
    expect(text).toContain('已发布')
    expect(text).toContain('2026-12-01 10:00:00')
    app.unmount(); host.remove()
  })

  it('③article 来源挂载：仍请求 /cms/article/{id}，不请求 /document/{id}', async () => {
    H.route = { params: { id: 'a-1' }, query: {} }
    const { host, app } = await mountView()
    expect(H.calls).toContainEqual({ verb: 'get', path: '/cms/article/a-1' })
    expect(H.calls.some((c) => c.path === '/document/a-1')).toBe(false)
    expect(host.textContent).toContain('示例文章')
    app.unmount(); host.remove()
  })

  it('④document 域失败：role=alert 展示后端原文 + 重试，不渲染空态', async () => {
    H.documentError = 'Forbidden: 无权查看该文档'
    const { host, app } = await mountView()
    const alert = host.querySelector('[role="alert"]')
    expect(alert).not.toBeNull()
    expect(alert?.textContent).toContain('Forbidden: 无权查看该文档')
    expect(alert?.textContent).toContain('重试')
    expect(host.textContent).not.toContain('暂无内容')
    app.unmount(); host.remove()
  })

  it('⑤源码：queryKey 按域区分，document 分支调 getDocumentDetail，article 分支字面量仍在', () => {
    const src = readFileSync(VIEW, 'utf8')
    expect(src).toContain("isDocumentSource.value ? 'document' : 'article'")
    expect(src).toContain('contentCenterService.getDocumentDetail(articleId.value)')
    expect(src).toContain('contentCenterService.getArticleDetail(articleId.value)')
  })
})
