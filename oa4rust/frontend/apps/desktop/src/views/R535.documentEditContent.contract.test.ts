// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R535：文档编辑必须按 id 拉详情回填正文，详情未取到或失败时禁止保存。
 * 正向：openEdit 调 getDocumentDetail 并解包、formContent 用详情 content、加载中禁用保存、
 *       失败拦截提交、create/update body 形状不变、运行时成功与失败两条链路。
 * 反证：改回 row.content 直填 / 去掉加载失败拦截 / 去掉禁用态三种变异必须让守卫失守。
 */
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  rows: [] as Array<Record<string, any>>,
  detail: {} as Record<string, any>,
  detailFails: false,
  updates: [] as Array<Record<string, any>>,
}))
const Q = vi.hoisted(() => ({ running: 0 }))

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
        if (path.startsWith('/document/list/mine')) {
          return Promise.resolve({ type: 'success', data: [...H.rows], message: '', count: H.rows.length, size: 20, position: 0 })
        }
        if (path === '/cms/core/entity/column/list') return Promise.resolve(ok([]))
        const m = /^\/document\/([^/]+)$/.exec(path)
        if (m) {
          if (H.detailFails) return Promise.resolve({ type: 'error', message: '详情读取失败：无权限' })
          return Promise.resolve({ type: 'success', data: H.detail, message: '', count: 0, size: 0, position: 0 })
        }
        return Promise.resolve(ok({}))
      },
      post: (path: string, body?: any) => {
        const m = /^\/document\/([^/]+)\/update$/.exec(path)
        if (m) H.updates.push(body)
        return Promise.resolve(ok({ id: m?.[1], updated: true }))
      },
      put: () => Promise.resolve(ok({})),
      delete: () => Promise.resolve(ok({})),
      upload: () => Promise.resolve(ok({})),
    },
  }
})

vi.mock('@tanstack/vue-query', async () => {
  const { ref, watch } = await import('vue')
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
      if (opts.enabled) watch(opts.enabled, (v: boolean) => { if (v) void run() }, { immediate: true })
      else void run()
      return { data, error, isLoading, isError, refetch: run }
    },
    useQueryClient: () => ({ invalidateQueries: async () => {} }),
  }
})

const SOURCE = readFileSync(resolve(import.meta.dirname, 'ContentDocumentsView.vue'), 'utf8')

function lineWith(src: string, needle: string): string {
  return src.split('\n').find((line) => line.includes(needle)) ?? ''
}
function blockOf(src: string, startNeedle: string, endNeedle = '\n}'): string {
  const start = src.indexOf(startNeedle)
  if (start < 0) return ''
  const end = src.indexOf(endNeedle, start + startNeedle.length)
  return end < 0 ? src.slice(start) : src.slice(start, end)
}
function editDetailGuard(src: string): boolean {
  const block = blockOf(src, 'async function loadEditDetail(id: string): Promise<void> {')
  return block.includes('contentCenterService.getDocumentDetail(id)')
    && /response\?\.data\?\.data \?\? response\?\.data \?\? \{\}/.test(block)
    && block.includes("String(detail.content ?? '')")
}
function noRowContentGuard(src: string): boolean {
  return !src.includes('row.content')
}
function blockedGuard(src: string): boolean {
  const button = lineWith(src, '保存修改')
  return button.includes('editFormBlocked')
    && src.includes('data-testid="edit-detail-loading"')
    && src.includes('data-testid="edit-detail-error"')
}
function failureGuard(src: string): boolean {
  const request = blockOf(src, 'function requestUpdate(): void {')
  return request.includes('if (editFormBlocked.value)') && request.includes('editDetailError')
}
function bodyShapeGuard(src: string): boolean {
  const create = blockOf(src, "if (pending.kind === 'create') {", '\n    } else if')
  const update = blockOf(src, "if (pending.kind === 'update') {", '\n    } else if')
  return create.includes('contentCenterService.createDocument({')
    && create.includes('categoryId: formCategory.value.trim(),')
    && create.includes('content: formContent.value,')
    && update.includes('contentCenterService.updateDocument(pending.id, {')
    && update.includes('categoryId: formCategory.value.trim(),')
    && update.includes('content: formContent.value,')
}

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./ContentDocumentsView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}
async function waitFor(cond: () => boolean, label: string): Promise<void> {
  for (let i = 0; i < 400; i++) {
    await Promise.resolve()
    await nextTick()
    if (cond()) return
  }
  throw new Error('等待超时：' + label)
}
function findButton(root: ParentNode, label: string): HTMLButtonElement {
  const button = [...root.querySelectorAll('button')].find((b) => (b.textContent ?? '').trim() === label)
  if (!button) throw new Error('找不到按钮：' + label)
  return button
}
function click(el: Element): void { el.dispatchEvent(new MouseEvent('click', { bubbles: true })) }

