// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R546（t175）审批详情「截止时间」语义契约：
 *  - 截止时间行读 basic.due_time（真实截止列），空值「—」，不得再读 basic.end_time；
 *  - 完成时间行仍读 basic.end_time（t150 交付），task-end-time 与 task-completed-time 同源；
 *  - 未完成任务若有 end_time，以「结束时间」行展示，不冒充截止时间；
 *  - due_time 为空时给一条 role=note 的诚实说明，非空时不显示。
 * 正向 5 条（含 2 条运行时挂载）+ 变异反证 3 条（断言真实失败输出）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({ detail: {} as Record<string, unknown> }))

vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: 'task-1' }, query: {} }),
  useRouter: () => ({ push: () => {} }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<unknown>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() } catch (err) { error.value = err } finally { isLoading.value = false }
    })
    return { data, error, isLoading, isError: ref(false), isFetching: ref(false), refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

// t441：视图新增 useSession（指派/转办可见性），给一个普通员工会话。
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u-contract', roles: [] } } }),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve({ type: 'success', data: H.detail }),
    post: () => Promise.resolve({ type: 'success', data: {} }),
    put: () => Promise.resolve({ type: 'success', data: {} }),
    delete: () => Promise.resolve({ type: 'success', data: {} }),
  },
  ApiError: class ApiError extends Error { status = 0 },
  extractErrorMessage: (response: any) => response?.message ?? '',
}))

const VIEW = resolve(import.meta.dirname, './ApprovalTaskDetail.vue')
const SRC = readFileSync(VIEW, 'utf8')
const NOTE_TEXT = '任务未设置截止时间；完成后显示的是完成时间。'

const lines = (src: string) => src.split('\n')
const dueLine = (src: string) => lines(src).find((l) => l.includes('<dt>截止时间</dt>')) ?? ''
const completedLine = (src: string) => lines(src).find((l) => l.includes('data-testid="task-completed-time"')) ?? ''
const noteLine = (src: string) => lines(src).find((l) => l.includes('task-due-note')) ?? ''

function checkDue(src: string): void {
  const line = dueLine(src)
  if (!line) throw new Error('截止时间行缺失')
  if (line.includes('basic.end_time')) throw new Error('截止时间仍读 end_time')
  if (!line.includes('basic.due_time')) throw new Error('截止时间未读 due_time')
  if (!line.includes('data-testid="task-due-time"')) throw new Error('截止时间行缺 task-due-time')
}
function checkCompleted(src: string): void {
  const line = completedLine(src)
  if (!line) throw new Error('完成时间行缺失')
  if (!line.includes('basic.end_time')) throw new Error('完成时间未读 end_time')
  if (!line.includes('task-end-time')) throw new Error('task-end-time 不在完成时间行')
}
function checkNote(src: string): void {
  const line = noteLine(src)
  if (!line) throw new Error('说明行缺失')
  if (!line.includes('role="note"')) throw new Error('说明行缺 role=note')
  if (!line.includes("displayDateTime(basic.due_time) === '—'")) throw new Error('说明行未按截止时间为空判断')
  if (!line.includes(NOTE_TEXT)) throw new Error('说明行文案被改：' + line)
}
function failureOf(fn: () => void): string {
  try { fn(); return '' } catch (error) { return error instanceof Error ? error.message : String(error) }
}

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./ApprovalTaskDetail.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}
const text = (host: HTMLElement, testid: string) => (host.querySelector('[data-testid="' + testid + '"]') as HTMLElement | null)?.textContent?.trim() ?? null

beforeEach(() => { H.detail = {} })

describe('R546 审批详情截止时间语义：正向', () => {
  it('①截止时间行读 due_time，不再读 end_time', () => {
    expect(() => checkDue(SRC)).not.toThrow()
  })

  it('②完成时间行仍读 end_time 且持有 task-end-time/task-completed-time', () => {
    expect(() => checkCompleted(SRC)).not.toThrow()
  })

  it('③说明行带 role=note 且只在截止时间为空时显示', () => {
    expect(() => checkNote(SRC)).not.toThrow()
  })

  it('④运行时：due_time 有值 → 截止行显示它，说明行不出现，结束时间行不冒充截止', async () => {
    H.detail = { id: 'task-1', task_status: 'active', person: '张三', title: '报销审批', due_time: '2026-12-12 18:00:00', end_time: '2026-12-11 09:05:00' }
    const { host, app } = await mountView()
    expect(text(host, 'task-due-time')).toBe('2026-12-12 18:00')
    expect(host.querySelector('[data-testid="task-due-note"]')).toBeNull()
    expect(text(host, 'task-end-time')).toBe('2026-12-11 09:05')
    app.unmount(); host.remove()
  })

  it('⑤运行时：due_time 缺失 → 截止行「—」并出现说明行，完成时间仍显示 end_time', async () => {
    H.detail = { id: 'task-1', task_status: 'completed', person: '张三', title: '报销审批', end_time: '2026-12-11 09:05:00' }
    const { host, app } = await mountView()
    expect(text(host, 'task-due-time')).toBe('—')
    const note = host.querySelector('[data-testid="task-due-note"]') as HTMLElement
    expect(note).not.toBeNull()
    expect(note.getAttribute('role')).toBe('note')
    expect(note.textContent?.trim()).toBe(NOTE_TEXT)
    expect(text(host, 'task-completed-time')).toBe('2026-12-11 09:05')
    expect(text(host, 'task-end-time')).toBe('2026-12-11 09:05')
    app.unmount(); host.remove()
  })
})

describe('R546 变异反证', () => {
  it('⑥截止时间改回 end_time → 判红', () => {
    const line = dueLine(SRC)
    const mutated = SRC.replace(line, line.replace('basic.due_time', 'basic.end_time'))
    expect(mutated).not.toBe(SRC)
    expect(failureOf(() => checkDue(mutated))).toBe('截止时间仍读 end_time')
  })

  it('⑦删掉 due 说明行 → 判红', () => {
    const mutated = SRC.replace(noteLine(SRC), '')
    expect(mutated).not.toBe(SRC)
    expect(failureOf(() => checkNote(mutated))).toBe('说明行缺失')
  })

  it('⑧完成时间行被删 → 判红', () => {
    const mutated = SRC.replace(completedLine(SRC), '')
    expect(mutated).not.toBe(SRC)
    expect(failureOf(() => checkCompleted(mutated))).toBe('完成时间行缺失')
  })
})
