// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t76 抄送写入口契约：x_read 只有读端没有写入口，「抄送我的」永远为空。
 * 门面只新增 addCcPersons → POST /processplatform/service/processing/read/work/{workId}；
 * 「我发起的审批」页有抄送面板、busy 防重入、成功区分 createdList/existList、失败透传后端原文（403/404 不吞）。
 * 反证：门面方法名或路径被改错时，源码守卫必须失守。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body?: unknown }>,
  invalidated: [] as unknown[][],
  works: [] as Record<string, unknown>[],
  people: [] as Record<string, unknown>[],
  readResponse: null as unknown,
  readReject: '',
  holdRead: false,
  releaseRead: null as null | ((value: unknown) => void),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path })
      if (path.includes('/work/list/my/paging/')) return Promise.resolve({ data: H.works, type: 'success', message: '' })
      return Promise.resolve({ data: [], type: 'success', message: '' })
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ method: 'post', path, body })
      if (path.includes('/read/work/')) {
        if (H.readReject) return Promise.reject(new Error(H.readReject))
        if (H.holdRead) return new Promise((resolve) => { H.releaseRead = resolve })
        return Promise.resolve(H.readResponse)
      }
      if (path.includes('/person/list/filter/')) return Promise.resolve({ data: H.people, type: 'success', message: '' })
      if (path.includes('/work/list/my')) return Promise.resolve({ data: H.works, type: 'success', message: '' })
      return Promise.resolve({ data: {}, type: 'success', message: '' })
    },
    put: (path: string, body?: unknown) => { H.calls.push({ method: 'put', path, body }); return Promise.resolve({ data: {}, type: 'success', message: '' }) },
    delete: (path: string) => { H.calls.push({ method: 'delete', path }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { value: { user: { unique: 'current-user' } } } }),
  ApiError: class ApiError extends Error {
    constructor(message: string, code?: number, payload?: unknown) { super(message); this.name = 'ApiError'; void code; void payload }
  },
  extractErrorMessage: (value: unknown) => String((value as { message?: unknown })?.message ?? (value as { prompt?: unknown })?.prompt ?? ''),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQueryClient: () => ({
    invalidateQueries: (opts: { queryKey?: unknown[] }) => { H.invalidated.push(opts.queryKey ?? []); return Promise.resolve() },
  }),
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    Promise.resolve()
      .then(() => opts.queryFn?.())
      .then((value: unknown) => { data.value = value })
      .catch((reason: unknown) => { error.value = reason })
    return { data, error, isLoading, refetch: () => Promise.resolve() }
  },
}))

const VDIR = import.meta.dirname
const VIEW = readFileSync(resolve(VDIR, 'StartedWorkView.vue'), 'utf8')
const FACADE_PATH = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const FACADE_SRC = readFileSync(FACADE_PATH, 'utf8')
const READ_ANCHOR = 'api.post(`/processplatform/service/processing/read/work/${encodeURIComponent(workId)}`, { personList })'
const READ_PATH = '/processplatform/service/processing/read/work/work-9'

function facadeBlock(): string {
  const start = FACADE_SRC.indexOf('export const approvalTaskService')
  const end = FACADE_SRC.indexOf('\n}', start)
  return FACADE_SRC.slice(start, end)
}

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./StartedWorkView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 80; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}
async function settle(host: HTMLElement, n = 200): Promise<void> { void host; for (let i = 0; i < n; i++) { await Promise.resolve(); await nextTick() } }
function click(node: Element | null): void { (node as HTMLElement).dispatchEvent(new MouseEvent('click', { bubbles: true })) }
function buttonByText(host: ParentNode, label: string): HTMLElement | null {
  return [...host.querySelectorAll('button')].find((b) => b.textContent?.trim() === label) as HTMLElement | undefined ?? null
}
async function openCcPanel(host: HTMLElement): Promise<void> {
  const row = host.querySelector('[data-testid="started-work-row"]')
  expect(row, '发起事项行必须渲染').not.toBeNull()
  click(buttonByText(row as ParentNode, '抄送'))
  await settle(host)
  expect(host.querySelector('[data-testid="started-work-cc"]'), '抄送面板必须打开').not.toBeNull()
}
async function pickPerson(host: HTMLElement, keyword: string): Promise<void> {
  const input = host.querySelector('.organization-selector input') as HTMLInputElement | null
  expect(input, '人员搜索框必须渲染').not.toBeNull()
  input!.value = keyword
  input!.dispatchEvent(new Event('input'))
  const form = host.querySelector('.organization-selector form') as HTMLFormElement | null
  expect(form, '人员搜索表单必须渲染').not.toBeNull()
  form!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
  await settle(host)
  const item = host.querySelector('.result-item') as HTMLElement | null
  expect(item, '搜索结果必须渲染').not.toBeNull()
  click(item)
  await settle(host)
}
const readCalls = () => H.calls.filter((c) => c.path.includes('/read/work/'))
const statusText = (host: HTMLElement): string => String(host.querySelector('[data-testid="started-work-cc-status"]')?.textContent ?? '')

