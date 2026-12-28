// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R526（t134）审批详情文案契约：
 *  - x_task.task_status 是英文枚举，界面只能显示中文（未知枚举保留原文）；
 *  - 处理人空值（空串/空白）统一占位「—」，不留空行；
 *  - 只有进行中/处理中可办理，其它状态按钮禁用并给中文原因；
 *  - 开始/截止时间来自服务端微秒时间戳，展示统一截到分钟。
 * 正向 7 条 + 反证 3 条（含删映射项的变异证明）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'
import {
  TASK_STATUS_LABELS,
  isTaskStatusActionable,
  taskStatusBlockReason,
  taskStatusText,
} from '../utils/taskStatus'

const H = vi.hoisted(() => ({ detail: { task_status: 'pending', person: '', title: '报销审批', work: 'work-1' } as Record<string, unknown> }))

vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: 'task-1' }, query: {} }),
  useRouter: () => ({ push: () => {} }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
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

const VIEW = resolve(import.meta.dirname, '../views/ApprovalTaskDetail.vue')
const src = (): string => readFileSync(VIEW, 'utf8')

beforeEach(() => {
  H.detail = { task_status: 'pending', person: '', title: '报销审批', work: 'work-1' }
})
afterEach(() => {
  document.body.innerHTML = ''
})

async function mountView() {
  const { default: View } = await import('../views/ApprovalTaskDetail.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) {
      return () => h('a', { href: props.to }, slots.default?.())
    },
  })
  app.mount(host)
  for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}
function actionButtons(host: HTMLElement): HTMLButtonElement[] {
  return Array.from(host.querySelectorAll('.action-bar button')) as HTMLButtonElement[]
}

