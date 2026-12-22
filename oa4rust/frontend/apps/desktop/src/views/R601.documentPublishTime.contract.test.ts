// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R601：文档详情「文档概要」如实展示后端已返回的 publishTime。
 * 正向：行位与成对结构 / 取值 / 空值诚实 / 非文档来源不渲染 / 既有内容零改动；
 * 反证：取值改成 create_time、空值伪造固定日期、去掉 document 域限定 → 守卫必红。
 *
 * t837：源码文本/内存变异断言收口。
 *   - ①⑤ 原为读 ContentDetailView.vue 源码的 toContain，现改为真挂载后的 DOM/调用断言；
 *   - ⑬ 原为 new Function 求值模板表达式，现改为真挂载后读表格单元格；
 *   - ⑥⑦⑧⑫⑭ 是内存变异元测试（把源码字符串改一改再喂给同一个守卫），删除：
 *     它们证明的是「守卫能红」，不是产品行为；外部注入反证覆盖同一目的（见 note 135）。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string }>,
  route: { params: { id: 'doc-1' } as Record<string, string>, query: { source: 'document' } as Record<string, string> },
  documentDetail: {} as Record<string, unknown>,
  articleDetail: {} as Record<string, unknown>,
}))

vi.mock('vue-router', () => ({ useRoute: () => H.route }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ verb: 'get', path })
      if (path.startsWith('/document/') && path.includes('/review/audit')) return Promise.resolve({ type: 'success', data: [], count: 0, size: 20 })
      if (path.startsWith('/document/')) return Promise.resolve({ type: 'success', data: H.documentDetail })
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

function ddFor(host: HTMLElement, label: string): string {
  const dt = Array.from(host.querySelectorAll('.kv dt')).find((el) => (el.textContent ?? '').trim() === label)
  if (!dt) throw new Error('找不到字段 ' + label)
  return (dt.nextElementSibling?.textContent ?? '').trim()
}

beforeEach(() => {
  H.calls.length = 0
  H.route = { params: { id: 'doc-1' }, query: { source: 'document' } }
  H.documentDetail = { id: 'doc-1', title: '季度报告', content: '正文内容', status: 'published', create_time: '2026-12-01 10:00:00', category_id: 'c-1', creator: 'p-1' }
  H.articleDetail = { title: '示例文章', content: '文章正文', category: '通知', editor: '王工', updateTime: '2026-12-09' }
})