beforeEach(() => {
  H.calls.length = 0
  H.invalidated.length = 0
  H.works = [{ id: 'work-9', title: '报销审批' }]
  H.people = [{ id: 'p-1', name: '张三', unitId: 'u-1' }]
  H.readResponse = { type: 'success', data: { value: true, createdList: [{ id: 'read-1', person: 'p-1' }], existList: [] } }
  H.readReject = ''
  H.holdRead = false
  H.releaseRead = null
})

describe('t76 抄送写入口：门面只新增一个方法 + 页面真写闭环', () => {
  it('① 门面源码守卫：addCcPersons 命中已注册 POST read/work/{workId}，既有 listMyReads 未动', () => {
    const block = facadeBlock()
    expect(block, 'approvalTaskService 门面缺失').not.toBe('')
    expect(block, '未新增 addCcPersons').toContain('addCcPersons: (workId: string, personList: string[])')
    expect(block, '抄送路径不是已注册的 read/work/{workId}').toContain(READ_ANCHOR)
    expect(block, '既有 listMyReads 被删或改').toContain('listMyReads: (page: number, size: number)')
    expect(block, '既有 listMyReads 路径被改').toContain('read/list/my/paging/')
  })

  it('② 门面运行时：addCcPersons 真发 POST read/work/{workId}，body 为 { personList }', async () => {
    const { approvalTaskService } = await import(FACADE_PATH)
    await approvalTaskService.addCcPersons('work-9', ['p-1'])
    expect(H.calls).toEqual([{ method: 'post', path: READ_PATH, body: { personList: ['p-1'] } }])
  })

  it('③ 页面源码守卫：抄送入口、面板、busy 防重入、原文失败、读端失效、不直连 api', () => {
    expect(VIEW, '行内抄送入口缺失').toContain('@click="openCc(w)"')
    expect(VIEW, '抄送面板缺失').toContain('data-testid="started-work-cc"')
    expect(VIEW, '抄送未走门面').toContain('approvalTaskService.addCcPersons(')
    expect(VIEW, '人员来源未走 orgPersonService').toContain('orgPersonService.searchPeople(')
    expect(VIEW, 'busy 未禁用提交').toContain(':disabled="ccBusy"')
    expect(VIEW, 'busy 未防重入').toContain('if (ccBusy.value) return')
    expect(VIEW, '未校验 value!==true').toContain('payload?.value !== true')
    expect(VIEW, '成功提示未区分 createdList').toContain('createdList')
    expect(VIEW, '成功提示未区分 existList').toContain('existList')
    expect(VIEW, '失败未透传后端原文').toContain("describeFailure('抄送失败', error)")
    expect(VIEW, '未失效抄送读端 queryKey').toContain("invalidateQueries({ queryKey: ['r29', 'approval', 'cc'] })")
    expect(VIEW.indexOf('>催办</button>'), '催办按钮必须仍在抄送之前（Rt14 依赖行内首个按钮）').toBeLessThan(VIEW.indexOf('>抄送</button>'))
  })

  it('④ 运行时：选人后确认 → 真发抄送，成功提示按 createdList 计数并失效读端', async () => {
    const { host, app } = await mountView()
    await openCcPanel(host)
    await pickPerson(host, '张')
    click(buttonByText(host, '确认抄送'))
    await settle(host)
    expect(readCalls()).toHaveLength(1)
    expect(readCalls()[0]).toEqual({ method: 'post', path: READ_PATH, body: { personList: ['p-1'] } })
    expect(statusText(host)).toContain('已抄送 1 人')
    expect(H.invalidated.some((key) => key.join('|') === 'r29|approval|cc'), '读端 queryKey 未失效').toBe(true)
    app.unmount(); host.remove()
  })

  it('⑤ 运行时：全部已在抄送中 → 提示区分 existList，不谎报新增', async () => {
    H.readResponse = { type: 'success', data: { value: true, createdList: [], existList: ['p-1', 'p-2'] } }
    const { host, app } = await mountView()
    await openCcPanel(host)
    await pickPerson(host, '张')
    click(buttonByText(host, '确认抄送'))
    await settle(host)
    expect(statusText(host)).toContain('未新增抄送')
    expect(statusText(host)).toContain('2 人此前已在抄送中')
    expect(statusText(host)).not.toContain('已抄送 2 人')
    app.unmount(); host.remove()
  })

  it('⑥ 运行时：type=error / value!==true / 403 / 404 都显示后端原文且不显示成功', async () => {
    const { host, app } = await mountView()
    await openCcPanel(host)
    await pickPerson(host, '张')

    H.readResponse = { type: 'error', message: '当前用户不是该事项的发起人' }
    click(buttonByText(host, '确认抄送'))
    await settle(host)
    expect(statusText(host)).toContain('当前用户不是该事项的发起人')
    expect(statusText(host)).not.toContain('已抄送')

    H.readResponse = { type: 'success', data: { value: false, message: '工作不存在' } }
    click(buttonByText(host, '确认抄送'))
    await settle(host)
    expect(statusText(host)).toContain('工作不存在')
    expect(statusText(host)).not.toContain('已抄送')

    H.readReject = '403 Forbidden：不是该事项的发起人'
    click(buttonByText(host, '确认抄送'))
    await settle(host)
    expect(statusText(host)).toContain('403 Forbidden')

    H.readReject = '404 Not Found：该事项不存在'
    click(buttonByText(host, '确认抄送'))
    await settle(host)
    expect(statusText(host)).toContain('404 Not Found')
    expect(statusText(host)).not.toContain('已抄送')
    app.unmount(); host.remove()
  })

  it('⑦ 运行时：提交挂起时 busy 防重入，重复点击只发一次', async () => {
    H.holdRead = true
    const { host, app } = await mountView()
    await openCcPanel(host)
    await pickPerson(host, '张')
    click(buttonByText(host, '确认抄送'))
    await settle(host, 40)
    click(buttonByText(host, '提交中…'))
    await settle(host, 40)
    expect(readCalls()).toHaveLength(1)
    H.releaseRead?.(H.readResponse)
    H.holdRead = false
    await settle(host)
    expect(statusText(host)).toContain('已抄送 1 人')
    app.unmount(); host.remove()
  })

  it('⑧ 运行时：不选人也能取消，取消后零抄送请求', async () => {
    const { host, app } = await mountView()
    await openCcPanel(host)
    click(buttonByText(host, '取消'))
    await settle(host)
    expect(host.querySelector('[data-testid="started-work-cc"]')).toBeNull()
    expect(readCalls()).toHaveLength(0)
    app.unmount(); host.remove()
  })

  it('⑨ 反证：门面方法名或路径被改错时，①的源码守卫必须失守', () => {
    expect(FACADE_SRC).toContain(READ_ANCHOR)
    const renamed = FACADE_SRC.replace('addCcPersons:', 'addCcPerson:')
    expect(renamed, '方法名未命中，反证无效').not.toBe(FACADE_SRC)
    expect(renamed, '改名后守卫仍通过').not.toContain('addCcPersons: (workId: string, personList: string[])')
    const repathed = FACADE_SRC.replace('/read/work/${encodeURIComponent(workId)}', '/read/works/${encodeURIComponent(workId)}')
    expect(repathed, '路径未命中，反证无效').not.toBe(FACADE_SRC)
    expect(repathed, '改路径后守卫仍通过').not.toContain(READ_ANCHOR)
  })
})
