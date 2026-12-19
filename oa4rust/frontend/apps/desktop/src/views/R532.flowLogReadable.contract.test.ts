// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R532（t150）流转记录可读性契约：
 *  - 详情与已办只读流转每行都有序号与「动作 / 办理人 / 时间 / 意见」四要素；
 *  - 动作优先 action，缺省 activityName，两者皆空才回落标题；
 *  - 意见为空时整段隐藏，不用「—」冒充内容；
 *  - 已完成任务追加「完成时间」行，原「截止时间」行保留。
 * 正向 6 条 + 变异反证 3 条（直出标题 / 丢失意见 / 丢失时间），反证实测判红。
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
// t441：视图新增 useSession（指派/转办可见性），给一个普通员工会话。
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
const DONE_FILE = resolve(VDIR, 'ApprovalDoneView.vue')
const detailSrc = (): string => readFileSync(DETAIL_FILE, 'utf8')
const doneSrc = (): string => readFileSync(DONE_FILE, 'utf8')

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

const HELPER_END = '\nasync function submit('
/** 去掉 TS 标注后才能用 new Function 求值源码片段。 */
function toJs(block: string): string {
  return block.replace(/: Record<string, unknown>/g, '').replace(/\): string \{/g, ') {')
}
function loadHelpers(source: string) {
  const start = source.indexOf('function flowAction(')
  const end = source.indexOf(HELPER_END, start)
  expect(start, 'flowAction 缺失').toBeGreaterThan(-1)
  expect(end, '流转工具块结束标记缺失').toBeGreaterThan(start)
  const block = toJs(source.slice(start, end))
  const factory = new Function(
    'formatBusinessDateTime', 'displayActivity', 'displayTaskTitle', 'displayPerson',
    block + '\nreturn { flowAction, flowTime, flowContent }',
  )
  return factory(
    (v: unknown) => formatBusinessDateTime(String(v ?? '')),
    (v: unknown) => String(v ?? '').trim() || '—',
    (v: unknown) => String(v ?? '').trim().replace(/^start:/i, '') || '新审批',
    (v: unknown) => String(v ?? '').trim() || '—',
  ) as { flowAction: (row: any) => string; flowTime: (row: any) => string; flowContent: (row: any) => string }
}
function mutate(source: string, from: string, to: string): string {
  expect(source, '变异锚点缺失').toContain(from)
  return source.replace(from, to)
}
const READABLE_ROW = { title: '同名标题', action: '审批通过', activityName: '财务复核', person: '张三', createTime: '2026-12-10 09:44:13.727996+08', content: '同意，按此方案执行。' }
/** 与模板同序拼行：动作 · 办理人 · 时间 · 意见（意见空则无此段）。 */
function composeLine(helpers: ReturnType<typeof loadHelpers>, row: any): string {
  const segments = [helpers.flowAction(row), '办理人：' + (String(row.person ?? '').trim() || '—'), helpers.flowTime(row)]
  const content = helpers.flowContent(row)
  if (content) segments.push('意见：' + content)
  return segments.join(' · ')
}
function expectReadable(line: string, row: any): void {
  expect(line, '动作').toContain(row.action)
  expect(line, '办理人').toContain(row.person)
  expect(line, '时间').toMatch(/\d{4}-\d{2}-\d{2} \d{2}:\d{2}/)
  expect(line, '意见').toContain(row.content)
}

