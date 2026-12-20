// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R532（t150）流转记录可读性契约（t826 断言收口）：
 *  - 真挂载行为断言：序号/四要素/意见条件段/datetime/动作优先级/时间截分/意见去空白；
 *  - 模板源码文本断言（原①②）删除，由真挂载 DOM 断言覆盖；
 *  - 内存变异元测试（原⑧⑨⑩）删除，由外部注入反证覆盖（改产品源码 → 精确红 → SHA 还原）；
 *  - 唯一源码级保留：flowTime 空值「时间未知」——模板 v-if="row.createTime" 隐藏空时间，
 *    DOM 不可见该文案，jsdom 无法断言；用容忍空白正则保留，理由见 note 148。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'
import { formatBusinessDateTime } from '../utils/date'

const H = vi.hoisted(() => ({
  detail: {} as Record<string, unknown>,
  flow: [] as any[],
  done: [] as any[],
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
vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: 'task-r532' }, query: {} }),
  useRouter: () => ({ push: () => {} }),
}))
const FLOW_PREFIX = '/processplatform/assemble/surface/worklog/list/workorworkcompleted/'
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u-contract', roles: [] } } }),
}))
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (p: string) => {
      if (p === '/processplatform/service/processing/task/task-r532') return Promise.resolve({ data: { data: H.detail } })
      if (p.startsWith(FLOW_PREFIX)) return Promise.resolve({ data: { data: H.flow } })
      if (p.indexOf('/taskcompleted/list/my/paging/') >= 0) return Promise.resolve({ data: { data: H.done } })
      return Promise.resolve({ data: {} })
    },
    post: () => Promise.resolve({ data: {} }),
    put: () => Promise.resolve({ data: {} }),
    delete: () => Promise.resolve({ data: {} }),
  },
  useSession: () => ({ state: { user: null } }),
}))

const VDIR = import.meta.dirname
const DETAIL_FILE = resolve(VDIR, 'ApprovalTaskDetail.vue')
const detailSrc = (): string => readFileSync(DETAIL_FILE, 'utf8')

const FLOW_ROWS = [
  { id: 'fl-1', title: '同名标题', action: '审批通过', person: '张三', createTime: '2026-12-10 09:44:13.727996+08', content: '同意，按此方案执行。' },
  { id: 'fl-2', title: '同名标题', action: '驳回', person: '李四', createTime: '2026-12-10 10:10:00', content: '' },
  { id: 'fl-3', title: '同名标题', activityName: '财务复核', person: '王五', createTime: '2026-12-10 11:00:00' },
]

beforeEach(() => {
  H.detail = { id: 'task-r532', task_status: 'active', title: '报销审批', person: '张三', work: 'work-1' }
  H.flow = FLOW_ROWS
  H.done = [{ id: 'done-1', title: '已办标题', job: 'work-r532', completedTime: '2026-12-10 09:00', createTime: '2026-12-09 11:00' }]
})
afterEach(() => { document.body.innerHTML = '' })

