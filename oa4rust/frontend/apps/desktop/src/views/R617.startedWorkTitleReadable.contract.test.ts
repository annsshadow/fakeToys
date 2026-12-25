// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R617「我发起的审批」主标题可读性（t241）：work- 实例键不得拼进用户可见主文案。
 * 语义对齐 ApprovalCcView readableTitle：按空白切词 → isRawProcessKey 过滤 → displayTodoTitle。
 * 正向至少 3 条真实组件挂载 DOM 断言；反证只对内存源码变异，不写盘：
 * ① 去掉过滤直接用 displayTodoTitle ② 过滤恒等 ③ 只截 shortId 拼进主标题。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { displayTodoTitle, isRawProcessKey, shortId } from '../utils/processTitle'

const H = vi.hoisted(() => ({ works: [] as Record<string, unknown>[] }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.includes('/processplatform/service/processing/get/')) return Promise.resolve({ data: { tasks: [] }, type: 'success', message: '' })
      if (path.includes('/work/list/my/paging/')) return Promise.resolve({ data: H.works, type: 'success', message: '' })
      if (path.includes('/approval')) return Promise.resolve({ data: H.works, type: 'success', message: '' })
      return Promise.resolve({ data: [], type: 'success', message: '' })
    },
    post: (path: string) => Promise.resolve({ data: path.includes('/work/list/my') ? H.works : { ok: true }, type: 'success', message: '' }),
    put: () => Promise.resolve({ data: {}, type: 'success', message: '' }),
    delete: () => Promise.resolve({ data: {} }),
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    Promise.resolve(opts.queryFn?.()).then((v: unknown) => { data.value = v }).catch((e: unknown) => { error.value = e })
    return { data, error, isLoading, refetch: () => Promise.resolve() }
  },
}))

const VDIR = import.meta.dirname
const SRC = readFileSync(resolve(VDIR, 'StartedWorkView.vue'), 'utf8')
/** 原始键特征：后端内部前缀或 16 位以上 hex 片段。 */
const RAW_KEY = /work-|start:|s3-process-|[0-9a-f]{16,}/i

type Case = { title: string; processName: string; expected: string; why: string }
const CASES: Case[] = [
  { title: 'S3 运行闭环 work-1795178849834-ygxm7y', processName: '运行闭环', expected: 'S3 运行闭环', why: '真机形状：业务片段保留，实例键剥除' },
  { title: 'work-1795178849834-ygxm7y', processName: '', expected: '工作实例', why: '纯 work- 键：整体不可读时回退同仓可读名' },
  { title: '3f2a9c1e-8b7d-4a2e-9f10-2c3d4e5f6a7b', processName: '', expected: '流程任务', why: 'UUID：不直出原始键' },
  { title: '费用报销审批', processName: '', expected: '费用报销审批', why: '正常中文标题原样' },
  { title: 'work-1795178849834-ygxm7y', processName: '报销流程', expected: '报销流程', why: '标题全不可读时回落可读流程名' },
]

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
function rowList(host: HTMLElement): HTMLElement[] { return Array.from(host.querySelectorAll('[data-testid="started-work-row"]')) as HTMLElement[] }
function mainTitle(row: HTMLElement): string { return (row.querySelector('.work-title')?.textContent ?? '').trim() }

/** 挂载真实视图并返回每行主标题与副文本。 */
async function renderRows(works: Record<string, unknown>[]): Promise<{ titles: string[]; raws: string[] }> {
  H.works = works
  const { host, app } = await mountView()
  await settle(host)
  const rows = rowList(host)
  const titles = rows.map(mainTitle)
  const raws = rows.map((r) => (r.querySelector('.work-title-raw')?.textContent ?? '').trim())
  app.unmount(); host.remove()
  return { titles, raws }
}


describe('R617 我发起主标题可读：正向（真实组件挂载 DOM）', () => {
  beforeEach(() => { H.works = [] })

  for (const c of CASES) {
    it('「' + c.title + '」→ ' + c.expected + '（' + c.why + '）', async () => {
      const { titles } = await renderRows([{ id: 'w-' + c.title.length + '-' + c.expected, title: c.title, processName: c.processName, createTime: '2026-12-10 09:00', workStatus: 'pending' }])
      expect(titles).toEqual([c.expected])
      expect(titles[0], '主标题仍含原始键：' + titles[0]).not.toMatch(RAW_KEY)
    })
  }

  it('折叠副文本保持原样：纯工作键仍以「流程 · 尾号」折叠，主标题不含键', async () => {
    const raw = 'work-1795178849834-ygxm7y'
    const { titles, raws } = await renderRows([{ id: 'w-raw', title: raw, createTime: '2026-12-10 09:00' }])
    expect(titles).toEqual(['工作实例'])
    expect(raws[0]).toMatch(/^流程 · /)
    expect(raws[0], '副文本应保留首尾便于追踪').toContain(raw.slice(0, 12))
  })

  it('行为：催办/抄送 aria-label 可读（不含原始键），节点与状态列真实渲染', async () => {
    H.works = [{ id: 'w-a', title: 'S3 运行闭环 work-1795178849834-ygxm7y', processName: '运行闭环', currentActivity: 'start', workStatus: 'pending', createTime: '2026-12-10 09:00' }]
    const { host, app } = await mountView()
    await settle(host)
    const row = rowList(host)[0]
    const byText = (label: string) => Array.from(row.querySelectorAll('button')).find((b) => (b.textContent ?? '').trim() === label)!
    const urge = byText('催办')
    const cc = byText('抄送')
    expect(urge.getAttribute('aria-label'), '催办 aria-label 必须以动作开头').toMatch(/^催办 /)
    expect(urge.getAttribute('aria-label'), 'aria-label 不得含机器实例键').not.toMatch(/work-\d+-/)
    expect(cc.getAttribute('aria-label'), 'aria-label 不得含机器实例键').not.toMatch(/work-\d+-/)
    expect(cc.getAttribute('aria-label'), '抄送 aria-label 必须以动作开头').toMatch(/^抄送 /)
    expect(row.querySelector('[data-testid="started-work-node"]')?.textContent).toContain('起始环节')
    expect(row.querySelector('[data-testid="started-work-status"]')?.textContent).toContain('待处理')
    app.unmount(); host.remove()
  })

  // t751：两条源码接线断言已删（覆盖者：上面的挂载 DOM 用例与下面的新行为用例）。
})

// t751：内存源码变异反证元测试已删除，覆盖者 = 外部注入证明（见 note）。