describe('R601 文档详情发布时间：正向', () => {
  it('①概要分区内：创建时间在发布时间之前，发布时间 dt/dd 成对', async () => {
    const { host, app } = await mountView()
    try {
      const summary = host.querySelector('[role="region"][aria-label="文档概要"]') as HTMLElement
      expect(summary, '缺少文档概要分区').not.toBeNull()
      const dts = Array.from(summary.querySelectorAll('.kv dt')).map((el) => (el.textContent ?? '').trim())
      const iCreate = dts.indexOf('创建时间')
      const iPub = dts.indexOf('发布时间')
      expect(iCreate, '缺创建时间').toBeGreaterThanOrEqual(0)
      expect(iPub, '发布时间应在创建时间之后').toBeGreaterThan(iCreate)
      // dt 有对应 dd：ddFor 找不到会抛；非文档来源另有 ④。
      expect(ddFor(host, '发布时间')).toBe('—')
    } finally {
      app.unmount(); host.remove()
    }
  })

  it('②document 域挂载：publishTime 微秒串按分钟精度进 DOM', async () => {
    H.documentDetail = { ...H.documentDetail, publishTime: '2026-12-11 08:05:03.123456' }
    const { host, app } = await mountView()
    expect(ddFor(host, '发布时间')).toBe('2026-12-11 08:05')
    expect(ddFor(host, '创建时间')).toBe('2026-12-01 10:00')
    app.unmount(); host.remove()
  })

  it('③空值诚实：缺失与空串都占位「—」，不回退成创建时间', async () => {
    const first = await mountView()
    expect(ddFor(first.host, '发布时间')).toBe('—')
    expect(ddFor(first.host, '创建时间')).toBe('2026-12-01 10:00')
    first.app.unmount(); first.host.remove()
    H.documentDetail = { ...H.documentDetail, publishTime: '' }
    const second = await mountView()
    expect(ddFor(second.host, '发布时间')).toBe('—')
    second.app.unmount(); second.host.remove()
  })

  it('④非文档来源不渲染发布时间行', async () => {
    H.route = { params: { id: 'a-1' }, query: {} }
    const { host, app } = await mountView()
    const labels = Array.from(host.querySelectorAll('.kv dt')).map((el) => (el.textContent ?? '').trim())
    expect(labels).not.toContain('发布时间')
    app.unmount(); host.remove()
  })

  it('⑤既有内容零改动：domain-note 原文、StatusTag、审核轨迹、刷新与返回入口仍在', async () => {
    const { host, app } = await mountView()
    try {
      const note = host.querySelector('[data-testid="document-update-note"]')
      expect(note?.textContent).toContain('文档库不记录更新人与更新时间；如需审计请查看下方审核轨迹。')
      expect(ddFor(host, '状态'), '状态徽标应有可见文案').not.toBe('')
      expect(ddFor(host, '状态')).not.toBe('—')
      expect(host.querySelector('[data-testid="review-audit-trail"]')).not.toBeNull()
      expect(host.querySelector('a[href="/content/documents"]'), '返回文档列表入口').not.toBeNull()

      H.calls.length = 0
      const refresh = Array.from(host.querySelectorAll('button')).find((b) => (b.textContent ?? '').trim() === '刷新')
      expect(refresh, '缺刷新按钮').toBeDefined()
      refresh!.dispatchEvent(new MouseEvent('click', { bubbles: true }))
      await settle(20)
      expect(H.calls.some((c) => c.verb === 'get' && c.path.startsWith('/document/')), '刷新应重新拉详情').toBe(true)
    } finally {
      app.unmount(); host.remove()
    }
  })
})

describe('R601 文档详情发布时间：snake_case 回归（真机失败复现）', () => {
  it('⑨只给 snake_case publish_time：必须渲染该时间（真机失败回归）', async () => {
    H.documentDetail = { ...H.documentDetail, publish_time: '2026-12-10 21:41:46.34207' }
    const { host, app } = await mountView()
    expect(ddFor(host, '发布时间')).toBe('2026-12-10 21:41')
    app.unmount(); host.remove()
  })

  it('⑩只给 camelCase publishTime：仍渲染（兼容保留）', async () => {
    H.documentDetail = { ...H.documentDetail, publishTime: '2026-12-11 08:05:03.123456' }
    const { host, app } = await mountView()
    expect(ddFor(host, '发布时间')).toBe('2026-12-11 08:05')
    app.unmount(); host.remove()
  })

  it('⑪两个键都缺失或空串：显示「—」，不回退成创建时间', async () => {
    const first = await mountView()
    expect(ddFor(first.host, '发布时间')).toBe('—')
    expect(ddFor(first.host, '创建时间')).toBe('2026-12-01 10:00')
    first.app.unmount(); first.host.remove()
    H.documentDetail = { ...H.documentDetail, publish_time: '', publishTime: '' }
    const second = await mountView()
    expect(ddFor(second.host, '发布时间')).toBe('—')
    second.app.unmount(); second.host.remove()
  })
})

describe('R601 文档详情栏目：空串回落（真机空白单元格复现）', () => {
  it('⑬栏目为空串/空白显示「—」；有值原样，不经时间格式化', async () => {
    H.documentDetail = { ...H.documentDetail, category_name: '   ' }
    const first = await mountView()
    expect(ddFor(first.host, '栏目')).toBe('—')
    first.app.unmount(); first.host.remove()

    H.documentDetail = { ...H.documentDetail, category_name: '研发文档' }
    const second = await mountView()
    expect(ddFor(second.host, '栏目')).toBe('研发文档')
    second.app.unmount(); second.host.remove()

    H.documentDetail = { ...H.documentDetail, category_name: '2026-12-10 21:41:46' }
    const third = await mountView()
    expect(ddFor(third.host, '栏目'), '栏目不应被当作时间格式化').toBe('2026-12-10 21:41:46')
    third.app.unmount(); third.host.remove()
  })
})