beforeEach(() => {
  H.detailFails = false
  H.updates = []
  Q.running = 0
  H.rows = [{ id: 'doc-1', title: '列表标题', category_id: 'c-1', creator: 'me', status: 'draft', create_time: '2026-12-01 09:00:00' }]
  H.detail = {
    id: 'doc-1',
    title: '详情标题',
    category_id: 'c-1',
    category_name: '栏目一',
    creator: 'me',
    status: 'draft',
    create_time: '2026-12-10 18:03:06.569997',
    content: '库中正文-1796',
  }
})

describe('R535 文档编辑正文回填与提交拦截', () => {
  it('① openEdit 按 id 调详情并解包，正文取详情而非列表行', () => {
    expect(editDetailGuard(SOURCE)).toBe(true)
    expect(noRowContentGuard(SOURCE)).toBe(true)
    expect(blockOf(SOURCE, 'function openEdit(row: Record<string, unknown>): void {')).toContain('void loadEditDetail(editingId.value)')
  })

  it('② 详情加载中保存按钮禁用，且有可见加载态与失败态', () => {
    expect(blockedGuard(SOURCE)).toBe(true)
    expect(lineWith(SOURCE, '保存修改')).toContain('editFormBlocked')
  })

  it('③ 详情失败时 requestUpdate 被拦截并展示原因', () => {
    expect(failureGuard(SOURCE)).toBe(true)
  })

  it('④ create/update 请求体形状不变（仍有 categoryId 与 content）', () => {
    expect(bodyShapeGuard(SOURCE)).toBe(true)
  })

  it('⑤ 运行时：编辑打开后正文来自详情，保存提交的是详情正文', async () => {
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="content-document-row"]'), '列表行')
    click(findButton(host.querySelector('[data-testid="content-document-row"]')!, '编辑'))
    const textarea = () => host.querySelector('#doc-content') as HTMLTextAreaElement | null
    await waitFor(() => textarea()?.value === '库中正文-1796' && !textarea()?.disabled, '详情正文回填')
    click(findButton(host, '保存修改'))
    await waitFor(() => (host.textContent ?? '').includes('确认保存文档修改'), '更新确认框')
    click(findButton(host, '确认执行'))
    await waitFor(() => H.updates.length === 1, '更新请求')
    expect(H.updates[0]).toEqual({ title: '详情标题', categoryId: 'c-1', content: '库中正文-1796' })
    app.unmount()
    host.remove()
  })

  it('⑥ 运行时：详情失败时展示原因且保存被禁用、不弹确认框', async () => {
    H.detailFails = true
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="content-document-row"]'), '列表行')
    click(findButton(host.querySelector('[data-testid="content-document-row"]')!, '编辑'))
    await waitFor(() => !!host.querySelector('[data-testid="edit-detail-error"]'), '失败提示')
    expect(host.querySelector('[data-testid="edit-detail-error"]')?.textContent).toContain('加载文档详情失败')
    const save = findButton(host, '保存修改')
    expect(save.disabled, '正文未取到时必须禁用保存').toBe(true)
    click(save)
    await nextTick()
    expect(host.textContent).not.toContain('确认保存文档修改')
    expect(H.updates.length).toBe(0)
    app.unmount()
    host.remove()
  })

  it('⑦ 反证：改回列表行 row.content 直填后守卫失守', () => {
    const editFn = blockOf(SOURCE, 'function openEdit(row: Record<string, unknown>): void {')
    const mutated = SOURCE.replace(editFn, editFn.replace("formContent.value = ''", "formContent.value = String(row.content ?? '')"))
    expect(mutated, '变异必须真实发生').not.toBe(SOURCE)
    expect(noRowContentGuard(mutated)).toBe(false)
  })

  it('⑧ 反证：去掉加载失败拦截后守卫失守', () => {
    const mutated = SOURCE.replace('  if (editFormBlocked.value) {', '  if (false) {')
    expect(mutated, '变异必须真实发生').not.toBe(SOURCE)
    expect(failureGuard(mutated)).toBe(false)
  })

  it('⑨ 反证：去掉保存按钮禁用态后守卫失守', () => {
    const mutated = SOURCE.replace(':disabled="!!busyKey || editFormBlocked"', ':disabled="!!busyKey"')
    expect(mutated, '变异必须真实发生').not.toBe(SOURCE)
    expect(blockedGuard(mutated)).toBe(false)
  })
})