describe('R532 流转记录可读性：正向', () => {
  it('①详情模板：序号 i+1、四要素、意见条件段、时间带机器可读 datetime', () => {
    const s = detailSrc()
    expect(s).toContain('{{ i + 1 }}.')
    expect(s).toContain('class="flow-action"')
    expect(s).toContain('class="flow-person"')
    expect(s).toContain('{{ flowTime(row) }}')
    expect(s).toContain(':datetime="String(row.createTime)"')
    expect(s).toContain('v-if="flowContent(row)"')
    expect(s).toContain('class="flow-content"')
    expect(s, '意见不得用占位冒充').not.toContain("flowContent(row) ?? '—'")
  })

  it('②已办模板：只读流转同样四要素并复用同一套字段命名', () => {
    const s = doneSrc()
    expect(s).toContain('{{ flowAction(log) }}')
    expect(s).toContain('{{ flowTime(log) }}')
    expect(s).toContain('v-if="flowContent(log)"')
    expect(s).toContain('class="flow-person"')
    expect(s).toContain(':datetime="String(log.createTime)"')
    expect(s).not.toContain('{{ log.id ??')
  })

  it('③动作优先级：action > activityName > 标题，全空给「动作未知」', () => {
    const helpers = loadHelpers(detailSrc())
    expect(helpers.flowAction({ action: '审批通过', activityName: '财务复核', title: '标题' })).toBe('审批通过')
    expect(helpers.flowAction({ activityName: '财务复核', title: '标题' })).toBe('财务复核')
    expect(helpers.flowAction({ title: 'start:某标题' })).toBe('某标题')
    expect(helpers.flowAction({ activity: '财务复核节点' }), '旧数据只有 activity 时不能丢').toBe('财务复核节点')
    expect(helpers.flowAction({})).toBe('动作未知')
  })

  it('④时间与意见：时间截到分钟、缺值说未知；意见去空白、空串保持空', () => {
    const helpers = loadHelpers(detailSrc())
    expect(helpers.flowTime({ createTime: '2026-12-10 09:44:13.727996+08' })).toBe(formatBusinessDateTime('2026-12-10 09:44:13.727996+08'))
    expect(helpers.flowTime({ createTime: '2026-12-10 09:44:13.727996+08' })).not.toContain(':13')
    expect(helpers.flowTime({})).toBe('时间未知')
    expect(helpers.flowContent({ content: '  同意  ' })).toBe('同意')
    expect(helpers.flowContent({ content: '   ' })).toBe('')
  })

  it('⑤运行时详情：同标题三行可区分，四要素进 DOM，空意见无意见段', async () => {
    const { host, app } = await mountDetail()
    const rows = Array.from(host.querySelectorAll('[data-testid="flow-log-row"]')) as HTMLElement[]
    expect(rows.length).toBe(3)
    const text = (n: number) => rows[n].textContent ?? ''
    expect(text(0)).toContain('1.')
    expect(text(0)).toContain('审批通过')
    expect(text(0)).toContain('办理人：张三')
    expect(text(0)).toContain(formatBusinessDateTime('2026-12-10 09:44:13.727996+08'))
    expect(text(0)).toContain('意见：同意，按此方案执行。')
    expect(text(1)).toContain('驳回')
    expect(text(1)).toContain('办理人：李四')
    expect(text(1), '空意见不得出现意见段').not.toContain('意见')
    expect(text(2), 'action 缺省用 activityName').toContain('财务复核')
    expect(text(0), '同标题行必须可区分').not.toBe(text(1))
    expect(rows[0].querySelector('time')?.getAttribute('datetime')).toBe('2026-12-10 09:44:13.727996+08')
    app.unmount()
  })

  it('⑥已完成任务追加完成时间且保留截止时间；进行中不追加', async () => {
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

  it('⑦运行时已办页：点开只读流转后每行含动作/办理人/时间/意见', async () => {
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

describe('R532 流转记录可读性：变异反证（实测判红）', () => {
  it('⑧直出标题：动作位被标题顶替 → 可读性断言失败', () => {
    const original = composeLine(loadHelpers(detailSrc()), READABLE_ROW)
    expect(() => expectReadable(original, READABLE_ROW)).not.toThrow()
    const mutated = loadHelpers(mutate(detailSrc(), 'if (action) return action', 'if (row.title) return String(row.title)'))
    const line = composeLine(mutated, READABLE_ROW)
    expect(line, '变异未生效').not.toContain('审批通过')
    expect(() => expectReadable(line, READABLE_ROW)).toThrow()
  })

  it('⑨丢失意见：content 段不再生成 → 可读性断言失败', () => {
    const original = composeLine(loadHelpers(detailSrc()), READABLE_ROW)
    expect(original).toContain('同意，按此方案执行。')
    const from = "function flowContent(row: Record<string, unknown>): string {\n  return String(row.content ?? '').trim()\n}"
    const to = "function flowContent(row: Record<string, unknown>): string {\n  return ''\n}"
    const mutated = loadHelpers(mutate(detailSrc(), from, to))
    const line = composeLine(mutated, READABLE_ROW)
    expect(line, '变异未生效').not.toContain('同意，按此方案执行。')
    expect(() => expectReadable(line, READABLE_ROW)).toThrow()
  })

  it('⑩丢失时间：时间不再格式化 → 可读性断言失败', () => {
    const original = composeLine(loadHelpers(detailSrc()), READABLE_ROW)
    expect(original).toMatch(/\d{4}-\d{2}-\d{2} \d{2}:\d{2}/)
    const mutated = loadHelpers(mutate(detailSrc(), "return raw ? formatBusinessDateTime(raw) : '时间未知'", "return ''"))
    const line = composeLine(mutated, READABLE_ROW)
    expect(line, '变异未生效').not.toMatch(/\d{4}-\d{2}-\d{2} \d{2}:\d{2}/)
    expect(() => expectReadable(line, READABLE_ROW)).toThrow()
  })
})
