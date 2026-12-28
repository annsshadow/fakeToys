// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R371: AttendanceApp.vue 写响应信封守护契约（源码级真执行，非文本断言）
// t874：整页真挂载要为 2408 行页面 mock 全部依赖，成本过高；按分诊保留「源码写入口 token
// 检查」并在此写明理由。但不再手写 stripTs 正则改写源码（内存变异）——改用真实的 TypeScript
// 编译器转换；函数定位改为按名正则，参数换行/空白/默认值都不影响提取。
// @vitest-environment node

import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import ts from 'typescript'
import { describe, expect, it } from 'vitest'
import { unwrapPage } from '../utils/pageEnvelope'

const source = readFileSync(fileURLToPath(new URL('./AttendanceApp.vue', import.meta.url)), 'utf8')

/**
 * 按函数名提取函数源码：只匹配 `[async] function <name>(`，再用括号配对找到参数列表
 * 结束处，函数体从其后第一个 `{` 开始按引号感知的括号配对截取。
 */
function extractFn(sig: string): string | null {
  const name = /function\s+([A-Za-z0-9_$]+)/.exec(sig)?.[1]
  if (!name) return null
  const head = new RegExp(`(?:async\\s+)?function\\s+${name}\\s*\\(`).exec(source)
  if (!head) return null
  const start = head.index
  let depth = 0
  let open = -1
  for (let j = start + head[0].length - 1; j < source.length; j++) {
    const c = source[j]
    if (c === '(') depth++
    else if (c === ')') {
      depth--
      if (depth === 0) {
        open = source.indexOf('{', j + 1)
        break
      }
    }
  }
  if (open < 0) return null
  let bodyDepth = 0,
    quote: string | null = null,
    esc = false
  for (let j = open; j < source.length; j++) {
    const c = source[j]
    if (quote) {
      if (esc) {
        esc = false
        continue
      }
      if (c === '\\') {
        esc = true
        continue
      }
      if (c === quote) quote = null
      continue
    }
    if (c === "'" || c === '"' || c === '`') {
      quote = c
      continue
    }
    if (c === '{') bodyDepth++
    else if (c === '}') {
      bodyDepth--
      if (bodyDepth === 0) return source.slice(start, j + 1)
    }
  }
  return null
}

/** 用真实 TypeScript 编译器去掉类型标注，不再手写正则在内存里改写源码。 */
function toJs(code: string): string {
  return ts.transpileModule(code, {
    compilerOptions: { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.None },
  }).outputText
}

const wsSrc = extractFn('function writeSucceeded(')
const gwSrc = extractFn('async function guardedWrite(')
if (!wsSrc || !gwSrc) throw new Error('AttendanceApp.vue 中找不到 writeSucceeded / guardedWrite')
const succeeded: (resp: any) => boolean = new Function(`${toJs(wsSrc)}\nreturn writeSucceeded`)()
const guarded: (p: Promise<any>) => Promise<any> = new Function(
  'writeSucceeded',
  `${toJs(gwSrc)}\nreturn guardedWrite`,
)(succeeded)

