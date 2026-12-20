// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R21 P4-05 内容详情契约：/content/detail/:id 去 redirect 空壳。
 * 三分区叙事：文档概要 → 正文/数据 → 操作；id 域一致按名走门面取数。
 * R6-F1 禁死控件（交互真消费）、R11-F1 禁位置拆分、R16c 禁造假成功。
 *
 * t673：能挂载的一律改成**挂载真视图**的行为断言（分区顺序、按名字段、正文、四态、
 * 路由 id 直达门面）。不能行为化的保留源码判据并写明理由：后端实体源码（R93）、
 * 应用路由表（main.ts）、以及「不得直连 api 字面量」这种**不存在性**风格守卫。
 * 纯 fixture 自证（文件存在性、`useRoute()`/`contentCenterService` 字样）已被挂载
 * 覆盖，删除。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ContentDetailView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string }>,
  route: { params: { id: 'a-1' } as Record<string, string>, query: {} as Record<string, string> },
  articleDetail: {} as Record<string, unknown>,
  articleError: '',
}))

vi.mock('vue-router', () => ({ useRoute: () => H.route }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ verb: 'get', path })
      if (path.startsWith('/document/') && path.includes('/review/audit')) {
        return Promise.resolve({ type: 'success', data: [], count: 0, size: 20 })
      }
      if (path.startsWith('/cms/article/')) {
        if (H.articleError) return Promise.reject(new Error(H.articleError))
        return Promise.resolve({ type: 'success', data: H.articleDetail })
      }
      return Promise.resolve({ type: 'success', data: [] })
    },
    post: (path: string) => {
      H.calls.push({ verb: 'post', path })
      return Promise.resolve({ type: 'success', data: {} })
    },
    put: (path: string) => {
      H.calls.push({ verb: 'put', path })
      return Promise.resolve({ type: 'success', data: {} })
    },
    delete: (path: string) => {
      H.calls.push({ verb: 'delete', path })
      return Promise.resolve({ type: 'success', data: {} })
    },
    upload: (path: string) => {
      H.calls.push({ verb: 'post', path })
      return Promise.resolve({ type: 'success', data: {} })
    },
  },
  ApiError: class ApiError extends Error {
    status: number
    constructor(message: string, status = 0) {
      super(message)
      this.name = 'ApiError'
      this.status = status
    }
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
      try {
        data.value = await opts.queryFn()
        error.value = null
      } catch (e) {
        error.value = e
        data.value = null
      } finally {
        isLoading.value = false
      }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
  useQueryClient: () => ({ invalidateQueries: async () => {} }),
}))

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mountView() {
  const { default: View } = await import('./ContentDetailView.vue')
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
  await settle()
  return { host, app }
}

beforeEach(() => {
  H.calls.length = 0
  H.route = { params: { id: 'a-1' }, query: {} }
  H.articleDetail = {
    title: '示例文章',
    content: '文章正文',
    category: '通知',
    editor: '王工',
    updateTime: '2026-12-09',
  }
  H.articleError = ''
  document.body.innerHTML = ''
})