async function flush(): Promise<void> {
  for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
}
async function mountDetail() {
  const { default: View } = await import('./ApprovalTaskDetail.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  await flush()
  return { host, app }
}
async function mountDone() {
  const { default: View } = await import('./ApprovalDoneView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await flush()
  return { host, app }
}
function setFlow(rows: any[]): void { H.flow = rows }
function detailRows(host: HTMLElement): NodeListOf<Element> { return host.querySelectorAll('[data-testid="flow-log-row"]') }
function flowActionText(host: HTMLElement, n: number): string {
  return (detailRows(host)[n].querySelector('.flow-action')?.textContent ?? '').trim()
}

describe('R532 流转记录可读性：真挂载行为', () => {
  it('①详情流转：序号 + 四要素 + 意见条件段 + datetime（覆盖原①⑤）', async () => {
    const { host, app } = await mountDetail()
    const rows = detailRows(host)
    expect(rows.length).toBe(3)
    const row0 = rows[0]
    expect(row0.textContent, '序号').toContain('1.')
    expect(row0.querySelector('.flow-action')).not.toBeNull()
    expect(row0.querySelector('.flow-person')?.textContent).toContain('办理人：张三')
    const time = row0.querySelector('time') as HTMLElement
    expect(time).not.toBeNull()
    expect(time.textContent).toContain(formatBusinessDateTime('2026-12-10 09:44:13.727996+08'))
    expect(time.getAttribute('datetime')).toBe('2026-12-10 09:44:13.727996+08')
    expect(row0.querySelector('.flow-content')?.textContent).toContain('意见：同意，按此方案执行。')
    expect(flowActionText(host, 0)).toBe('审批通过')
    expect(flowActionText(host, 1)).toBe('驳回')
    expect(flowActionText(host, 2), 'action 缺省用 activityName').toBe('财务复核')
    expect(row0.textContent, '同标题行必须可区分').not.toBe(rows[1].textContent)
    expect(rows[1].querySelector('.flow-content'), '空意见不得出现意见段').toBeNull()
    app.unmount()
  })

  it('②动作优先级：action > activityName > 旧 activity > start:标题 > 动作未知（覆盖原③）', async () => {
    setFlow([
      { id: 'p1', action: '审批通过', activityName: '财务复核', title: '标题', person: '张三', createTime: '2026-12-10 09:00:00' },
      { id: 'p2', activityName: '财务复核', title: '标题', person: '李四', createTime: '2026-12-10 10:00:00' },
      { id: 'p3', activity: '财务复核节点', person: '王五', createTime: '2026-12-10 11:00:00' },
      { id: 'p4', title: 'start:某标题', person: '赵六', createTime: '2026-12-10 12:00:00' },
      { id: 'p5', person: '钱七', createTime: '2026-12-10 13:00:00' },
    ])
    const { host, app } = await mountDetail()
    expect(flowActionText(host, 0)).toBe('审批通过')
    expect(flowActionText(host, 1)).toBe('财务复核')
    expect(flowActionText(host, 2), '旧数据只有 activity 时不能丢').toBe('财务复核节点')
    expect(flowActionText(host, 3), 'start: 前缀须剥离').toBe('某标题')
    expect(flowActionText(host, 4), '全空回落动作未知').toBe('动作未知')
    app.unmount()
  })

  it('③时间截到分钟 + 意见去空白 + datetime 原样（覆盖原④可行为化部分）', async () => {
    setFlow([
      { id: 't1', action: '通过', person: '张三', createTime: '2026-12-10 09:44:13.727996+08', content: '  同意  ' },
    ])
    const { host, app } = await mountDetail()
    const row = detailRows(host)[0]
    const time = row.querySelector('time') as HTMLElement
    expect(time.textContent).toContain(formatBusinessDateTime('2026-12-10 09:44:13.727996+08'))
    expect(time.textContent, '不得含秒').not.toContain(':13')
    expect(time.getAttribute('datetime')).toBe('2026-12-10 09:44:13.727996+08')
    expect(row.querySelector('.flow-content')?.textContent, '意见去首尾空白').toBe('意见：同意')
    app.unmount()
  })

  it('④空意见整段隐藏，非空意见保留（覆盖原④⑤空意见段）', async () => {
    setFlow([
      { id: 'c1', action: '通过', person: '张三', createTime: '2026-12-10 09:00:00', content: '   ' },
      { id: 'c2', action: '驳回', person: '李四', createTime: '2026-12-10 10:00:00', content: '内容' },
    ])
    const { host, app } = await mountDetail()
    const rows = detailRows(host)
    expect(rows[0].querySelector('.flow-content'), '空白意见须整段隐藏').toBeNull()
    expect(rows[1].querySelector('.flow-content')?.textContent).toBe('意见：内容')
    app.unmount()
  })

  it('⑤时间空值「时间未知」（jsdom 无法断言，源码级容忍空白正则；理由见 note 148）', () => {
    // 模板 :88 <time v-if="row.createTime"> 对空 createTime 不渲染 time 元素，
    // flowTime({}) 的「时间未知」分支永不进 DOM，无法用可观察行为断言；
    // 故保留一条容忍空白/引号的源码正则，仅钉住该防御性兜底文案。
    expect(detailSrc()).toMatch(/return\s+raw\s*\?\s*formatBusinessDateTime\(raw\)\s*:\s*['"]时间未知['"]/)
  })

  it('⑥已完成任务追加完成时间、保留截止时间；进行中不追加（原⑥）', async () => {
    H.detail = { id: 'task-r532', task_status: 'completed', title: '报销审批', person: '张三', work: 'work-1', end_time: '2026-12-11 09:05:00.123456' }
    const first = await mountDetail()
    const end = first.host.querySelector('[data-testid="task-end-time"]') as HTMLElement
    const completed = first.host.querySelector('[data-testid="task-completed-time"]') as HTMLElement
    expect(end, '原截止时间行被删').not.toBeNull()
    expect(completed, '完成时间行缺失').not.toBeNull()
    expect(end.textContent).toBe('2026-12-11 09:05')
    expect(completed.textContent).toBe(end.textContent)
    const basic = (first.host.querySelector('[data-testid="task-basic"]') as HTMLElement).textContent ?? ''
    expect(basic).toContain('截止时间')
    expect(basic).toContain('完成时间')
    first.app.unmount()

    H.detail = { id: 'task-r532', task_status: 'active', title: '报销审批', person: '张三', work: 'work-1', end_time: '2026-12-11 09:05:00.123456' }
    const second = await mountDetail()
    expect(second.host.querySelector('[data-testid="task-completed-time"]')).toBeNull()
    second.app.unmount()
  })

  it('⑦已办页只读流转：点开后每行含动作/办理人/时间/意见且可区分（原⑦）', async () => {
    const { host, app } = await mountDone()
    const open = host.querySelector('[aria-label^="查看只读流转"]') as HTMLButtonElement
    expect(open, '查看流转按钮未渲染').not.toBeNull()
    open.click()
    await flush()
    const rows = Array.from(host.querySelectorAll('[data-testid="done-flow-log-row"]')) as HTMLElement[]
    expect(rows.length).toBe(3)
    const text = (n: number) => rows[n].textContent ?? ''
    expect(text(0)).toContain('审批通过')
    expect(text(0)).toContain('办理人：张三')
    expect(text(0)).toContain(formatBusinessDateTime('2026-12-10 09:44:13.727996+08'))
    expect(text(0)).toContain('同意，按此方案执行。')
    expect(text(1), '空意见不得出现意见段').not.toContain('意见')
    expect(text(2), 'action 缺省用 activityName').toContain('财务复核')
    expect(text(0)).not.toBe(text(1))
    app.unmount()
  })
})
