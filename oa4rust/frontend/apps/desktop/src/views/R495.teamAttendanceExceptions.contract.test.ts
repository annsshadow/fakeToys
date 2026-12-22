// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R495：我的团队「出勤异常摘要」必须读真实考勤明细端点，不再把缺陷写成空态。
 *
 * 本文件由源码文本断言转为行为断言：真挂载 MyTeamView + mock @oa4rust/sdk 与
 * @tanstack/vue-query，断言真实请求端点、异常过滤口径、中文状态渲染、加载/失败/空三态
 * 与区块 a11y。原 27 条源码文本断言的逐条判定见
 * docs/work/oa4rust/notes/2026-12-20-103-r495-source-to-behavior.md。
 *
 * 反证：把异常过滤改恒真（不过滤 normal）→ ③/⑤ 精确红；把端点返回 error 信封 → ④ 失败态红。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body: unknown }>,
  members: [] as Record<string, unknown>[],
  depts: [] as Record<string, unknown>[],
  accounts: [] as Record<string, unknown>[],
  attendance: [] as Record<string, unknown>[],
  attendanceError: '',
  attendancePending: false,
}))

const okEnvelope = (data: unknown) => ({ type: 'success', data })
const errEnvelope = (message: string) => ({ type: 'error', message })
const ATT_PATH = '/attendance/assemble/control/attendancedetail/filter/list'

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path, body: undefined })
      if (path === '/org/team/members') return Promise.resolve(okEnvelope({ members: H.members }))
      if (path === '/departments/tree') return Promise.resolve(okEnvelope(H.depts))
      if (path === '/person/list/-/next/100') return Promise.resolve(okEnvelope(H.accounts))
      if (path === ATT_PATH) {
        if (H.attendancePending) return new Promise(() => {}) // 加载态：永不 resolve
        if (H.attendanceError) return Promise.resolve(errEnvelope(H.attendanceError))
        return Promise.resolve(okEnvelope(H.attendance))
      }
      return Promise.resolve(okEnvelope([]))
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ method: 'post', path, body })
      return Promise.resolve(okEnvelope({ added: 1 }))
    },
    put: (path: string, body?: unknown) => {
      H.calls.push({ method: 'put', path, body })
      return Promise.resolve(okEnvelope({ previousLeaderId: 'l-1', leaderId: 'p-1', moved: 1 }))
    },
    delete: (path: string, options?: { body?: unknown }) => {
      H.calls.push({ method: 'delete', path, body: options?.body })
      return Promise.resolve(okEnvelope({ removed: 1 }))
    },
  },
  ApiError: class ApiError extends Error {
    status: number
    payload?: unknown
    constructor(message: string, status = 0, payload?: unknown) { super(message); this.name = 'ApiError'; this.status = status; this.payload = payload }
  },
  extractErrorMessage: (response: unknown) => {
    const r = response as { type?: unknown; message?: unknown } | null
    return r?.type === 'error' ? String(r.message ?? '') : ''
  },
  useSession: () => ({ state: { value: { user: null } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      isLoading.value = true
      try { data.value = await opts.queryFn(); error.value = null } catch (e) { error.value = e } finally { isLoading.value = false }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
}))

async function mountView() {
  const { default: View } = await import('./MyTeamView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  await settle()
  return { host, app }
}
async function settle(rounds = 200): Promise<void> { for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() } }
function attSection(host: HTMLElement): HTMLElement { return host.querySelector('[aria-label="出勤异常摘要"]') as HTMLElement }
function attRows(host: HTMLElement): HTMLElement[] { return [...host.querySelectorAll('[data-testid="mt-attendance-row"]')] as HTMLElement[] }
const attGets = () => H.calls.filter((c) => c.method === 'get' && c.path === ATT_PATH)

beforeEach(() => {
  H.calls.length = 0
  H.members = []
  H.depts = []
  H.accounts = []
  H.attendance = []
  H.attendanceError = ''
  H.attendancePending = false
})

