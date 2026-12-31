// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R485 审核轨迹契约：内容详情页仅在 source=document 时消费 GET /document/{id}/review/audit。
 * 四态真实：加载中 / 失败（role=alert，展示后端真实原因，不渲染假的成功列表）/ 空 / 有数据；
 * 有数据时动作中文映射、意见原文、操作人、时间必须真实进 DOM。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string }>,
  route: { params: { id: 'doc-1' } as Record<string, string>, query: { source: 'document' } as Record<string, string> },
  auditRows: [] as Record<string, unknown>[],
  auditError: '',
  auditPending: false,
  resolveAudit: null as null | ((value: unknown) => void),
}))

vi.mock('vue-router', () => ({ useRoute: () => H.route }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path })
      if (path.startsWith('/document/') && path.includes('/review/audit')) {
        if (H.auditError) return Promise.resolve({ type: 'error', message: H.auditError })
        if (H.auditPending) return new Promise((resolve) => { H.resolveAudit = resolve })
        return Promise.resolve({ type: 'success', data: H.auditRows, count: H.auditRows.length, size: 20 })
      }
      if (path.startsWith('/cms/article/')) {
        return Promise.resolve({ type: 'success', data: { title: '示例文档', content: '正文', category: '通知', editor: '王工', updateTime: '2026-12-09' } })
      }
      return Promise.resolve({ type: 'success', data: [] })
    },
    post: (path: string) => { H.calls.push({ method: 'post', path }); return Promise.resolve({ type: 'success', data: {} }) },
    put: (path: string) => { H.calls.push({ method: 'put', path }); return Promise.resolve({ type: 'success', data: {} }) },
    delete: (path: string) => { H.calls.push({ method: 'delete', path }); return Promise.resolve({ type: 'success', data: {} }) },
    upload: (path: string) => { H.calls.push({ method: 'post', path }); return Promise.resolve({ type: 'success', data: {} }) },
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
  useSession: () => ({ state: { value: { user: null } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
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

async function settle(rounds = 200): Promise<void> { for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() } }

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
  H.auditRows = []
  H.auditError = ''
  H.auditPending = false
  H.resolveAudit = null
})

describe('R485 内容详情页审核轨迹', () => {
  it('①门面真打 GET /document/{id}/review/audit（含分页参数编码）', async () => {
    const { contentCenterService } = await import('../../../../packages/apis/src/domainFacades')
    await contentCenterService.getReviewAudit('doc-1')
    expect(H.calls).toEqual([{ method: 'get', path: '/document/doc-1/review/audit' }])
    H.calls.length = 0
    await contentCenterService.getReviewAudit('doc-1', { page: 2, size: 20 })
    expect(H.calls).toEqual([{ method: 'get', path: '/document/doc-1/review/audit?page=2&size=20' }])
  })

  it('②document 来源：两条审计记录的动作中文、意见、操作人、时间真实进 DOM', async () => {
    H.auditRows = [
      { id: 'a-1', action: 'publish', opinion: '同意发布，内容合规', operator: 'op-1', operatorName: '王审核', createTime: '2026-12-09 10:00:00' },
      { id: 'a-2', action: 'cancel', opinion: '引用来源失效，撤回', operator: 'op-2', operatorName: '李编辑', createTime: '2026-12-09 12:30:00' },
    ]
    const { host, app } = await mountView()
    expect(H.calls.some((c) => c.path.startsWith('/document/doc-1/review/audit'))).toBe(true)
    const items = host.querySelectorAll('[data-testid="review-audit-item"]')
    expect(items.length).toBe(2)
    const text = host.textContent ?? ''
    expect(text).toContain('发布')
    expect(text).toContain('撤回')
    expect(text).toContain('同意发布，内容合规')
    expect(text).toContain('王审核')
    expect(text).toContain('2026-12-09 10:00')
    app.unmount(); host.remove()
  })

  it('③失败态：role=alert 展示后端真实原因，不把失败渲染成空列表或成功列表', async () => {
    H.auditError = '审计查询失败：数据库连接超时'
    const { host, app } = await mountView()
    const alert = host.querySelector('[role="alert"]')
    expect(alert).not.toBeNull()
    expect(alert?.textContent).toContain('审计查询失败：数据库连接超时')
    expect(host.querySelectorAll('[data-testid="review-audit-item"]').length).toBe(0)
    expect(host.textContent).not.toContain('暂无审核记录')
    app.unmount(); host.remove()
  })

  it('④非 document 来源：不请求审核轨迹端点，也不渲染轨迹区块', async () => {
    H.route = { params: { id: 'art-9' }, query: {} }
    const { host, app } = await mountView()
    expect(H.calls.some((c) => c.path.includes('/review/audit'))).toBe(false)
    expect(host.querySelector('[data-testid="review-audit-trail"]')).toBeNull()
    app.unmount(); host.remove()
  })

  it('⑤空态：后端返回空数组时显示「暂无审核记录」且无列表项', async () => {
    H.auditRows = []
    const { host, app } = await mountView()
    expect(host.querySelector('[data-testid="review-audit-trail"]')?.textContent).toContain('暂无审核记录')
    expect(host.querySelectorAll('[data-testid="review-audit-item"]').length).toBe(0)
    app.unmount(); host.remove()
  })

  it('⑥加载态：请求未返回时显示加载中文案，返回后渲染列表', async () => {
    H.auditPending = true
    const { host, app } = await mountView()
    expect(host.querySelector('[data-testid="review-audit-trail"]')?.textContent).toContain('审核轨迹加载中')
    H.auditRows = [{ id: 'a-9', action: 'publish', opinion: '补发通过', operatorName: '赵主管', createTime: '2026-12-10 09:00:00' }]
    H.resolveAudit?.({ type: 'success', data: H.auditRows, count: 1, size: 20 })
    await settle()
    expect(host.querySelectorAll('[data-testid="review-audit-item"]').length).toBe(1)
    expect(host.textContent).toContain('补发通过')
    app.unmount(); host.remove()
  })
})
