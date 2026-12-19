// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R509 t79 抄送标记已读闭环：门面 PUT read/{id}/processing、页面标记入口 + busy 防重、
 * 成功后重拉列表、失败读后端原文不伪造成功；带反证（门面方法删除或 PUT 改 POST 必须红）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string; body?: unknown }>,
  putResult: { type: 'success', data: { id: 'cc-1', readCompletedId: 'rc-1', value: true } } as any,
  putPending: false as boolean,
  resolvePut: null as null | ((value: unknown) => void),
  invalidated: [] as unknown[],
  readRows: [{ id: 'cc-1', title: '待阅标题', applicationName: '应用', processName: '流程', createTime: '2026-12-09 10:00' }] as any[],
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => { try { data.value = await opts.queryFn() } catch (e) { error.value = e } finally { isLoading.value = false } }
    Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
  useQueryClient: () => ({ invalidateQueries: (arg: any) => { H.invalidated.push(arg?.queryKey); return Promise.resolve() } }),
}))

vi.mock('@oa4rust/sdk', () => ({
  ApiError: class ApiError extends Error {
    constructor(message: string, code?: number, payload?: unknown) { super(message); this.name = 'ApiError'; void code; void payload }
  },
  extractErrorMessage: (value: unknown) => String((value as { message?: unknown })?.message ?? (value as { prompt?: unknown })?.prompt ?? ''),
  api: {
    get: (p: string) => { H.calls.push({ verb: 'get', path: p }); return Promise.resolve({ data: { data: H.readRows, count: H.readRows.length, type: 'success' } }) },
    put: (p: string, b?: unknown) => {
      H.calls.push({ verb: 'put', path: p, body: b })
      if (H.putPending) return new Promise((res) => { H.resolvePut = res })
      return Promise.resolve(H.putResult)
    },
    post: (p: string, b?: unknown) => { H.calls.push({ verb: 'post', path: p, body: b }); return Promise.resolve({ data: {} }) },
    delete: (p: string) => { H.calls.push({ verb: 'delete', path: p }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: { unique: 'u-1' } } }),
}))

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ApprovalCcView.vue')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const VIEW_SRC = readFileSync(VIEW, 'utf8')
const FACADE_SRC = readFileSync(FACADE, 'utf8')
const READ_PUT = '/processplatform/service/processing/read/cc-1/processing'

/** 反证用纯谓词：真实源码必须命中；删掉 markCcRead 或把 PUT 改成 POST 必须失守。 */
function facadeGuard(src: string): boolean {
  const start = src.indexOf('markCcRead:')
  if (start < 0) return false
  const block = src.slice(start, start + 260)
  return /markCcRead:\s*\(id: string\) =>\s*\n\s*guardEnvelope\(api\.put\(`\/processplatform\/service\/processing\/read\/\$\{encodeURIComponent\(id\)\}\/processing`\)\)/.test(block)
}

