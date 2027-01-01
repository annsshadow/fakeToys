// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R509 t79 抄送标记已读闭环：门面 PUT read/{id}/processing、页面标记入口 + busy 防重、
 * 成功后重拉列表、失败读后端原文不伪造成功。
 *
 * t805 契约断言转行为断言（见 note 2026-12-20-140）：原 it1 的源码文本守卫 + 内存变异
 * （facadeGuard/toContain listMyReads）与 it3 的 11 条源码文本断言已删除——它们被真挂载
 * 行为断言覆盖（门面调用用 it1、点击→PUT/invalidate 用 it3、失败原文用 it4、busy 用 it5、
 * 静态口径用 it6），元测试由外部注入反证覆盖。
 */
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
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const READ_PUT = '/processplatform/service/processing/read/cc-1/processing'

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
  it('1 门面运行时真发 PUT read/{id}/processing 且 id 编码（覆盖原 facadeGuard 源码守卫与 PUT→POST 元测试）', async () => {
    const facade = await import(FACADE)
    await (facade.approvalTaskService as any).markCcRead('a b/c')
    expect(H.calls).toEqual([{ verb: 'put', path: '/processplatform/service/processing/read/a%20b%2Fc/processing', body: undefined }])
  })

  it('2 门面 listMyReads 运行时真发 GET + 路径（覆盖原 listMyReads 源码文本断言）', async () => {
    const facade = await import(FACADE)
    await (facade.approvalTaskService as any).listMyReads(1, 20)
    expect(H.calls).toEqual([{ verb: 'get', path: '/processplatform/assemble/surface/read/list/my/paging/1/size/20' }])
  })

  it('3 真挂载：点标记已读 → 真发 PUT 且 invalidate 抄送读端（覆盖原 @click/markCcRead/invalidate 接线源码断言）', async () => {
    const { host, app } = await mountCc()
    markButton(host).click()
    for (let i = 0; i < 20; i++) { await Promise.resolve(); await nextTick() }
    const puts = H.calls.filter((c) => c.verb === 'put')
    expect(puts).toEqual([{ verb: 'put', path: READ_PUT, body: undefined }])
    // #644：标记已读后三份缓存（待阅/已办/已办计数）必须一起失效。
    expect(H.invalidated).toEqual([
      ['r29', 'approval', 'cc'],
      ['r29', 'approval', 'cc-done'],
      ['r29', 'approval', 'cc-done-count'],
    ])
    app.unmount(); host.remove()
  })

  it('4 真挂载：200+type=error → 显示后端原文、不重拉、不伪造成功（覆盖原 markError/describeListError 源码断言）', async () => {
    H.putResult = { type: 'error', message: 'read not found', prompt: 'com.x.base.core.project.exception.ExceptionEntityNotExist' }
    const { host, app } = await mountCc()
    markButton(host).click()
    for (let i = 0; i < 20; i++) { await Promise.resolve(); await nextTick() }
    expect(host.textContent ?? '').toContain('标记已读失败：read not found')
    expect(H.invalidated).toEqual([])
    expect(host.textContent ?? '').not.toContain('标记成功')
    app.unmount(); host.remove()
  })

  it('5 真挂载：200+value!==true → 不伪造成功（覆盖原 response.data.value!==true 抛错源码断言）', async () => {
    H.putResult = { type: 'success', data: { value: false } }
    const { host, app } = await mountCc()
    markButton(host).click()
    for (let i = 0; i < 20; i++) { await Promise.resolve(); await nextTick() }
    expect(host.textContent ?? '').toContain('标记已读失败：后端未确认标记已读（value !== true）')
    expect(H.invalidated).toEqual([])
    expect(host.textContent ?? '').not.toContain('标记成功')
    app.unmount(); host.remove()
  })

  it('6 真挂载：提交挂起时 busy 防重入 + 按钮文案/禁用由 DOM 断言（覆盖原 :disabled/markingId 文案源码断言）', async () => {
    H.putPending = true
    const { host, app } = await mountCc()
    const button = markButton(host)
    expect(button.textContent).toContain('标记已读')
    expect(button.disabled).toBe(false)
    button.click()
    await nextTick()
    expect(button.textContent).toContain('标记中…')
    expect(button.disabled).toBe(true)
    button.click()
    await nextTick()
    expect(H.calls.filter((c) => c.verb === 'put').length).toBe(1)
    H.resolvePut?.({ type: 'success', data: { value: true } })
    for (let i = 0; i < 10; i++) { await Promise.resolve(); await nextTick() }
    expect(button.disabled).toBe(false)
    app.unmount(); host.remove()
  })

  it('7 真挂载：静态说明文案可见 + 不含旧 xread 口径（覆盖原 toContain/not.toContain 文案源码断言）', async () => {
    const { host, app } = await mountCc()
    const text = host.textContent ?? ''
    expect(text).toContain('本列表只含未处理的待阅记录，标记已读后将从列表移出。')
    expect(text).not.toContain('已读状态按记录 xread 显示')
    app.unmount(); host.remove()
  })
})
