// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R510 t81 抄送已办页签：门面 readcompleted 读端两方法（列表 + 独立 count）、双页签默认待阅、
 * 已办三态与诚实空态、计数来自 count 端点而非页长；带反证（改路径或删 count 请求必须红）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string }>,
  doneRows: [{ id: 'rc-1', title: '已办标题', applicationName: '费用报销应用', processName: '报销审批流程', createTime: '2026-12-09 11:00', updateTime: '2026-12-09 12:00' }] as any[],
  doneCount: 7 as number,
  doneError: '' as string,
  readRows: [{ id: 'cc-1', title: '待阅标题', applicationName: '待阅应用', processName: '待阅流程', createTime: '2026-12-09 10:00' }] as any[],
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
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))

vi.mock('@oa4rust/sdk', () => ({
  ApiError: class ApiError extends Error {
    constructor(message: string) { super(message); this.name = 'ApiError' }
  },
  extractErrorMessage: (value: any) => String(value?.message ?? value?.prompt ?? ''),
  api: {
    get: (p: string) => {
      H.calls.push({ verb: 'get', path: p })
      if (p.indexOf('/readcompleted/list/my/paging/') >= 0) {
        if (H.doneError) return Promise.reject(new Error(H.doneError))
        return Promise.resolve({ type: 'success', data: { data: H.doneRows, count: H.doneRows.length } })
      }
      if (p.indexOf('/readcompleted/list/count/application') >= 0) return Promise.resolve({ type: 'success', data: [], count: H.doneCount })
      return Promise.resolve({ type: 'success', data: { data: H.readRows, count: H.readRows.length } })
    },
    post: (p: string) => { H.calls.push({ verb: 'post', path: p }); return Promise.resolve({ data: {} }) },
    put: (p: string) => { H.calls.push({ verb: 'put', path: p }); return Promise.resolve({ data: {} }) },
    delete: (p: string) => { H.calls.push({ verb: 'delete', path: p }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: { unique: 'u-1' } } }),
}))

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ApprovalCcView.vue')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const VIEW_SRC = readFileSync(VIEW, 'utf8')
const FACADE_SRC = readFileSync(FACADE, 'utf8')
const DONE_LIST = '/processplatform/assemble/surface/readcompleted/list/my/paging/1/size/20'
const DONE_COUNT = '/processplatform/assemble/surface/readcompleted/list/count/application'

/** 反证用纯谓词：真实源码必须命中；改路径 / 删 count 方法必须失守。 */
function facadeGuard(src: string): boolean {
  const list = src.indexOf('listMyReadCompleted: (page: number, size: number) =>') >= 0 &&
    src.indexOf('guardEnvelope(api.get(`${SURFACE}/readcompleted/list/my/paging/${page}/size/${size}`))') >= 0
  const count = src.indexOf('countMyReadCompleted: () =>') >= 0 &&
    src.indexOf('guardEnvelope(api.get(`${SURFACE}/readcompleted/list/count/application`))') >= 0
  return list && count
}

function viewGuard(src: string): boolean {
  return src.indexOf("const tab = ref<'pending' | 'done'>('pending')") >= 0 &&
    src.indexOf('approvalTaskService.listMyReadCompleted(donePage.value, donePageSize.value)') >= 0 &&
    src.indexOf('approvalTaskService.countMyReadCompleted()') >= 0 &&
    src.indexOf("enabled: computed(() => tab.value === 'done')") >= 0 &&
    src.indexOf('暂无抄送已办记录') >= 0
}

async function mountCc() {
  const { default: View } = await import('./ApprovalCcView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, slots: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  await settle()
  return { host, app }
}
async function settle() { for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() } }
function tabButton(host: HTMLElement, label: string): HTMLButtonElement {
  const button = Array.from(host.querySelectorAll('button')).find((b) => (b.textContent ?? '').trim() === label)
  if (!button) throw new Error('未找到页签按钮：' + label)
  return button as HTMLButtonElement
}

beforeEach(() => {
  H.calls.length = 0
  H.doneRows = [{ id: 'rc-1', title: '已办标题', applicationName: '费用报销应用', processName: '报销审批流程', createTime: '2026-12-09 11:00', updateTime: '2026-12-09 12:00' }]
  H.doneCount = 7
  H.doneError = ''
  H.readRows = [{ id: 'cc-1', title: '待阅标题', applicationName: '待阅应用', processName: '待阅流程', createTime: '2026-12-09 10:00' }]
})

