// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R486：内容中心文档域门面必须在 document 模型闭环（method+path 精确锁定），
 * 文档页只经门面读写、写操作必须二次确认、按钮可真实走完 新建→发布→撤回→删除。
 * 反证：任一方法换回 /cms/article、动词错配、视图直连 api 字面端点或去掉确认框，本测试必红。
 */
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ContentDocumentsView.vue')

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string; body?: unknown }>,
  documents: [] as Array<Record<string, any>>,
  failDelete: false,
}))
const Q = vi.hoisted(() => ({ entries: [] as Array<{ run: () => Promise<void> }>, running: 0 }))

vi.mock('@oa4rust/sdk', () => {
  class ApiError extends Error {
    constructor(message: string, public status?: number, public payload?: unknown) { super(message); this.name = 'ApiError' }
  }
  const ok = (data: unknown) => ({ type: 'success', data, message: '', count: 0, size: 0, position: 0 })
  return {
    ApiError,
    extractErrorMessage: (response: any) => String(response?.message ?? response?.prompt ?? ''),
    useSession: () => ({ state: { user: null } }),
    api: {
      get: (path: string) => {
        H.calls.push({ verb: 'get', path })
        if (path.startsWith('/document/list/mine')) {
          const params = new URLSearchParams(path.split('?')[1] ?? '')
          let rows = [...H.documents]
          const keyword = params.get('keyword')
          if (keyword) rows = rows.filter((d) => String(d.title ?? '').includes(keyword))
          const status = params.get('status')
          if (status && status !== 'all') rows = rows.filter((d) => d.status === status)
          const page = Number(params.get('page') ?? 1)
          const size = Number(params.get('size') ?? 20)
          return Promise.resolve({ type: 'success', data: rows.slice((page - 1) * size, page * size), message: '', count: rows.length, size, position: 0 })
        }
        const m = /^\/document\/([^/]+)$/.exec(path)
        if (m) {
          const doc = H.documents.find((d) => d.id === decodeURIComponent(m[1]!))
          return Promise.resolve(doc ? ok(doc) : { type: 'error', message: 'document not found' })
        }
        return Promise.resolve(ok({}))
      },
      post: (path: string, body?: any) => {
        H.calls.push({ verb: 'post', path, body })
        if (path === '/document') {
          const id = 'new-' + (H.documents.length + 1)
          H.documents.unshift({ id, title: body?.title ?? '', category_id: body?.categoryId ?? '', content: body?.content ?? '', creator: 'me', status: 'draft', create_time: '2026-12-10 10:00:00' })
          return Promise.resolve(ok({ id, status: 'draft' }))
        }
        const m = /^\/document\/([^/]+)\/update$/.exec(path)
        if (m) {
          const doc = H.documents.find((d) => d.id === decodeURIComponent(m[1]!))
          if (doc && body?.title != null) doc.title = body.title
          return Promise.resolve(ok({ id: m[1], updated: true }))
        }
        return Promise.resolve(ok({}))
      },
      put: (path: string, body?: unknown) => {
        H.calls.push({ verb: 'put', path, body })
        const cancel = /^\/document\/publish\/([^/]+)\/cancel$/.exec(path)
        if (cancel) {
          const doc = H.documents.find((d) => d.id === decodeURIComponent(cancel[1]!))
          if (doc) doc.status = 'draft'
          return Promise.resolve(ok({ id: cancel[1], cancelled: true }))
        }
        const publish = /^\/document\/publish\/([^/]+)$/.exec(path)
        if (publish) {
          const doc = H.documents.find((d) => d.id === decodeURIComponent(publish[1]!))
          if (doc) doc.status = 'published'
          return Promise.resolve(ok({ id: publish[1], published: true }))
        }
        return Promise.resolve(ok({}))
      },
      delete: (path: string) => {
        H.calls.push({ verb: 'delete', path })
        if (H.failDelete) return Promise.reject(new Error('后端删除失败：无权限'))
        const m = /^\/document\/([^/]+)$/.exec(path)
        if (m) H.documents = H.documents.filter((d) => d.id !== decodeURIComponent(m[1]!))
        return Promise.resolve(ok({ deleted: true }))
      },
    },
  }
})

vi.mock('@tanstack/vue-query', async () => {
  const { ref } = await import('vue')
  return {
    useQuery: (opts: any) => {
      const data = ref(null as any)
      const error = ref(null as any)
      const isLoading = ref(false)
      const isError = ref(false)
      async function run(): Promise<void> {
        if (opts.enabled && !opts.enabled.value) return
        Q.running++
        isLoading.value = true
        isError.value = false
        try { data.value = await opts.queryFn() } catch (e) { error.value = e; isError.value = true } finally { isLoading.value = false; Q.running-- }
      }
      Q.entries.push({ run })
      void run()
      return { data, error, isLoading, isError, refetch: run }
    },
    useQueryClient: () => ({ invalidateQueries: async () => { for (const entry of [...Q.entries]) await entry.run() } }),
  }
})

