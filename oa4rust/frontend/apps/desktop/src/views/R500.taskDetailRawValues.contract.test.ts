// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t55 审批详情页基本信息区：机器键与英文枚举不再直出。
 * 标题剥掉 start: 前缀；当前环节 start→起始环节（未登记值原样）；任务状态 active→进行中（不再拼接英文枚举）。
 * 运行时挂载真实视图断言 DOM；反证用例把前缀剥除拆成恒等，证明 ① 的期望确实依赖清洗。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'
import { displayTodoTitle, isRawProcessKey } from '../utils/processTitle'

const DETAIL_ID = 'task-r500-raw'
const DETAIL_PATH = '/processplatform/service/processing/task/' + DETAIL_ID
const FLOW_PREFIX = '/processplatform/assemble/surface/worklog/list/workorworkcompleted/'
let detailResponse: any = {}
let flowResponse: any[] = []

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const isError = ref(false)
    const isFetching = ref(false)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() } catch (err) { error.value = err; isError.value = true } finally { isLoading.value = false; isFetching.value = false }
    })
    return { data, error, isLoading, isError, isFetching, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))
vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: DETAIL_ID } }),
  useRouter: () => ({ push: () => {} }),
}))
// t441：视图新增 useSession（指派/转办可见性），给一个普通员工会话。
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u-contract', roles: [] } } }),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (p: string) => {
      if (p === DETAIL_PATH) return Promise.resolve({ data: { data: detailResponse } })
      if (p.startsWith(FLOW_PREFIX)) return Promise.resolve({ data: { data: flowResponse } })
      return Promise.resolve({ data: {} })
    },
    post: () => Promise.resolve({ data: {} }),
    put: () => Promise.resolve({ data: {} }),
    delete: () => Promise.resolve({ data: {} }),
  },
  useSession: () => ({ state: { user: null } }),
}))

const VIEW = resolve(import.meta.dirname, 'ApprovalTaskDetail.vue')

async function mountDetail() {
  const { default: View } = await import('./ApprovalTaskDetail.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}
const basicText = (host: HTMLElement) => host.querySelector('[data-testid="task-basic"]')?.textContent ?? ''

describe('t55 审批详情基本信息区：机器键与英文枚举不直出', () => {
  it('① 标题 start:E2E-CLOSURE-1 → DOM 出现 E2E-CLOSURE-1 且不出现 start:', async () => {
    detailResponse = { id: DETAIL_ID, title: 'start:E2E-CLOSURE-1', activity: 'start', task_status: 'active' }
    const { host, app } = await mountDetail()
    const text = basicText(host)
    expect(text).toContain('E2E-CLOSURE-1')
    expect(text).not.toContain('start:')
    expect(text).toMatch(/标题\s*E2E-CLOSURE-1/)
    app.unmount()
    host.remove()
  })

  it('② 当前环节 start → 起始环节；未登记值原样显示', async () => {
    detailResponse = { id: DETAIL_ID, activity: 'start' }
    const first = await mountDetail()
    expect(basicText(first.host)).toContain('起始环节')
    expect(basicText(first.host)).toMatch(/当前环节\s*起始环节/)
    first.app.unmount()
    first.host.remove()
    detailResponse = { id: DETAIL_ID, activity: '财务复核节点' }
    const second = await mountDetail()
    expect(basicText(second.host)).toContain('财务复核节点')
    second.app.unmount()
    second.host.remove()
  })

  it('③ 任务状态 active 渲染中文，不再拼接英文枚举', async () => {
    detailResponse = { id: DETAIL_ID, task_status: 'active' }
    const { host, app } = await mountDetail()
    const text = basicText(host)
    expect(text).toContain('进行中')
    expect(text).not.toContain('active')
    expect(text).toMatch(/任务状态\s*进行中/)
    app.unmount()
    host.remove()
  })

  it('⑤ 流转记录行的 start: 标题同样清洗，活动 token 同样中文化', async () => {
    detailResponse = { id: DETAIL_ID, work: 'work-r500' }
    flowResponse = [{ id: 'fl-1', title: 'start:E2E-FLOW-1' }, { id: 'fl-2', activity: 'start' }]
    const { host, app } = await mountDetail()
    const flow = host.querySelector('[data-testid="task-flow-log"]')?.textContent ?? ''
    expect(flow).toContain('E2E-FLOW-1')
    expect(flow).not.toContain('start:')
    expect(flow).toContain('起始环节')
    app.unmount()
    host.remove()
    flowResponse = []
  })

  it('④ 反证：把 start: 前缀剥除拆成恒等，① 的期望立刻不成立', () => {
    const source = readFileSync(VIEW, 'utf8')
    const fn = source.match(/function displayTaskTitle[^]*?\n\}/)?.[0] ?? ''
    expect(fn).toContain("replace(/^start:/i, '')")
    const toJs = (src: string) => src.replace(/function displayTaskTitle\([^)]*\)[^{]*\{/, 'function displayTaskTitle(title) {')
    const compile = (src: string) =>
      new Function('isRawProcessKey', 'displayTodoTitle', `${src}; return displayTaskTitle`)(isRawProcessKey, displayTodoTitle) as (title: unknown) => string
    const real = compile(toJs(fn))
    expect(real('start:E2E-CLOSURE-1')).toBe('E2E-CLOSURE-1')
    const identity = compile(toJs(fn).replace("raw.replace(/^start:/i, '')", 'raw'))
    expect(identity('start:E2E-CLOSURE-1')).not.toBe('E2E-CLOSURE-1')
  })
})