describe('R510 t81 抄送已办页签：门面 readcompleted 读端 + 双页签 + 独立 count', () => {
  it('1 门面只新增两个 readcompleted 方法且路径为真实注册字面量（反证：改路径或删 count 必须红）', () => {
    expect(facadeGuard(FACADE_SRC), '真实门面必须命中守卫').toBe(true)
    expect(facadeGuard(FACADE_SRC.replace('readcompleted/list/my/paging/${page}/size/${size}', 'read/list/my/paging/${page}/size/${size}')), '已办列表改回待阅路径后必须失守').toBe(false)
    expect(facadeGuard(FACADE_SRC.replace('countMyReadCompleted: () =>', 'countMyReadCompletedRenamed: () =>')), '删掉 count 方法后必须失守').toBe(false)
    const aStart = FACADE_SRC.indexOf('export const approvalTaskService')
    const aBlock = FACADE_SRC.slice(aStart, FACADE_SRC.indexOf('\n}', aStart))
    expect(aBlock, 'listMyReads 被改').toContain('listMyReads:')
    expect(aBlock, 'markCcRead 被改').toContain('markCcRead:')
  })

  it('2 门面运行时真发列表与 count 两条 GET', async () => {
    const facade = await import(FACADE)
    const svc = facade.approvalTaskService as any
    await svc.listMyReadCompleted(2, 10)
    await svc.countMyReadCompleted()
    expect(H.calls).toEqual([
      { verb: 'get', path: '/processplatform/assemble/surface/readcompleted/list/my/paging/2/size/10' },
      { verb: 'get', path: DONE_COUNT },
    ])
  })

  it('3 视图双页签默认待阅、已办查询与 count 独立、空态诚实（反证：默认页签改成已办必须红）', () => {
    expect(viewGuard(VIEW_SRC), '真实视图必须命中守卫').toBe(true)
    expect(viewGuard(VIEW_SRC.replace("ref<'pending' | 'done'>('pending')", "ref<'pending' | 'done'>('done')")), '默认页签改成已办后必须失守').toBe(false)
    expect(viewGuard(VIEW_SRC.replace('approvalTaskService.countMyReadCompleted()', 'approvalTaskService.listMyReadCompleted(1, 20)')), '去掉独立 count 后必须失守').toBe(false)
    expect(VIEW_SRC).toContain('role="tablist"')
    expect(VIEW_SRC).toContain("switchTab('pending')")
    expect(VIEW_SRC).toContain("switchTab('done')")
  })

  it('4 运行时：默认待阅不渲染已办；切页签后已办行按真字段显示，计数来自 count 端点不是页长', async () => {
    const { host, app } = await mountCc()
    expect(host.querySelector('[data-testid="approval-cc-done"]'), '默认页签不应渲染已办区块').toBeNull()
    tabButton(host, '抄送已办').click()
    await settle()
    const row = host.querySelector('[data-testid="approval-cc-done-row"]')?.textContent ?? ''
    expect(row).toContain('已办标题')
    expect(row).toContain('费用报销应用')
    expect(row).toContain('报销审批流程')
    expect(row).toContain('2026-12-09 11:00')
    expect(row).toContain('rc-1')
    expect(row, '状态必须中文化').toContain('已完成')
    expect(row).not.toContain('completed')
    expect(host.textContent ?? '', '总数必须取 count 端点的 7').toContain('共 7 条')
    expect(host.textContent ?? '', '不得把本页行数当总数').not.toContain('共 1 条')
    expect(H.calls.filter((c) => c.path === DONE_LIST).length, '已办列表必须独立请求').toBe(1)
    expect(H.calls.filter((c) => c.path === DONE_COUNT).length, 'count 必须独立请求').toBe(1)
    expect(H.calls.filter((c) => c.verb !== 'get').length, '读页签不得发写请求').toBe(0)
    app.unmount(); host.remove()
  })

  it('5 运行时：已办为空显示诚实空态', async () => {
    H.doneRows = []
    const { host, app } = await mountCc()
    tabButton(host, '抄送已办').click()
    await settle()
    expect(host.textContent ?? '').toContain('暂无抄送已办记录')
    app.unmount(); host.remove()
  })

  it('6 运行时：已办加载失败显示后端原文与重试，不伪造行', async () => {
    H.doneError = '无权限访问抄送已办'
    const { host, app } = await mountCc()
    tabButton(host, '抄送已办').click()
    await settle()
    expect(host.textContent ?? '').toContain('抄送已办加载失败：无权限访问抄送已办')
    expect(host.textContent ?? '').toContain('重试')
    expect(host.querySelector('[data-testid="approval-cc-done-row"]'), '失败不得渲染行').toBeNull()
    app.unmount(); host.remove()
  })
})