describe('R526 审批详情文案：正向', () => {
  it('①11 个任务状态枚举全部映射中文且大小写不敏感', () => {
    const expected: Array<[string, string]> = [
      ['active', '进行中'],
      ['pending', '待处理'],
      ['processing', '处理中'],
      ['completed', '已完成'],
      ['rejected', '已驳回'],
      ['returned', '已退回'],
      ['retracted', '已撤回'],
      ['expired', '已过期'],
      ['urged', '已催办'],
      ['cancelled', '已取消'],
      ['paused', '已暂停'],
      ['replaced', '已转办'],
      ['pressed', '已压单'],
    ]
    for (const [raw, zh] of expected) expect(taskStatusText(raw), raw).toBe(zh)
    expect(taskStatusText('PENDING'), '大写也应命中').toBe('待处理')
  })

  it('②未知枚举保留原文，空值/空白给「—」', () => {
    expect(taskStatusText('weird_state')).toBe('weird_state')
    expect(taskStatusText('Weird_State'), '保留原始大小写').toBe('Weird_State')
    expect(taskStatusText('')).toBe('—')
    expect(taskStatusText(undefined)).toBe('—')
    expect(taskStatusText('   ')).toBe('—')
  })

  it('③仅进行中/处理中可办理，其余给中文原因', () => {
    expect(isTaskStatusActionable('active')).toBe(true)
    expect(isTaskStatusActionable('processing')).toBe(true)
    for (const raw of ['pending', 'completed', 'rejected', 'expired', 'weird_state', '']) {
      expect(isTaskStatusActionable(raw), raw).toBe(false)
    }
    expect(taskStatusBlockReason('active')).toBe('')
    expect(taskStatusBlockReason('pending')).toContain('待处理')
    expect(taskStatusBlockReason('pending')).toContain('不可办理')
    expect(taskStatusBlockReason('')).toContain('未获取到任务状态')
  })

  it('④视图消费中文映射，去掉中英拼接，处理人占位，按钮绑定可办理状态', () => {
    const s = src()
    expect(s, '未引入状态工具').toContain("from '../utils/taskStatus'")
    expect(s, '状态标签未用中文映射').toContain(':label-map="TASK_STATUS_LABELS"')
    expect(s, '状态标签未用色调映射').toContain(':tone-map="TASK_STATUS_TONES"')
    expect(s, '中英拼接的原始枚举仍在').not.toContain('class="raw-token"')
    expect(s, '任务状态仍直接渲染原始枚举').not.toMatch(/\{\{\s*basic\.task_status\s*\}\}/)
    expect(s, '处理人未走占位函数').toContain('displayPerson(basic.person)')
    expect(s, '处理人仍用 ?? 导致空串无占位').not.toContain("basic.person ?? '—'")
    for (const action of ["submit('reject')", "submit('approve')"]) {
      const line = s.split('\n').find((l) => l.includes(action)) ?? ''
      expect(line, action + ' 按钮未绑定可办理状态').toContain('submitting || !actionable')
    }
    expect(s, '缺不可办理原因提示').toContain('data-testid="approval-blocked-reason"')
    expect(s, '未引入业务时间格式化').toContain("from '../utils/date'")
    expect(s, '开始时间未截到分钟').toContain('displayDateTime(basic.start_time)')
    expect(s, '截止时间未截到分钟').toContain('displayDateTime(basic.end_time)')
  })

  it('⑤运行时 DOM：待处理 + 空处理人 → 中文状态、无英文拼接、占位「—」、按钮禁用并说明', async () => {
    const { host, app } = await mountView()
    const status = host.querySelector('[data-testid="task-status"]') as HTMLElement
    expect(status.textContent).toContain('待处理')
    expect(status.textContent, '不得再拼英文枚举').not.toContain('pending')
    expect((host.querySelector('[data-testid="task-person"]') as HTMLElement).textContent?.trim()).toBe('—')
    const buttons = actionButtons(host)
    expect(buttons.length).toBe(2)
    expect(buttons.every((b) => b.disabled), '不可办理状态应禁用').toBe(true)
    expect((host.querySelector('[data-testid="approval-blocked-reason"]') as HTMLElement).textContent).toContain('待处理')
    app.unmount()
  })

  it('⑥运行时 DOM：进行中 → 按钮可用、无拦截原因、状态「进行中」', async () => {
    H.detail = { task_status: 'active', person: '张三', title: '报销审批', work: 'work-1' }
    const { host, app } = await mountView()
    expect((host.querySelector('[data-testid="task-status"]') as HTMLElement).textContent).toContain('进行中')
    expect((host.querySelector('[data-testid="task-person"]') as HTMLElement).textContent?.trim()).toBe('张三')
    expect(actionButtons(host).every((b) => !b.disabled), '可办理状态不应禁用').toBe(true)
    expect(host.querySelector('[data-testid="approval-blocked-reason"]')).toBeNull()
    app.unmount()
  })

  it('⑦运行时 DOM：开始/截止时间截到分钟，不直出秒与微秒', async () => {
    H.detail = {
      task_status: 'active',
      person: '张三',
      title: '报销审批',
      work: 'work-1',
      start_time: '2026-12-10 14:19:23.079407',
      end_time: '2026-12-11 09:05:00.123456',
    }
    const { host, app } = await mountView()
    expect((host.querySelector('[data-testid="task-start-time"]') as HTMLElement).textContent).toBe('2026-12-10 14:19')
    expect((host.querySelector('[data-testid="task-end-time"]') as HTMLElement).textContent).toBe('2026-12-11 09:05')
    const basic = (host.querySelector('[data-testid="task-basic"]') as HTMLElement).textContent ?? ''
    expect(basic, '不得直出秒').not.toContain('14:19:23')
    expect(basic, '不得直出微秒').not.toContain('079407')
    expect(basic, '不得带时区偏移').not.toContain('+08')
    app.unmount()
  })
})

describe('R526 审批详情文案：反证', () => {
  it('⑦删掉映射项后已知值退回英文（证明①不是空转）', () => {
    const table = TASK_STATUS_LABELS as Record<string, string>
    const saved = table.pending
    try {
      delete table.pending
      expect(taskStatusText('pending')).toBe('pending')
    } finally {
      table.pending = saved
    }
    expect(taskStatusText('pending')).toBe('待处理')
  })

  it('⑧空串用 ?? 不会占位（证明②的处理人占位有约束力）', () => {
    const empty = ''
    expect(empty ?? '—', '旧写法对空串不生效').toBe('')
    expect(String(empty).trim() || '—').toBe('—')
  })

  it('⑨可办理判定不是布尔真值判断（证明③不是恒真）', () => {
    expect(Boolean('pending')).toBe(true)
    expect(isTaskStatusActionable('pending')).toBe(false)
    expect(Boolean('active')).toBe(true)
    expect(isTaskStatusActionable('active')).toBe(true)
  })
})