type Opts = { prompts?: string[]; confirm?: boolean; moreTab?: string; form?: Record<string, string> }
function makeCtx(resp: any, opts: Opts = {}) {
  const calls: any = { api: [], toast: [], loadAppeals: 0, loadData: 0, switchMore: 0, confirm: null, prompts: [] }
  const api: any = new Proxy(
    {},
    {
      get:
        (_t, method: string) =>
        async (...args: any[]) => {
          calls.api.push({ method, args })
          const r = typeof resp === 'function' ? resp(method, args) : resp
          if (r?.__reject) throw new Error(r.__reject)
          return r
        },
    },
  )
  const toast = {
    success: (m: string) => calls.toast.push(['success', m]),
    error: (m: string) => calls.toast.push(['error', m]),
    info: (m: string) => calls.toast.push(['info', m]),
  }
  const q = [...(opts.prompts ?? [])]
  const prompt = (...a: any[]) => {
    calls.prompts.push(a)
    return q.shift() ?? ''
  }
  const confirmMsg = async () => {
    calls.confirm = opts.confirm === undefined ? true : opts.confirm
    return calls.confirm
  }
  const rows = { value: [{ id: 'R371-ROW' }] }
  calls.rows = rows
  const moreItems = { value: [] }
  const moreTab = { value: opts.moreTab ?? 'v2group' }
  const configForm = { value: { kind: '', error: '', ...(opts.form ?? {}) } }
  const params = [api, toast, prompt, confirmMsg, succeeded, guarded, calls, rows, moreItems, moreTab, configForm]
  const attendanceService = new Proxy(
    {},
    {
      get: (_t, method: string) => (...args: any[]) => api[method](`/attendance/assemble/control/${method}`, ...args),
    },
  )
  const names = [
    '__api',
    '__toast',
    '__prompt',
    '__confirmMsg',
    '__succeeded',
    '__guarded',
    '__calls',
    '__rows',
    '__moreItems',
    '__moreTab',
    '__configForm',
    '__attendanceService',
    '__unwrapPage',
  ]
  const prelude = `
    const api = __api, attendanceService = __attendanceService, toast = __toast, prompt = __prompt, confirmMsg = __confirmMsg,
      writeSucceeded = __succeeded, guardedWrite = __guarded,
      loadAppeals = async () => { __calls.loadAppeals++ },
      loadData = () => { __calls.loadData++ },
      loadRules = () => {}, loadWorkplaces = () => {}, loadSettings = () => {},
      switchMore = () => { __calls.switchMore++ },
      records = __rows, moreItems = __moreItems, moreTab = __moreTab, configForm = __configForm,
      unwrapPage = __unwrapPage,
      // t525：attWrite3 新增模块级在途旗标（防重复提交），切片 harness 需同形 stub。
      attWriteBusy = { value: false },
      businessTodayYMD = () => '2026-11-22',
      businessTodayYM = () => '2026-11',
      qc = { invalidateQueries() {} }, am = { mutate() {} };
  `
  const compile = (sig: string, name: string) => {
    const body = extractFn(sig)
    if (!body) throw new Error(`无法提取函数: ${sig}`)
  return new Function(...names, `${prelude}\n${toJs(body)}\nreturn ${name}`)(...params, attendanceService, unwrapPage)
  }
  return { calls, compile }
}