beforeEach(() => {
  H.calls.length = 0
  H.failDelete = false
  H.documents = [
    { id: 'doc-1', title: '年度规划稿', category_id: 'c-1', creator: 'me', status: 'draft', create_time: '2026-12-01 09:00:00' },
    { id: 'a b/c', title: '编码文档', category_id: 'c-2', creator: 'me', status: 'draft', create_time: '2026-12-02 09:00:00' },
  ]
  Q.entries.length = 0
  Q.running = 0
})

async function facade(): Promise<any> {
  return (await import('../../../../packages/apis/src/domainFacades')).contentCenterService
}

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./ContentDocumentsView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}

const listGets = (): number => H.calls.filter((c) => c.verb === 'get' && c.path.startsWith('/document/list/mine')).length
async function waitFor(cond: () => boolean, label: string): Promise<void> {
  for (let i = 0; i < 300; i++) {
    await Promise.resolve()
    await nextTick()
    if (cond()) return
  }
  throw new Error('等待超时：' + label)
}
/** 等列表第 n 次拉取完成（running 归零 + 调用数到位），避免读到刷新中的中间态。 */
async function waitForListRefetch(n: number): Promise<void> {
  await waitFor(() => Q.running === 0 && listGets() >= n, '列表第 ' + n + ' 次拉取完成')
}
function findButton(root: ParentNode, label: string): HTMLButtonElement {
  const button = [...root.querySelectorAll('button')].find((b) => (b.textContent ?? '').trim() === label)
  if (!button) throw new Error('找不到按钮：' + label)
  return button
}
function findRow(host: HTMLElement, text: string): HTMLElement | null {
  return [...host.querySelectorAll<HTMLElement>('[data-testid="content-document-row"]')].find((r) => (r.textContent ?? '').includes(text)) ?? null
}
function click(el: Element): void { el.dispatchEvent(new MouseEvent('click', { bubbles: true })) }
function setInput(el: HTMLInputElement, value: string): void {
  el.value = value
  el.dispatchEvent(new Event('input', { bubbles: true }))
}