describe('R495 我的团队出勤异常摘要', () => {
  it('① 门面真调用走考勤明细端点，且不改动既有团队成员方法端点', async () => {
    const { orgPersonService } = await import('../../../../packages/apis/src/domainFacades')
    await orgPersonService.listTeamAttendanceExceptions()
    expect(attGets()).toHaveLength(1)
    await orgPersonService.teamMembers()
    expect(H.calls.some((c) => c.method === 'get' && c.path === '/org/team/members')).toBe(true)
    await orgPersonService.addTeamMembers(['p-x'])
    expect(H.calls.some((c) => c.method === 'post' && c.path === '/org/team/members')).toBe(true)
  })

  it('② 真挂载后视图消费该端点（挂载期发起一次 GET），渲染真实数据而非旧不可用空态', async () => {
    H.attendance = [{ id: 'a-1', date: '2026-12-01', personId: 'p-1', status: 'late' }]
    const { host } = await mountView()
    expect(attGets()).toHaveLength(1)
    expect(attRows(host)).toHaveLength(1)
    const section = attSection(host)
    expect(section).toBeTruthy()
    expect(section.textContent).not.toContain('数据源暂不可用')
    expect(section.textContent).not.toContain('暂不可用')
  })

  it('③ 非 normal 计异常、normal 与数字别名 1 不计入；状态经中文 StatusTag 展示而非英文枚举', async () => {
    H.attendance = [
      { id: 'a-1', date: '2026-12-01', personId: 'p-1', status: 'late' },
      { id: 'a-2', date: '2026-12-02', personId: 'p-2', status: 'normal' },
      { id: 'a-3', date: '2026-12-03', personId: 'p-3', status: '1' },
      { id: 'a-4', date: '2026-12-04', personId: 'p-4', status: 'bogus' },
    ]
    const { host } = await mountView()
    const rows = attRows(host)
    expect(rows).toHaveLength(2)
    const text = attSection(host).textContent ?? ''
    expect(text).toContain('迟到')
    expect(text).toContain('其他异常')
    expect(text).not.toContain('2026-12-02')
    expect(text).not.toContain('2026-12-03')
    expect(text).not.toMatch(/\blate\b/)
    expect(text).not.toContain('bogus')
    // tone-map 被消费：迟到=warn、其他异常=danger 的 class 真渲染
    expect(rows.some((r) => r.querySelector('.o2-status--warn'))).toBe(true)
    expect(rows.some((r) => r.querySelector('.o2-status--danger'))).toBe(true)
  })

  it('④ 三态齐备：空态诚实文案、失败 role=alert + 可重试、加载 role=status', async () => {
    // 空态
    let mounted = await mountView()
    expect(attSection(mounted.host).textContent ?? '').toContain('近 30 天无出勤异常')
    mounted.app.unmount()
    // 失败 + 重试
    H.attendanceError = '后端返回：明细查询失败'
    mounted = await mountView()
    const alert = attSection(mounted.host).querySelector('[role="alert"]') as HTMLElement
    expect(alert).toBeTruthy()
    expect(alert.textContent).toContain('后端返回：明细查询失败')
    const retry = [...alert.querySelectorAll('button')].find((b) => (b.textContent ?? '').includes('重试'))
    expect(retry).toBeTruthy()
    const before = attGets().length
    retry!.click()
    await settle()
    expect(attGets().length).toBe(before + 1)
    mounted.app.unmount()
    // 加载态
    H.attendancePending = true
    mounted = await mountView()
    const status = attSection(mounted.host).querySelector('[role="status"]') as HTMLElement
    expect(status).toBeTruthy()
    expect(status.textContent).toContain('加载中')
  })

  it('⑤ 行渲染日期/人员/中文状态（缺字段显示 —），区块保留 region 与 aria-label', async () => {
    H.attendance = [
      { id: 'a-1', date: '2026-12-11', personId: 'p-9', status: 'late' },
      { id: 'a-2', status: 'nonesign' }, // 缺 date/personId
    ]
    const { host } = await mountView()
    const section = attSection(host)
    expect(section.getAttribute('aria-label')).toBe('出勤异常摘要')
    expect(section.getAttribute('role')).toBe('region')
    const rows = attRows(host)
    expect(rows).toHaveLength(2)
    expect(rows[0].textContent).toContain('2026-12-11')
    expect(rows[0].textContent).toContain('p-9')
    expect(rows[0].textContent).toContain('迟到')
    expect(rows[1].textContent).toContain('—')
    expect(rows[1].textContent).toContain('未签到')
  })
})