const CASES: Array<{
  id: string
  sig: string
  fn: string
  args: any[]
  prompts: string[]
  form?: Record<string, string>
  confirm?: boolean
  moreTab?: string
  ok: string
  eff: string
}> = [
  {
    id: 'auditAppealV2',
    sig: 'async function auditAppealV2(a: A, auditStatus: string)',
    fn: 'auditAppealV2',
    args: [{ id: 'R371-A' }, 'approved'],
    prompts: [],
    ok: '已审核申诉',
    eff: 'loadAppeals',
  },
  {
    id: 'checkAppeal',
    sig: 'async function checkAppeal(a: A)',
    fn: 'checkAppeal',
    args: [{ id: 'R371-A' }],
    prompts: [],
    ok: '已标记检查',
    eff: 'loadAppeals',
  },
  {
    id: 'updateAppealStatus',
    sig: 'async function updateAppealStatus(a: A, status: string)',
    fn: 'updateAppealStatus',
    args: [{ id: 'R371-A' }, 'processing'],
    prompts: [],
    ok: '已更新申诉状态',
    eff: 'loadAppeals',
  },
  {
    id: 'archiveAppeal',
    sig: 'async function archiveAppeal(a: A)',
    fn: 'archiveAppeal',
    args: [{ id: 'R371-A' }],
    prompts: [],
    confirm: true,
    ok: '已归档申诉',
    eff: 'loadAppeals',
  },
  {
    id: 'attV2Write/workplaceCreate',
    sig: 'async function attV2Write(op: string)',
    fn: 'attV2Write',
    args: ['workplaceCreate'],
    prompts: ['R371地点', 'R371地址'],
    ok: '考勤 v2 操作已提交',
    eff: '',
  },
  {
    id: 'attCoreEntity/recordCreate',
    sig: 'async function attCoreEntity(op: string)',
    fn: 'attCoreEntity',
    args: ['recordCreate'],
    prompts: [],
    form: { userId: 'R371人员', checkInTime: '2026-11-22 09:00' },
    ok: '考勤核心实体操作已提交',
    eff: '',
  },
  {
    id: 'attWrite3/adminCreate',
    sig: 'async function attWrite3(op: string)',
    fn: 'attWrite3',
    args: ['adminCreate'],
    prompts: [],
    ok: '考勤操作已提交',
    eff: '',
  },
  {
    id: 'attV2Ops/appealMgrStatus',
    sig: 'async function attV2Ops(op: string)',
    fn: 'attV2Ops',
    args: ['appealMgrStatus'],
    prompts: ['R371-OP'],
    ok: '考勤操作已提交',
    eff: '',
  },
  {
    id: 'attAppealWrite/appealById',
    sig: 'async function attAppealWrite(op: string)',
    fn: 'attAppealWrite',
    args: ['appealById'],
    prompts: ['R371-APPEAL'],
    ok: '申诉流程已发起',
    eff: '',
  },
  {
    id: 'reciveDetailById',
    sig: 'async function reciveDetailById()',
    fn: 'reciveDetailById',
    args: [],
    prompts: ['R371-DETAIL'],
    ok: '明细接收已提交',
    eff: '',
  },
  {
    id: 'createAttDetail',
    sig: 'async function createAttDetail()',
    fn: 'createAttDetail',
    args: [],
    prompts: ['R371-PERSON', '2026-11-22', 'normal'],
    ok: '考勤明细已创建',
    eff: 'loadData',
  },
  {
    id: 'reciveMobileDetail',
    sig: 'async function reciveMobileDetail()',
    fn: 'reciveMobileDetail',
    args: [],
    prompts: ['R371-PERSON', '2026-11-22'],
    ok: '移动端接收已提交',
    eff: '',
  },
  {
    id: 'myMobileDetail',
    sig: 'async function myMobileDetail()',
    fn: 'myMobileDetail',
    args: [],
    prompts: ['R371-PERSON'],
    ok: '我的考勤明细',
    eff: '',
  },
  {
    id: 'importLeave',
    sig: 'async function importLeave()',
    fn: 'importLeave',
    args: [],
    prompts: ['sick', 'R371-PERSON'],
    ok: '请假导入已提交',
    eff: '',
  },
  {
    id: 'importAttV2Records/daily',
    sig: 'async function importAttV2Records(mode: string)',
    fn: 'importAttV2Records',
    args: ['daily'],
    prompts: ['2026-11-22', 'R371-PERSON', 'OnDuty'],
    ok: '按日导入',
    eff: '',
  },
  {
    id: 'checkMyRestDate',
    sig: 'async function checkMyRestDate()',
    fn: 'checkMyRestDate',
    args: [],
    prompts: ['2026-11-22'],
    ok: '休息日校验已提交',
    eff: '',
  },
  {
    id: 'analyseOne',
    sig: 'async function analyseOne(r: R)',
    fn: 'analyseOne',
    args: [{ id: 'R371-D' }],
    prompts: [],
    ok: '已标记分析',
    eff: '',
  },
  {
    id: 'archiveOne',
    sig: 'async function archiveOne(r: R)',
    fn: 'archiveOne',
    args: [{ id: 'R371-D' }],
    prompts: [],
    ok: '已归档',
    eff: '',
  },
  {
    id: 'deleteDetail',
    sig: 'async function deleteDetail(r: R)',
    fn: 'deleteDetail',
    args: [{ id: 'R371-ROW' }],
    prompts: [],
    confirm: true,
    ok: '已删除',
    eff: 'loadData',
  },
  {
    id: 'addGroup',
    sig: 'async function addGroup()',
    fn: 'addGroup',
    args: [],
    prompts: [],
    form: { groupName: 'R371组' },
    ok: '已新建考勤组',
    eff: 'switchMore',
  },
  {
    id: 'addShift',
    sig: 'async function addShift()',
    fn: 'addShift',
    args: [],
    prompts: [],
    form: { shiftName: 'R371班', onDutyTime: '09:00', offDutyTime: '18:00' },
    ok: '已新建班次',
    eff: 'switchMore',
  },
  {
    id: 'addLeave',
    sig: 'async function addLeave()',
    fn: 'addLeave',
    args: [],
    prompts: [],
    form: { leaveType: '事假', leaveStart: '2026-11-22 09:00', leaveEnd: '2026-11-22 18:00' },
    ok: '已新建请假',
    eff: 'switchMore',
  },
  {
    id: 'addSelfHoliday',
    sig: 'async function addSelfHoliday()',
    fn: 'addSelfHoliday',
    args: [],
    prompts: [],
    form: { holidayDate: '2026-11-22', holidayReason: 'R371' },
    ok: '假期申请已提交',
    eff: 'switchMore',
  },
  {
    id: 'syncDingding',
    sig: 'async function syncDingding()',
    fn: 'syncDingding',
    args: [],
    prompts: ['2026-11-01', '2026-11-22'],
    ok: '钉钉同步已启动',
    eff: '',
  },
  {
    id: 'syncQywx',
    sig: 'async function syncQywx()',
    fn: 'syncQywx',
    args: [],
    prompts: ['2026-11-01', '2026-11-22'],
    ok: '企微同步已启动',
    eff: '',
  },
  {
    id: 'statDingdingPerson',
    sig: 'async function statDingdingPerson()',
    fn: 'statDingdingPerson',
    args: [],
    prompts: ['2026', '11'],
    ok: '个人月统计已触发',
    eff: '',
  },
  {
    id: 'syncGroupSchedule',
    sig: 'async function syncGroupSchedule()',
    fn: 'syncGroupSchedule',
    args: [],
    prompts: ['G371', 'U371', '2026-11'],
    ok: '群排班同步已受理',
    eff: '',
  },
  {
    id: 'deleteMore',
    sig: 'async function deleteMore(it: MoreItem)',
    fn: 'deleteMore',
    args: [{ id: 'R371-M' }],
    prompts: [],
    confirm: true,
    ok: '已删除',
    eff: 'switchMore',
  },
  {
    id: 'addCycle',
    sig: 'async function addCycle()',
    fn: 'addCycle',
    args: [],
    prompts: [],
    form: { cycleYear: '2026', cycleMonth: '11' },
    ok: '已新建统计周期',
    eff: '',
  },
]

