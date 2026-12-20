// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R536（t162）：「我发起的审批」显示事项状态，已完成事项禁用催办。
 *
 * 依赖 t161：后端 work_list_my 每行新增 workStatus（completed / pending / 空串）。
 * 状态中文字典唯一来源是 utils/taskStatus.ts，视图以 `taskStatusText as statusLabel` 引入，不建第二份字典。
 * 反证（必须判红）：① 去掉状态列；② 去掉 :disabled；③ 把空状态推断成「进行中」。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { TASK_STATUS_LABELS, taskStatusText } from '../utils/taskStatus'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()


const H = vi.hoisted(() => ({
  works: [] as Record<string, unknown>[],
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.includes('/processplatform/service/processing/get/')) return Promise.resolve({ data: { tasks: [] }, type: 'success', message: '' })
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
function statusText(row: HTMLElement): string { return (row.querySelector('[data-testid="started-work-status"]')?.textContent ?? '').trim() }
function buttonByText(root: ParentNode, label: string): HTMLButtonElement | null {
  return Array.from(root.querySelectorAll('button')).find((b) => b.textContent?.trim() === label) as HTMLButtonElement | undefined ?? null
}

/** 正向守卫：状态列存在、位于发起时间与操作之间，且按名取值经 statusLabel 中文化。 */
function guardStatusColumn(src: string): void {
  const head = src.slice(src.indexOf('<thead>'), src.indexOf('</thead>'))
  const time = head.indexOf('<th>发起时间</th>')
  const status = head.indexOf('<th>状态</th>')
  const action = head.indexOf('<th>操作</th>')
  if (time < 0 || status < 0 || action < 0 || !(time < status && status < action)) throw new Error('状态列缺失或不在发起时间与操作之间')
  if (!src.includes('statusLabel(workStatusOf(w))')) throw new Error('状态列未按名取值并经 statusLabel 中文化')
  if (!src.includes('String(w.workStatus ?? w.work_status ?? \'\')')) throw new Error('状态列未按名取 w.workStatus 并回落 w.work_status')
}

/** 正向守卫：催办禁用走 :disabled，@click 原样；抄送不受状态影响。 */
function guardUrgeDisabled(src: string): void {
  const urge = /<button[^>]*@click="urge\(w\)"[^>]*>/.exec(src)
  if (!urge) throw new Error('催办按钮缺失或 @click 被改')
  if (!urge[0].includes(':disabled="isWorkCompleted(w)"')) throw new Error('已完成行催办未禁用')
  const cc = /<button[^>]*@click="openCc\(w\)"[^>]*>/.exec(src)
  if (!cc) throw new Error('抄送按钮缺失')
  if (cc[0].includes('disabled')) throw new Error('抄送按钮被状态影响')
}

/** 正向守卫：空状态必须回落「—」，不得推断成任何中文状态。 */
function guardEmptyStatusNotInferred(src: string): void {
  const m = /function workStatusOf\(w: StartedRow\): string \{ return (.*?) \}/.exec(src)
  if (!m) throw new Error('找不到 workStatusOf')
  const value = String(new Function('w', 'return (' + m[1] + ')')({}))
  const label = taskStatusText(value)
  if (label !== '—') throw new Error('空状态被显示为：' + label)
}

const noStatusColumn = SRC.replace('<th>状态</th>', '').replace('<td data-testid="started-work-status">{{ statusLabel(workStatusOf(w)) }}</td>', '')
const noDisabled = SRC.replace(' :disabled="isWorkCompleted(w)"', '')
const inferActive = SRC.replace("String(w.workStatus ?? w.work_status ?? '')", "String(w.workStatus ?? w.work_status ?? 'active')")

beforeEach(() => {
  H.works = [
    { id: 'work-done', title: '已完成事项', workStatus: 'completed' },
    { id: 'work-pending', title: '待处理事项', workStatus: 'pending' },
    { id: 'work-unknown', title: '无状态事项' },
    { id: 'work-snake', title: '蛇形键事项', work_status: 'completed' },
  ]
})

describe('R536 「我发起的审批」状态列与催办禁用：正向', () => {
  it('①状态列按名取值：completed/pending 中文化，空值回落「—」，蛇形键兼容', async () => {
    const { host, app } = await mountView()
    await settle(host)
    const rows = rowList(host)
    expect(rows).toHaveLength(4)
    expect(rows.map(statusText)).toEqual(['已完成', '待处理', '—', '已完成'])
    app.unmount(); host.remove()
  })

  it('②已完成行催办按钮 disabled 且给出可见原因；未完成行不变；抄送不受影响', async () => {
    const { host, app } = await mountView()
    await settle(host)
    const rows = rowList(host)
    const urge = rows.map((r) => buttonByText(r, '催办'))
    expect(urge.map((b) => b?.disabled)).toEqual([true, false, false, true])
    expect(rows[0].querySelector('[data-testid="started-work-urge-blocked"]')?.textContent).toContain(normSrc('已完成，无需催办'))
    expect(rows[1].querySelector('[data-testid="started-work-urge-blocked"]')).toBeNull()
    expect(rows[2].querySelector('[data-testid="started-work-urge-blocked"]')).toBeNull()
    expect(urge[0]?.getAttribute('title')).toBe('已完成，无需催办')
    for (const row of rows) expect(buttonByText(row, '抄送')?.disabled, '抄送不得被状态禁用').toBe(false)
    app.unmount(); host.remove()
  })

  it('③源码：状态列在发起时间与操作之间，且以 taskStatusText as statusLabel 复用唯一定义', () => {
    expect(() => guardStatusColumn(SRC)).not.toThrow()
    expect(normSrc(SRC)).toContain("import { taskStatusText as statusLabel } from '../utils/taskStatus'")
    expect(SRC, '不得新建第二份状态字典').not.toMatch(/const [A-Z_]*STATUS[A-Z_]*\s*(?::[^=]+)?=\s*\{/)
  })

  it('④源码：@click="urge(w)" 逐字保留，禁用走 :disabled，抄送按钮无 disabled', () => {
    expect(normSrc(SRC)).toContain(normSrc('@click="urge(w)"'))
    expect(() => guardUrgeDisabled(SRC)).not.toThrow()
  })

  it('⑤taskStatus.ts 已覆盖 work_status 实际取值，无需补映射', () => {
    expect(TASK_STATUS_LABELS.completed).toBe('已完成')
    expect(TASK_STATUS_LABELS.pending).toBe('待处理')
    expect(taskStatusText('completed')).toBe('已完成')
    expect(taskStatusText('pending')).toBe('待处理')
    expect(taskStatusText('')).toBe('—')
  })
})

describe('R536 变异反证', () => {
  it('⑥去掉状态列 → 判红', () => {
    expect(noStatusColumn).not.toBe(SRC)
    expect(() => guardStatusColumn(noStatusColumn)).toThrow(/状态列缺失/)
  })

  it('⑦去掉 :disabled → 判红', () => {
    expect(noDisabled).not.toBe(SRC)
    expect(() => guardUrgeDisabled(noDisabled)).toThrow(/已完成行催办未禁用/)
  })

  it('⑧把空值推断成「进行中」→ 判红', () => {
    expect(inferActive).not.toBe(SRC)
    expect(() => guardEmptyStatusNotInferred(inferActive)).toThrow(/空状态被显示为：进行中/)
  })
})