async function mountCc() {
  const { default: View } = await import('./ApprovalCcView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, slots: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

function markButton(host: HTMLElement): HTMLButtonElement {
  const button = Array.from(host.querySelectorAll('button')).find((b) => (b.textContent ?? '').includes('标记已读')) as HTMLButtonElement | undefined
  if (!button) throw new Error('未找到「标记已读」按钮')
  return button
}

beforeEach(() => {
  H.calls.length = 0
  H.invalidated.length = 0
  H.putPending = false
  H.resolvePut = null
  H.putResult = { type: 'success', data: { id: 'cc-1', readCompletedId: 'rc-1', value: true } }
})

describe('R509 t79 抄送标记已读：门面 PUT read/{id}/processing + 页面入口/busy/失败原文', () => {
  it('1 门面只新增 markCcRead 且路径为 PUT read/{id}/processing（反证：删除或改 POST 必须红）', () => {
    expect(facadeGuard(FACADE_SRC), '真实门面必须命中守卫').toBe(true)
    expect(facadeGuard(FACADE_SRC.replace('markCcRead:', 'markCcReadRenamed:')), '删掉/改名后守卫必须失守').toBe(false)
    expect(facadeGuard(FACADE_SRC.replace('guardEnvelope(api.put(`/processplatform/service/processing/read/', 'guardEnvelope(api.post(`/processplatform/service/processing/read/')), 'PUT 改 POST 后守卫必须失守').toBe(false)
    const aStart = FACADE_SRC.indexOf('export const approvalTaskService')
    const aBlock = FACADE_SRC.slice(aStart, FACADE_SRC.indexOf('\n}', aStart))
    expect(aBlock, 'listMyReads 被改').toContain('listMyReads:')
    expect(aBlock, 'listMyReads 路径被改').toContain('read/list/my/paging/')
  })

  it('2 门面运行时真发 PUT read/{id}/processing 且 id 编码', async () => {
    const facade = await import(FACADE)
    await (facade.approvalTaskService as any).markCcRead('a b/c')
    expect(H.calls).toEqual([{ verb: 'put', path: '/processplatform/service/processing/read/a%20b%2Fc/processing', body: undefined }])
  })

  it('3 视图有标记已读入口、busy 防重、成功后 invalidate、失败读原文，说明为诚实口径', () => {
    expect(VIEW_SRC).toContain('@click="markRead(row)"')
    expect(VIEW_SRC).toContain(':disabled="!!markingId"')
    expect(VIEW_SRC).toContain("markingId === row.id ? '标记中…' : '标记已读'")
    expect(VIEW_SRC).toContain('if (markingId.value) return')
    expect(VIEW_SRC).toContain('await approvalTaskService.markCcRead(id)')
    expect(VIEW_SRC).toContain("if (response?.data?.value !== true) throw new Error(")
    expect(VIEW_SRC).toContain("await qc.invalidateQueries({ queryKey: ['r29', 'approval', 'cc'] })")
    expect(VIEW_SRC).toContain("markError.value = describeListError('标记已读失败', error)")
    // t563：错误态用共享 AsyncState（role=alert 在组件内）；标记已读失败原本无重试按钮。
    expect(VIEW_SRC).toContain('<AsyncState v-if="markError"')
    expect(VIEW_SRC).toContain('本列表只含未处理的待阅记录，标记已读后将从列表移出。')
    expect(VIEW_SRC, '不得再声称按 xread 显示已读状态').not.toContain('已读状态按记录 xread 显示')
  })

  it('4 运行时：点标记已读 → 真发 PUT 并 invalidate 抄送读端', async () => {
    const { host, app } = await mountCc()
    markButton(host).click()
    for (let i = 0; i < 20; i++) { await Promise.resolve(); await nextTick() }
    const puts = H.calls.filter((c) => c.verb === 'put')
    expect(puts).toEqual([{ verb: 'put', path: READ_PUT, body: undefined }])
    expect(H.invalidated).toEqual([['r29', 'approval', 'cc']])
    app.unmount(); host.remove()
  })

  it('5 运行时：200+type=error → 显示后端原文、不重拉、不伪造成功', async () => {
    H.putResult = { type: 'error', message: 'read not found', prompt: 'com.x.base.core.project.exception.ExceptionEntityNotExist' }
    const { host, app } = await mountCc()
    markButton(host).click()
    for (let i = 0; i < 20; i++) { await Promise.resolve(); await nextTick() }
    expect(host.textContent ?? '').toContain('标记已读失败：read not found')
    expect(H.invalidated).toEqual([])
    expect(host.textContent ?? '').not.toContain('标记成功')
    app.unmount(); host.remove()
  })

  it('6 运行时：提交挂起时 busy 防重入，重复点击只发一次 PUT', async () => {
    H.putPending = true
    const { host, app } = await mountCc()
    const button = markButton(host)
    button.click()
    await nextTick()
    button.click()
    await nextTick()
    expect(H.calls.filter((c) => c.verb === 'put').length).toBe(1)
    H.resolvePut?.({ type: 'success', data: { value: true } })
    for (let i = 0; i < 10; i++) { await Promise.resolve(); await nextTick() }
    app.unmount(); host.remove()
  })
})