describe('R371 writeSucceeded / guardedWrite', () => {
  it('type:success 无权威 bool 仍判成功', () => expect(succeeded({ type: 'success', data: {} })).toBe(true))
  it('type 缺省且 success 非 false 判成功', () => expect(succeeded({ success: true, data: {} })).toBe(true))
  it('type:error 判失败', () => expect(succeeded({ type: 'error', message: 'x' })).toBe(false))
  it('success:false 判失败', () => expect(succeeded({ type: 'success', success: false })).toBe(false))
  it('undefined/null 判失败', () => {
    expect(succeeded(undefined)).toBe(false)
    expect(succeeded(null)).toBe(false)
  })
  it('guardedWrite 对 type:error 抛后端 message，对成功透传', async () => {
    await expect(guarded(Promise.resolve({ type: 'error', message: 'R371 backend error' }))).rejects.toThrow(
      'R371 backend error',
    )
    await expect(guarded(Promise.resolve({ type: 'success', data: { id: 'X' } }))).resolves.toMatchObject({
      type: 'success',
    })
  })
})

describe('R371 真实写函数 200+type:error 不误报成功', () => {
  for (const c of CASES) {
    it(`${c.id}: type:error → toast.error 透传 message 且不落态`, async () => {
      const ctx = makeCtx(
        { type: 'error', message: 'R371 backend error' },
        { prompts: c.prompts, form: (c as any).form, confirm: (c as any).confirm, moreTab: (c as any).moreTab },
      )
      const fn = ctx.compile(c.sig, c.fn)
      await fn(...c.args)
      const succ = ctx.calls.toast.filter((t: any) => t[0] === 'success')
      expect(
        succ.some((t: any) => String(t[1]).includes(c.ok)),
        '不应弹成功 toast',
      ).toBe(false)
      const err = ctx.calls.toast.filter((t: any) => t[0] === 'error')
      expect(
        err.some((t: any) => String(t[1]).includes('R371 backend error')),
        '应透传后端 message',
      ).toBe(true)
      if (c.eff) expect((ctx.calls as any)[c.eff], '成功副作用不应触发').toBe(0)
      if (c.id === 'deleteDetail')
        expect(
          (ctx.calls.rows?.value || []).some((x: any) => x.id === 'R371-ROW'),
          '行不应被移除',
        ).toBe(true)
    })
    it(`${c.id}: type:success → 成功 toast 与副作用保持`, async () => {
      const ctx = makeCtx(
        { type: 'success', data: { id: 'R371-NEW', inserted: 1, count: 1 } },
        { prompts: c.prompts, form: (c as any).form, confirm: (c as any).confirm, moreTab: (c as any).moreTab },
      )
      const fn = ctx.compile(c.sig, c.fn)
      await fn(...c.args)
      expect(
        ctx.calls.toast.some((t: any) => t[0] === 'success' && String(t[1]).includes(c.ok)),
        '成功 toast 应保留',
      ).toBe(true)
      if (c.eff) expect((ctx.calls as any)[c.eff], '成功副作用应触发').toBeGreaterThan(0)
    })
  }
})