describe('R486 内容中心文档域门面与文档页契约', () => {
  it('①七个新方法各自命中正确 method+path，零 /cms/article', async () => {
    const svc = await facade()
    await svc.listMyDocuments({ page: 2, size: 10, keyword: 'abc', status: 'draft' })
    await svc.getDocumentDetail('doc-1')
    await svc.createDocument({ title: '标题', categoryId: 'c-1', content: '正文', appId: 'app-1' })
    await svc.updateDocument('doc-1', { title: '新标题' })
    await svc.publishDocument('doc-1')
    await svc.cancelPublishDocument('doc-1')
    await svc.deleteDocument('doc-1')
    expect(H.calls).toEqual([
      { verb: 'get', path: '/document/list/mine?page=2&size=10&keyword=abc&status=draft' },
      { verb: 'get', path: '/document/doc-1' },
      { verb: 'post', path: '/document', body: { title: '标题', categoryId: 'c-1', content: '正文', appId: 'app-1' } },
      { verb: 'post', path: '/document/doc-1/update', body: { title: '新标题' } },
      { verb: 'put', path: '/document/publish/doc-1', body: {} },
      { verb: 'put', path: '/document/publish/doc-1/cancel', body: {} },
      { verb: 'delete', path: '/document/doc-1' },
    ])
    for (const c of H.calls) expect(c.path.startsWith('/cms/article'), '写操作不得回到 article 模型').toBe(false)
  })

  it('②列表参数可缺省且 id 必须编码，禁止直接拼接', async () => {
    const svc = await facade()
    await svc.listMyDocuments()
    await svc.getDocumentDetail('a b/c')
    await svc.updateDocument('a b/c', {})
    await svc.publishDocument('a b/c')
    await svc.cancelPublishDocument('a b/c')
    await svc.deleteDocument('a b/c')
    expect(H.calls.map((c) => c.path)).toEqual([
      '/document/list/mine',
      '/document/a%20b%2Fc',
      '/document/a%20b%2Fc/update',
      '/document/publish/a%20b%2Fc',
      '/document/publish/a%20b%2Fc/cancel',
      '/document/a%20b%2Fc',
    ])
  })

  it('③文档页只走门面：无 api 字面端点，五个写入口齐全，分页用后端 count，keyword 服务端过滤', () => {
    const view = readFileSync(VIEW, 'utf8')
    expect(view, '视图不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    for (const m of ['listMyDocuments', 'getDocumentDetail', 'createDocument', 'updateDocument', 'publishDocument', 'cancelPublishDocument', 'deleteDocument'])
      expect(view, '缺门面调用 ' + m).toContain('contentCenterService.' + m)
    expect(view, 'keyword 必须进服务端查询参数').toContain('keyword: appliedKeyword.value || undefined')
    expect(view, '分页 total 必须经 unwrapPage 取后端显式 count').toContain('unwrapPage(listQuery.data.value).total')
    expect(view, '总数缺失时不得用 0 冒充').not.toMatch(/count\s*\?\?\s*0/)
    expect(view, '分页器必须消费 total').toContain(':total="total"')
    expect(view, '不得本地 slice 假分页').not.toMatch(/\.slice\(\s*\(?page/)
    expect(view, '写操作必须二次确认').toContain('<ConfirmDialog')
    expect(view, 't581: prop 级注入证明裸标签断言不够').toContain('@cancel="cancelWrite"')
    expect(view, '确认后才能执行写操作').toContain('@confirm="confirmWrite"')
    expect(view, '必须有 busy 防重复提交').toContain('busyKey')
    expect(view, '失败必须展示服务端原文').toContain('服务端原文')
    expect(view, '详情字段必须保留 categoryId 真字段').toContain('documentDetail.categoryId')
    expect(view, '不得读错字段 documentDetail.category').not.toMatch(/documentDetail\.category\b/)
  })

  it('④按钮闭环：新建 → 列表出现 → 发布 → 已发布 → 撤回 → 草稿 → 删除 → 列表消失', async () => {
    H.documents = [{ id: 'd-1', title: '已有草稿', category_id: '', creator: 'me', status: 'draft', create_time: '2026-12-01 09:00:00' }]
    const { host, app } = await mountView()
    await waitForListRefetch(1)
    expect(host.textContent).toContain('共 1 篇')

    click(findButton(host, '新建文档'))
    await waitFor(() => !!host.querySelector('#doc-title'), '新建抽屉')
    setInput(host.querySelector('#doc-title') as HTMLInputElement, '新文档标题')
    await nextTick()
    click(findButton(host, '创建文档'))
    await waitFor(() => (host.textContent ?? '').includes('确认新建文档'), '新建确认框')
    click(findButton(host, '确认执行'))
    await waitForListRefetch(2)
    expect(findRow(host, '新文档标题'), '新行必须出现').toBeTruthy()
    expect(H.documents.length).toBe(2)
    expect(host.textContent).toContain('共 2 篇')

    click(findButton(findRow(host, '新文档标题')!, '发布'))
    await waitFor(() => (host.textContent ?? '').includes('确认发布文档'), '发布确认框')
    click(findButton(host, '确认执行'))
    await waitForListRefetch(3)
    expect(findRow(host, '新文档标题')?.textContent, '状态必须变为已发布').toContain('已发布')

    click(findButton(findRow(host, '新文档标题')!, '撤回'))
    await waitFor(() => (host.textContent ?? '').includes('确认撤回文档'), '撤回确认框')
    click(findButton(host, '确认执行'))
    await waitForListRefetch(4)
    expect(findRow(host, '新文档标题')?.textContent, '状态必须回到草稿').toContain('草稿')

    click(findButton(findRow(host, '新文档标题')!, '删除'))
    await waitFor(() => (host.textContent ?? '').includes('确认删除文档'), '删除确认框')
    click(findButton(host, '确认执行'))
    await waitForListRefetch(5)
    expect(findRow(host, '新文档标题'), '删除后行必须消失').toBeNull()
    expect(host.textContent).toContain('共 1 篇')
    app.unmount()
    host.remove()
  })

  it('⑤写失败如实报错且行保留（不伪造成功）', async () => {
    H.documents = [{ id: 'd-1', title: '失败样例', category_id: '', creator: 'me', status: 'draft', create_time: '2026-12-01 09:00:00' }]
    H.failDelete = true
    const { host, app } = await mountView()
    await waitForListRefetch(1)
    click(findButton(findRow(host, '失败样例')!, '删除'))
    await waitFor(() => (host.textContent ?? '').includes('确认删除文档'), '删除确认框')
    click(findButton(host, '确认执行'))
    await waitFor(() => !!host.querySelector('[data-testid="content-write-error"]'), '错误区出现')
    expect(host.querySelector('[data-testid="content-write-error"]')?.textContent).toContain('后端删除失败：无权限')
    expect(findRow(host, '失败样例'), '失败后行必须保留').toBeTruthy()
    app.unmount()
    host.remove()
  })
})