describe('R21 P4-05 内容详情视图：三分区 + id 域一致 + 四态诚实', () => {
  it('三分区语义锚点存在且顺序正确（挂载后按 DOM 顺序断言）', async () => {
    const { host, app } = await mountView()
    try {
      const labels = Array.from(host.querySelectorAll('[role="region"]')).map((n) =>
        n.getAttribute('aria-label'),
      )
      expect(labels.slice(0, 3)).toEqual(['文档概要', '正文/数据', '操作'])
      expect(host.querySelector('[data-testid="content-detail-view"]')).not.toBeNull()
    } finally {
      app.unmount()
    }
  })

  it('文档概要渲染门面返回的真值（按名取字段，不做位置拆分）', async () => {
    const { host, app } = await mountView()
    try {
      const text = host.textContent ?? ''
      expect(text).toContain('示例文章')
      expect(text).toContain('通知')
      expect(text).toContain('王工')
      expect(text).toContain('2026-12-09')
    } finally {
      app.unmount()
    }
    // 不存在性判据（行为断言证不了一个「没有」）：分区内不得靠 split/parts 位置取字段
    const src = readFileSync(VIEW, 'utf8')
    expect(src.slice(src.indexOf('summary-section'))).not.toMatch(/\.split\(|parts\[\d+\]/)
  })

  it('R93 详情字段族同批根治（保留：后端 cms_core_entity 是 Rust 源码）', () => {
    const docView = readFileSync(resolve(VDIR, 'ContentDocumentsView.vue'), 'utf8')
    expect(docView, '详情预览栏目必须读 documentDetail.categoryId').toContain(
      'documentDetail.categoryId',
    )
    expect(docView, '详情预览不得再读错字段 documentDetail.category').not.toMatch(
      /documentDetail\.category\b/,
    )
    const backend = readFileSync(
      resolve(VDIR, '../../../../../backend/crates/cms_core_entity/src/lib.rs'),
      'utf8',
    )
    expect(backend, '后端须返 categoryId').toContain('"categoryId"')
    expect(backend, '后端须返 authorId').toContain('"authorId"')
    expect(backend, '后端须返 createTime').toContain('"createTime"')
  })

  it('正文/数据分区渲染正文真值，非空壳', async () => {
    const { host, app } = await mountView()
    try {
      const body = Array.from(host.querySelectorAll('[role="region"]')).find(
        (n) => n.getAttribute('aria-label') === '正文/数据',
      )
      expect(body?.textContent).toContain('文章正文')
      expect(body?.textContent).toContain('正文/数据')
    } finally {
      app.unmount()
    }
  })

  it('操作分区四态：失败 role=alert 展示后端原文 + 重试入口', async () => {
    H.articleError = 'Forbidden: 无权查看该文档'
    const { host, app } = await mountView()
    try {
      const alert = host.querySelector('[role="alert"]')
      expect(alert, '错误态缺 role=alert').not.toBeNull()
      expect(alert?.textContent).toContain('Forbidden: 无权查看该文档')
      expect(alert?.textContent).toContain('重试')
      expect(host.textContent).not.toContain('暂无内容')
      expect(host.textContent).not.toMatch(/操作成功|保存成功/)
    } finally {
      app.unmount()
    }
  })

  it('操作分区四态：空态给 role=status 与诚实占位，不造假成功', async () => {
    H.articleDetail = {}
    const { host, app } = await mountView()
    try {
      expect(host.querySelector('[role="status"]'), '空/加载态缺 role=status').not.toBeNull()
      expect(host.textContent).toMatch(/暂无|加载中|—/)
      expect(host.textContent).not.toMatch(/操作成功|保存成功/)
    } finally {
      app.unmount()
    }
  })

  it('id 域一致：路由 id 经门面直达（行为断言）', async () => {
    const { app } = await mountView()
    try {
      expect(H.calls).toContainEqual({ verb: 'get', path: '/cms/article/a-1' })
    } finally {
      app.unmount()
    }
    // 不存在性判据（风格守卫）：视图不得绕开门面直连 api 字面量
    const src = readFileSync(VIEW, 'utf8')
    expect(src, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    // 门面那一层是真的（现有行为断言，保留）
    const facades = await import(FACADE)
    H.calls.length = 0
    const o = (facades as any).contentCenterService
    await o.getArticleDetail('a-1')
    expect(H.calls).toEqual([{ verb: 'get', path: '/cms/article/a-1' }])
  })

  it('main.ts detail 路由真改 component，file redirect 降为 1，其余守卫零回归（保留：应用路由表源码）', () => {
    expect(MAIN_TS).toMatch(
      /path: '\/content\/detail\/:id',\s*name: 'ContentDetailView',\s*component: \(\) => import\('\.\/views\/ContentDetailView\.vue'\)/,
    )
    expect(MAIN_TS).not.toMatch(/path: '\/content\/detail\/:id',\s*redirect:/)
    const redirects = [...MAIN_TS.matchAll(/redirect: '([^']+)'/g)].map((m) => m[1])
    expect(redirects.sort(), '旧 58 别名已整体删除').toEqual(['/login', '/workbench/today'])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    expect(MAIN_TS).toContain("component: () => import('./views/ContentDocumentsView.vue')")
    expect(MAIN_TS).toContain("component: () => import('./views/ContentFilesView.vue')")
  })
})
