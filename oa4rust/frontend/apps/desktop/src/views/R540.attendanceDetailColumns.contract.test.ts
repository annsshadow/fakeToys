// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R540（t169）考勤明细列诚实性契约：
 *  - 姓名列保持 personName||name||'—'（t168 后端已回填 personName）；
 *  - 上班/下班/工时三列渲染后端真实值：无值时保留 '—'，不伪造（工时带中文单位）；
 *  - 有明细行时出现一条 role=note + data-testid 的说明，空态不出现。
 * 正向 5 条 + 变异反证 3 条（每条反证断言真实的失败输出）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({ rows: [] as any[] }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) =>
      Promise.resolve(path.includes('attendancedetail/filter/list') ? { type: 'success', data: H.rows, count: H.rows.length } : { type: 'success', data: [] }),
    post: () => Promise.resolve({ type: 'success', data: {} }),
    put: () => Promise.resolve({ type: 'success', data: {} }),
    delete: () => Promise.resolve({ type: 'success', data: {} }),
  },
  useSession: () => ({ state: { user: { unique: 'admin', roles: ['admin'] } }, hasRole: () => true }),
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'admin', roles: ['admin'] } }, hasRole: () => true }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() } catch (err) { error.value = err } finally { isLoading.value = false }
    })
    return { data, error, isLoading, isError: ref(false), refetch: () => {} }
  },
  useMutation: () => ({ mutate: () => {}, mutateAsync: async () => ({}), isPending: ref(false) }),
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

const VIEW = resolve(import.meta.dirname, 'AttendanceApp.vue')
const SRC = readFileSync(VIEW, 'utf8')
const NOTE_TEXT = '考勤明细记录出勤日期与状态；上班/下班时间与工时来自当天的移动端打卡记录，没有打卡记录时显示「—」。'
const NOTE_TESTID = 'attendance-detail-source-note'
const COLUMNS = ["{{r.checkInTime||'—'}}", "{{r.checkOutTime||'—'}}", "{{workHoursText(r.workHours)}}"]

function noteLine(src: string): string {
  return src.split('\n').find((line) => line.includes(NOTE_TESTID)) ?? ''
}

/** 正向守卫：说明行存在、带 role=note、不被逐行渲染，且位于明细行之后。 */
function guardNote(src: string): void {
  const line = noteLine(src)
  if (!line) throw new Error('说明行缺失')
  if (!line.includes('role="note"')) throw new Error('说明行缺少 role=note')
  if (line.includes('v-for')) throw new Error('说明行被逐行渲染')
  if (!line.includes(NOTE_TEXT)) throw new Error('说明行文案被改：' + line)
  const rowAt = src.indexOf('v-for="r in records"')
  const noteAt = src.indexOf(NOTE_TESTID)
  if (rowAt < 0 || noteAt < rowAt) throw new Error('说明行不在明细行之后')
}

/** 正向守卫：三列仍为 '—' 兜底，且没有伪造时间。 */
function guardColumns(src: string): void {
  const faked = src.match(/r\.checkInTime\|\|'(?!—)([^']+)'/)
  if (faked) throw new Error('列出现伪造值：' + faked[1])
  for (const cell of COLUMNS) if (!src.includes(cell)) throw new Error('列兜底被改：' + cell)
}

function failureOf(fn: () => void): string {
  try { fn(); return '' } catch (error) { return error instanceof Error ? error.message : String(error) }
}

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./AttendanceApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 80; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

beforeEach(() => { H.rows = [] })
afterEach(() => { document.body.innerHTML = '' })

describe('R540 考勤明细列诚实性：正向', () => {
  it('①三列仍用「—」兜底，未伪造任何值', () => {
    expect(() => guardColumns(SRC)).not.toThrow()
  })

  it('②说明行带 role=note 与 data-testid，且只出现一次、不在行内', () => {
    expect(() => guardNote(SRC)).not.toThrow()
    expect(SRC.split(NOTE_TESTID)).toHaveLength(2)
    expect(noteLine(SRC)).toContain('class="att-note"')
  })

  it('③表头六列文字与行内四个按钮零改动', () => {
    for (const label of ['姓名', '日期', '上班', '下班', '工时', '状态']) expect(SRC).toContain('>' + label + '</span>')
    for (const handler of ['detailInfo(r)', 'analyseOne(r)', 'archiveOne(r)', 'deleteDetail(r)']) expect(SRC).toContain('@click="' + handler + '"')
  })

  it('④运行时：喂一行明细，姓名显示张三、三列为「—」、说明行出现', async () => {
    H.rows = [{ id: 'd1', personId: 'p1', personName: '张三', date: '2026-11-20', status: 'normal' }]
    const { host, app } = await mountView()
    const row = host.querySelector('.tr') as HTMLElement
    expect(row).not.toBeNull()
    const tds = Array.from(row.querySelectorAll('.td')) as HTMLElement[]
    expect(tds[0].textContent?.trim()).toBe('张三')
    expect(tds[2].textContent?.trim()).toBe('—')
    expect(tds[3].textContent?.trim()).toBe('—')
    expect(tds[4].textContent?.trim()).toBe('—')
    const note = host.querySelector('[data-testid="' + NOTE_TESTID + '"]') as HTMLElement
    expect(note).not.toBeNull()
    expect(note.getAttribute('role')).toBe('note')
    expect(note.textContent?.trim()).toBe(NOTE_TEXT)
    expect(host.querySelectorAll('[data-testid="' + NOTE_TESTID + '"]')).toHaveLength(1)
    app.unmount()
  })

  it('⑤运行时：空数组时说明行不出现，空态保持原样', async () => {
    const { host, app } = await mountView()
    expect(host.querySelector('[data-testid="' + NOTE_TESTID + '"]')).toBeNull()
    expect(host.querySelector('[data-testid="attendance-empty-cta"]')).not.toBeNull()
    app.unmount()
  })
})

describe('R540 变异反证', () => {
  it('⑥删掉说明行 → 判红', () => {
    const mutated = SRC.replace(noteLine(SRC), '')
    expect(mutated).not.toBe(SRC)
    expect(failureOf(() => guardNote(mutated))).toBe('说明行缺失')
  })

  it('⑦说明行改成逐行渲染 → 判红', () => {
    const mutated = SRC.replace('<p class="att-note" role="note"', '<p v-for="r in records" class="att-note" role="note"')
    expect(mutated).not.toBe(SRC)
    expect(failureOf(() => guardNote(mutated))).toBe('说明行被逐行渲染')
  })

  it('⑧上班列改写成伪造值 → 判红', () => {
    const mutated = SRC.replace("{{r.checkInTime||'—'}}", "{{r.checkInTime||'09:00'}}")
    expect(mutated).not.toBe(SRC)
    expect(failureOf(() => guardColumns(mutated))).toBe('列出现伪造值：09:00')
    expect(mutated).not.toContain("{{r.checkInTime||'—'}}")
  })
})
